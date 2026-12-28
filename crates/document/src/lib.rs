//! Everything the user has made, and every way to change it. No UI, no GPU.
//!
//! ```text
//! Session      the current Document + undo history + message log, and which file each
//!              undo step belongs to                                 (the only mutable part)
//!   commands   typed text → an action
//!   script     Document ↔ the commands that build it (.calc files; the app does the I/O)
//!   actions    pure functions: (&Document, args) → Outcome { doc, messages, value }
//! Document     the lines, their plots and the view, as one immutable value
//!   presets    a few lines and settings written at once (lorenz)
//!   Plot       an Equation + color + kind (curve, surface, contour)
//!   ViewState  3D or a 2D plane, plus manual axis ranges
//! ```

pub mod actions;
mod bare_rows;
mod color;
pub mod commands;
mod constrained_extrema;
mod critical_points;
pub mod display;
mod document;
pub mod equilibria_rows;
mod format;
mod function_shortcut;
mod guards;
mod held;
mod line_words;
mod matrix_plot;
mod particle_options;
mod plot;
mod points_list;
pub mod presets;
pub mod reading;
pub mod script;
mod session;
mod shaped_plot;
mod solve_rows;
mod space_search;
mod steps;
mod styles;
mod subplots;
mod vector_arrows;
pub mod vector_rows;
mod view;
mod window;

pub use actions::{Level, Message, Outcome};
pub use commands::FileCommand;

pub use document::{DefinitionEntry, Document, Entry, ObjectId, Rejected, Slider, SliderRange};
pub use format::{format_g, shortest, tidy};
pub use guards::TANGENT_GUARD;
pub use matrix_plot::{MatrixDraw, MatrixView};
pub use particle_options::{MAX_TRAIL, MAX_TRAIL_POSITIONS, PARTICLES_USAGE, ParticleOptions, Particles};
pub use plot::{
    CONTOUR_SAMPLES, CURVE_SAMPLES, Color, Dots, FIELD_SAMPLES, GRADIENT_SAMPLES, MAX_PLOT_COST, Plot,
    PlotKind, SURFACE_SAMPLES, color_from_hex, color_to_hex, rgb,
};
pub use points_list::{Cell, PointList};
pub use presets::{LORENZ_SYSTEM, LorenzSettings, MANDELBROT_MAP, Preset};
pub use script::{load_script, to_script};
pub use session::{Gesture, MAX_HISTORY, MAX_LOG, Session};
pub use space_search::{Sought, SpaceDots, SpacePlot, SpaceSearch, nothing_in};
pub use vector_arrows::{DENSITY_RANGE, FIELD_DENSITY_3D, VectorArrows};
pub use view::{DEFAULT_RANGE, Plane, ViewMode, ViewState};
