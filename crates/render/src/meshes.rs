//! Plots → vertex arrays, ready to upload to the GPU. Pure: same plot and region, same vertices.
//!
//! Three vertex layouts, one per shader:
//!
//! ```text
//! LineVertex     position color            curves, contours, axes  (pairs = segments)
//! SurfaceVertex  position normal color     surfaces                (triples = triangles)
//! GridVertex     position color is_major   the 2D grid             (pairs = segments)
//! ```
//!
//! Vertices are `f32` because that's what the GPU draws; the math before them is `f64`.

use bytemuck::{Pod, Zeroable};
use document::{Color, Plane, Plot, PlotKind};
use mathcore::{Axis, Equation, Point, nice_spacing, sample_contours, sample_curve, sample_surface};

/// (lowest, highest) along one axis.
pub type Range = (f64, f64);

// How finely plots are sampled. Defined by the document, which checks each plot's cost
// against them when it's created.
pub use document::{CONTOUR_SAMPLES, CURVE_SAMPLES, SURFACE_SAMPLES};

/// The most grid lines across one axis. Lines are square by default (one spacing for both
/// axes, from the shorter one); an axis that would need more than this gets its own spacing.
pub const MAX_GRID_LINES: usize = 400;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct LineVertex {
    pub position: [f32; 3],
    pub color: [f32; 3],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct SurfaceVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct GridVertex {
    pub position: [f32; 3],
    pub color: [f32; 3],
    /// 1.0 for major lines (every 5th, labelled), 0.0 for minor ones.
    pub is_major: f32,
}

/// What to draw for one plot. The variant says which shader draws it.
#[derive(Debug, Clone, PartialEq)]
pub enum Mesh {
    /// Line segments: vertices 0–1, 2–3, ...
    Lines(Vec<LineVertex>),
    /// Triangles: vertices 0–1–2, 3–4–5, ...
    Triangles(Vec<SurfaceVertex>),
}

/// Where a plot is being drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Region {
    /// The 3D view: each plot uses its own domain.
    ThreeD,
    /// A 2D view of `plane`, showing these ranges of its horizontal and vertical axes.
    Plane { plane: Plane, h_range: Range, v_range: Range },
}

/// The mesh for any plot in `region`, or `None` if there's nothing to draw there.
///
/// Adding a `PlotKind` without a builder here won't compile.
pub fn plot_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    match plot.kind() {
        PlotKind::Curve => curve_mesh(plot, region),
        PlotKind::Surface => surface_mesh(plot, region),
        PlotKind::Contour { interval } => contour_mesh(plot, interval, region),
    }
}

// ---- axes and grid --------------------------------------------------------------------

/// Three colored axis lines through the origin: x red, y green, z blue.
pub fn axes_mesh(length: f64) -> Mesh {
    let mut vertices = Vec::with_capacity(6);
    for axis in Axis::ALL {
        let mut color = [0.0; 3];
        color[axis.index()] = 1.0;
        for sign in [-1.0, 1.0] {
            let mut position = [0.0; 3];
            position[axis.index()] = sign * length;
            vertices.push(line_vertex(position, color));
        }
    }
    Mesh::Lines(vertices)
}

/// The values of the labelled (major) grid lines.
#[derive(Debug, Clone, PartialEq)]
pub struct GridLabels {
    /// Major vertical lines, labelled along the bottom.
    pub h: Vec<f64>,
    /// Major horizontal lines, labelled along the left.
    pub v: Vec<f64>,
}

/// A grid covering the visible ranges of a 2D view, with every `major_every`-th line major.
pub fn grid_mesh(
    plane: Plane,
    h_range: Range,
    v_range: Range,
    major_every: i64,
) -> (Vec<GridVertex>, GridLabels) {
    let (h_axis, v_axis, _) = plane.axes();
    let shared = nice_spacing((h_range.1 - h_range.0).min(v_range.1 - v_range.0), 10);

    // (value, is it major?) for every grid line across a range
    let line_values = |(lo, hi): Range| -> Vec<(f64, bool)> {
        let too_many = (hi - lo) / shared > MAX_GRID_LINES as f64;
        let spacing = if too_many { nice_spacing(hi - lo, 10) } else { shared };
        let (first, last) = ((lo / spacing).floor(), (hi / spacing).ceil());
        // bounded, in case k is so large that k + 1 == k in floating point
        (0..=MAX_GRID_LINES + 2)
            .map(|j| first + j as f64)
            .take_while(|k| *k <= last)
            .map(|k| (k * spacing, k.rem_euclid(major_every as f64) == 0.0))
            .collect()
    };
    let (h_lines, v_lines) = (line_values(h_range), line_values(v_range));

    let mut vertices = Vec::new();
    // a line at `value` on axis `across`, running the length of `extent` along axis `along`
    let mut add_lines = |lines: &[(f64, bool)], along: Axis, across: Axis, extent: Range| {
        for &(value, major) in lines {
            let color = if major { [0.7; 3] } else { [0.4; 3] };
            let ends = [extent.0, extent.1].map(|end| {
                let mut position = [0.0; 3];
                position[along.index()] = end;
                position[across.index()] = value;
                position
            });
            if ends.iter().all(fits_f32) {
                for position in ends {
                    let is_major = if major { 1.0 } else { 0.0 };
                    vertices.push(GridVertex { position: to_f32(position), color, is_major });
                }
            }
        }
    };
    add_lines(&v_lines, h_axis, v_axis, h_range); // horizontal lines
    add_lines(&h_lines, v_axis, h_axis, v_range); // vertical lines

    let majors = |lines: &[(f64, bool)]| lines.iter().filter(|(_, major)| *major).map(|(v, _)| *v).collect();
    (vertices, GridLabels { h: majors(&h_lines), v: majors(&v_lines) })
}

// ---- curves ---------------------------------------------------------------------------

fn curve_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let eq = plot.equation();
    let (input_axis, domain, out_span) = match region {
        Region::ThreeD => {
            let input = eq.inputs.first().copied().unwrap_or_else(|| first_axis_except(eq.output));
            (input, plot.domain(), span(plot.domain()))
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
    let points: Vec<Point> = fine.iter().step_by(2).copied().collect();
    let midpoints: Vec<Point> = fine.iter().skip(1).step_by(2).copied().collect();
    lines(&curve_segments(&points, &midpoints, eq.output.index(), out_span), plot.color())
}

/// The in-plane axis a curve runs along, or `None` if the curve isn't in this plane.
///
/// `y = x^2` in xy runs along x; `x = y^2` runs along y; `y = 3` runs along the other
/// in-plane axis; `z = x` isn't in xy at all.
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

fn first_axis_except(axis: Axis) -> Axis {
    Axis::ALL.into_iter().find(|a| *a != axis).expect("there are 3 axes")
}

fn span((lo, hi): Range) -> f64 {
    hi - lo
}

/// Consecutive point pairs as line segments, skipping undefined points and asymptotes.
///
/// Asymptote test, applied only to segments with a big jump: a steep but continuous
/// piece goes steadily one way, so the value halfway along lies between the endpoint
/// values. Across an asymptote like tan(x) at π/2 the midpoint either shoots outside
/// them or the curve reverses direction (up to +∞, then back from −∞).
fn curve_segments(points: &[Point], midpoints: &[Point], out: usize, out_span: f64) -> Vec<Point> {
    let mut vertices = Vec::new();
    for (pair, mid) in points.windows(2).zip(midpoints) {
        let (a, b) = (pair[0], pair[1]);
        if !a.iter().chain(&b).all(|c| c.is_finite()) {
            continue;
        }
        let (fa, fb, fm) = (a[out], b[out], mid[out]);
        let big_jump = (fb - fa).abs() > 0.05 * out_span;
        let monotone = (fm - fa) * (fb - fm) >= 0.0; // also false when fm is NaN
        if big_jump && !monotone {
            continue;
        }
        vertices.extend([a, b]);
    }
    vertices
}

// ---- surfaces -------------------------------------------------------------------------

fn surface_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    if region != Region::ThreeD {
        return None; // a surface has no flat picture; use a contour for that
    }
    let n = SURFACE_SAMPLES;
    let grid = sample_surface(plot.equation(), plot.domain(), plot.domain(), n)
        .expect("a Plot with PlotKind::Surface has 2 inputs");
    let color = plot.color();

    let mut vertices = Vec::new();
    for row in 0..n - 1 {
        for col in 0..n - 1 {
            // Each grid cell becomes two triangles: (p1, p3, p2) and (p2, p3, p4)
            let (p1, p2) = (*grid.get(row, col), *grid.get(row, col + 1));
            let (p3, p4) = (*grid.get(row + 1, col), *grid.get(row + 1, col + 1));
            for triangle in [[p1, p3, p2], [p2, p3, p4]] {
                if !triangle.iter().all(fits_f32) {
                    continue;
                }
                let normal = to_f32(face_normal(triangle));
                for corner in triangle {
                    vertices.push(SurfaceVertex { position: to_f32(corner), normal, color });
                }
            }
        }
    }
    (!vertices.is_empty()).then_some(Mesh::Triangles(vertices))
}

/// The unit normal of a triangle (zero for a degenerate one).
fn face_normal([a, b, c]: [Point; 3]) -> Point {
    let sub = |p: Point, q: Point| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    let (u, v) = (sub(b, a), sub(c, a));
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if length > 1e-12 { n.map(|x| x / length) } else { n }
}

// ---- contours -------------------------------------------------------------------------

/// Level curves. In 3D each one floats at its height c; in the 2D plane of the equation's
/// inputs (xy for z = f(x, y)) they're drawn flat, like a topographic map.
fn contour_mesh(plot: &Plot, interval: Option<f64>, region: Region) -> Option<Mesh> {
    let eq = plot.equation();
    let ranges = match region {
        Region::ThreeD => (plot.domain(), plot.domain()),
        Region::Plane { plane, h_range, v_range } => {
            let (h_axis, v_axis, _) = plane.axes();
            let visible =
                |axis: Axis| if axis == h_axis { Some(h_range) } else { (axis == v_axis).then_some(v_range) };
            match eq.inputs[..] {
                [a, b] => (visible(a)?, visible(b)?),
                _ => return None,
            }
        }
    };

    let levels = sample_contours(eq, ranges.0, ranges.1, interval, CONTOUR_SAMPLES)
        .expect("a Plot with PlotKind::Contour has 2 inputs");
    let mut vertices: Vec<Point> = levels.iter().flat_map(|l| l.segments.iter().flatten().copied()).collect();
    if let Region::Plane { .. } = region {
        for vertex in &mut vertices {
            vertex[eq.output.index()] = 0.0; // flatten into the plane
        }
    }
    lines(&vertices, plot.color())
}

// ---- helpers --------------------------------------------------------------------------

/// A line mesh of vertex pairs, all one color, leaving out segments the GPU can't draw.
/// `None` if nothing is left.
fn lines(vertices: &[Point], color: Color) -> Option<Mesh> {
    let (pairs, _) = vertices.as_chunks::<2>();
    let kept: Vec<LineVertex> = pairs
        .iter()
        .filter(|pair| pair.iter().all(fits_f32))
        .flatten()
        .map(|p| line_vertex(*p, color))
        .collect();
    (!kept.is_empty()).then_some(Mesh::Lines(kept))
}

/// Finite, and still finite as the f32 the GPU gets (1e300 isn't: it would become infinity).
fn fits_f32(p: &Point) -> bool {
    p.iter().all(|c| (*c as f32).is_finite())
}

fn line_vertex(position: Point, color: Color) -> LineVertex {
    LineVertex { position: to_f32(position), color }
}

fn to_f32(p: Point) -> [f32; 3] {
    p.map(|c| c as f32)
}
