//! Focus on hover in a 2D view (docs/design/view-2d.md, board C): which curve is under the
//! cursor, and the marks on it: its zeros, its extrema, and where it crosses the other
//! curves. Pure: same arguments, same answer.
//!
//! The work is numeric and bounded: each of the (at most `MAX_CROSSING_CURVES` + 2) searches
//! is mathcore's `find_roots` over the visible range (4001 evaluations), and a curve whose
//! evaluation costs more than `COST_LIMIT` nodes is left out. The app calls `focus_marks`
//! when the hovered curve or the view changes, not every frame.

use document::{ObjectId, Plane, Plot, PlotKind, format_g};
use mathcore::{BinOp, Compiled, Expr, compile, diff, find_roots};

use crate::meshes::{Range, curve_axis_in_plane, region_test};
use crate::readout::PlanePoint;

/// The most marks of each kind on the hovered curve.
pub const MAX_MARKS_PER_KIND: usize = 8;
/// The most other curves it is crossed with.
pub const MAX_CROSSING_CURVES: usize = 8;
/// A curve costing more nodes per evaluation than this is not searched (`find_roots`
/// evaluates 4001 times per search).
pub const COST_LIMIT: f64 = 2000.0;
/// How near the cursor a curve must pass to be the hovered one, in points.
pub const HOVER_REACH: f64 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkKind {
    Zero,
    Maximum,
    Minimum,
    Crossing,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    pub kind: MarkKind,
    pub point: PlanePoint,
    /// Short: `(1.57, 0)`, `max (1.57, 3)`.
    pub label: String,
}

/// Whether `plot` is a curve of one input drawn in `plane` (not restricted), and its input axis.
fn plain_curve(plot: &Plot, plane: Plane) -> Option<mathcore::Axis> {
    if !matches!(plot.kind(), PlotKind::Curve) || region_test(plot).is_some() {
        return None;
    }
    let eq = plot.equation()?;
    if eq.inputs.len() > 1 || eq.cost_per_point() > COST_LIMIT {
        return None;
    }
    curve_axis_in_plane(eq, plane)
}

/// The curve nearest the cursor, if one passes within `HOVER_REACH` points. `pixel` is the size
/// of one point in world units, (horizontal, vertical). The distance is perpendicular to the
/// curve (its slope read through dual numbers), so a steep curve is as easy to catch as a flat one.
#[must_use]
pub fn curve_under_cursor<'a>(
    plots: impl IntoIterator<Item = (ObjectId, &'a Plot)>,
    plane: Plane,
    cursor: PlanePoint,
    pixel: (f64, f64),
) -> Option<ObjectId> {
    let (h_axis, _, _) = plane.axes();
    let mut best: Option<(f64, ObjectId)> = None;
    for (id, plot) in plots {
        let Some(input_axis) = plain_curve(plot, plane) else { continue };
        let eq = plot.equation()?;
        // along = the input's coordinate and size of a point; across = the output's
        let (along, across, p_along, p_across) = if input_axis == h_axis {
            (cursor.0, cursor.1, pixel.0, pixel.1)
        } else {
            (cursor.1, cursor.0, pixel.1, pixel.0)
        };
        let args: &[f64] = if eq.inputs.is_empty() { &[] } else { &[along] };
        let value = eq.eval(args);
        let slope = if eq.inputs.is_empty() { 0.0 } else { eq.gradient_at(args)[0] };
        if !(value.is_finite() && slope.is_finite()) {
            continue;
        }
        let rise = (value - across) / p_across;
        let slope_in_points = slope * p_along / p_across;
        let distance = rise.abs() / (1.0 + slope_in_points * slope_in_points).sqrt();
        if distance <= HOVER_REACH && best.is_none_or(|(d, _)| distance < d) {
            best = Some((distance, id));
        }
    }
    best.map(|(_, id)| id)
}

/// The marks on `target` over the visible ranges: zeros, maxima and minima, and crossings with
/// each of `others` (curves of the same plane, in the same direction). Zeros first, then
/// extrema, then crossings, each kind capped; only points inside both ranges.
#[must_use]
pub fn focus_marks<'a>(
    target: &Plot,
    others: impl IntoIterator<Item = &'a Plot>,
    plane: Plane,
    h_range: Range,
    v_range: Range,
) -> Vec<Mark> {
    let Some(input_axis) = plain_curve(target, plane) else { return Vec::new() };
    let eq = target.equation().expect("a plain curve has an equation");
    let (h_axis, _, _) = plane.axes();
    let along = if input_axis == h_axis { h_range } else { v_range };
    let name = input_axis.name();
    let plane_point = |input: f64, output: f64| -> PlanePoint {
        if input_axis == h_axis { (input, output) } else { (output, input) }
    };
    let inside =
        |p: PlanePoint| (h_range.0..=h_range.1).contains(&p.0) && (v_range.0..=v_range.1).contains(&p.1);
    let value_at = |x: f64| eq.eval(&[x]);
    let text = |p: PlanePoint| format!("({}, {})", number(p.0), number(p.1));
    let mut marks: Vec<Mark> = Vec::new();
    let add = |marks: &mut Vec<Mark>, kind: MarkKind, point: PlanePoint, label: String, input: f64| {
        let near = |m: &Mark| {
            let m_input = if input_axis == h_axis { m.point.0 } else { m.point.1 };
            (m_input - input).abs() <= 1e-9 * (1.0 + input.abs())
        };
        if inside(point) && point.0.is_finite() && point.1.is_finite() && !marks.iter().any(near) {
            marks.push(Mark { kind, point, label });
            true
        } else {
            false
        }
    };

    if !eq.inputs.is_empty() {
        let Ok(f) = compile(&eq.expr, &[name]) else { return marks };
        // zeros
        for x in roots(&f, along).into_iter().take(MAX_MARKS_PER_KIND) {
            let p = plane_point(x, 0.0);
            add(&mut marks, MarkKind::Zero, p, text(p), x);
        }
        // extrema: where the derivative is zero and the curve turns
        if let Ok(derivative) = diff(&eq.expr, name)
            && let Ok(d) = compile(&derivative, &[name])
        {
            let delta = (along.1 - along.0) * 1e-4;
            let mut kept = 0;
            for x in roots(&d, along) {
                if kept == MAX_MARKS_PER_KIND {
                    break;
                }
                let (y, before, after) = (value_at(x), value_at(x - delta), value_at(x + delta));
                let kind = if y > before && y > after {
                    MarkKind::Maximum
                } else if y < before && y < after {
                    MarkKind::Minimum
                } else {
                    continue; // an inflection, or a plateau
                };
                let p = plane_point(x, y);
                let word = if kind == MarkKind::Maximum { "max" } else { "min" };
                if add(&mut marks, kind, p, format!("{word} {}", text(p)), x) {
                    kept += 1;
                }
            }
        }
    }
    // crossings with the other curves: where f - g = 0
    for other in others.into_iter().take(MAX_CROSSING_CURVES) {
        let (Some(other_axis), Some(other_eq)) = (plain_curve(other, plane), other.equation()) else {
            continue;
        };
        if other_axis != input_axis || other_eq.output != eq.output || other_eq.expr == eq.expr {
            continue;
        }
        let difference = Expr::bin(BinOp::Sub, eq.expr.clone(), other_eq.expr.clone());
        let Ok(g) = compile(&difference, &[name]) else { continue };
        let Some(scan) = find_roots(&g, along.0, along.1) else { continue };
        if scan.truncated {
            continue; // the curves coincide somewhere: no single point to mark
        }
        let args = |x: f64| if eq.inputs.is_empty() { Vec::new() } else { vec![x] };
        let mut kept = 0;
        for x in scan.roots {
            if kept == MAX_MARKS_PER_KIND {
                break;
            }
            let y = eq.eval(&args(x));
            let p = plane_point(x, y);
            if add(&mut marks, MarkKind::Crossing, p, text(p), x) {
                kept += 1;
            }
        }
    }
    marks
}

fn roots(f: &Compiled, (lo, hi): Range) -> Vec<f64> {
    find_roots(f, lo, hi).map(|scan| scan.roots).unwrap_or_default()
}

fn number(value: f64) -> String {
    let tidy: f64 = format!("{value:.10}").parse().unwrap_or(value);
    format_g(tidy + 0.0, 3)
}
