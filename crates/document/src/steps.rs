//! The `steps` command (C3 decision 4: steps recorded, shown later): `steps integrate(f, x)`
//! prints how the integrator found the antiderivative, one step per line, then the answer.
//! A pure action like the others (it lives here because `actions.rs` is at its length cap).

use mathcore::{Expr, antiderivative, free_vars, parse_with, split_tuple};

use crate::actions::{Level, Message, Outcome, fail};
use crate::document::Document;

const USAGE: &str = "Usage: steps integrate(f, x)";

/// `text` is the whole call, `integrate(f, x)` (or `integrate(f)` when f has one variable).
/// One info message per recorded step, then `∫ f dx = answer`; the value is the answer.
/// Nothing in the document changes.
#[must_use]
pub fn steps(doc: &Document, text: &str) -> Outcome<Option<String>> {
    let (integrand, variable) = match read_call(doc, text) {
        Ok(read) => read,
        Err(why) => return fail(doc, why),
    };
    match antiderivative(&integrand, &variable) {
        Err(e) => fail(doc, e.to_string()),
        Ok(found) => {
            let answer = found.result.to_string();
            let info = |text: String| Message { level: Level::Info, text };
            let mut messages: Vec<Message> =
                found.steps.iter().enumerate().map(|(i, step)| info(format!("{}. {step}", i + 1))).collect();
            messages.push(info(format!("∫ {integrand} d{variable} = {answer}")));
            Outcome { doc: doc.clone(), messages, value: Some(answer) }
        }
    }
}

/// The integrand (definitions inlined) and the variable of `integrate(f, x)` or `integrate(f)`.
fn read_call(doc: &Document, text: &str) -> Result<(Expr, String), String> {
    let usage = || USAGE.to_string();
    let (args, rest) = text.trim().strip_prefix("integrate").and_then(split_tuple).ok_or_else(usage)?;
    if !rest.is_empty() || args.is_empty() || args.len() > 2 {
        return Err("steps shows an antiderivative: steps integrate(f, x), without limits".to_string());
    }
    let integrand = parse_with(args[0], doc.resolved()).map_err(|e| e.to_string())?;
    if let Some(variable) = args.get(1) {
        return Ok((integrand, variable.trim().to_string()));
    }
    let variables = free_vars(&integrand);
    let mut names = variables.iter();
    match (names.next(), names.next()) {
        (Some(only), None) => Ok((integrand.clone(), only.clone())),
        (None, _) | (Some(_), Some(_)) => {
            Err("steps integrate(f) needs f to have one variable: write steps integrate(f, x)".to_string())
        }
    }
}
