//! The app: an eframe window around a `document::Session`.
//!
//! ```text
//! app          the window layout, keyboard shortcuts, File menu (CalcApp)
//! files        reading and writing .calc files, file dialogs (the only disk access)
//! editor       the Editor tab: the document's lines, one row each
//! editor_keys  what the editor's keys do (pure, unit-tested)
//! interactive  sliders and simulation settings, under the editor
//! panels       the View tab
//! command_bar  the input under the view, with ↑/↓ history
//! output_log   every message, errors in red, under the command bar
//! viewport     plots drawn with wgpu, camera controls, 2D labels and readout
//! ```

pub mod app;
pub mod command_bar;
pub mod editor;
pub mod editor_keys;
pub mod files;
pub mod interactive;
pub mod output_log;
pub mod panels;
pub mod viewport;

pub use app::CalcApp;
