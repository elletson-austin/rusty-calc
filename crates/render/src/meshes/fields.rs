//! Vector fields (gradients, ODE arrows and slopes), points and tangent planes.

use super::surfaces::{Paint, height_color, triangles};
use super::{
    FIELD_SAMPLES, GRADIENT_SAMPLES, Label, Mesh, Place, Range, Region, Shape, TANGENT_SAMPLES,
    curve_axis_in_plane, fits_f32, line_vertex, lines, span,
};
use document::{Plane, Plot, PlotKind, VectorArrows};
use mathcore::{Axis, Grid, Point, linspace, nice_spacing};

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

/// Where a field's arrows go, and the grid's spacing along u and v.
struct Tails {
    centers: Vec<(f64, f64)>,
    du: f64,
    dv: f64,
}

/// The arrows' places over `ranges`, about `n` along each axis. In 3D, the centers of an n×n
/// grid of cells filling the box. In a 2D view, fixed points of the plane, so dragging the
/// view moves the view, not the arrows: along each axis a round step near span/n (1, 2 or
/// 5 × 10ᵏ, `nice_spacing`, the same for every pan of one zoom) and the centers (k + ½)·step
/// that are in view. At most `2n + 2` along an axis (a round step is over 2/3 of span/n).
fn tails(n: usize, ranges: (Range, Range), region: Region) -> Tails {
    match region {
        Region::ThreeD(_) => Tails {
            centers: cell_centers(n, ranges),
            du: span(ranges.0) / n as f64,
            dv: span(ranges.1) / n as f64,
        },
        Region::Plane { .. } => {
            let along = |range: Range| {
                let step = nice_spacing(span(range), n);
                if !(step.is_finite() && step > 0.0) {
                    return (Vec::new(), 1.0);
                }
                let first = (range.0 / step - 0.5).ceil();
                let places: Vec<f64> = (0..2 * n + 2)
                    .map(|k| (first + k as f64 + 0.5) * step)
                    .take_while(|&p| p <= range.1)
                    .collect();
                (places, step)
            };
            let ((us, du), (vs, dv)) = (along(ranges.0), along(ranges.1));
            let centers = vs.iter().flat_map(|&v| us.iter().map(move |&u| (u, v))).collect();
            Tails { centers, du, dv }
        }
    }
}

/// One arrow: its shaft and head strokes as vertex pairs, and how long its vector was.
struct Arrow {
    magnitude: f64,
    vertices: Vec<Point>,
}

fn cross(a: Point, b: Point) -> Point {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit(a: Point) -> Point {
    let length = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    a.map(|c| c / length)
}

/// The unit vectors an arrowhead's strokes lean toward, perpendicular to the direction `dir`:
/// the one in the plane for a flat arrow (z = 0), two for an arrow in space.
fn head_sides(dir: Point, planar: bool) -> Vec<Point> {
    if planar {
        return vec![[-dir[1], dir[0], 0.0]];
    }
    let up = if dir[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
    let first = unit(cross(dir, up));
    vec![first, cross(dir, first)]
}

/// Arrows of `vectors`, each from its tail in `tails`: scaled to their length (the longest
/// `GRADIENT_LONGEST` of `spacing`), or all `GRADIENT_NORMED` of it when `normed`. A vector
/// that is zero or not finite has no arrow. A `planar` arrow lies in z = 0 and has a head of
/// two strokes; one in space has four, so it reads from any side. The one home of arrow
/// drawing: gradients (M4), ODE fields (5c) and vector fields (9a).
fn arrow_list(tails: &[Point], vectors: &[Point], normed: bool, spacing: f64, planar: bool) -> Vec<Arrow> {
    let size = |v: &Point| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let longest = vectors.iter().map(size).filter(|m| m.is_finite()).fold(0.0f64, f64::max);
    let mut arrows = Vec::new();
    for (&tail, vector) in tails.iter().zip(vectors) {
        let magnitude = size(vector);
        if !(magnitude.is_finite() && magnitude > 0.0 && longest > 0.0) {
            continue;
        }
        let length = if normed { GRADIENT_NORMED } else { GRADIENT_LONGEST * magnitude / longest } * spacing;
        let dir = vector.map(|c| c / magnitude);
        let tip = [0, 1, 2].map(|i| tail[i] + dir[i] * length);
        let mut vertices = vec![tail, tip];
        let head = HEAD_LENGTH * length;
        for side in head_sides(dir, planar) {
            for sign in [-1.0f64, 1.0] {
                let (sin, cos) = (sign * HEAD_ANGLE).to_radians().sin_cos();
                // the arrow's direction turned back by 180° ± the head angle
                let back = [0, 1, 2].map(|i| -(dir[i] * cos + side[i] * sin));
                vertices.extend([tip, [0, 1, 2].map(|i| tip[i] + back[i] * head)]);
            }
        }
        arrows.push(Arrow { magnitude, vertices });
    }
    arrows
}

/// Flat arrows in the (u, v) plane, placed in space by `place`: gradients and ODE fields.
fn arrows(
    tails: &[(f64, f64)],
    vectors: &[(f64, f64)],
    normed: bool,
    spacing: f64,
    place: impl Fn(f64, f64) -> Point,
) -> Vec<Point> {
    let flat = |&(u, v): &(f64, f64)| [u, v, 0.0];
    let (tails, vectors): (Vec<Point>, Vec<Point>) =
        (tails.iter().map(flat).collect(), vectors.iter().map(flat).collect());
    arrow_list(&tails, &vectors, normed, spacing, true)
        .into_iter()
        .flat_map(|arrow| arrow.vertices)
        .map(|p| place(p[0], p[1]))
        .collect()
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
    let Tails { centers: tails, du, dv } = tails(n, ranges, region);
    // by dual numbers (D1): no derivative formula is built
    let slopes: Vec<(f64, f64)> = tails
        .iter()
        .map(|&(u, v)| match eq.gradient_at(&[u, v])[..] {
            [gu, gv] => (gu, gv),
            _ => unreachable!("a Plot with PlotKind::Gradient has 2 inputs"),
        })
        .collect();
    let spacing = du.min(dv);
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
    if let Some(arrows) = plot.vector_of() {
        return vector_mesh(plot, arrows, region);
    }
    let field = plot.field_of().expect("a Plot with PlotKind::Arrows or Slopes has a field");
    let ranges = match region {
        Region::ThreeD(bounds) => (bounds[0], bounds[1]),
        Region::Plane { plane: Plane::Xy, h_range, v_range } => (h_range, v_range),
        Region::Plane { .. } => return None,
    };
    let n = FIELD_SAMPLES;
    let Tails { centers, du, dv } = tails(n, ranges, region);
    let vectors: Vec<(f64, f64)> = centers.iter().map(|&(x, y)| field.at(x, y)).collect();
    let place = |x: f64, y: f64| [x, y, 0.0];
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

/// A vector field's arrows (Step 9a, docs/design/vectors.md), on a grid of `grid()` arrows a
/// side, tails at the cells' centers.
///
/// - F(x, y): like a gradient's arrows, in the plane of the xy view and on the box's floor
///   in 3D, one color.
/// - F(x, y, z): a grid filling the box, in 3D only, each arrow colored by |F| from the
///   smallest on the grid to the largest. In a 2D view a note says where to see it.
///
/// Scaled to |F| (the longest one grid space long), or all one length when `normed`; none
/// where F is undefined or zero.
fn vector_mesh(plot: &Plot, arrows: &VectorArrows, region: Region) -> Option<Mesh> {
    let normed = matches!(plot.kind(), PlotKind::Arrows { normed: true });
    let (field, n) = (&arrows.field, arrows.grid());
    if field.dimension() == 2 {
        let (ranges, height) = match region {
            Region::ThreeD(bounds) => ((bounds[0], bounds[1]), bounds[2].0),
            Region::Plane { plane: Plane::Xy, h_range, v_range } => ((h_range, v_range), 0.0),
            Region::Plane { .. } => return None,
        };
        let Tails { centers, du, dv } = tails(n, ranges, region);
        let vectors: Vec<(f64, f64)> = centers
            .iter()
            .map(|&(x, y)| {
                let [fx, fy, _] = field.at(&[x, y]);
                (fx, fy)
            })
            .collect();
        return lines(&arrows_of(&centers, &vectors, normed, du.min(dv), height), plot.color());
    }
    let Region::ThreeD(bounds) = region else {
        let note =
            format!("{} has three inputs, so its arrows are drawn in the 3D view, not here", field.name());
        return Some(Mesh { shape: Shape::Lines(Vec::new()), labels: Vec::new(), note: Some(note) });
    };
    let cells = bounds.map(|range| span(range) / n as f64);
    let at = |range: Range, i: usize| range.0 + span(range) / n as f64 * (i as f64 + 0.5);
    let mut tails = Vec::with_capacity(n * n * n);
    for i in 0..n * n * n {
        tails.push([at(bounds[0], i % n), at(bounds[1], i / n % n), at(bounds[2], i / (n * n))]);
    }
    let vectors: Vec<Point> = tails.iter().map(|tail| field.at(tail)).collect();
    let spacing = cells.into_iter().fold(f64::INFINITY, f64::min);
    let drawn = arrow_list(&tails, &vectors, normed, spacing, false);
    // the color scale's ends: the smallest and largest |F| on the grid
    let sizes = vectors.iter().map(|v| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt());
    let sizes: Vec<f64> = sizes.filter(|m| m.is_finite()).collect();
    let (low, high) =
        (sizes.iter().copied().fold(f64::INFINITY, f64::min), sizes.iter().copied().fold(0.0, f64::max));
    let mut vertices = Vec::new();
    for arrow in drawn {
        let t = if high > low { (arrow.magnitude - low) / (high - low) } else { 0.5 };
        let color = height_color(t);
        let pairs = arrow.vertices.as_chunks::<2>().0;
        vertices.extend(
            pairs.iter().filter(|pair| pair.iter().all(fits_f32)).flatten().map(|p| line_vertex(*p, color)),
        );
    }
    (!vertices.is_empty()).then(|| Mesh { shape: Shape::Lines(vertices), labels: Vec::new(), note: None })
}

/// The flat arrows of F(x, y) as vertices in space, on the plane z = `height`.
fn arrows_of(
    tails: &[(f64, f64)],
    vectors: &[(f64, f64)],
    normed: bool,
    spacing: f64,
    height: f64,
) -> Vec<Point> {
    arrows(tails, vectors, normed, spacing, |x, y| [x, y, height])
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

/// A point: a dot where it is, and no vertices. A named point or vector (Step 9c) is
/// labelled with its name.
pub(super) fn point_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let p = plot.dot_position().expect("a Plot with PlotKind::Point has a position");
    let mut labels = vec![Label { text: String::new(), anchor: p, color: plot.color(), place: Place::Dot }];
    if plot.shaped_of().is_some() {
        labels.push(Label {
            text: plot.text().to_string(),
            anchor: p,
            color: plot.color(),
            place: Place::AboveLeft,
        });
    }
    point_shown(p, region).then(|| Mesh { shape: Shape::Lines(Vec::new()), labels, note: None })
}

/// One arrow from `tail` along `along`, of exactly its own length: its shaft and head as vertex
/// pairs (none when `along` is zero or not finite). `arrow_list` scales the longest to
/// GRADIENT_LONGEST of the spacing, so a spacing of length / GRADIENT_LONGEST draws it true.
pub(super) fn arrow_strokes(tail: Point, along: Point, planar: bool) -> Vec<Point> {
    let length = (along[0] * along[0] + along[1] * along[1] + along[2] * along[2]).sqrt();
    if !(length.is_finite() && length > 0.0) {
        return Vec::new();
    }
    let arrow = arrow_list(&[tail], &[along], false, length / GRADIENT_LONGEST, planar);
    arrow.into_iter().flat_map(|a| a.vertices).collect()
}

/// A named point or vector drawn as an arrow (Step 9c): from the origin (or its `from`
/// point) to the point, or for a vector to the tail plus the vector; its name at the tip.
/// In a 2D view only when it lies in that plane, as a point does.
pub(super) fn arrow_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let draw = plot.shaped_of().expect("a Plot with PlotKind::Arrow is a named point or vector");
    let (tail, tip) = (draw.tail(), draw.tip());
    let along = [0, 1, 2].map(|i| tip[i] - tail[i]);
    let length = (along[0] * along[0] + along[1] * along[1] + along[2] * along[2]).sqrt();
    if !(length.is_finite() && length > 0.0) || !fits_f32(&tail) || !fits_f32(&tip) {
        return None;
    }
    if let Region::Plane { plane, .. } = region {
        let out = plane.axes().2.index();
        if tail[out] != 0.0 || tip[out] != 0.0 {
            return None;
        }
    }
    let planar = tail[2] == 0.0 && tip[2] == 0.0;
    let mut mesh = lines(&arrow_strokes(tail, along, planar), plot.color())?;
    mesh.labels.push(Label {
        text: plot.text().to_string(),
        anchor: tip,
        color: plot.color(),
        place: Place::AboveLeft,
    });
    Some(mesh)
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
