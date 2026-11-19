//! Everything the user has made, and every way to change it. No UI, no GPU.
//!
//! ```text
//! Session      the current Document + undo history + message log   (the only mutable part)
//!   commands   typed text → an action
//!   actions    pure functions: (&Document, args) → Outcome { doc, messages, value }
//! Document     plots, simulations and the view, as one immutable value
//!   Plot       an Equation + color + kind (curve, surface, contour)
//!   ViewState  3D or a 2D plane, plus manual axis ranges
//! ```

pub mod actions;
pub mod commands;
mod document;
mod format;
mod plot;
mod session;
mod view;

pub use actions::{Level, Message, Outcome};
pub use document::{Document, Entry, ObjectId, SceneObject};
pub use format::format_g;
pub use plot::{
    CONTOUR_SAMPLES, CURVE_SAMPLES, Color, DEFAULT_DOMAIN, LorenzAttractor, MAX_PLOT_COST, Plot, PlotKind,
    SURFACE_SAMPLES, Simulation,
};
pub use session::{MAX_HISTORY, MAX_LOG, Session};
pub use view::{Plane, ViewMode, ViewState};
