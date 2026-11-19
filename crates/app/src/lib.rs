//! The app: an eframe window around a `document::Session`.
//!
//! ```text
//! app          the window layout, keyboard shortcuts          (CalcApp)
//! command_bar  the input under the view, with ↑/↓ history
//! panels       Plots / Simulations / View tabs in the sidebar
//! plot_list    one editable row per plot
//! output_log   every message, errors in red
//! viewport     plots drawn with wgpu, camera controls, 2D labels and readout
//! ```

pub mod app;
pub mod command_bar;
mod layout;
pub mod output_log;
pub mod panels;
pub mod plot_list;
pub mod viewport;

pub use app::CalcApp;
