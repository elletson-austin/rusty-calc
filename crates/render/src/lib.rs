//! Everything about drawing, up to the GPU, as pure functions. No GPU code lives here
//! (this crate doesn't depend on wgpu), so it can all be tested without a window.
//!
//! ```text
//! meshes   Plot + Region → vertices (curves, surfaces, contours), plus the axes and 2D grid
//! readout  plots + cursor point → the hover text in 2D views
//! camera   Camera3D / Camera2D values → view and projection matrices
//! ```
//!
//! The GPU side (in the app, P4) uploads these vertices and matrices and draws them.

pub mod camera;
pub mod meshes;
pub mod readout;

pub use camera::{Camera2D, Camera3D, Projection};
pub use meshes::{
    GridLabels, GridVertex, LineVertex, Mesh, Range, Region, SurfaceVertex, axes_mesh, grid_mesh, plot_mesh,
};
pub use readout::{PlanePoint, ReadoutLine, plane_point, readout};
