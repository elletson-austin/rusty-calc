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
//!
//! Text travels with its mesh as `Label`s anchored in world space: a grid brings its
//! numbers, a curve in a 2D view brings its name at its last point. The overlay just
//! draws whatever labels the meshes on screen carry.
//!
//! This file holds the vertex and mesh types, `plot_mesh` (which picks a builder by the
//! plot's kind) and the helpers every builder uses; one file per concern holds the builders
//! (O7c): `axes` (the box and the grid), `curves`, `surfaces`, `fields` (vector fields,
//! points, tangents), `contours` (and hessdet) and `regions` (restrictions, clipping). What
//! was public in the single file is re-exported here, so paths didn't change.

mod axes;
mod contours;
mod critical;
mod curves;
mod fields;
mod regions;
mod surfaces;

use bytemuck::{Pod, Zeroable};
use document::{Color, DEFAULT_RANGE, Plane, Plot, PlotKind};
use mathcore::Point;

use contours::{contour_mesh, hessdet_mesh};
use critical::critical_mesh;
use curves::{curve_mesh, parametric_mesh, solution_mesh};
use fields::{field_mesh, gradient_mesh, point_mesh, tangent_mesh};
use regions::restricted;
use surfaces::surface_mesh;

pub use axes::{BOX_EDGES, NearWalls, axes_mesh, grid_mesh, grid_number, near_walls};
pub use curves::curve_axis_in_plane;
pub use fields::{GRADIENT_LONGEST, GRADIENT_NORMED, SLOPE_LENGTH, TANGENT_PATCH, point_shown};
pub use regions::outline_mesh;
pub(crate) use regions::region_test;
pub use surfaces::height_color;

/// (lowest, highest) along one axis.
pub type Range = (f64, f64);

// How finely plots are sampled. Defined by the document, which checks each plot's cost
// against them when it's created.
pub use document::{
    CONTOUR_SAMPLES, CURVE_SAMPLES, FIELD_SAMPLES, GRADIENT_SAMPLES, SURFACE_SAMPLES, TANGENT_SAMPLES,
};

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
    /// On the bottom edge of the view, below the anchor (numbers for vertical grid lines).
    BottomEdge,
    /// On the left edge of the view, beside the anchor (numbers for horizontal grid lines).
    LeftEdge,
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
/// In a 2D view a line mesh carries the plot's text as a label at its last point (the
/// Python version labels plots only in 2D).
///
/// Adding a `PlotKind` without a builder here won't compile.
pub fn plot_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let mut mesh = match plot.kind() {
        PlotKind::Curve => curve_mesh(plot, region),
        PlotKind::Surface { .. } => surface_mesh(plot, region),
        PlotKind::Contour { interval } => contour_mesh(plot, interval, region),
        PlotKind::Parametric => parametric_mesh(plot, region),
        PlotKind::Tangent => tangent_mesh(plot, region),
        PlotKind::Point => point_mesh(plot, region),
        PlotKind::Gradient { normed } => gradient_mesh(plot, normed, region),
        PlotKind::Hessdet { interval } => hessdet_mesh(plot, interval, region),
        PlotKind::Critical => critical_mesh(plot, region),
        PlotKind::Solution => solution_mesh(plot, region),
        PlotKind::Arrows { .. } | PlotKind::Slopes => field_mesh(plot, region),
        // no mesh: the viewport steps and draws them on the GPU (flow.rs)
        PlotKind::Particles => None,
    }?;
    if let Some(m) = region_test(plot) {
        mesh = restricted(mesh, &m, matches!(plot.kind(), PlotKind::Gradient { .. }))?;
    }
    if let (Region::Plane { .. }, Shape::Lines(vertices)) = (region, &mesh.shape)
        // a field (arrows, slopes) has no "end" to name
        && !matches!(plot.kind(), PlotKind::Gradient { .. } | PlotKind::Arrows { .. } | PlotKind::Slopes)
        && let Some(last) = vertices.last()
    {
        // a hessdet's curves are D's, not its surface's: say so
        let text = if matches!(plot.kind(), PlotKind::Hessdet { .. }) {
            plot.label()
        } else {
            plot.text().to_string()
        };
        let label = Label {
            text,
            anchor: last.position.map(f64::from),
            color: plot.color(),
            place: Place::AboveLeft,
        };
        mesh.labels.push(label);
    }
    Some(mesh)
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
