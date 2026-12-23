//! The view's settings: `view`, `range` (an axis, `auto`, `equal`, `stretch`), `scale` and
//! `types`.

use std::fmt;

use mathcore::Axis;

use super::{Command, ParseError, message_err};
use crate::format::shortest;
use crate::view::ViewMode;

/// `view 3d | xy | xz | yz` (`view 2d xy` works too; `view 2d` alone means xy)
pub(super) fn parse(rest: &str) -> Result<Command, ParseError> {
    let rest = rest.to_lowercase();
    let mut words: Vec<&str> = rest.split_whitespace().collect();
    if words.first() == Some(&"2d") {
        words.remove(0);
        if words.is_empty() {
            words.push("xy");
        }
    }
    let [word] = words[..] else {
        return message_err("Usage: view 3d | xy | xz | yz");
    };
    match ViewMode::from_name(word) {
        Some(mode) => Ok(Command::View(mode)),
        None => message_err(format!("Unknown view '{word}'. Use 3d, xy, xz, or yz.")),
    }
}

/// `range <axis> <min> <max>` or `range auto`
pub(super) fn parse_range(rest: &str) -> Result<Command, ParseError> {
    let rest = rest.to_lowercase();
    let words: Vec<&str> = rest.split_whitespace().collect();
    if words == ["auto"] {
        return Ok(Command::AutoRange);
    }
    if words == ["equal"] || words == ["stretch"] {
        return Ok(Command::EqualScales(words == ["equal"]));
    }
    let usage =
        || message_err("Usage: range <x|y|z> <min> <max>   or   range auto   or   range equal | stretch");
    let [axis, lo, hi] = words[..] else {
        return usage();
    };
    let (Ok(lo), Ok(hi)) = (lo.parse::<f64>(), hi.parse::<f64>()) else {
        return usage();
    };
    match Axis::from_name(axis) {
        Some(axis) => Ok(Command::Range { axis, lo, hi }),
        None => message_err(format!("Unknown axis '{axis}'. Use x, y, or z.")),
    }
}

/// `scale <axis> <s>`
pub(super) fn parse_scale(rest: &str) -> Result<Command, ParseError> {
    let rest = rest.to_lowercase();
    let words: Vec<&str> = rest.split_whitespace().collect();
    let usage = || message_err("Usage: scale <x|y|z> <s>   (the 3D box drawn range/s long; 1 undoes it)");
    let [axis, scale] = words[..] else {
        return usage();
    };
    let Ok(scale) = scale.parse::<f64>() else {
        return usage();
    };
    match Axis::from_name(axis) {
        Some(axis) => Ok(Command::Scale { axis, scale }),
        None => message_err(format!("Unknown axis '{axis}'. Use x, y, or z.")),
    }
}

/// `types on | off` (R3h).
pub(super) fn parse_types(rest: &str) -> Result<Command, ParseError> {
    let word = rest.to_lowercase();
    if word == "on" || word == "off" {
        Ok(Command::Types(word == "on"))
    } else {
        message_err("Usage: types on | off")
    }
}

pub(super) fn write(f: &mut fmt::Formatter<'_>, mode: ViewMode) -> fmt::Result {
    write!(f, "view {}", mode.name())
}

pub(super) fn write_range(f: &mut fmt::Formatter<'_>, axis: Axis, lo: f64, hi: f64) -> fmt::Result {
    write!(f, "range {axis} {} {}", shortest(lo), shortest(hi))
}

pub(super) fn write_scale(f: &mut fmt::Formatter<'_>, axis: Axis, scale: f64) -> fmt::Result {
    write!(f, "scale {axis} {}", shortest(scale))
}
