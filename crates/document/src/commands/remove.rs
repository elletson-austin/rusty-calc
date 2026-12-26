//! `remove`, `hide` and `unhide`: the commands that name a plot or definition by its text.

use std::fmt;

use super::{Command, ParseError, message_err};
use crate::actions::{self, Outcome};
use crate::document::Document;
use crate::plot::Plot;
use crate::presets::Preset;

/// What `remove` removes.
#[derive(Debug, Clone, PartialEq)]
pub enum Removal {
    /// `remove <text>`: the definition with that name, or else the plot with that text.
    Named(String),
    /// `remove curve|surface|contour|parametric <text>`
    Plot { kind: &'static str, equation: String },
    /// `remove lorenz`, `remove mandelbrot`
    Preset(Preset),
}

/// `remove [curve|surface|contour] <equation>`, `remove <name>` or `remove lorenz`
pub(super) fn parse(rest: &str) -> Result<Command, ParseError> {
    if let Some(preset) = Preset::from_name(rest) {
        return Ok(Command::Remove(Removal::Preset(preset)));
    }
    let (first, after) = rest.split_once(' ').unwrap_or((rest, ""));
    let first = first.to_lowercase();
    if let Some(kind) = Plot::NAMES.iter().find(|k| **k == first)
        && !after.trim().is_empty()
    {
        Ok(Command::Remove(Removal::Plot { kind, equation: after.trim().to_string() }))
    } else if !rest.is_empty() {
        Ok(Command::Remove(Removal::Named(rest.to_string())))
    } else {
        message_err("Usage: remove [curve|surface|contour] <equation>   or   remove lorenz | mandelbrot")
    }
}

/// `hide [curve|surface|contour|parametric|tangent] <plot>`, or `unhide …`.
pub(super) fn parse_hide(rest: &str, hidden: bool) -> Result<Command, ParseError> {
    let rest = rest.trim();
    if rest.is_empty() {
        let verb = if hidden { "hide" } else { "unhide" };
        return message_err(format!("Usage: {verb} [curve|surface|contour|parametric|tangent] <plot>"));
    }
    let (first, after) = rest.split_once(' ').unwrap_or((rest, ""));
    let first = first.to_lowercase();
    if let Some(kind) = Plot::NAMES.iter().find(|k| **k == first)
        && !after.trim().is_empty()
    {
        Ok(Command::Hide { hidden, kind: Some(kind), text: after.trim().to_string() })
    } else {
        Ok(Command::Hide { hidden, kind: None, text: rest.to_string() })
    }
}

pub(super) fn write(f: &mut fmt::Formatter<'_>, removal: &Removal) -> fmt::Result {
    match removal {
        Removal::Named(text) => write!(f, "remove {text}"),
        Removal::Plot { kind, equation } => write!(f, "remove {kind} {equation}"),
        Removal::Preset(preset) => write!(f, "remove {}", preset.name()),
    }
}

pub(super) fn write_hide(
    f: &mut fmt::Formatter<'_>,
    hidden: bool,
    kind: Option<&str>,
    text: &str,
) -> fmt::Result {
    let verb = if hidden { "hide" } else { "unhide" };
    match kind {
        Some(kind) => write!(f, "{verb} {kind} {text}"),
        None => write!(f, "{verb} {text}"),
    }
}

pub(super) fn run(doc: &Document, removal: Removal) -> Outcome {
    match removal {
        Removal::Named(text) => match doc.definition_named(&text) {
            Some((id, _)) => actions::remove_definition(doc, id),
            None => actions::remove_plot_by_text(doc, &text, None),
        },
        Removal::Plot { kind, equation } => actions::remove_plot_by_text(doc, &equation, Some(kind)),
        Removal::Preset(preset) => actions::remove_preset(doc, preset),
    }
}
