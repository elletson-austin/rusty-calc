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
use mathcore::{Axis, PlaneField, if_critical};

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
            // a hessdet's D isn't its surface's value (R3d: drawn as a contour)
            PlotKind::Contour { .. } if plot.hessdet_of().is_some() => plot.label(),
            // nor is a gradient's ∇f (R3d2: drawn as arrows)
            PlotKind::Arrows { .. } if plot.gradient_of().is_some() => plot.label(),
            PlotKind::Critical
            | PlotKind::Extrema
            | PlotKind::Solution
            | PlotKind::Orbit
            | PlotKind::Domain
            | PlotKind::Particles
            | PlotKind::Grid
            | PlotKind::Morph
            | PlotKind::Eigen
            | PlotKind::Equilibria
            | PlotKind::Eigenvectors
            | PlotKind::Separatrices
            | PlotKind::Roots => {
                plot.label()
            }
            PlotKind::Curve
            | PlotKind::Surface { .. }
            | PlotKind::Contour { .. }
            | PlotKind::Parametric
            | PlotKind::Point
            | PlotKind::Arrow
            // arrows and slopes of one system show the same field
            | PlotKind::Arrows { .. }
            | PlotKind::Slopes => plot.text().to_string(),
        };
        if shown.contains(&key) {
            continue;
        }
        if let Some(reading) = reading_at(plot, plane, h, v) {
            shown.push(key);
            lines.push(reading.into_line());
        }
    }
    lines
}

/// What one plot reads at a point of its plane: its name, and its value as the readout
/// writes it (`shown`) and as the legend does (`value`). `None` for a value: undefined here.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Reading {
    pub name: String,
    /// After the name in the readout: `y = 2.25`. `None`: `undefined`.
    pub shown: Option<String>,
    /// In the legend's row: `2.25`. `None`: `—`.
    pub value: Option<String>,
    pub color: Color,
    pub marker: Option<PlanePoint>,
}

impl Reading {
    /// A reading whose legend value is what the readout shows.
    fn same(plot: &Plot, name: String, shown: Option<String>) -> Reading {
        Reading { name, value: shown.clone(), shown, color: plot.color(), marker: None }
    }

    fn into_line(self) -> ReadoutLine {
        let text = format!("{}:  {}", self.name, self.shown.as_deref().unwrap_or("undefined"));
        ReadoutLine { text, color: Some(self.color), marker: self.marker }
    }
}

/// The plot's reading at (h, v) of its plane. `None`: it has no value to give there (a
/// parametric curve, a point, or a restricted plot outside its region).
pub(crate) fn reading_at(plot: &Plot, plane: Plane, h: f64, v: f64) -> Option<Reading> {
    let (h_axis, v_axis, _) = plane.axes();
    // a restricted plot isn't there outside its region
    let mut point = [0.0; 3];
    (point[h_axis.index()], point[v_axis.index()]) = (h, v);
    if region_test(plot).is_some_and(|m| m(point) > 0.0) {
        return None;
    }
    plot_line(plot, plane, h, v)
}

fn plot_line(plot: &Plot, plane: Plane, h: f64, v: f64) -> Option<Reading> {
    let (h_axis, v_axis, _) = plane.axes();
    let at = |axis: Axis| if axis == h_axis { Some(h) } else { (axis == v_axis).then_some(v) };
    if let Some(hessdet) = plot.hessdet_of() {
        // D, and what the second derivative test would say of a critical point here
        let args = [at(hessdet.d.inputs[0])?, at(hessdet.d.inputs[1])?];
        let d = hessdet.d.eval(&args);
        let shown = match hessdet.verdict(&args) {
            Some(verdict) if d.is_finite() => {
                Some(format!("D = {},  {}", significant(d), if_critical(&verdict)))
            }
            _ => None,
        };
        return Some(Reading::same(plot, plot.label(), shown));
    }
    if let Some(field) = plot.field_of() {
        return field_line(plot, field, plane, h, v);
    }
    if let Some(arrows) = plot.vector_of() {
        // F at the cursor, in the view of its two inputs where its arrows are (xy for
        // F(x, y), the graph's inputs for a gradient); a field of three inputs has no point
        // here
        let field = &arrows.field;
        let [a, b] = field.axes() else { return None };
        let [fa, fb, _] = field.at(&[at(*a)?, at(*b)?]);
        let shown = (fa.is_finite() && fb.is_finite()).then(|| (significant(fa), significant(fb)));
        return Some(match arrows.graph {
            Some(_) => Reading::same(plot, plot.label(), shown.map(|(a, b)| format!("∇ = ({a}, {b})"))),
            None => Reading::same(plot, field.name().to_string(), shown.map(|(a, b)| format!("({a}, {b})"))),
        });
    }
    // a solution is its sampled points, not an equation
    if matches!(plot.kind(), PlotKind::Solution) {
        return solution_line(plot, plane, h);
    }
    // A parametric curve has no single value at the cursor (a circle has two at most x),
    // so it has no line.
    let eq = plot.function()?;
    // the readout says `y = 2.25`; the legend's row, whose formula already says `y =`, `2.25`
    let line = |value: f64, marker| {
        let number = value.is_finite().then(|| significant(value));
        Some(Reading {
            // a tangent's text is its graph's and its point: named by its word too
            name: if plot.tangent_plane().is_some() { plot.label() } else { plot.text().to_string() },
            shown: number.as_ref().map(|n| format!("{} = {n}", eq.output)),
            value: number,
            color: plot.color(),
            marker,
        })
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
        PlotKind::Parametric
        | PlotKind::Point
        | PlotKind::Arrow
        | PlotKind::Critical
        | PlotKind::Extrema
        | PlotKind::Solution
        | PlotKind::Orbit
        | PlotKind::Domain
        | PlotKind::Arrows { .. }
        | PlotKind::Slopes
        | PlotKind::Particles
        | PlotKind::Grid
        | PlotKind::Morph
        | PlotKind::Eigen
        | PlotKind::Equilibria
        | PlotKind::Eigenvectors
        | PlotKind::Separatrices
        | PlotKind::Roots => None,
    }
}

/// A solution's value at the cursor's time (the xy view, where it's drawn): one equation's
/// y at x = h, between the two sampled points around it, as the curve is drawn. `None`
/// outside what was sampled (past its range, or where it blew up), and for what isn't a
/// graph over the horizontal axis: a phase plane, a system's (x(t), y(t)).
///
/// Stepped again on each call, at most what drawing it costs (`MAX_PLOT_COST`).
fn solution_line(plot: &Plot, plane: Plane, h: f64) -> Option<Reading> {
    let solution = plot.solution_of()?;
    let system = solution.system();
    if !matches!(plane, Plane::Xy) || !system.is_one_equation() || solution.is_phase() {
        return None;
    }
    let value = value_between(&solution.points(), h)?;
    let number = significant(value);
    Some(Reading {
        name: plot.text().to_string(),
        shown: Some(format!("{} = {number}", system.state()[0])),
        value: Some(number),
        color: plot.color(),
        marker: Some((h, value)),
    })
}

/// The polyline's height at `h`: on the first segment spanning it, interpolated.
fn value_between(points: &[[f64; 3]], h: f64) -> Option<f64> {
    if let [only] = points {
        return (only[0] == h).then_some(only[1]);
    }
    points.windows(2).find_map(|w| {
        let (a, b) = (w[0], w[1]);
        if !(a[0].min(b[0]) <= h && h <= a[0].max(b[0])) {
            return None;
        }
        let along = if b[0] == a[0] { 0.0 } else { (h - a[0]) / (b[0] - a[0]) };
        let value = a[1] + along * (b[1] - a[1]);
        value.is_finite().then_some(value)
    })
}

/// An ODE's field at the cursor (Step 5c), in the xy view where it's drawn: y' for one
/// equation (the slope there), each state variable's rate for a system, and (y', y'') in a
/// phase plane (5d).
fn field_line(plot: &Plot, field: &PlaneField, plane: Plane, x: f64, y: f64) -> Option<Reading> {
    if !matches!(plane, Plane::Xy) {
        return None;
    }
    let (fx, fy) = field.at(x, y);
    let system = field.system();
    let shown = if !(fx.is_finite() && fy.is_finite()) {
        None
    } else if system.is_one_equation() && !field.is_phase() {
        Some(format!("{}' = {}", system.state()[0], significant(fy)))
    } else {
        let s = system.state();
        Some(format!("({}', {}') = ({}, {})", s[0], s[1], significant(fx), significant(fy)))
    };
    Some(Reading::same(plot, plot.text().to_string(), shown))
}

/// `value` to a fixed number of decimals, with no "-0.00".
pub(crate) fn fixed(value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    if text.parse::<f64>() == Ok(0.0) { text.trim_start_matches('-').to_string() } else { text }
}

/// Five significant digits, without float noise (0.30000000000000004) or -0.
pub(crate) fn significant(value: f64) -> String {
    format_g(round_to(value, 10) + 0.0, 5)
}

/// Round to `decimals` places, as the decimal text shows it (like Python's `round`).
pub(crate) fn round_to(value: f64, decimals: usize) -> f64 {
    format!("{value:.decimals$}").parse().expect("a formatted f64 parses")
}
