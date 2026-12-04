//! Vector fields (gradients, ODE arrows and slopes), points and tangent planes.

use super::surfaces::{Paint, triangles};
use super::{
    FIELD_SAMPLES, GRADIENT_SAMPLES, Label, Mesh, Place, Range, Region, Shape, TANGENT_SAMPLES,
    curve_axis_in_plane, fits_f32, lines, span,
};
use document::{Plane, Plot, PlotKind};
use mathcore::{Axis, Grid, Point, linspace};

/// How long arrows are, in grid spaces: the steepest one when scaled, every one when normed.
pub const GRADIENT_LONGEST: f64 = 0.9;
pub const GRADIENT_NORMED: f64 = 0.8;
/// An arrowhead's two strokes: this fraction of the arrow long, this many degrees off it.
const HEAD_LENGTH: f64 = 0.3;
const HEAD_ANGLE: f64 = 25.0;
/// How long a slope field's segments are, in grid spaces (Step 5c).
pub const SLOPE_LENGTH: f64 = 0.7;

/// The centers of an n×n grid of cells over `ranges` (u, then v), row by row.
fn cell_centers(n: usize, ranges: (Range, Range)) -> Vec<(f64, f64)> {
    let (du, dv) = (span(ranges.0) / n as f64, span(ranges.1) / n as f64);
    (0..n * n)
        .map(|i| (ranges.0.0 + du * ((i % n) as f64 + 0.5), ranges.1.0 + dv * ((i / n) as f64 + 0.5)))
        .collect()
}

/// Arrows of `vectors`, each from its tail in `tails` (in (u, v), placed in space by
/// `place`): scaled to their length (the longest `GRADIENT_LONGEST` of `spacing`), or all
/// `GRADIENT_NORMED` of it when `normed`. A vector that is zero or not finite has no arrow.
/// The one home of arrow drawing: gradients (M4) and ODE fields (5c).
fn arrows(
    tails: &[(f64, f64)],
    vectors: &[(f64, f64)],
    normed: bool,
    spacing: f64,
    place: impl Fn(f64, f64) -> Point,
) -> Vec<Point> {
    let longest =
        vectors.iter().map(|&(gu, gv)| gu.hypot(gv)).filter(|m| m.is_finite()).fold(0.0f64, f64::max);
    let mut vertices = Vec::new();
    for (&(u, v), &(gu, gv)) in tails.iter().zip(vectors) {
        let magnitude = gu.hypot(gv);
        if !(magnitude.is_finite() && magnitude > 0.0 && longest > 0.0) {
            continue;
        }
        let length = if normed { GRADIENT_NORMED } else { GRADIENT_LONGEST * magnitude / longest } * spacing;
        let (dir_u, dir_v) = (gu / magnitude, gv / magnitude);
        let tip = (u + dir_u * length, v + dir_v * length);
        vertices.extend([place(u, v), place(tip.0, tip.1)]);
        for side in [-1.0f64, 1.0] {
            let (sin, cos) = (side * HEAD_ANGLE).to_radians().sin_cos();
            // the arrow's direction turned back by 180° ± the head angle
            let (back_u, back_v) = (-(dir_u * cos - dir_v * sin), -(dir_u * sin + dir_v * cos));
            let head = HEAD_LENGTH * length;
            vertices.extend([place(tip.0, tip.1), place(tip.0 + back_u * head, tip.1 + back_v * head)]);
        }
    }
    vertices
}

/// Arrows of ∇f = (∂f/∂u, ∂f/∂v) on a `GRADIENT_SAMPLES`² grid over the inputs u, v: each
/// arrow's tail at the center of its cell, pointing uphill. Scaled to |∇f| (the steepest
/// `GRADIENT_LONGEST` of a grid space long), or all `GRADIENT_NORMED` long when `normed`.
/// Where ∇f is undefined or zero, no arrow.
///
/// In the 2D view of the inputs (xy for z = f(x, y)) they're flat, across what's visible;
/// in 3D they lie on the box's floor below the output axis, across the box.
pub(super) fn gradient_mesh(plot: &Plot, normed: bool, region: Region) -> Option<Mesh> {
    let eq = plot.equation().expect("a Plot with PlotKind::Gradient has an equation");
    let [a, b] = eq.inputs[..] else { unreachable!("a Plot with PlotKind::Gradient has 2 inputs") };
    let (ranges, height) = match region {
        Region::ThreeD(bounds) => ((bounds[a.index()], bounds[b.index()]), bounds[eq.output.index()].0),
        Region::Plane { plane, h_range, v_range } => {
            let (h_axis, v_axis, _) = plane.axes();
            let visible =
                |axis: Axis| if axis == h_axis { Some(h_range) } else { (axis == v_axis).then_some(v_range) };
            ((visible(a)?, visible(b)?), 0.0)
        }
    };
    let n = GRADIENT_SAMPLES;
    let tails = cell_centers(n, ranges);
    // by dual numbers (D1): no derivative formula is built
    let slopes: Vec<(f64, f64)> = tails
        .iter()
        .map(|&(u, v)| match eq.gradient_at(&[u, v])[..] {
            [gu, gv] => (gu, gv),
            _ => unreachable!("a Plot with PlotKind::Gradient has 2 inputs"),
        })
        .collect();
    let spacing = (span(ranges.0) / n as f64).min(span(ranges.1) / n as f64);
    let place = |u: f64, v: f64| {
        let mut p = [0.0; 3];
        p[a.index()] = u;
        p[b.index()] = v;
        p[eq.output.index()] = height;
        p
    };
    lines(&arrows(&tails, &slopes, normed, spacing, place), plot.color())
}

/// An ODE's field F(x, y) in the plane (Step 5c, docs/design/odes.md) on a
/// `FIELD_SAMPLES`² grid: as arrows (like a gradient's), or as `Slopes`, segments of
/// F's direction centered on each grid point, all `SLOPE_LENGTH` grid spaces long. Where
/// its solutions are: in the xy view, and at z = 0 in 3D across the box. Where F is zero
/// (an equilibrium) or undefined, nothing.
pub(super) fn field_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let field = plot.field_of().expect("a Plot with PlotKind::Arrows or Slopes has a field");
    let ranges = match region {
        Region::ThreeD(bounds) => (bounds[0], bounds[1]),
        Region::Plane { plane: Plane::Xy, h_range, v_range } => (h_range, v_range),
        Region::Plane { .. } => return None,
    };
    let n = FIELD_SAMPLES;
    let centers = cell_centers(n, ranges);
    let vectors: Vec<(f64, f64)> = centers.iter().map(|&(x, y)| field.at(x, y)).collect();
    let place = |x: f64, y: f64| [x, y, 0.0];
    let (du, dv) = (span(ranges.0) / n as f64, span(ranges.1) / n as f64);
    let vertices = match plot.kind() {
        PlotKind::Arrows { normed } => arrows(&centers, &vectors, normed, du.min(dv), place),
        PlotKind::Slopes => {
            let mut vertices = Vec::with_capacity(2 * centers.len());
            for (&(x, y), &(fx, fy)) in centers.iter().zip(&vectors) {
                // the direction in grid spaces, so every segment is as long on screen
                // whatever each axis's range (the direction itself doesn't change)
                let (cu, cv) = (fx / du, fy / dv);
                let length = cu.hypot(cv);
                if !(length.is_finite() && length > 0.0) {
                    continue;
                }
                let half = SLOPE_LENGTH / 2.0 / length;
                let (hx, hy) = (cu * half * du, cv * half * dv);
                vertices.extend([place(x - hx, y - hy), place(x + hx, y + hy)]);
            }
            vertices
        }
        other => unreachable!("field_mesh draws arrows and slopes, not a {}", other.name()),
    };
    lines(&vertices, plot.color())
}

// ---- points ---------------------------------------------------------------------------

/// Whether a point is drawn in `region`: in 3D while it's inside the box; in a 2D view only
/// if it lies in that plane (its out-of-plane coordinate is 0), so `(1, 2)` shows in xy.
#[must_use]
pub fn point_shown(p: Point, region: Region) -> bool {
    if !p.iter().all(|c| c.is_finite()) || !fits_f32(&p) {
        return false;
    }
    match region {
        Region::ThreeD(bounds) => (0..3).all(|i| (bounds[i].0..=bounds[i].1).contains(&p[i])),
        Region::Plane { plane, .. } => p[plane.axes().2.index()] == 0.0,
    }
}

/// A point: a dot where it is, and no vertices.
pub(super) fn point_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let p = plot.position().expect("a Plot with PlotKind::Point has a position");
    point_shown(p, region).then(|| Mesh {
        shape: Shape::Lines(Vec::new()),
        labels: vec![Label { text: String::new(), anchor: p, color: plot.color(), place: Place::Dot }],
        note: None,
    })
}

// ---- tangent planes -------------------------------------------------------------------

/// How much of the box a tangent plane's patch spans: this fraction of its narrower input
/// side, centered on the point.
pub const TANGENT_PATCH: f64 = 0.4;

/// A tangent and a dot at its point of contact (where that point is drawn: see
/// `point_shown`).
///
/// - A tangent plane: a patch of it around the point, 3D only (like a surface, it has no
///   flat picture).
/// - A tangent line: the line across the box in 3D, and across the view in a 2D plane
///   where its curve shows (`curve_axis_in_plane`).
pub(super) fn tangent_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let tangent = plot.tangent_plane().expect("a Plot with PlotKind::Tangent has a tangent");
    let shape = match (&tangent.surface.inputs[..], region) {
        (&[a, b], Region::ThreeD(bounds)) => {
            let half = TANGENT_PATCH / 2.0 * span(bounds[a.index()]).min(span(bounds[b.index()]));
            let (us, vs) = (
                linspace(tangent.point[0] - half, tangent.point[0] + half, TANGENT_SAMPLES),
                linspace(tangent.point[1] - half, tangent.point[1] + half, TANGENT_SAMPLES),
            );
            let grid =
                Grid::from_fn(TANGENT_SAMPLES, TANGENT_SAMPLES, |row, col| tangent.at(&[us[col], vs[row]]));
            Shape::Triangles(triangles(&grid, TANGENT_SAMPLES, Paint::Plain(plot.color()))?)
        }
        (&[_, _], Region::Plane { .. }) => return None,
        (&[a], region) => {
            let (lo, hi) = match region {
                Region::ThreeD(bounds) => bounds[a.index()],
                Region::Plane { plane, h_range, v_range } => {
                    if curve_axis_in_plane(&tangent.surface, plane) != Some(a) {
                        return None; // its curve isn't drawn in this plane
                    }
                    if a == plane.axes().0 { h_range } else { v_range }
                }
            };
            lines(&[tangent.at(&[lo]), tangent.at(&[hi])], plot.color())?.shape
        }
        _ => unreachable!("a tangent's graph has 1 or 2 inputs"),
    };
    let contact = tangent.contact();
    let labels = if point_shown(contact, region) {
        vec![Label { text: String::new(), anchor: contact, color: plot.color(), place: Place::Dot }]
    } else {
        vec![]
    };
    Some(Mesh { shape, labels, note: None })
}
