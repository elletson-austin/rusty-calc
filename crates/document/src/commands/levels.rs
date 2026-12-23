//! `contour` and `hessdet`, the two commands that draw level curves: they share `[every
//! <interval|auto>] [bold <level>]`.

use std::fmt;

use super::plot::{split_color, written_color};
use super::{Command, ParseError, error, message_err};
use crate::actions::{self, Outcome};
use crate::document::Document;
use crate::function_shortcut::function_row;
use crate::line_words::{level_words, written_levels};
use crate::plot::Color;

/// `contour <equation> [every <interval|auto>] [bold <level>] [color #rrggbb]`
pub(super) fn parse_contour(rest: &str) -> Result<Command, ParseError> {
    let (equation, interval, bold, color) = parse_levels("contour", rest)?;
    Ok(Command::Contour { equation, interval, bold, color })
}

/// `hessdet <surface> [every <interval|auto>] [bold <level>] [color #rrggbb]`
pub(super) fn parse_hessdet(rest: &str) -> Result<Command, ParseError> {
    let (equation, interval, bold, color) = parse_levels("hessdet", rest)?;
    Ok(Command::Hessdet { equation, interval, bold, color })
}

/// What `contour` and `hessdet` share, `<equation> [every <interval|auto>] [bold <level>]
/// [color #rrggbb]`: the equation, the interval (`None`: auto), the bold level and the color.
type Levels = (String, Option<f64>, Option<f64>, Option<Color>);

fn parse_levels(word: &str, rest: &str) -> Result<Levels, ParseError> {
    let (rest, color) = split_color(rest)?;
    let (equation, interval, bold) = match level_words(rest) {
        Ok(read) => read,
        Err((why, written)) => return message_err(format!("{why}. Usage: {word} <equation> {written}")),
    };
    if equation.is_empty() {
        return message_err(format!("Usage: {word} <equation> [every <number>] [bold <level>]"));
    }
    Ok((equation, interval, bold, color))
}

/// `word` is the command's name, `contour` or `hessdet`.
pub(super) fn write(
    f: &mut fmt::Formatter<'_>,
    word: &str,
    equation: &str,
    interval: Option<f64>,
    bold: Option<f64>,
    color: Option<Color>,
) -> fmt::Result {
    write!(f, "{word} {equation}{}{}", written_levels(interval, bold), written_color(color))
}

pub(super) fn run_contour(
    doc: &Document,
    equation: &str,
    interval: Option<f64>,
    bold: Option<f64>,
    color: Option<Color>,
) -> Outcome {
    match function_row(doc, equation) {
        Err(why) => error(doc, &why),
        Ok(row) => actions::add_contour(doc, &row, interval, bold, color).discard_value(),
    }
}
