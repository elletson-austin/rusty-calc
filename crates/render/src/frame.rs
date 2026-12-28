//! What goes on screen this frame, decided by one pure function: `frame(doc, camera, size)`.
//!
//! The viewport executes the plan: it builds (or reuses from its GPU cache) the mesh for
//! each `DrawItem`, draws them in order, and draws the labels those meshes carry.

use document::{Document, ObjectId, Plane, Plot, PlotKind};
use glam::{DMat4, DVec3};
use mathcore::Point;

use crate::camera::Camera;
use crate::integral::integral_note;
use crate::meshes::{
    Bounds, Mesh, NearWalls, Range, Region, Shape, axes_mesh, focus_mesh, grid_mesh, near_walls,
    outline_mesh, plot_mesh,
};

/// What a mesh is of: the GPU cache's key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Key {
    Axes,
    Grid,
    Plot(ObjectId),
    /// A restricted plot's region's outline (drawn after the plot).
    Outline(ObjectId),
    /// The hovered curve, drawn again brighter and wider over the others.
    Focus,
    /// A restricted graph's integral over its region: no drawing, only a note.
    Integral(ObjectId),
}

/// Everything a mesh depends on: same signature, same mesh. The cache rebuilds a mesh
/// only when its signature changes (the plot was edited, or a 2D view panned).
#[derive(Debug, Clone, PartialEq)]
pub enum Signature {
    /// The 3D axes and the box's edges.
    Axes {
        /// Which walls face the camera: where the tick numbers go. Part of the signature,
        /// so orbiting rebuilds the axes only when it flips.
        near: NearWalls,
        bounds: Bounds,
    },
    Grid {
        plane: Plane,
        h_range: Range,
        v_range: Range,
        /// The view's size in points: the numbers along the axes thin out to fit it.
        size: (f64, f64),
    },
    Plot {
        plot: Box<Plot>,
        region: Region,
    }, // boxed: a plot is much bigger than the other variants
    /// The integral of a restricted curve or surface over its region, inside the box.
    Integral {
        plot: Box<Plot>,
        bounds: Bounds,
    },
    /// The outline of a restricted plot's region.
    Outline {
        plot: Box<Plot>,
        region: Region,
    },
    /// The hovered curve, brighter and wider (`focus_mesh`): of a contour, the one level
    /// line under the cursor.
    Focus {
        plot: Box<Plot>,
        region: Region,
        level: Option<f64>,
    },
}

impl Signature {
    /// The mesh this signature describes, or `None` if there's nothing to draw.
    #[must_use]
    pub fn build(&self) -> Option<Mesh> {
        match self {
            Signature::Axes { bounds, near } => Some(axes_mesh(*bounds, *near)),
            Signature::Grid { plane, h_range, v_range, size } => {
                let mesh = grid_mesh(*plane, *h_range, *v_range, *size);
                (mesh.vertex_count() > 0).then_some(mesh)
            }
            Signature::Plot { plot, region } => plot_mesh(plot, *region),
            Signature::Outline { plot, region } => outline_mesh(plot, *region),
            Signature::Focus { plot, region, level } => focus_mesh(plot, *region, *level),
            Signature::Integral { plot, bounds } => integral_note(plot, *bounds).map(|note| Mesh {
                shape: Shape::Lines(Vec::new()),
                labels: Vec::new(),
                note: Some(note),
            }),
        }
    }
}

/// One thing to draw.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawItem {
    pub key: Key,
    pub signature: Signature,
}

/// The plan for one frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    /// World → clip space (wgpu's: depth 0..1). In 3D it divides by the box's scales first
    /// (`ViewState::scales`), so the camera looks at the box as drawn.
    pub view_proj: DMat4,
    /// Where the camera is, for lighting: in drawn space (world / `scale`).
    pub eye: DVec3,
    /// Where the light is (in 3D, above the box: see `light_for`), in drawn space.
    pub light: DVec3,
    /// The box's scales (1, 1, 1 in 2D): a world point is drawn at `p / scale`. Lighting
    /// works in drawn space, so the shaders take it too.
    pub scale: DVec3,
    /// What part of the world is drawn.
    pub region: Region,
    /// What to draw, back to front: the axes or grid first, then each plot in order.
    pub items: Vec<DrawItem>,
    /// The view's size in points.
    pub size: (f64, f64),
    /// In 2D, the part of the plane contours were sampled over: the viewport keeps it and
    /// hands it back next frame (`frame_with_window`). `None` in 3D.
    pub window: Option<SampleWindow>,
}

/// The part of a 2D plane that contours (and hessdets) are sampled over: the view with a
/// margin, kept from frame to frame while the view stays inside it, so panning doesn't
/// re-sample them every frame (that was most of the time a 2D frame took).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SampleWindow {
    pub plane: Plane,
    pub h_range: Range,
    pub v_range: Range,
}

/// A new window is this many times the view's size, centred on it.
pub const WINDOW_MARGIN: f64 = 1.5;

/// The window for a view of `plane` showing `h_range` × `v_range`: `previous`, while it's of
/// the same plane, holds the view, and isn't more than twice the view's size along either
/// axis (zoomed in a lot, it would sample too coarsely); otherwise a new one.
#[must_use]
pub fn sample_window(
    previous: Option<SampleWindow>,
    plane: Plane,
    h_range: Range,
    v_range: Range,
) -> SampleWindow {
    let span = |(lo, hi): Range| hi - lo;
    let holds = |window: Range, view: Range| {
        window.0 <= view.0 && view.1 <= window.1 && span(view) >= span(window) / 2.0
    };
    if let Some(w) = previous
        && w.plane == plane
        && holds(w.h_range, h_range)
        && holds(w.v_range, v_range)
    {
        return w;
    }
    let widen = |(lo, hi): Range| {
        let (mid, half) = ((lo + hi) / 2.0, (hi - lo) / 2.0 * WINDOW_MARGIN);
        (mid - half, mid + half)
    };
    SampleWindow { plane, h_range: widen(h_range), v_range: widen(v_range) }
}

/// What to draw for `doc` through `camera`, in a view of `width` × `height` points.
///
/// In 3D: the axes, then every plot that isn't hidden. In 2D: the grid over the visible ranges (the fixed
/// ranges, if both are set), then every plot that isn't hidden. A plot with nothing to show in this region
/// (a surface in 2D) is still listed: its build gives `None`.
#[must_use]
pub fn frame(doc: &Document, camera: Camera, width: f64, height: f64) -> Frame {
    frame_with_window(doc, camera, width, height, None)
}

/// `frame`, keeping last frame's sampling window when it still holds the view (see
/// `sample_window`): what the viewport draws with, so contours aren't re-sampled on every
/// panned frame. Contours and hessdets are sampled over the window; everything else over
/// the view.
#[must_use]
pub fn frame_with_window(
    doc: &Document,
    camera: Camera,
    width: f64,
    height: f64,
    previous: Option<SampleWindow>,
) -> Frame {
    let (view, projection, eye, region, scale) = match camera {
        Camera::ThreeD(c) => (
            c.view_matrix(),
            c.projection_matrix(width, height),
            c.position(),
            Region::ThreeD(doc.view().bounds()),
            DVec3::from_array(doc.view().scales()),
        ),
        Camera::Flat(c) => {
            // fixed ranges: exactly, if the view stretches; else widened to the window's shape
            // (as `Cameras::for_view` fits the camera)
            let (h_range, v_range) = match doc.view().fixed_ranges() {
                Some((h, v)) if doc.view().stretched() => (h, v),
                Some((h, v)) => crate::camera::widened(h, v, width, height),
                None => c.visible_ranges(width, height),
            };
            let projection = c.projection_matrix(width, height, Some((h_range, v_range)));
            let region = Region::Plane { plane: c.plane, h_range, v_range };
            (c.view_matrix(), projection, c.position(), region, DVec3::ONE)
        }
    };
    let background = match region {
        Region::ThreeD(bounds) => {
            // the camera is in drawn space; the walls in world units
            let near = near_walls(bounds, (eye * scale).to_array());
            DrawItem { key: Key::Axes, signature: Signature::Axes { bounds, near } }
        }
        Region::Plane { plane, h_range, v_range } => DrawItem {
            key: Key::Grid,
            signature: Signature::Grid { plane, h_range, v_range, size: (width, height) },
        },
    };
    let window = match region {
        Region::ThreeD(_) => None,
        Region::Plane { plane, h_range, v_range } => Some(sample_window(previous, plane, h_range, v_range)),
    };
    let plots = doc.visible_plots().flat_map(|(id, plot)| {
        // a bifurcation diagram's dots don't depend on the view: one region for good, so
        // panning and zooming don't run its map again
        let diagram = plot.orbit_of().is_some_and(|run| run.diagram().is_some());
        let region = match (plot.kind(), window) {
            _ if diagram && !matches!(region, Region::Plane { plane: Plane::Xz | Plane::Yz, .. }) => {
                Region::Plane { plane: Plane::Xy, h_range: (0.0, 0.0), v_range: (0.0, 0.0) }
            }
            (
                PlotKind::Contour { .. }
                | PlotKind::Critical
                | PlotKind::Extrema
                | PlotKind::Equilibria
                | PlotKind::Eigenvectors
                | PlotKind::Separatrices
                | PlotKind::Roots,
                Some(w),
            ) => Region::Plane { plane: w.plane, h_range: w.h_range, v_range: w.v_range },
            _ => region,
        };
        let item = DrawItem {
            key: Key::Plot(id),
            signature: Signature::Plot { plot: Box::new(plot.clone()), region },
        };
        // a restricted plot of two inputs brings its region's outline, and a restricted
        // curve or surface its integral (the user, 2026-12-12, reversing R3d5's (A); a
        // guarded tangent too). A search's guards bound the search, not a plot: undrawn.
        let restricted = plot.restriction().has_region() && !bounds_a_search(plot.kind()); // holes alone ({x ≠ 0}) bound nothing
        let two_inputs = plot.restriction_vars().is_some_and(|vars| vars.len() == 3);
        let outline = (restricted && two_inputs).then(|| DrawItem {
            key: Key::Outline(id),
            signature: Signature::Outline { plot: Box::new(plot.clone()), region },
        });
        let integral = (restricted && matches!(plot.kind(), PlotKind::Curve | PlotKind::Surface { .. }))
            .then(|| DrawItem {
                key: Key::Integral(id),
                signature: Signature::Integral { plot: Box::new(plot.clone()), bounds: doc.view().bounds() },
            });
        std::iter::once(item).chain(outline).chain(integral)
    });
    let items = std::iter::once(background).chain(plots).collect();
    let light = match region {
        Region::ThreeD(bounds) => light_for(drawn_bounds(bounds, scale.to_array())),
        Region::Plane { .. } => eye, // nothing in 2D is lit
    };
    let drawn = DMat4::from_scale(scale.recip());
    Frame {
        view_proj: projection * view * drawn,
        eye,
        light,
        scale,
        region,
        items,
        size: (width, height),
        window,
    }
}

/// The 3D box as drawn: each axis's walls divided by its scale (`ViewState::scales`). The
/// camera is framed on it, and lit above it.
#[must_use]
pub fn drawn_bounds(bounds: Bounds, scales: [f64; 3]) -> Bounds {
    std::array::from_fn(|i| (bounds[i].0 / scales[i], bounds[i].1 / scales[i]))
}

/// Where the light goes for the 3D box: above it and a little to the side, at (20, 10, 40)
/// from the center of the default box and proportionally farther for a bigger one.
#[must_use]
pub fn light_for(bounds: Bounds) -> DVec3 {
    let mid = |(lo, hi): Range| (lo + hi) / 2.0;
    let span = |(lo, hi): Range| hi - lo;
    let center = DVec3::new(mid(bounds[0]), mid(bounds[1]), mid(bounds[2]));
    let radius = DVec3::new(span(bounds[0]), span(bounds[1]), span(bounds[2])).length() / 2.0;
    let default_radius = DVec3::splat(20.0).length() / 2.0;
    center + DVec3::new(20.0, 10.0, 40.0) * (radius / default_radius)
}

impl Frame {
    /// This frame with the plot `id` drawn again on top, brighter and wider (hover focus);
    /// of a contour, only its level line `level` (`level_lines`' value). Nothing is added if
    /// the document has no such plot.
    #[must_use]
    pub fn with_focus(mut self, doc: &Document, id: ObjectId, level: Option<f64>) -> Frame {
        if let Some(plot) = doc.plot(id) {
            // a contour's lines were sampled over the window, not the view: the same here
            let window = self.window.filter(|_| matches!(plot.kind(), PlotKind::Contour { .. }));
            let region = window.map_or(self.region, |w| Region::Plane {
                plane: w.plane,
                h_range: w.h_range,
                v_range: w.v_range,
            });
            self.items.push(DrawItem {
                key: Key::Focus,
                signature: Signature::Focus { plot: Box::new(plot.clone()), region, level },
            });
        }
        self
    }

    /// Where `point` lands in the view, in points from its top left (x right, y down), or
    /// `None` if it's behind the camera.
    #[must_use]
    pub fn world_to_screen(&self, point: Point) -> Option<(f64, f64)> {
        let clip = self.view_proj * DVec3::from_array(point).extend(1.0);
        if clip.w <= 1e-12 || !clip.is_finite() {
            return None;
        }
        let (x, y) = (clip.x / clip.w, clip.y / clip.w);
        let (width, height) = self.size;
        Some(((x + 1.0) / 2.0 * width, (1.0 - y) / 2.0 * height))
    }
}

/// Whether a plot's guards bound a search (critical points, extrema: the "+" menu writes
/// the view's ranges on them, R3d5 (D)) rather than cut a piece of a plot: those draw no
/// outline, or 2D would fill with squares (the user, 2026-12-12).
fn bounds_a_search(kind: PlotKind) -> bool {
    match kind {
        PlotKind::Critical | PlotKind::Extrema => true,
        PlotKind::Curve
        | PlotKind::Surface { .. }
        | PlotKind::Contour { .. }
        | PlotKind::Parametric
        | PlotKind::Point
        | PlotKind::Solution
        | PlotKind::Orbit
        | PlotKind::Domain
        | PlotKind::Arrows { .. }
        | PlotKind::Slopes
        | PlotKind::Particles
        | PlotKind::Arrow
        | PlotKind::Grid
        | PlotKind::Morph
        | PlotKind::Eigen
        | PlotKind::Equilibria
        | PlotKind::Eigenvectors
        | PlotKind::Separatrices
        | PlotKind::Roots => false,
    }
}

/// The range of each axis (x, y, z) the view `region` shows: the box's in 3D; in 2D the
/// view's two axes as shown, the third the box's. What the "+" menu writes a search's
/// guards from (`actions::add_subplot`; the user, 2026-12-12).
#[must_use]
pub fn shown_ranges(region: Region, bounds: Bounds) -> Bounds {
    match region {
        Region::ThreeD(shown) => shown,
        Region::Plane { plane, h_range, v_range } => {
            let (h, v, _) = plane.axes();
            let mut shown = bounds;
            shown[h.index()] = h_range;
            shown[v.index()] = v_range;
            shown
        }
    }
}
