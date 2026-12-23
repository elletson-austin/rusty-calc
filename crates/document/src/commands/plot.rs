//! `plot` (and an equation on its own), `gradient`, `tangent`, a restriction `{…}` on any
//! drawing command, and the trailing `color #rrggbb` they share with the level curves.

use std::fmt;

use super::{Command, ParseError, error, message_err};
use crate::actions::{self, Outcome};
use crate::document::Document;
use crate::function_shortcut::function_row;
use crate::plot::{Color, color_from_hex, color_to_hex};

/// `<equation> [colormap] [color #rrggbb]`
pub(super) fn parse(rest: &str) -> Result<Command, ParseError> {
    let (equation, color) = split_color(rest)?;
    let equation = equation.trim();
    let (equation, colormap) = if let Some((before, word)) = equation.rsplit_once(char::is_whitespace)
        && word.eq_ignore_ascii_case("colormap")
    {
        (before.trim(), true)
    } else {
        (equation, false)
    };
    Ok(Command::Plot { equation: equation.to_string(), colormap, color })
}

/// `tangent <surface> at (a, b) [color #rrggbb]`
pub(super) fn parse_tangent(rest: &str) -> Result<Command, ParseError> {
    if rest.is_empty() {
        return message_err("Usage: tangent <surface> at (a, b)");
    }
    let (text, color) = split_color(rest)?;
    Ok(Command::Tangent { text: text.trim().to_string(), color })
}

/// `gradient <equation> [normed] [color #rrggbb]`
pub(super) fn parse_gradient(rest: &str) -> Result<Command, ParseError> {
    let (rest, color) = split_color(rest)?;
    let rest = rest.trim();
    let (equation, normed) = if let Some((before, word)) = rest.rsplit_once(' ')
        && word.eq_ignore_ascii_case("normed")
    {
        (before.trim(), true)
    } else {
        (rest, false)
    };
    if equation.is_empty() {
        return message_err("Usage: gradient <equation> [normed]");
    }
    Ok(Command::Gradient { equation: equation.to_string(), normed, color })
}

/// Split a trailing `color #rrggbb` off a command: (the rest, the color if there was one).
pub(super) fn split_color(rest: &str) -> Result<(&str, Option<Color>), ParseError> {
    let Some((before, hex)) = rest.rsplit_once(" color ") else {
        return Ok((rest, None));
    };
    match color_from_hex(hex.trim()) {
        Some(color) => Ok((before, Some(color))),
        None => message_err(format!("'{}' isn't a color. Use #rrggbb, like color #5c9efa.", hex.trim())),
    }
}

/// ` color #rrggbb`, or nothing.
pub(super) fn written_color(color: Option<Color>) -> String {
    color.map(|c| format!(" color {}", color_to_hex(c))).unwrap_or_default()
}

pub(super) fn write(
    f: &mut fmt::Formatter<'_>,
    equation: &str,
    colormap: bool,
    color: Option<Color>,
) -> fmt::Result {
    let colormap = if colormap { " colormap" } else { "" };
    write!(f, "plot {equation}{colormap}{}", written_color(color))
}

pub(super) fn write_gradient(
    f: &mut fmt::Formatter<'_>,
    equation: &str,
    normed: bool,
    color: Option<Color>,
) -> fmt::Result {
    let normed = if normed { " normed" } else { "" };
    write!(f, "gradient {equation}{normed}{}", written_color(color))
}

pub(super) fn write_tangent(f: &mut fmt::Formatter<'_>, text: &str, color: Option<Color>) -> fmt::Result {
    write!(f, "tangent {text}{}", written_color(color))
}

pub(super) fn run(doc: &Document, equation: &str, colormap: bool, color: Option<Color>) -> Outcome {
    match function_row(doc, equation) {
        Err(why) => error(doc, &why),
        Ok(row) if colormap => actions::add_colormap(doc, &row, color).discard_value(),
        Ok(row) => actions::add_plot(doc, &row, color).discard_value(),
    }
}
