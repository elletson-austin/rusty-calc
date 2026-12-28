//! Everything about drawing, up to the GPU, as pure functions. No GPU code lives here
//! (this crate doesn't depend on wgpu), so it can all be tested without a window.
//!
//! ```text
//! meshes      Plot + Region → vertices (curves, surfaces, contours) and their labels,
//!             plus the axes and the 2D grid
//! readout     plots + cursor point → the hover text in 2D views
//! camera      Camera3D / Camera2D values → view and projection matrices; Cameras keeps
//!             one per view mode
//! navigation  camera + mouse and keys → the new camera
//! frame       document + camera → what to draw this frame
//! flow        document → the flows of particles the viewport steps on the GPU (5e)
//! pictures    document → the maps run over a grid on the GPU, and their legend's bar
//! ```
//!
//! The GPU side (in the app) uploads these vertices and matrices and draws them.

pub mod camera;
pub mod flow;
pub mod focus;
pub mod frame;
mod integral;
pub mod legend;
pub mod meshes;
pub mod navigation;
pub mod picking;
pub mod pictures;
pub mod readout;

pub use camera::{Camera, Camera2D, Camera3D, Cameras, Projection, widened};
pub use frame::{
    DrawItem, Frame, Key, SampleWindow, Signature, WINDOW_MARGIN, drawn_bounds, frame, frame_with_window,
    sample_window, shown_ranges,
};
pub use integral::integral_note;
pub use legend::{Legend, LegendPicture, LegendRow, MAX_LEGEND_ROWS, NO_VALUE, legend, surface_legend};
pub use meshes::{
    BOLD, BOX_EDGES, Bounds, Corner, DEFAULT_BOUNDS, DIAGRAM_DOT, FOCUS_WIDTH_FACTOR, GRID_TEXT, GridLevel,
    GridVertex, Label, LineVertex, MAX_LEVEL_SEGMENTS, Mesh, NearWalls, Place, Range, Region, SOFT_NORMAL,
    Shape, SurfaceVertex, axes_mesh, focus_mesh, grid_mesh, height_color, label_corners, level_lines,
    near_walls, number_position, outline_mesh, plot_mesh, point_shown,
};
pub use navigation::{Input, Navigated, navigate};
pub use readout::{PlanePoint, ReadoutLine, plane_point, readout};
