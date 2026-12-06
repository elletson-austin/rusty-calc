//! Curves: y = f(x), parametric curves, ODE solutions.

use super::{CURVE_SAMPLES, Mesh, Region, curve_width, span, wide_lines};
use document::{Plane, Plot};
use mathcore::{Axis, Equation, Point, sample_curve, sample_parametric};

pub(super) fn curve_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let eq = plot.equation().expect("a Plot with PlotKind::Curve has an equation");
    let (input_axis, domain, out_span) = match region {
        Region::ThreeD(bounds) => {
            let input = eq.inputs.first().copied().unwrap_or_else(|| first_axis_except(eq.output));
            (input, bounds[input.index()], span(bounds[eq.output.index()]))
        }
        Region::Plane { plane, h_range, v_range } => {
            let input = curve_axis_in_plane(eq, plane)?;
            if input == plane.axes().0 {
                (input, h_range, span(v_range))
            } else {
                (input, v_range, span(h_range))
            }
        }
    };

    // Sample twice as finely: even samples are segment endpoints, odd ones their midpoints.
    let fine = sample_curve(eq, domain, 2 * CURVE_SAMPLES - 1, Some(input_axis))
        .expect("a curve has at most one input, and input_axis is that input");
    let mut spans = [f64::INFINITY; 3]; // only the output can jump
    spans[eq.output.index()] = out_span;
    wide_lines(&curve_segments(&fine, spans), plot.color(), curve_width(region))
}

/// The in-plane axis a curve runs along, or `None` if the curve isn't in this plane.
///
/// `y = x^2` in xy runs along x; `x = y^2` runs along y; `y = 3` runs along the other
/// in-plane axis; `z = x` isn't in xy at all.
#[must_use]
pub fn curve_axis_in_plane(eq: &Equation, plane: Plane) -> Option<Axis> {
    let (h_axis, v_axis, _) = plane.axes();
    let input_axis = if eq.output == h_axis {
        v_axis
    } else if eq.output == v_axis {
        h_axis
    } else {
        return None;
    };
    match eq.inputs[..] {
        [input] if input != input_axis => None,
        _ => Some(input_axis),
    }
}

pub(super) fn first_axis_except(axis: Axis) -> Axis {
    Axis::ALL.into_iter().find(|a| *a != axis).expect("there are 3 axes")
}

/// Line segments through finely sampled points: even samples are segment endpoints, odd
/// ones their midpoints. Skips undefined points and asymptotes.
///
/// Asymptote test, applied to each coordinate that makes a big jump (more than 5% of its
/// `spans` entry; give `INFINITY` for coordinates that can't jump): a steep but continuous
/// piece goes steadily one way, so the value halfway along lies between the endpoint
/// values. Across an asymptote like tan(x) at π/2 the midpoint either shoots outside
/// them or the curve reverses direction (up to +∞, then back from −∞).
fn curve_segments(fine: &[Point], spans: [f64; 3]) -> Vec<Point> {
    let mut vertices = Vec::new();
    for window in fine.windows(3).step_by(2) {
        let [a, mid, b] = [window[0], window[1], window[2]];
        if !a.iter().chain(&b).all(|c| c.is_finite()) {
            continue;
        }
        let breaks = (0..3).any(|i| {
            let (fa, fb, fm) = (a[i], b[i], mid[i]);
            let big_jump = (fb - fa).abs() > 0.05 * spans[i];
            let monotone = (fm - fa) * (fb - fm) >= 0.0; // also false when fm is NaN
            big_jump && !monotone
        });
        if !breaks {
            vertices.extend([a, b]);
        }
    }
    vertices
}

// ---- parametric curves ----------------------------------------------------------------

/// A parametric curve over its own t range, in 3D, and in a 2D view whose plane it lies
/// flat in (`(cos(t), sin(t))` in xy). It doesn't depend on the visible range.
///
/// A jump counts as big against the curve's own extent along that axis, not the view:
/// the samples beside an asymptote are the curve's most extreme ones, so crossing it
/// jumps most of the extent, while a smooth curve turning between two samples doesn't.
pub(super) fn parametric_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let curve = plot.parametric_curve().expect("a Plot with PlotKind::Parametric has a curve");
    if let Region::Plane { plane, .. } = region
        && !curve.is_flat_along(plane.axes().2)
    {
        return None;
    }
    let fine = sample_parametric(curve, 2 * CURVE_SAMPLES - 1);
    let spans: [f64; 3] = std::array::from_fn(|i| {
        let finite = fine.iter().map(|p| p[i]).filter(|c| c.is_finite());
        let (lo, hi) = finite.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), c| (lo.min(c), hi.max(c)));
        hi - lo // NaN when nothing's finite; then nothing is drawn anyway
    });
    wide_lines(&curve_segments(&fine, spans), plot.color(), curve_width(region))
}

// ---- ODE solutions --------------------------------------------------------------------

/// An ODE's solution from its point (Step 5b, docs/design/odes.md), joined step to step:
/// in 3D, and in the xy view when it lies flat there (one equation, whose points are
/// (x, y(x)), or a system of two variables). One equation without a range of its own runs
/// across the x range shown. A blow-up ends it where the steps stopped being finite.
pub(super) fn solution_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let solution = plot.solution_of().expect("a Plot with PlotKind::Solution has a solution");
    let system = solution.system();
    let flat = system.independent() == "x" || system.dimension() == 2;
    let x_range = match region {
        Region::ThreeD(bounds) => bounds[0],
        Region::Plane { plane: Plane::Xy, h_range, .. } if flat => h_range,
        Region::Plane { .. } => return None,
    };
    let points = solution.points(x_range);
    let segments: Vec<Point> = points.windows(2).flat_map(|w| [w[0], w[1]]).collect();
    wide_lines(&segments, plot.color(), curve_width(region))
}
