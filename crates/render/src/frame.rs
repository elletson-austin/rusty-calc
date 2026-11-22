//! What goes on screen this frame, decided by one pure function: `frame(doc, camera, size)`.
//!
//! The viewport executes the plan: it builds (or reuses from its GPU cache) the mesh for
//! each `DrawItem`, draws them in order, and draws the labels those meshes carry.

use document::{Document, ObjectId, Plane, Plot};
use glam::{DMat4, DVec3};
use mathcore::Point;

use crate::camera::Camera;
use crate::meshes::{Bounds, Mesh, Range, Region, axes_mesh, grid_mesh, plot_mesh};

/// Every 5th grid line is major (brighter, and labelled).
pub const MAJOR_EVERY: i64 = 5;

/// What a mesh is of: the GPU cache's key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Key {
    Axes,
    Grid,
    Plot(ObjectId),
}

/// Everything a mesh depends on: same signature, same mesh. The cache rebuilds a mesh
/// only when its signature changes (the plot was edited, or a 2D view panned).
#[derive(Debug, Clone, PartialEq)]
pub enum Signature {
    /// The 3D axes and the box's edges.
    Axes {
        bounds: Bounds,
    },
    Grid {
        plane: Plane,
        h_range: Range,
        v_range: Range,
    },
    Plot {
        plot: Box<Plot>,
        region: Region,
    }, // boxed: a plot is much bigger than the other variants
}

impl Signature {
    /// The mesh this signature describes, or `None` if there's nothing to draw.
    pub fn build(&self) -> Option<Mesh> {
        match self {
            Signature::Axes { bounds } => Some(axes_mesh(*bounds)),
            Signature::Grid { plane, h_range, v_range } => {
                let mesh = grid_mesh(*plane, *h_range, *v_range, MAJOR_EVERY);
                (mesh.vertex_count() > 0).then_some(mesh)
            }
            Signature::Plot { plot, region } => plot_mesh(plot, *region),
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
    /// World → clip space (wgpu's: depth 0..1).
    pub view_proj: DMat4,
    /// Where the camera is, for lighting.
    pub eye: DVec3,
    /// Where the light is (in 3D, above the box: see `light_for`).
    pub light: DVec3,
    /// What part of the world is drawn.
    pub region: Region,
    /// What to draw, back to front: the axes or grid first, then each plot in order.
    pub items: Vec<DrawItem>,
    /// The view's size in points.
    pub size: (f64, f64),
}

/// What to draw for `doc` through `camera`, in a view of `width` × `height` points.
///
/// In 3D: the axes, then every plot that isn't hidden. In 2D: the grid over the visible ranges (the fixed
/// ranges, if both are set), then every plot that isn't hidden. A plot with nothing to show in this region
/// (a surface in 2D) is still listed: its build gives `None`.
pub fn frame(doc: &Document, camera: Camera, width: f64, height: f64) -> Frame {
    let (view, projection, eye, region) = match camera {
        Camera::ThreeD(c) => (
            c.view_matrix(),
            c.projection_matrix(width, height),
            c.position(),
            Region::ThreeD(doc.view().bounds()),
        ),
        Camera::Flat(c) => {
            let (h_range, v_range) =
                doc.view().fixed_ranges().unwrap_or_else(|| c.visible_ranges(width, height));
            let projection = c.projection_matrix(width, height, Some((h_range, v_range)));
            (c.view_matrix(), projection, c.position(), Region::Plane { plane: c.plane, h_range, v_range })
        }
    };
    let background = match region {
        Region::ThreeD(bounds) => DrawItem { key: Key::Axes, signature: Signature::Axes { bounds } },
        Region::Plane { plane, h_range, v_range } => {
            DrawItem { key: Key::Grid, signature: Signature::Grid { plane, h_range, v_range } }
        }
    };
    let plots = doc.visible_plots().map(|(id, plot)| DrawItem {
        key: Key::Plot(id),
        signature: Signature::Plot { plot: Box::new(plot.clone()), region },
    });
    let items = std::iter::once(background).chain(plots).collect();
    let light = match region {
        Region::ThreeD(bounds) => light_for(bounds),
        Region::Plane { .. } => eye, // nothing in 2D is lit
    };
    Frame { view_proj: projection * view, eye, light, region, items, size: (width, height) }
}

/// Where the light goes for the 3D box: above it and a little to the side, at (20, 10, 40)
/// from the center of the default box and proportionally farther for a bigger one.
pub fn light_for(bounds: Bounds) -> DVec3 {
    let mid = |(lo, hi): Range| (lo + hi) / 2.0;
    let span = |(lo, hi): Range| hi - lo;
    let center = DVec3::new(mid(bounds[0]), mid(bounds[1]), mid(bounds[2]));
    let radius = DVec3::new(span(bounds[0]), span(bounds[1]), span(bounds[2])).length() / 2.0;
    let default_radius = DVec3::splat(20.0).length() / 2.0;
    center + DVec3::new(20.0, 10.0, 40.0) * (radius / default_radius)
}

impl Frame {
    /// Where `point` lands in the view, in points from its top left (x right, y down), or
    /// `None` if it's behind the camera.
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
