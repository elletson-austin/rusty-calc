//! Plots → vertex arrays, ready to upload to the GPU. Pure: same plot and region, same vertices.
//!
//! Three vertex layouts, one per shader:
//!
//! ```text
//! LineVertex     position color            curves, contours, axes  (pairs = segments)
//! SurfaceVertex  position normal color     surfaces                (triples = triangles)
//! GridVertex     position color alpha width the 2D grid          (pairs = segments)
//! ```
//!
//! Vertices are `f32` because that's what the GPU draws; the math before them is `f64`.
//!
//! Text travels with its mesh as `Label`s anchored in world space: a grid brings its
//! numbers, a curve in a 2D view brings its name at its last point. The overlay just
//! draws whatever labels the meshes on screen carry.
//!
//! This file holds the vertex and mesh types, `plot_mesh` (which picks a builder by the
//! plot's kind) and the helpers every builder uses; one file per concern holds the builders
//! (O7c): `axes` (the box), `grid` (the 2D grid), `curves`, `orbit` (a map's dots),
//! `declutter` (where names beside dots go), `modulus` (|w| over a grid in ℂ), `surfaces`, `fields` (vector fields,
//! points, tangents), `contours` (and hessdet) and `regions` (restrictions, clipping). What
//! was public in the single file is re-exported here, so paths didn't change.

mod axes;
mod contours;
mod critical;
mod curves;
mod declutter;
mod equilibria;
mod extrema;
mod fields;
mod grid;
mod matrices;
mod modulus;
pub(crate) mod orbit;
mod regions;
mod roots;
mod space;
mod surfaces;

use bytemuck::{Pod, Zeroable};
use document::{Color, DEFAULT_RANGE, Plane, Plot, PlotKind};
use mathcore::Point;

use contours::contour_mesh;
use critical::critical_mesh;
use curves::{curve_mesh, parametric_mesh, solution_mesh};
pub use equilibria::{SADDLE_COLOR, STABLE_COLOR, UNDECIDED_COLOR, UNSTABLE_COLOR, kind_color, stable_shade};
use equilibria::{eigenvectors_mesh, equilibria_mesh, separatrices_mesh};
use extrema::extrema_mesh;
use fields::{arrow_mesh, field_mesh, point_mesh, tangent_dot};
use matrices::{eigen_mesh, matrix_mesh};
use modulus::modulus_mesh;
pub(crate) use modulus::sampled_rect;
use orbit::orbit_mesh;
use regions::restricted;
use roots::roots_mesh;
use space::space_mesh;
use surfaces::surface_mesh;

pub use axes::{BOX_EDGES, NearWalls, axes_mesh, near_walls};
pub use contours::{MAX_LEVEL_SEGMENTS, level_lines};
pub use curves::curve_axis_in_plane;
pub use declutter::{Corner, label_corners, number_position};
pub use fields::{GRADIENT_LONGEST, GRADIENT_NORMED, SLOPE_LENGTH, point_shown};
pub use grid::{GridLevel, grid_mesh, grid_number, label_values};
pub use orbit::DIAGRAM_DOT;
pub use regions::outline_mesh;
pub(crate) use regions::region_test;
use regions::search_ranges;
pub use surfaces::height_color;

/// (lowest, highest) along one axis.
pub type Range = (f64, f64);

// How finely plots are sampled. Defined by the document, which checks each plot's cost
// against them when it's created.
pub use document::{CONTOUR_SAMPLES, CURVE_SAMPLES, FIELD_SAMPLES, GRADIENT_SAMPLES, SURFACE_SAMPLES};

/// The most grid lines across one axis. Lines are square by default (one spacing for both
/// axes, from the shorter one); an axis that would need more than this gets its own spacing.
pub const MAX_GRID_LINES: usize = 400;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct LineVertex {
    pub position: [f32; 3],
    pub color: [f32; 3],
    /// How wide the line is, in line widths: 1, or `BOLD` (both ends of a segment the same).
    pub width: f32,
}

/// The width of a bold line (a hessdet's D = 0), in line widths.
pub const BOLD: f32 = 2.5;

/// The length of a normal that asks for soft light: brighter in the shade and no brighter in
/// the sun than its colour, for a surface whose colour is data (a modulus surface's hue).
/// A normal of length 1 is lit as usual, one of length 0 not at all (shaders.wgsl).
pub const SOFT_NORMAL: f32 = 2.0;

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
    /// The line's opacity, 0 to 1 (a `GridLevel`'s).
    pub alpha: f32,
    /// The line's width, in line widths.
    pub width: f32,
}

/// Something to draw: its vertices, and the text that goes with it.
#[derive(Debug, Clone, PartialEq)]
pub struct Mesh {
    pub shape: Shape,
    pub labels: Vec<Label>,
    /// Something to say about how it was drawn, shown under its line in the editor: a
    /// contour whose interval was widened to stay within `MAX_LEVELS`.
    pub note: Option<String>,
}

/// The vertices of a mesh. The variant says which shader draws it.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// Line segments: vertices 0–1, 2–3, ...
    Lines(Vec<LineVertex>),
    /// Triangles: vertices 0–1–2, 3–4–5, ...
    Triangles(Vec<SurfaceVertex>),
    /// The 2D grid's line segments, major and minor.
    Grid(Vec<GridVertex>),
    /// Small round dots, one a vertex, `width` line widths across: a bifurcation diagram,
    /// far too many for labels.
    Dots(Vec<LineVertex>),
}

/// Text placed relative to a point in the world.
#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    pub text: String,
    pub anchor: Point,
    pub color: Color,
    pub place: Place,
}

/// Where a label goes relative to where its anchor lands on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Just above the anchor, ending at it (a plot's name at the end of its curve).
    AboveLeft,
    /// A number along the horizontal axis, just below it at the anchor (on the axis line);
    /// kept in the view when the axis is off it. With a halo.
    AxisH,
    /// A number along the vertical axis, just left of it at the anchor; kept in the view
    /// when the axis is off it. With a halo.
    AxisV,
    /// A filled dot exactly at the anchor (a tangent plane's point of contact); the label's
    /// text isn't shown.
    Dot,
    /// Centred on the anchor, over a patch of the background, so the line it sits on
    /// breaks around it (a contour level's value, as on a map).
    OnLine,
    /// Centred on the anchor (the 3D box's tick numbers).
    Center,
    /// Centred on the anchor, larger (the 3D axes' names).
    Name,
    /// Beside the anchor, to the right where there's room, with a halo (a mark on the
    /// hovered curve: its zero, extremum or crossing).
    Mark,
}

/// The color of grid numbers.
pub const GRID_TEXT: Color = [200.0 / 255.0; 3];

impl Mesh {
    fn new(shape: Shape) -> Mesh {
        Mesh { shape, labels: Vec::new(), note: None }
    }

    #[must_use]
    pub fn vertex_count(&self) -> usize {
        match &self.shape {
            Shape::Lines(v) => v.len(),
            Shape::Triangles(v) => v.len(),
            Shape::Grid(v) => v.len(),
            Shape::Dots(v) => v.len(),
        }
    }
}

/// The 3D box: (lowest, highest) along x, y and z. 3D plots are sampled across it and cut
/// off at its walls (the GPU discards whatever lands outside).
pub type Bounds = [Range; 3];

/// The box when no range is set: -10 to 10 along each axis.
pub const DEFAULT_BOUNDS: Bounds = [DEFAULT_RANGE; 3];

/// Where a plot is being drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Region {
    /// The 3D view, inside this box.
    ThreeD(Bounds),
    /// A 2D view of `plane`, showing these ranges of its horizontal and vertical axes.
    Plane { plane: Plane, h_range: Range, v_range: Range },
}

/// The mesh for any plot in `region`, or `None` if there's nothing to draw there.
///
/// (A plot's name in a 2D view is a row of the legend: `legend.rs`.)
///
/// Adding a `PlotKind` without a builder here won't compile.
#[must_use]
pub fn plot_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let mut mesh = match plot.kind() {
        PlotKind::Curve => curve_mesh(plot, region),
        PlotKind::Surface { .. } => surface_mesh(plot, region),
        PlotKind::Contour { interval, bold } => contour_mesh(plot, interval, bold, region),
        PlotKind::Parametric => parametric_mesh(plot, region),
        PlotKind::Point => point_mesh(plot, region),
        PlotKind::Arrow => arrow_mesh(plot, region),
        PlotKind::Critical | PlotKind::Extrema if let Some(space) = plot.space_of() => {
            space_mesh(space, plot.color(), region)
        }
        PlotKind::Critical => critical_mesh(plot, region),
        PlotKind::Extrema => extrema_mesh(plot, region),
        PlotKind::Solution => solution_mesh(plot, region),
        PlotKind::Orbit => orbit_mesh(plot, region),
        PlotKind::Arrows { .. } | PlotKind::Slopes => field_mesh(plot, region),
        // a value over a grid: a surface in 3D, else the GPU's flat picture (pictures.rs)
        PlotKind::Domain => modulus_mesh(plot, region),
        // no mesh: the viewport steps and draws them on the GPU (flow.rs)
        PlotKind::Particles => None,
        PlotKind::Grid | PlotKind::Morph => matrix_mesh(plot, region),
        PlotKind::Eigen => eigen_mesh(plot, region),
        PlotKind::Equilibria => equilibria_mesh(plot, region),
        PlotKind::Eigenvectors => eigenvectors_mesh(plot, region),
        PlotKind::Separatrices => separatrices_mesh(plot, region),
        PlotKind::Roots => roots_mesh(plot, region),
    }?;
    // a tangent's dot, the handle of the point on its line (R3d3)
    mesh.labels.extend(tangent_dot(plot, region));
    if let Some(m) = region_test(plot) {
        mesh = restricted(mesh, &m, matches!(plot.kind(), PlotKind::Arrows { .. }))?;
    }
    // (a plot's name in a 2D view is a row of the legend, not a label at the end of its
    // curve: legend.rs)
    Some(mesh)
}

/// How much wider the hovered curve is drawn, and how far its color moves toward white.
pub const FOCUS_WIDTH_FACTOR: f32 = 1.7;
const FOCUS_LIGHTEN: f32 = 0.45;

/// The plot's mesh drawn as the focused curve: brighter and wider, with no labels. Drawn over
/// the plot's own mesh. For a contour, `level` picks the one level line under the cursor
/// (`level_lines`' value; the user, 2026-12-11: never all of them); `None` focuses the whole
/// plot.
#[must_use]
pub fn focus_mesh(plot: &Plot, region: Region, level: Option<f64>) -> Option<Mesh> {
    let mut mesh = match level {
        Some(level) => {
            let mesh = contours::level_mesh(plot, level, region)?;
            match region_test(plot) {
                Some(m) => restricted(mesh, &m, false)?,
                None => mesh,
            }
        }
        None => plot_mesh(plot, region)?,
    };
    let Shape::Lines(vertices) = &mut mesh.shape else { return None };
    for v in vertices.iter_mut() {
        v.color = v.color.map(|c| c + (1.0 - c) * FOCUS_LIGHTEN);
        v.width *= FOCUS_WIDTH_FACTOR;
    }
    mesh.labels.clear();
    mesh.note = None;
    Some(mesh)
}

// ---- helpers --------------------------------------------------------------------------

/// A line mesh of vertex pairs, all one color, leaving out segments the GPU can't draw.
/// `None` if nothing is left.
fn lines(vertices: &[Point], color: Color) -> Option<Mesh> {
    wide_lines(vertices, color, 1.0)
}

/// The width of a 2D curve, in line widths (the view draws a width of 1 as 2 points, so
/// 1.25 is 2.5 points, and scales with the display's pixel ratio: view-2d.md, "Curve width").
pub const CURVE_WIDTH_2D: f32 = 1.25;

/// The line width for a curve in `region`: `CURVE_WIDTH_2D` in a 2D view, 1 in 3D.
fn curve_width(region: Region) -> f32 {
    match region {
        Region::Plane { .. } => CURVE_WIDTH_2D,
        Region::ThreeD(_) => 1.0,
    }
}

/// `lines` at a width given in line widths.
fn wide_lines(vertices: &[Point], color: Color, width: f32) -> Option<Mesh> {
    let (pairs, _) = vertices.as_chunks::<2>();
    let kept: Vec<LineVertex> = pairs
        .iter()
        .filter(|pair| pair.iter().all(fits_f32))
        .flatten()
        .map(|p| LineVertex { width, ..line_vertex(*p, color) })
        .collect();
    (!kept.is_empty()).then(|| Mesh::new(Shape::Lines(kept)))
}

/// Finite, and still finite as the f32 the GPU gets (1e300 isn't: it would become infinity).
fn fits_f32(p: &Point) -> bool {
    p.iter().all(|c| (*c as f32).is_finite())
}

fn line_vertex(position: Point, color: Color) -> LineVertex {
    LineVertex { position: to_f32(position), color, width: 1.0 }
}

fn span((lo, hi): Range) -> f64 {
    hi - lo
}

fn to_f32(p: Point) -> [f32; 3] {
    p.map(|c| c as f32)
}
