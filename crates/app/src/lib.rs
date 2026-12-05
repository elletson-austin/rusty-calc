//! The app: an eframe window around a `document::Session`.
//!
//! ```text
//! app          the window layout, keyboard shortcuts, File menu (CalcApp)
//! files        reading and writing .calc files, file dialogs (the only disk access)
//! fonts        the bundled fonts (JetBrains Mono, STIX Two Math), installed once
//! typeset_paint  a typeset formula measured and painted with egui (the one painter)
//! syntax       a row's text → colored spans (pure); highlight paints them
//! messages     the notes, warnings and errors under rows: icon, one line, click for all
//! editor       the Editor tab: the document's lines, one row each
//! editor_keys  what the editor's keys do (pure, unit-tested)
//! interactive  sliders and simulation settings, under the editor
//! panels       the View tab
//! command_bar  the input under the view, with ↑/↓ history
//! output_log   every message, errors in red, under the command bar
//! viewport     plots drawn with wgpu, camera controls, 2D labels and readout
//! ```

// The app is the impure shell (O8e): its functions draw and read files, and ignoring a result
// there isn't the bug it is in the pure crates, so the workspace's must_use lints are off here.
#![allow(clippy::must_use_candidate, clippy::return_self_not_must_use)]

pub mod app;
pub mod command_bar;
pub mod display_column;
pub mod display_math;
pub mod editor;
pub mod editor_keys;
pub mod files;
pub mod fonts;
pub mod highlight;
pub mod interactive;
pub mod messages;
pub mod output_log;
pub mod panels;
pub mod solved_math;
pub mod syntax;
pub mod typeset_paint;
pub mod viewport;

pub use app::CalcApp;
