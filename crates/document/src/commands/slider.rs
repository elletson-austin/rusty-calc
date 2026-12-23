//! `slider <name> <min> <max> [step <size>]`

use std::fmt;

use super::{Command, ParseError, message_err};
use crate::format::shortest;

pub(super) fn parse(rest: &str) -> Result<Command, ParseError> {
    let words: Vec<&str> = rest.split_whitespace().collect();
    let (name, numbers, step) = if let [name, lo, hi] = words[..] {
        (name, [lo, hi], None)
    } else if let [name, lo, hi, step_word, step] = words[..]
        && step_word.eq_ignore_ascii_case("step")
    {
        (name, [lo, hi], Some(step))
    } else {
        return message_err("Usage: slider <name> <min> <max> [step <size>]");
    };
    let number = |text: &str| {
        text.parse::<f64>().map_err(|_| ParseError::Message(format!("'{text}' isn't a number.")))
    };
    let step = step.map(number).transpose()?;
    Ok(Command::Slider { name: name.to_string(), lo: number(numbers[0])?, hi: number(numbers[1])?, step })
}

pub(super) fn write(
    f: &mut fmt::Formatter<'_>,
    name: &str,
    lo: f64,
    hi: f64,
    step: Option<f64>,
) -> fmt::Result {
    write!(f, "slider {name} {} {}", shortest(lo), shortest(hi))?;
    match step {
        Some(step) => write!(f, " step {}", shortest(step)),
        None => Ok(()),
    }
}
