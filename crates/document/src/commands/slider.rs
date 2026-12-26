//! `slider <name> <min> <max> [step <size>]`, and a complex constant's two:
//! `slider <name> <re min> <re max> <im min> <im max> [step <re size> [<im size>]]`.

use std::fmt;

use super::{Command, ParseError, message_err};
use crate::format::shortest;

const USAGE: &str = "Usage: slider <name> <min> <max> [step <size>]";

pub(super) fn parse(rest: &str) -> Result<Command, ParseError> {
    let words: Vec<&str> = rest.split_whitespace().collect();
    let number = |text: &str| {
        text.parse::<f64>().map_err(|_| ParseError::Message(format!("'{text}' isn't a number.")))
    };
    // the range's numbers, then the steps after the word `step`
    let at = words.iter().position(|w| w.eq_ignore_ascii_case("step")).unwrap_or(words.len());
    let (range, steps) = words.split_at(at);
    let steps = steps.get(1..);
    match (range, steps) {
        (&[name, lo, hi], None | Some(&[_])) => {
            let step = steps.map(|s| number(s[0])).transpose()?;
            Ok(Command::Slider { name: name.to_string(), lo: number(lo)?, hi: number(hi)?, step })
        }
        (&[name, a, b, c, d], None | Some(&[_] | &[_, _])) if c.parse::<f64>().is_ok() => {
            // one step is both parts'
            let step = match steps {
                Some(s) => Some([number(s[0])?, number(s[s.len() - 1])?]),
                None => None,
            };
            let (re, im) = ([number(a)?, number(b)?], [number(c)?, number(d)?]);
            Ok(Command::ComplexSlider { name: name.to_string(), re, im, step })
        }
        _words => message_err(USAGE),
    }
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

pub(super) fn write_complex(
    f: &mut fmt::Formatter<'_>,
    name: &str,
    [re, im]: [[f64; 2]; 2],
    step: Option<[f64; 2]>,
) -> fmt::Result {
    let [a, b, c, d] = [re[0], re[1], im[0], im[1]].map(shortest);
    write!(f, "slider {name} {a} {b} {c} {d}")?;
    match step {
        Some([re, im]) => write!(f, " step {} {}", shortest(re), shortest(im)),
        None => Ok(()),
    }
}
