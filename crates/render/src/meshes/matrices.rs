//! A 2×2 matrix drawn (Steps 9e and 9f, docs/design/vectors-matrices.md, decision 5): the grid
//! moved by it over the grey one, where î and ĵ land, and its eigenvector lines.
//!
//! ```text
//! plot    A·(k·h, s) and A·(s, k·h) for whole k: the lattice's lines, mapped; and an arrow to
//!         each column of A (where î and ĵ land), labelled
//! morph   the same with (1 − s)I + sA
//! eigen   a line through the origin along each real eigenvector, labelled with its λ
//! ```
//!
//! Flat in the plane z = 0, in a 2D xy view and in the 3D one. A singular matrix collapses the
//! grid onto a line (or the origin): a segment with both ends at one point is left out and
//! nothing is divided by the length of a direction that has none. A 3×3 matrix (3D, later) and
//! an `eigen` with nothing to draw are a mesh with no vertices and a note.

use super::fields::arrow_strokes;
use super::{BOLD, Label, LineVertex, Mesh, Place, Range, Region, Shape, fits_f32, line_vertex};
use document::{MatrixDraw, MatrixView, Plane, Plot, format_g};
use mathcore::{Point, nice_spacing};

/// Lattice lines on each side of the origin: with the unit step of the grey grid (about a
/// twentieth of the view) the moved lattice reaches past the view's edges.
const LATTICE: i32 = 30;
/// How much of its color the lattice lines keep (the moved axes and the arrows keep all of it).
const LATTICE_DIM: f32 = 0.55;
/// The width of the moved axes, in line widths (the lattice's own are 1).
const MOVED_AXIS: f32 = 1.8;
/// Below this, a size or a determinant counts as zero.
const TINY: f64 = 1e-9;

/// The ranges of the plane the matrix acts on, `None` where it isn't drawn (the xz and yz
/// views: a matrix acts on x and y).
fn ranges(region: Region) -> Option<(Range, Range)> {
    match region {
        Region::ThreeD(bounds) => Some((bounds[0], bounds[1])),
        Region::Plane { plane: Plane::Xy, h_range, v_range } => Some((h_range, v_range)),
        Region::Plane { plane: Plane::Xz | Plane::Yz, .. } => None,
    }
}

fn flat(x: f64, y: f64) -> Point {
    [x, y, 0.0]
}

fn apply(m: [[f64; 2]; 2], x: f64, y: f64) -> Point {
    flat(m[0][0] * x + m[0][1] * y, m[1][0] * x + m[1][1] * y)
}

fn nothing(draw: &MatrixDraw) -> Option<Mesh> {
    Some(Mesh { shape: Shape::Lines(Vec::new()), labels: Vec::new(), note: draw.note.clone() })
}

/// The grid moved by the matrix, and where î and ĵ land: a `plot` (`Grid`) or `morph s` line.
pub(super) fn matrix_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let draw = plot.matrix_of().expect("a Plot with PlotKind::Grid or Morph is a matrix's");
    let Some(m) = draw.moved_by() else { return nothing(draw) };
    let (h_range, v_range) = ranges(region)?;
    let color = plot.color();
    // a lattice line about every tenth of the view, a whole number of units: 1 at the default zoom
    let step = nice_spacing((h_range.1 - h_range.0).min(v_range.1 - v_range.0), 10);
    let reach = f64::from(LATTICE) * step;
    let mut vertices: Vec<LineVertex> = Vec::new();
    // the lattice is dimmer than the moved axes and the arrows, which are what to look at
    let dim = color.map(|c| c * LATTICE_DIM);
    let mut add = |from: Point, to: Point, width: f32, color: [f32; 3]| {
        // a segment with no length (a collapsed direction) has nothing to draw
        if from == to || !fits_f32(&from) || !fits_f32(&to) {
            return;
        }
        for p in [from, to] {
            vertices.push(LineVertex { width, ..line_vertex(p, color) });
        }
    };
    for k in -LATTICE..=LATTICE {
        let at = f64::from(k) * step;
        let (width, shade) = if k == 0 { (MOVED_AXIS, color) } else { (1.0, dim) };
        add(apply(m, at, -reach), apply(m, at, reach), width, shade); // the images of the vertical lines
        add(apply(m, -reach, at), apply(m, reach, at), width, shade); // the horizontal ones
    }
    let mut labels = Vec::new();
    for (column, mark) in [([m[0][0], m[1][0]], "î"), ([m[0][1], m[1][1]], "ĵ")] {
        let tip = flat(column[0], column[1]);
        let strokes = arrow_strokes(flat(0.0, 0.0), tip, true);
        add_pairs(&mut vertices, &strokes, color);
        if fits_f32(&tip) {
            labels.push(Label {
                text: format!("{}·{mark}", draw.name),
                anchor: tip,
                color,
                place: Place::AboveLeft,
            });
        }
    }
    let determinant = m[0][0] * m[1][1] - m[0][1] * m[1][0];
    let size = m.iter().flatten().fold(0.0_f64, |a, b| a.max(b.abs()));
    let note = if size <= TINY {
        // everything lands on the origin: a dot, so there is something to see
        labels.push(Label { text: String::new(), anchor: flat(0.0, 0.0), color, place: Place::Dot });
        Some(format!("{} is the zero matrix: it sends every point to the origin", draw.name))
    } else if determinant.abs() <= TINY * size * size {
        Some(format!(
            "{} is singular (det = 0): the grid collapses onto a line through the origin",
            draw.name
        ))
    } else {
        None
    };
    // a morph says where it is: s = 0 is the grid as it was, s = 1 the matrix's
    let note = match (&draw.view, note) {
        (MatrixView::Morph { slider, t }, other) => {
            let at = format!("{slider} = {}", format_g(*t, 4));
            Some(other.map_or(at.clone(), |n| format!("{at}; {n}")))
        }
        (MatrixView::Grid | MatrixView::Eigen { .. }, other) => other,
    };
    Some(Mesh { shape: Shape::Lines(vertices), labels, note })
}

/// The eigenvector lines of a 2×2 matrix: through the origin along each real eigenvector,
/// across the view, with its λ at the end of the visible part. Complex eigenvalues and a
/// whole plane of eigenvectors have nothing to draw: a mesh with no vertices and the note.
pub(super) fn eigen_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let draw = plot.matrix_of().expect("a Plot with PlotKind::Eigen is a matrix's");
    let MatrixView::Eigen { lines } = &draw.view else { return nothing(draw) };
    let (h_range, v_range) = ranges(region)?;
    let color = plot.color();
    let mut vertices: Vec<LineVertex> = Vec::new();
    let mut labels = Vec::new();
    for line in lines {
        let Some([x, y]) = line.directions.first().and_then(|d| <[f64; 2]>::try_from(d.as_slice()).ok())
        else {
            continue;
        };
        let size = x.hypot(y);
        if !(size.is_finite() && size > TINY) {
            continue;
        }
        let (dx, dy) = (x / size, y / size);
        // how far along the direction the view's box ends (so the line crosses the whole view)
        let reach = |bounds: Range, d: f64| {
            if d > TINY {
                bounds.1.max(0.0) / d
            } else if d < -TINY {
                bounds.0.min(0.0) / d
            } else {
                f64::INFINITY
            }
        };
        let (forward, backward) =
            (reach(h_range, dx).min(reach(v_range, dy)), reach(h_range, -dx).min(reach(v_range, -dy)));
        // the line runs out past the view's edges, whichever way the origin sits
        let long = 2.0 * (h_range.0.abs().max(h_range.1.abs()) + v_range.0.abs().max(v_range.1.abs())) + 1.0;
        let (a, b) = (flat(-long * dx, -long * dy), flat(long * dx, long * dy));
        if fits_f32(&a) && fits_f32(&b) {
            vertices.extend([a, b].map(|p| LineVertex { width: BOLD * 0.6, ..line_vertex(p, color) }));
        }
        // its name where the line leaves the view, a little inside
        let (end, s) = if forward.is_finite() && forward > 0.0 { (1.0, forward) } else { (-1.0, backward) };
        let s = if s.is_finite() && s > 0.0 { 0.65 * s } else { 1.0 };
        labels.push(Label {
            text: format!("λ = {}", format_g(line.value, 6)),
            anchor: flat(end * s * dx, end * s * dy),
            color,
            place: Place::AboveLeft,
        });
    }
    // the origin, where they all cross
    if !vertices.is_empty() {
        labels.push(Label { text: String::new(), anchor: [0.0; 3], color, place: Place::Dot });
    }
    Some(Mesh { shape: Shape::Lines(vertices), labels, note: draw.note.clone() })
}

/// `strokes` (vertex pairs) added to `vertices` in `color`.
fn add_pairs(vertices: &mut Vec<LineVertex>, strokes: &[Point], color: [f32; 3]) {
    vertices.extend(strokes.iter().filter(|p| fits_f32(p)).map(|p| line_vertex(*p, color)));
}
