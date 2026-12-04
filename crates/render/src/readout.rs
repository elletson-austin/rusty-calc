//! What's under the cursor in a 2D view, as lines of text. Pure: same arguments, same lines.
//!
//! meshes/ turns plots into vertices; this turns plots plus a cursor point into the
//! hover readout. The UI only draws what this returns.
//!
//! ```text
//! x = 1.50,  y = 0.75              the cursor, rounded to what one pixel can show
//! y = x^2:  y = 2.25               a curve, at the cursor's x (and a dot on the curve there)
//! z = x^2 + y^2:  z = 2.8125       a surface or contour, at the cursor's (x, y)
//! ```

use document::{Color, Plane, Plot, PlotKind, format_g};
use mathcore::{Axis, PlaneField};

use crate::meshes::{Range, curve_axis_in_plane, region_test};

/// A point in a plane: (horizontal, vertical).
pub type PlanePoint = (f64, f64);

#[derive(Debug, Clone, PartialEq)]
pub struct ReadoutLine {
    pub text: String,
    /// `None`: the normal text color.
    pub color: Option<Color>,
    /// A point on a curve to mark with a dot.
    pub marker: Option<PlanePoint>,
}

/// Viewport pixel (x right, y down) → plane coordinates (h right, v up).
#[must_use]
pub fn plane_point(pixel: (f64, f64), size: (f64, f64), h_range: Range, v_range: Range) -> PlanePoint {
    let ((px, py), (width, height)) = (pixel, size);
    let h = h_range.0 + px / width * (h_range.1 - h_range.0);
    let v = v_range.1 - py / height * (v_range.1 - v_range.0);
    (h, v)
}

/// The readout at `point` in `plane`. `step` is the size of one pixel in world units.
///
/// The point is first rounded to the digits that `step` can resolve, and every value is
/// computed at that rounded point, so the numbers shown always agree with each other.
pub fn readout<'a>(
    plots: impl IntoIterator<Item = &'a Plot>,
    plane: Plane,
    point: PlanePoint,
    step: f64,
) -> Vec<ReadoutLine> {
    let (h_axis, v_axis, _) = plane.axes();
    let decimals = (-step.log10() - 1e-9).ceil().max(0.0) as usize;
    let (h, v) = (round_to(point.0, decimals), round_to(point.1, decimals));

    let cursor = format!("{h_axis} = {},  {v_axis} = {}", fixed(h, decimals), fixed(v, decimals));
    let mut lines = vec![ReadoutLine { text: cursor, color: None, marker: None }];
    let mut shown: Vec<String> = Vec::new();
    for plot in plots {
        // a surface and its contour show the same value: once (a gradient shows another)
        let key = match plot.kind() {
            PlotKind::Gradient { .. }
            | PlotKind::Hessdet { .. }
            | PlotKind::Critical
            | PlotKind::Solution
            | PlotKind::Particles => {
                plot.label()
            }
            PlotKind::Curve
            | PlotKind::Surface { .. }
            | PlotKind::Contour { .. }
            | PlotKind::Parametric
            | PlotKind::Point
            | PlotKind::Tangent
            // arrows and slopes of one system show the same field
            | PlotKind::Arrows { .. }
            | PlotKind::Slopes => plot.text().to_string(),
        };
        if shown.contains(&key) {
            continue;
        }
        // a restricted plot isn't there outside its region
        let mut point = [0.0; 3];
        (point[h_axis.index()], point[v_axis.index()]) = (h, v);
        if region_test(plot).is_some_and(|m| m(point) > 0.0) {
            continue;
        }
        if let Some(line) = plot_line(plot, plane, h, v) {
            shown.push(key);
            lines.push(line);
        }
    }
    lines
}

fn plot_line(plot: &Plot, plane: Plane, h: f64, v: f64) -> Option<ReadoutLine> {
    let (h_axis, v_axis, _) = plane.axes();
    let at = |axis: Axis| if axis == h_axis { Some(h) } else { (axis == v_axis).then_some(v) };
    if let Some(hessdet) = plot.hessdet_of() {
        // D, and what the second derivative test would say of a critical point here
        let args = [at(hessdet.d.inputs[0])?, at(hessdet.d.inputs[1])?];
        let d = hessdet.d.eval(&args);
        let text = match hessdet.verdict(&args) {
            Some(verdict) if d.is_finite() => {
                format!("{}:  D = {},  {verdict}", plot.label(), significant(d))
            }
            _ => format!("{}:  undefined", plot.label()),
        };
        return Some(ReadoutLine { text, color: Some(plot.color()), marker: None });
    }
    if let Some(field) = plot.field_of() {
        return field_line(plot, field, plane, h, v);
    }
    if let Some(arrows) = plot.vector_of() {
        // F(x, y) at the cursor, in the xy view where its arrows are; a field of three
        // inputs has no point here
        let field = &arrows.field;
        if plane != Plane::Xy || field.dimension() != 2 {
            return None;
        }
        let [fx, fy, _] = field.at(&[h, v]);
        let text = if fx.is_finite() && fy.is_finite() {
            format!("{}:  ({}, {})", field.name(), significant(fx), significant(fy))
        } else {
            format!("{}:  undefined", field.name())
        };
        return Some(ReadoutLine { text, color: Some(plot.color()), marker: None });
    }
    // A parametric curve has no single value at the cursor (a circle has two at most x),
    // so it has no line.
    let eq = plot.equation()?;
    let line = |value: f64, marker| {
        Some(ReadoutLine { text: describe(plot, eq.output, value), color: Some(plot.color()), marker })
    };

    match plot.kind() {
        PlotKind::Curve => {
            let input_axis = curve_axis_in_plane(eq, plane)?;
            let input = at(input_axis).expect("curve_axis_in_plane returns an in-plane axis");
            let args: &[f64] = if eq.inputs.is_empty() { &[] } else { &[input] };
            let value = eq.eval(args);
            let marker =
                value.is_finite().then(|| if input_axis == h_axis { (input, value) } else { (value, input) });
            line(value, marker)
        }
        PlotKind::Surface { .. } | PlotKind::Contour { .. } => {
            let args = [at(eq.inputs[0])?, at(eq.inputs[1])?];
            line(eq.eval(&args), None)
        }
        PlotKind::Gradient { .. } => {
            let args = [at(eq.inputs[0])?, at(eq.inputs[1])?];
            let [gu, gv] = eq.gradient_at(&args)[..] else {
                unreachable!("a Plot with PlotKind::Gradient has 2 inputs")
            };
            let text = if gu.is_finite() && gv.is_finite() {
                format!("{}:  ∇ = ({}, {})", plot.label(), significant(gu), significant(gv))
            } else {
                format!("{}:  undefined", plot.label())
            };
            Some(ReadoutLine { text, color: Some(plot.color()), marker: None })
        }
        PlotKind::Parametric
        | PlotKind::Point
        | PlotKind::Tangent
        | PlotKind::Hessdet { .. }
        | PlotKind::Critical
        | PlotKind::Solution
        | PlotKind::Arrows { .. }
        | PlotKind::Slopes
        | PlotKind::Particles => None,
    }
}

/// An ODE's field at the cursor (Step 5c), in the xy view where it's drawn: y' for one
/// equation (the slope there), each state variable's rate for a system, and (y', y'') in a
/// phase plane (5d).
fn field_line(plot: &Plot, field: &PlaneField, plane: Plane, x: f64, y: f64) -> Option<ReadoutLine> {
    if !matches!(plane, Plane::Xy) {
        return None;
    }
    let (fx, fy) = field.at(x, y);
    let system = field.system();
    let text = if !(fx.is_finite() && fy.is_finite()) {
        format!("{}:  undefined", plot.text())
    } else if system.independent() == "x" && !field.is_phase() {
        format!("{}:  y' = {}", plot.text(), significant(fy))
    } else {
        let s = system.state();
        format!("{}:  ({}', {}') = ({}, {})", plot.text(), s[0], s[1], significant(fx), significant(fy))
    };
    Some(ReadoutLine { text, color: Some(plot.color()), marker: None })
}

fn describe(plot: &Plot, output: Axis, value: f64) -> String {
    if !value.is_finite() {
        return format!("{}:  undefined", plot.text());
    }
    format!("{}:  {output} = {}", plot.text(), significant(value))
}

/// `value` to a fixed number of decimals, with no "-0.00".
fn fixed(value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    if text.parse::<f64>() == Ok(0.0) { text.trim_start_matches('-').to_string() } else { text }
}

/// Five significant digits, without float noise (0.30000000000000004) or -0.
fn significant(value: f64) -> String {
    format_g(round_to(value, 10) + 0.0, 5)
}

/// Round to `decimals` places, as the decimal text shows it (like Python's `round`).
fn round_to(value: f64, decimals: usize) -> f64 {
    format!("{value:.decimals$}").parse().expect("a formatted f64 parses")
}
