//! The app: an eframe window around a `document::Session`.
//!
//! ```text
//! app          the window layout, keyboard shortcuts, File menu (CalcApp)
//! files        reading and writing .calc files, file dialogs (the only disk access)
//! command_bar  the input under the view, with ↑/↓ history
//! panels       Plots / Simulations / View tabs in the sidebar
//! definitions_panel  the Definitions tab: one row per definition, sliders for constants
//! plot_list    one editable row per plot
//! output_log   every message, errors in red
//! viewport     plots drawn with wgpu, camera controls, 2D labels and readout
//! ```

pub mod app;
pub mod command_bar;
pub mod definitions_panel;
pub mod files;
mod layout;
pub mod output_log;
pub mod panels;
pub mod plot_list;
pub mod viewport;

pub use app::CalcApp;
