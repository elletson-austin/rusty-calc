//! Focus on hover in a 2D view (docs/design/view-2d.md, board C): which curve (or ODE solution,
//! or contour) is under the
//! cursor, and the marks on it: its zeros, its extrema, and where it crosses the other
//! curves. Pure: same arguments, same answer.
//!
//! The work is numeric and bounded: the hovered curve's own searches and one per other curve
//! (at most `MAX_CROSSING_CURVES`; `focus/crossings.rs`) are mathcore's `find_roots` (4001
//! evaluations), two parametric curves a `PARAMETRIC_SAMPLES` squared test of segments; a curve
//! whose evaluation costs more than `COST_LIMIT` nodes is left out. The app calls `focus_marks`
//! when the hovered curve or the view changes, not every frame.

mod crossings;

use document::{ObjectId, Plane, Plot, PlotKind, format_g};
use mathcore::{Axis, Compiled, Equation, Parametric, compile, diff, find_roots};

use crate::meshes::{Label, Place, Range, curve_axis_in_plane, region_test};
use crate::readout::PlanePoint;

use crossings::{Crossable, crossings};

/// The most marks of each kind on the hovered curve.
pub const MAX_MARKS_PER_KIND: usize = 8;
/// The most other curves it is crossed with.
pub const MAX_CROSSING_CURVES: usize = 8;
/// A curve costing more nodes per evaluation than this is not searched (`find_roots`
/// evaluates 4001 times per search).
pub const COST_LIMIT: f64 = 2000.0;
/// How many points of a parametric curve are tried against the cursor (a polyline).
pub const PARAMETRIC_SAMPLES: usize = 512;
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

/// The color of a mark's label.
const MARK_TEXT: [f32; 3] = [235.0 / 255.0; 3];

impl Mark {
    /// The mark's label, placed with the view's other labels (`label_corners`).
    #[must_use]
    pub fn text_in(&self, plane: Plane) -> Label {
        let (h, v, _) = plane.axes();
        let mut anchor = [0.0; 3];
        anchor[h.index()] = self.point.0;
        anchor[v.index()] = self.point.1;
        Label { text: self.label.clone(), anchor, color: MARK_TEXT, place: Place::Mark }
    }
}

/// Whether `plot` is a curve of one input drawn in `plane` (not restricted), and its input axis.
fn plain_curve(plot: &Plot, plane: Plane) -> Option<mathcore::Axis> {
    if !matches!(plot.kind(), PlotKind::Curve) || region_test(plot).is_some() {
        return None;
    }
    let eq = plot.function()?;
    if eq.inputs.len() > 1 || eq.cost_per_point() > COST_LIMIT {
        return None;
    }
    curve_axis_in_plane(eq, plane)
}

/// Whether `plot` is a parametric curve lying flat in `plane` (not restricted, not a fixed
/// point), cheap enough to sample.
fn plain_parametric(plot: &Plot, plane: Plane) -> Option<&Parametric> {
    if !matches!(plot.kind(), PlotKind::Parametric) || region_test(plot).is_some() {
        return None;
    }
    let curve = plot.parametric_curve()?;
    (curve.cost_per_point() <= COST_LIMIT && curve.is_flat_along(plane.axes().2)).then_some(curve)
}

/// The curve's points in the plane, `PARAMETRIC_SAMPLES` of them over its t range, and
/// whether they close up (the last is the first).
fn plane_samples(curve: &Parametric, plane: Plane) -> (Vec<PlanePoint>, bool) {
    let (h, v, _) = plane.axes();
    let (lo, hi) = curve.t_range;
    let points: Vec<PlanePoint> = (0..PARAMETRIC_SAMPLES)
        .map(|i| {
            let t = lo + (hi - lo) * i as f64 / (PARAMETRIC_SAMPLES - 1) as f64;
            let point = curve.point(t);
            (point[h.index()], point[v.index()])
        })
        .collect();
    let span = (hi - lo).abs().max(1.0);
    let closed = points
        .first()
        .zip(points.last())
        .is_some_and(|(a, b)| (a.0 - b.0).abs() <= 1e-9 * span && (a.1 - b.1).abs() <= 1e-9 * span);
    (points, closed)
}

/// How far, in points, the cursor is from the segment `a`-`b` (`pixel`: a point in world
/// units); `None` when an end isn't finite.
fn distance_to_segment(a: PlanePoint, b: PlanePoint, cursor: PlanePoint, pixel: (f64, f64)) -> Option<f64> {
    let scaled = |p: PlanePoint| ((p.0 - cursor.0) / pixel.0, (p.1 - cursor.1) / pixel.1);
    let (a, b) = (scaled(a), scaled(b));
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length_squared = dx * dx + dy * dy;
    // the nearest point of the segment to the cursor (the origin here)
    let along =
        if length_squared > 0.0 { (-(a.0 * dx + a.1 * dy) / length_squared).clamp(0.0, 1.0) } else { 0.0 };
    let distance = (a.0 + along * dx).hypot(a.1 + along * dy);
    distance.is_finite().then_some(distance)
}

/// How far, in points, the cursor is from the curve's polyline.
fn distance_to_polyline(points: &[PlanePoint], cursor: PlanePoint, pixel: (f64, f64)) -> f64 {
    points
        .windows(2)
        .filter_map(|w| distance_to_segment(w[0], w[1], cursor, pixel))
        .fold(f64::INFINITY, f64::min)
}

/// The points of an ODE solution drawn in `plane` (only the xy view, and only a one-equation
/// or two-variable system, which lie flat there: `solution_mesh`'s own test), at most
/// `MAX_STEPS` of them.
fn solution_samples(plot: &Plot, plane: Plane) -> Option<Vec<PlanePoint>> {
    if !matches!(plot.kind(), PlotKind::Solution) || plane != Plane::Xy || region_test(plot).is_some() {
        return None;
    }
    let solution = plot.solution_of()?;
    let system = solution.system();
    (system.is_one_equation() || system.dimension() == 2)
        .then(|| solution.points().iter().map(|p| (p[0], p[1])).collect())
}

/// A contour's level lines, each its value and its segments in the plane's own coordinates
/// (`level_lines`, over the sampling window the lines are drawn from): what
/// `contour_under_cursor` measures. The app keeps these between frames: they are a
/// `CONTOUR_SAMPLES` squared sampling to make.
pub type LevelLines = Vec<(f64, Vec<[PlanePoint; 2]>)>;

/// The contour and its level line passing within `HOVER_REACH` points of the cursor, the
/// nearest if several: (the plot, the line's value). `pixel` as for `curve_under_cursor`.
#[must_use]
pub fn contour_under_cursor<'a>(
    contours: impl IntoIterator<Item = (ObjectId, &'a LevelLines)>,
    cursor: PlanePoint,
    pixel: (f64, f64),
) -> Option<(ObjectId, f64)> {
    let mut best: Option<(f64, (ObjectId, f64))> = None;
    for (id, lines) in contours {
        for (level, segments) in lines {
            let distance = segments
                .iter()
                .filter_map(|[a, b]| distance_to_segment(*a, *b, cursor, pixel))
                .fold(f64::INFINITY, f64::min);
            if distance <= HOVER_REACH && best.is_none_or(|(d, _)| distance < d) {
                best = Some((distance, (id, *level)));
            }
        }
    }
    best.map(|(_, found)| found)
}

/// The curve nearest the cursor, if one passes within `HOVER_REACH` points. `pixel` is the size
/// of one point in world units, (horizontal, vertical). The distance is perpendicular to the
/// curve (its slope read through dual numbers), so a steep curve is as easy to catch as a flat one.
/// A parametric curve is a polyline of `PARAMETRIC_SAMPLES` points.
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
        if let Some(curve) = plain_parametric(plot, plane) {
            let distance = distance_to_polyline(&plane_samples(curve, plane).0, cursor, pixel);
            if distance <= HOVER_REACH && best.is_none_or(|(d, _)| distance < d) {
                best = Some((distance, id));
            }
            continue;
        }
        if let Some(points) = solution_samples(plot, plane) {
            let distance = distance_to_polyline(&points, cursor, pixel);
            if distance <= HOVER_REACH && best.is_none_or(|(d, _)| distance < d) {
                best = Some((distance, id));
            }
            continue;
        }
        let Some(input_axis) = plain_curve(plot, plane) else { continue };
        let eq = plot.function()?;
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

/// `plot` as something that can be crossed, if it is a curve of `plane`.
fn crossable(plot: &Plot, plane: Plane) -> Option<Crossable<'_>> {
    if let Some(curve) = plain_parametric(plot, plane) {
        return Some(Crossable::Path(curve));
    }
    Some(Crossable::Graph(plot.function()?, plain_curve(plot, plane)?))
}

/// Whether the two are one graph written twice: they cross nowhere and everywhere.
fn same_graph(a: Crossable, b: Crossable) -> bool {
    matches!((a, b), (Crossable::Graph(f, i), Crossable::Graph(g, j)) if i == j && f.expr == g.expr)
}

/// Adds a mark at `point`, unless it is undefined, outside the ranges, or at a point already
/// marked.
fn add_mark(
    marks: &mut Vec<Mark>,
    ranges: (Range, Range),
    kind: MarkKind,
    p: PlanePoint,
    label: String,
) -> bool {
    let ((h_lo, h_hi), (v_lo, v_hi)) = ranges;
    let same = |m: &Mark| {
        (m.point.0 - p.0).abs() <= 1e-9 * (1.0 + p.0.abs())
            && (m.point.1 - p.1).abs() <= 1e-9 * (1.0 + p.1.abs())
    };
    let inside = (h_lo..=h_hi).contains(&p.0) && (v_lo..=v_hi).contains(&p.1);
    if inside && p.0.is_finite() && p.1.is_finite() && !marks.iter().any(same) {
        marks.push(Mark { kind, point: p, label });
        true
    } else {
        false
    }
}

fn text(p: PlanePoint) -> String {
    format!("({}, {})", number(p.0), number(p.1))
}

/// The marks on `target` over the visible ranges: zeros, maxima and minima, and crossings with
/// each of `others` (the curves of the same plane, graphs in either direction and parametric
/// curves). Zeros first (a graph's) or extrema first (a parametric curve's), crossings last,
/// each kind capped; only points inside both ranges.
#[must_use]
pub fn focus_marks<'a>(
    target: &Plot,
    others: impl IntoIterator<Item = &'a Plot>,
    plane: Plane,
    h_range: Range,
    v_range: Range,
) -> Vec<Mark> {
    let Some(hovered) = crossable(target, plane) else { return Vec::new() };
    let ranges = (h_range, v_range);
    let mut marks = match hovered {
        Crossable::Graph(eq, input) => graph_marks(eq, input, plane, ranges),
        Crossable::Path(curve) => parametric_marks(curve, plane, ranges),
    };
    for other in others.into_iter().filter_map(|p| crossable(p, plane)).take(MAX_CROSSING_CURVES) {
        if same_graph(hovered, other) {
            continue;
        }
        let Some(points) = crossings(hovered, other, plane, h_range, v_range) else { continue };
        let mut kept = 0;
        for p in points {
            if kept == MAX_MARKS_PER_KIND {
                break;
            }
            if add_mark(&mut marks, ranges, MarkKind::Crossing, p, text(p)) {
                kept += 1;
            }
        }
    }
    marks
}

/// A graph's zeros, maxima and minima over the view's range of its input.
fn graph_marks(eq: &Equation, input_axis: Axis, plane: Plane, ranges: (Range, Range)) -> Vec<Mark> {
    let (h_axis, _, _) = plane.axes();
    let along = if input_axis == h_axis { ranges.0 } else { ranges.1 };
    let name = input_axis.name();
    let plane_point = |input: f64, output: f64| -> PlanePoint {
        if input_axis == h_axis { (input, output) } else { (output, input) }
    };
    let value_at = |x: f64| eq.eval(&[x]);
    let mut marks: Vec<Mark> = Vec::new();
    if !eq.inputs.is_empty() {
        let Ok(f) = compile(&eq.expr, &[name]) else { return marks };
        // zeros
        for x in roots(&f, along).into_iter().take(MAX_MARKS_PER_KIND) {
            let p = plane_point(x, 0.0);
            add_mark(&mut marks, ranges, MarkKind::Zero, p, text(p));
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
                if add_mark(&mut marks, ranges, kind, p, format!("{word} {}", text(p))) {
                    kept += 1;
                }
            }
        }
    }
    marks
}

/// The marks on a parametric curve over its t range, inside the view: where it turns along
/// each axis of the plane (the extrema of x(t) and of y(t): `max y (0, 1)`, `min x (-1, 0)`),
/// then where it crosses an axis (x(t) = 0, y(t) = 0). A crossing at the same point as an
/// extremum is that extremum. At most `MAX_MARKS_PER_KIND` extrema per component and zeros
/// per axis; a closed curve wraps t, so its start is not an end.
fn parametric_marks(curve: &Parametric, plane: Plane, ranges: (Range, Range)) -> Vec<Mark> {
    let (h, v, _) = plane.axes();
    let (lo, hi) = curve.t_range;
    let closed = plane_samples(curve, plane).1;
    let at = |t: f64| {
        let point = curve.point(t);
        (point[h.index()], point[v.index()])
    };
    let mut marks: Vec<Mark> = Vec::new();
    let delta = (hi - lo) * 1e-4;
    // t's neighbour beyond `t`: wrapped round on a closed curve, none past an open end
    let neighbour = |t: f64| -> Option<f64> {
        if t < lo || t > hi {
            closed.then_some(if t < lo { t + (hi - lo) } else { t - (hi - lo) })
        } else {
            Some(t)
        }
    };
    // the components in the plane, as (index in the plane, name for the labels)
    let components = [(h, h.name()), (v, v.name())];
    for (axis, name) in components {
        let component = &curve.components[axis.index()];
        let Ok(derivative) = diff(component, "t") else { continue };
        let Ok(d) = compile(&derivative, &["t"]) else { continue };
        let value = |t: f64| curve.point(t)[axis.index()];
        let mut kept = 0;
        for t in roots(&d, curve.t_range) {
            if kept == MAX_MARKS_PER_KIND {
                break;
            }
            let (Some(before), Some(after)) = (neighbour(t - delta), neighbour(t + delta)) else { continue };
            let (y, before, after) = (value(t), value(before), value(after));
            let kind = if y > before && y > after {
                MarkKind::Maximum
            } else if y < before && y < after {
                MarkKind::Minimum
            } else {
                continue; // an inflection, or a plateau
            };
            let p = at(t);
            let word = if kind == MarkKind::Maximum { "max" } else { "min" };
            if add_mark(&mut marks, ranges, kind, p, format!("{word} {name} {}", text(p))) {
                kept += 1;
            }
        }
    }
    for (axis, _) in components {
        let Ok(f) = compile(&curve.components[axis.index()], &["t"]) else { continue };
        for t in roots(&f, curve.t_range).into_iter().take(MAX_MARKS_PER_KIND) {
            let p = at(t);
            add_mark(&mut marks, ranges, MarkKind::Zero, p, text(p));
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
