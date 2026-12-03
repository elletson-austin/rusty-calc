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

use bytemuck::{Pod, Zeroable};
use document::{Color, DEFAULT_RANGE, Plane, Plot, PlotKind, format_g};
use mathcore::{
    ANY_VALUE, Axis, ContourLevel, Equation, Grid, MAX_LEVELS, Point, linspace, marching_squares,
    nice_spacing, sample_contours, sample_curve, sample_parametric, sample_surface,
};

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

// ---- axes and grid --------------------------------------------------------------------

/// The color of the 3D box's edges.
pub const BOX_EDGES: Color = [0.35; 3];

/// Which of the box's walls face the camera, along x and along y: where the tick numbers go,
/// so they're in front of the plots, not behind them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NearWalls {
    /// The +x wall (`true`) or the -x wall.
    pub x_high: bool,
    /// The +y wall (`true`) or the -y wall.
    pub y_high: bool,
}

/// The walls on the eye's side of the box's middle.
#[must_use]
pub fn near_walls(bounds: Bounds, eye: Point) -> NearWalls {
    let middle = |(lo, hi): Range| (lo + hi) / 2.0;
    NearWalls { x_high: eye[0] >= middle(bounds[0]), y_high: eye[1] >= middle(bounds[1]) }
}

/// The most ticks along one edge (a guard: `nice_spacing` gives about 5).
const MAX_TICKS: usize = 12;

/// The 3D view's frame: three colored axis lines through the origin, wall to wall (x red,
/// y green, z blue), then the box's 12 edges in grey, so it shows where plots are cut off,
/// then tick marks. An axis line that misses the box (the origin is outside it) is cut off
/// entirely.
///
/// Labels: each axis's name past its + end, in its colour; and about 5 tick numbers per
/// axis (in grey, at `nice_spacing` multiples) just outside the box's edges nearest the
/// camera (`near`): x along the bottom edge on the near y wall, y along the bottom edge on
/// the near x wall, z up the side edge on the near x wall and the far y wall (a side of the
/// picture, not its front, so the numbers don't cover the plot).
#[must_use]
pub fn axes_mesh(bounds: Bounds, near: NearWalls) -> Mesh {
    let mut segments: Vec<(Point, Point, Color)> = Vec::with_capacity(3 + 12 + 3 * MAX_TICKS);
    for axis in Axis::ALL {
        let mut color = [0.0; 3];
        color[axis.index()] = 1.0;
        let (lo, hi) = bounds[axis.index()];
        let (mut a, mut b) = ([0.0; 3], [0.0; 3]);
        (a[axis.index()], b[axis.index()]) = (lo, hi);
        segments.push((a, b, color));
    }
    // each edge runs along one axis, at one of the two walls of each of the other two
    for axis in 0..3 {
        let (other1, other2) = ((axis + 1) % 3, (axis + 2) % 3);
        for wall1 in [bounds[other1].0, bounds[other1].1] {
            for wall2 in [bounds[other2].0, bounds[other2].1] {
                let (mut a, mut b) = ([0.0; 3], [0.0; 3]);
                (a[axis], b[axis]) = bounds[axis];
                (a[other1], b[other1]) = (wall1, wall1);
                (a[other2], b[other2]) = (wall2, wall2);
                segments.push((a, b, BOX_EDGES));
            }
        }
    }

    let mut labels = Vec::new();
    let wall = |axis: usize, high: bool| if high { bounds[axis].1 } else { bounds[axis].0 };
    // a step outward from the box along `axis`, toward wall `high`: a fraction of its span
    let out = |axis: usize, high: bool, fraction: f64| {
        let step = span(bounds[axis]) * fraction;
        if high { step } else { -step }
    };
    // (the axis the edge runs along, and the two walls it lies on: (axis, high wall?))
    let edges = [
        (0, [(1, near.y_high), (2, false)]),
        (1, [(0, near.x_high), (2, false)]),
        (2, [(0, near.x_high), (1, !near.y_high)]),
    ];
    for (axis, walls) in edges {
        for (value, text) in ticks(bounds[axis]) {
            let (mut on_edge, mut mark_end, mut anchor) = ([0.0; 3], [0.0; 3], [0.0; 3]);
            for p in [&mut on_edge, &mut mark_end, &mut anchor] {
                p[axis] = value;
            }
            for (other, high) in walls {
                on_edge[other] = wall(other, high);
                mark_end[other] = wall(other, high) + out(other, high, 0.025);
                anchor[other] = wall(other, high) + out(other, high, 0.08);
            }
            segments.push((on_edge, mark_end, BOX_EDGES));
            labels.push(Label { text, anchor, color: GRID_TEXT, place: Place::Center });
        }
    }
    for axis in Axis::ALL {
        let i = axis.index();
        // the axis's colour, lightened so the name reads on the dark background
        let mut color = [0.6; 3];
        color[i] = 1.0;
        let mut anchor = [0.0; 3];
        anchor[i] = bounds[i].1 + span(bounds[i]) * 0.06;
        labels.push(Label { text: axis.name().to_string(), anchor, color, place: Place::Name });
    }
    labels.retain(|l| fits_f32(&l.anchor));

    let vertices = segments
        .into_iter()
        .filter(|(a, b, _)| fits_f32(a) && fits_f32(b))
        .flat_map(|(a, b, color)| [line_vertex(a, color), line_vertex(b, color)])
        .collect();
    Mesh { shape: Shape::Lines(vertices), labels, note: None }
}

/// About 5 tidy values across `range` (multiples of `nice_spacing`), at most `MAX_TICKS`,
/// each with its text: as many significant digits as it takes to tell neighbours apart
/// (on a box from 1000000 to 1000007, `1000003`, not `1e+06`).
fn ticks((lo, hi): Range) -> Vec<(f64, String)> {
    let spacing = nice_spacing(hi - lo, 5);
    if !(spacing > 0.0 && spacing.is_finite()) {
        return Vec::new();
    }
    let first = (lo / spacing - 1e-9).ceil();
    let biggest = lo.abs().max(hi.abs());
    let apart = biggest.log10().floor() - spacing.log10().floor() + 1.0;
    // and every digit before the point, up to %g's six (60 to one digit is 6e+01)
    let whole = (biggest.log10().floor() + 1.0).min(6.0);
    let digits = apart.max(whole).clamp(1.0, 15.0) as usize;
    (0..MAX_TICKS)
        .map(|j| (first + j as f64) * spacing)
        .take_while(|v| *v <= hi + spacing * 1e-9)
        .map(|v| {
            // tidied first, so 0.30000000000000004 reads 0.3
            let tidy = (v / spacing).round() * spacing;
            (v, format_g(tidy + 0.0, digits.max(1)))
        })
        .collect()
}

/// A grid covering the visible ranges of a 2D view, with every `major_every`-th line major.
/// Major lines are labelled with their value: vertical ones on the bottom edge,
/// horizontal ones on the left edge.
#[must_use]
pub fn grid_mesh(plane: Plane, h_range: Range, v_range: Range, major_every: i64) -> Mesh {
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

    let mut labels = Vec::new();
    for (lines, axis, place) in [(&h_lines, h_axis, Place::BottomEdge), (&v_lines, v_axis, Place::LeftEdge)] {
        for &(value, _) in lines.iter().filter(|(_, major)| *major) {
            // on the bottom-left corner's edges, moved along `axis` to the line
            let mut anchor = [0.0; 3];
            anchor[h_axis.index()] = h_range.0;
            anchor[v_axis.index()] = v_range.0;
            anchor[axis.index()] = value;
            labels.push(Label { text: grid_number(value), anchor, color: GRID_TEXT, place });
        }
    }
    Mesh { shape: Shape::Grid(vertices), labels, note: None }
}

/// A grid value as a short label: 0.30000000000000004 → "0.3", -0 → "0".
#[must_use]
pub fn grid_number(value: f64) -> String {
    let tidy: f64 = format!("{value:.10}").parse().expect("a formatted f64 parses");
    format_g(tidy + 0.0, 6)
}

// ---- curves ---------------------------------------------------------------------------

fn curve_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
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
    lines(&curve_segments(&fine, spans), plot.color())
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

fn first_axis_except(axis: Axis) -> Axis {
    Axis::ALL.into_iter().find(|a| *a != axis).expect("there are 3 axes")
}

fn span((lo, hi): Range) -> f64 {
    hi - lo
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
fn parametric_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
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
    lines(&curve_segments(&fine, spans), plot.color())
}

// ---- ODE solutions --------------------------------------------------------------------

/// An ODE's solution from its point (Step 5b, docs/design/odes.md), joined step to step:
/// in 3D, and in the xy view when it lies flat there (one equation, whose points are
/// (x, y(x)), or a system of two variables). One equation without a range of its own runs
/// across the x range shown. A blow-up ends it where the steps stopped being finite.
fn solution_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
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
    lines(&segments, plot.color())
}

// ---- surfaces -------------------------------------------------------------------------

fn surface_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let Region::ThreeD(bounds) = region else {
        return None; // a surface has no flat picture; use a contour for that
    };
    let n = SURFACE_SAMPLES;
    let eq = plot.equation().expect("a Plot with PlotKind::Surface has an equation");
    let [a, b] = eq.inputs[..] else { unreachable!("a Plot with PlotKind::Surface has 2 inputs") };
    let grid = sample_surface(eq, bounds[a.index()], bounds[b.index()], n)
        .expect("a Plot with PlotKind::Surface has 2 inputs");
    let paint = match plot.kind() {
        PlotKind::Surface { colormap: true } => {
            Paint::Height { axis: eq.output.index(), range: bounds[eq.output.index()] }
        }
        _ => Paint::Plain(plot.color()),
    };
    triangles(&grid, n, paint).map(|vertices| Mesh::new(Shape::Triangles(vertices)))
}

/// How a surface's vertices are coloured.
#[derive(Debug, Clone, Copy)]
enum Paint {
    /// All one colour.
    Plain(Color),
    /// By height along `axis` (its coordinate index), from the ramp's bottom at `range.0` to
    /// its top at `range.1` (`height_color`).
    Height { axis: usize, range: Range },
}

impl Paint {
    fn at(self, point: Point) -> Color {
        match self {
            Paint::Plain(color) => color,
            Paint::Height { axis, range: (lo, hi) } => height_color((point[axis] - lo) / (hi - lo)),
        }
    }
}

/// The colour-by-height ramp at `t` (0 at the bottom of the box, 1 at its top): dark blue
/// through teal and green to yellow, brighter all the way up (viridis, simplified to five
/// stops). Outside 0..1, and NaN, it's the nearest end.
#[must_use]
pub fn height_color(t: f64) -> Color {
    const STOPS: [Color; 5] = [
        [0.267, 0.005, 0.329],
        [0.229, 0.322, 0.546],
        [0.128, 0.567, 0.551],
        [0.369, 0.789, 0.383],
        [0.993, 0.906, 0.144],
    ];
    let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) } as f32;
    let scaled = t * (STOPS.len() - 1) as f32;
    let i = (scaled.floor() as usize).min(STOPS.len() - 2);
    let f = scaled - i as f32;
    let (a, b) = (STOPS[i], STOPS[i + 1]);
    [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f]
}

/// An n×n grid of points as lit triangles, two per cell, coloured by `paint`, leaving out
/// any the GPU can't draw. `None` if none are left.
fn triangles(grid: &Grid<Point>, n: usize, paint: Paint) -> Option<Vec<SurfaceVertex>> {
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
                    vertices.push(SurfaceVertex {
                        position: to_f32(corner),
                        normal,
                        color: paint.at(corner),
                    });
                }
            }
        }
    }
    (!vertices.is_empty()).then_some(vertices)
}

// ---- vector fields: gradients, and ODEs' arrows and slopes ------------------------------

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
fn gradient_mesh(plot: &Plot, normed: bool, region: Region) -> Option<Mesh> {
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
fn field_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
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
fn point_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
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
fn tangent_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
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
    let eq = plot.equation().expect("a Plot with PlotKind::Contour has an equation");
    // the inputs' ranges, and the values whose levels can show
    let (ranges, within) = match region {
        Region::ThreeD(bounds) => match eq.inputs[..] {
            [a, b] => ((bounds[a.index()], bounds[b.index()]), bounds[eq.output.index()]),
            _ => return None,
        },
        Region::Plane { plane, h_range, v_range } => {
            let (h_axis, v_axis, _) = plane.axes();
            let visible =
                |axis: Axis| if axis == h_axis { Some(h_range) } else { (axis == v_axis).then_some(v_range) };
            match eq.inputs[..] {
                [a, b] => ((visible(a)?, visible(b)?), ANY_VALUE),
                _ => return None,
            }
        }
    };

    let levels = sample_contours(eq, ranges.0, ranges.1, interval, within, CONTOUR_SAMPLES)
        .expect("a Plot with PlotKind::Contour has 2 inputs");
    let mut vertices: Vec<Point> = levels.iter().flat_map(|l| l.segments.iter().flatten().copied()).collect();
    if let Region::Plane { .. } = region {
        for vertex in &mut vertices {
            vertex[eq.output.index()] = 0.0; // flatten into the plane
        }
    }
    let mut mesh = lines(&vertices, plot.color())?;
    mesh.labels = level_labels(&levels, region, eq.output.index(), plot.color());
    mesh.note = widened(interval, &levels);
    Some(mesh)
}

/// Each level's value, written once on its curve, in a 2D view (in 3D the heights show
/// on the box): at the point of the curve nearest the region's middle that's at least a
/// twelfth of the region from every label placed so far, in its middle 60%. (The region
/// is the sampling window, `frame::SampleWindow`, 1.5 views wide.) A level with no
/// such point is left unlabelled, so labels never crowd. Levels are placed in order, and
/// at most `LABEL_CANDIDATES` points of each are tried, so the work is bounded.
fn level_labels(levels: &[ContourLevel], region: Region, output: usize, color: Color) -> Vec<Label> {
    const LABEL_CANDIDATES: usize = 400;
    let Region::Plane { plane, h_range, v_range } = region else { return Vec::new() };
    let (h_axis, v_axis, _) = plane.axes();
    let (h, v) = (h_axis.index(), v_axis.index());
    // the region is the sampling window, 1.5 views wide: a twelfth of it is about an eighth
    // of the view
    let gap = span(h_range).min(span(v_range)) / 12.0;
    let inside = |p: &Point| {
        // inside the window's middle 1/1.5 (the view it was made around): 5% of the view in
        let within = |x: f64, (lo, hi): Range| x > lo + 0.2 * (hi - lo) && x < hi - 0.2 * (hi - lo);
        within(p[h], h_range) && within(p[v], v_range)
    };
    let middle = ((h_range.0 + h_range.1) / 2.0, (v_range.0 + v_range.1) / 2.0);
    let distance = |p: &Point, (a, b): (f64, f64)| (p[h] - a).hypot(p[v] - b);

    let mut placed: Vec<Label> = Vec::new();
    for level in levels {
        let step = level.segments.len().div_ceil(LABEL_CANDIDATES).max(1);
        let spot = level
            .segments
            .iter()
            .step_by(step)
            .map(|[p, q]| {
                let mut m = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0, (p[2] + q[2]) / 2.0];
                m[output] = 0.0; // flat in the plane, like the curve
                m
            })
            .filter(|m| inside(m) && fits_f32(m))
            .filter(|m| placed.iter().all(|l| distance(m, (l.anchor[h], l.anchor[v])) >= gap))
            .min_by(|a, b| distance(a, middle).total_cmp(&distance(b, middle)));
        if let Some(anchor) = spot {
            placed.push(Label { text: format_g(level.level + 0.0, 5), anchor, color, place: Place::OnLine });
        }
    }
    placed
}

/// When the levels drawn are further apart than `interval` asked (the levels were capped at
/// `MAX_LEVELS`), a note saying so: "every 0.01 is too fine here: drawn every 1 (at most 50 levels)". (No arrows: egui's
/// fonts have no →.).
fn widened(interval: Option<f64>, levels: &[ContourLevel]) -> Option<String> {
    let asked = interval?;
    let [first, second, ..] = levels else { return None };
    let drawn = second.level - first.level;
    (drawn > asked * 1.5).then(|| {
        format!(
            "every {} is too fine here: drawn every {} (at most {MAX_LEVELS} levels)",
            format_g(asked, 6),
            format_g(drawn, 6)
        )
    })
}

/// A hessdet: D's level curves, D = 0 bold (where saddles give way to maxima and minima).
/// Flat in the 2D view of the surface's inputs, like a contour; in 3D on the box's floor,
/// like gradient arrows, since D's values aren't heights on the surface (every level shows,
/// not just those within the box's height).
fn hessdet_mesh(plot: &Plot, interval: Option<f64>, region: Region) -> Option<Mesh> {
    let d = &plot.hessdet_of().expect("a Plot with PlotKind::Hessdet has a hessdet").d;
    let [a, b] = d.inputs[..] else { unreachable!("a hessdet's D has its surface's 2 inputs") };
    let (ranges, height) = match region {
        Region::ThreeD(bounds) => ((bounds[a.index()], bounds[b.index()]), bounds[d.output.index()].0),
        Region::Plane { plane, h_range, v_range } => {
            let (h_axis, v_axis, _) = plane.axes();
            let visible =
                |axis: Axis| if axis == h_axis { Some(h_range) } else { (axis == v_axis).then_some(v_range) };
            ((visible(a)?, visible(b)?), 0.0)
        }
    };
    let levels = sample_contours(d, ranges.0, ranges.1, interval, ANY_VALUE, CONTOUR_SAMPLES)
        .expect("a hessdet's D has 2 inputs");
    let mut kept = Vec::new();
    for level in &levels {
        let width = if level.level == 0.0 { BOLD } else { 1.0 };
        for segment in &level.segments {
            let ends = segment.map(|mut p| {
                p[d.output.index()] = height; // on the floor, or flat in the plane
                p
            });
            if ends.iter().all(fits_f32) {
                kept.extend(ends.map(|p| LineVertex { width, ..line_vertex(p, plot.color()) }));
            }
        }
    }
    let mut mesh = (!kept.is_empty()).then(|| Mesh::new(Shape::Lines(kept)))?;
    mesh.labels = level_labels(&levels, region, d.output.index(), plot.color());
    mesh.note = widened(interval, &levels);
    Some(mesh)
}

// ---- regions (M6d) --------------------------------------------------------------------

/// A plot's restriction as one function of a point in the world: m ≤ 0 inside. It reads
/// the plot's inputs from the point, and works the output out from them when the
/// restriction uses it (`{z >= 0}`), since a flattened contour's point has lost it. `None`
/// for a plot drawn everywhere.
pub(crate) fn region_test(plot: &Plot) -> Option<impl Fn(Point) -> f64> {
    let restriction = plot.restriction();
    if restriction.is_empty() {
        return None;
    }
    let vars = plot.restriction_vars()?;
    let compiled = restriction.compile(&vars).ok()?;
    let graph = match plot.hessdet_of() {
        Some(hessdet) => hessdet.surface.clone(),
        None => plot.equation()?.clone(),
    };
    let uses_output = restriction.uses().iter().any(|v| v == graph.output.name());
    Some(move |p: Point| {
        let mut args: Vec<f64> = graph.inputs.iter().map(|a| p[a.index()]).collect();
        let output = if uses_output { graph.eval(&args) } else { 0.0 };
        args.push(output);
        compiled.m(&args)
    })
}

/// `mesh` with only what's inside `m ≤ 0`: line segments cut where they cross, triangles
/// clipped along it (so the edge is clean, not stepped), labels left out when their anchor
/// is outside. Gradient arrows (`arrows`: six vertices each) are kept whole, by their tail.
/// `None` if nothing's left.
fn restricted(mesh: Mesh, m: &impl Fn(Point) -> f64, arrows: bool) -> Option<Mesh> {
    let at = |v: [f32; 3]| m(v.map(f64::from));
    let shape = match mesh.shape {
        Shape::Lines(vertices) if arrows => {
            Shape::Lines(vertices.chunks(6).filter(|a| at(a[0].position) <= 0.0).flatten().copied().collect())
        }
        Shape::Lines(vertices) => {
            let mut kept = Vec::new();
            for pair in vertices.as_chunks::<2>().0 {
                if let Some([a, b]) =
                    clip_segment([pair[0], pair[1]], [at(pair[0].position), at(pair[1].position)])
                {
                    kept.extend([a, b]);
                }
            }
            Shape::Lines(kept)
        }
        Shape::Triangles(vertices) => {
            let mut kept = Vec::new();
            for t in vertices.as_chunks::<3>().0 {
                let ms = [at(t[0].position), at(t[1].position), at(t[2].position)];
                kept.extend(clip_triangle([t[0], t[1], t[2]], ms));
            }
            Shape::Triangles(kept)
        }
        grid @ Shape::Grid(_) => grid,
    };
    let labels = mesh.labels.into_iter().filter(|l| m(l.anchor) <= 0.0).collect::<Vec<_>>();
    let empty = match &shape {
        Shape::Lines(v) => v.is_empty(),
        Shape::Triangles(v) => v.is_empty(),
        Shape::Grid(v) => v.is_empty(),
    };
    (!empty || !labels.is_empty()).then_some(Mesh { shape, labels, note: mesh.note })
}

/// Where along a → b the region's edge is, from m at each end (one ≤ 0, the other > 0):
/// m is taken as linear between them. `None` if that can't be said (m not finite).
fn crossing(ma: f64, mb: f64) -> Option<f32> {
    let t = ma / (ma - mb);
    (t.is_finite() && (0.0..=1.0).contains(&t)).then_some(t as f32)
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// The part of a segment inside (m ≤ 0), if any.
fn clip_segment([a, b]: [LineVertex; 2], [ma, mb]: [f64; 2]) -> Option<[LineVertex; 2]> {
    let cut = |t: f32| LineVertex {
        position: lerp3(a.position, b.position, t),
        color: lerp3(a.color, b.color, t),
        ..a
    };
    match (ma <= 0.0, mb <= 0.0) {
        (true, true) => Some([a, b]),
        (false, false) => None,
        (true, false) => Some([a, cut(crossing(ma, mb)?)]),
        (false, true) => Some([cut(crossing(ma, mb)?), b]),
    }
}

/// The part of a triangle inside (m ≤ 0), as triangles: the polygon left after cutting it
/// along m = 0 (taking m as linear across it), fanned out from its first corner.
fn clip_triangle(t: [SurfaceVertex; 3], ms: [f64; 3]) -> Vec<SurfaceVertex> {
    if ms.iter().all(|m| *m <= 0.0) {
        return t.to_vec();
    }
    let mut polygon: Vec<SurfaceVertex> = Vec::with_capacity(4);
    for i in 0..3 {
        let (a, b, ma, mb) = (t[i], t[(i + 1) % 3], ms[i], ms[(i + 1) % 3]);
        if ma <= 0.0 {
            polygon.push(a);
        }
        if (ma <= 0.0) != (mb <= 0.0)
            && let Some(s) = crossing(ma, mb)
        {
            polygon.push(SurfaceVertex {
                position: lerp3(a.position, b.position, s),
                color: lerp3(a.color, b.color, s),
                normal: a.normal,
            });
        }
    }
    (1..polygon.len().saturating_sub(1)).flat_map(|i| [polygon[0], polygon[i], polygon[i + 1]]).collect()
}

/// The outline of a two-input plot's region: m's zero contour over its inputs, in the
/// plot's colour, on the box's floor in 3D and flat in the 2D view of its inputs. `None`
/// for a plot drawn everywhere, a curve (its piece shows its ends), or a view it isn't in.
#[must_use]
pub fn outline_mesh(plot: &Plot, region: Region) -> Option<Mesh> {
    let m = region_test(plot)?;
    let graph = match plot.hessdet_of() {
        Some(hessdet) => &hessdet.surface,
        None => plot.equation()?,
    };
    let [a, b] = graph.inputs[..] else { return None };
    let (ranges, height) = match region {
        Region::ThreeD(bounds) => ((bounds[a.index()], bounds[b.index()]), bounds[graph.output.index()].0),
        Region::Plane { plane, h_range, v_range } => {
            let (h_axis, v_axis, _) = plane.axes();
            let visible =
                |axis: Axis| if axis == h_axis { Some(h_range) } else { (axis == v_axis).then_some(v_range) };
            ((visible(a)?, visible(b)?), 0.0)
        }
    };
    let n = CONTOUR_SAMPLES;
    let (u, v) = (linspace(ranges.0.0, ranges.0.1, n), linspace(ranges.1.0, ranges.1.1, n));
    let place = |p: f64, q: f64| {
        let mut point = [0.0; 3];
        point[a.index()] = p;
        point[b.index()] = q;
        point[graph.output.index()] = height;
        point
    };
    // m's values, finite (outside where undefined) so the crossings can be placed
    let values = Grid::from_fn(n, n, |row, col| {
        let value = m(place(u[col], v[row]));
        if value.is_nan() { 1e12 } else { value.clamp(-1e12, 1e12) }
    });
    let vertices: Vec<Point> = marching_squares(&values, &u, &v, 0.0)
        .into_iter()
        .flat_map(|[p, q]| [place(p[0], p[1]), place(q[0], q[1])])
        .collect();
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
    (!kept.is_empty()).then(|| Mesh::new(Shape::Lines(kept)))
}

/// Finite, and still finite as the f32 the GPU gets (1e300 isn't: it would become infinity).
fn fits_f32(p: &Point) -> bool {
    p.iter().all(|c| (*c as f32).is_finite())
}

fn line_vertex(position: Point, color: Color) -> LineVertex {
    LineVertex { position: to_f32(position), color, width: 1.0 }
}

fn to_f32(p: Point) -> [f32; 3] {
    p.map(|c| c as f32)
}
