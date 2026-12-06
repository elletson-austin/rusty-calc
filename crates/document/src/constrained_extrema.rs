//! `extrema(f, g = c)`, and the check behind the `extrema on` line (docs/design/
//! constrained-extrema.md, front S). Pure actions like the others.
//!
//! `extrema(f, g = c)` prints one line per point of the constraint curve g = c in the view
//! where f has a constrained maximum or minimum (Lagrange: ∇f = λ∇g), `(x, y) ≈ (1, 1),
//! z ≈ 2, λ ≈ 0.5: max`, after a line that says the range and that the answer is
//! approximate. Points where g's gradient is 0 are listed apart. Nothing in the document
//! changes.

use mathcore::{
    ConstrainedExtrema, ConstrainedSurface, Equation, MAX_CONSTRAINED_POINTS, constrained_word,
    parse_equation_with, split_tuple,
};

use crate::actions::{Level, Message, Outcome, fail};
use crate::document::Document;
use crate::format::format_g;
use crate::function_shortcut::function_row;
use crate::plot::MAX_PLOT_COST;

const USAGE: &str = "Usage: extrema(f, g = c), where f is a surface z = f(x, y) or the name of f(x, y), and g = c a constraint like x^2 + y^2 = 1";
/// Significant digits in a printed coordinate, height or multiplier.
const DIGITS: usize = 6;

/// Refuses a search that would be too slow to run on every change of the view
/// (`Plot::extrema`'s check).
pub(crate) fn check_cost(search: &ConstrainedSurface) -> mathcore::Result<()> {
    if search.cost() > MAX_PLOT_COST {
        return Err(mathcore::MathError::new(format!(
            "'{}' on {} is too slow to search for extrema: about {:.0} million evaluations (the limit is {:.0} million)",
            search.surface.text,
            search.constraint,
            search.cost() / 1e6,
            MAX_PLOT_COST / 1e6
        )));
    }
    Ok(())
}

/// `text` is the whole call, `extrema(f, g = c)`. One info message for the range, then one
/// per point; the value is those lines joined, for tests and scripts.
#[must_use]
pub fn extrema(doc: &Document, text: &str) -> Outcome<Option<String>> {
    let (surface, search) = match read_call(doc, text) {
        Ok(read) => read,
        Err(why) => return fail(doc, why),
    };
    let [a, b] = search.inputs;
    let (x, y) = (doc.view().range_in(a), doc.view().range_in(b));
    let found = match search.find(x, y) {
        Ok(found) => found,
        Err(e) => return fail(doc, e.to_string()),
    };
    let range = format!(
        "{} ≤ {a} ≤ {}, {} ≤ {b} ≤ {}, approximate",
        format_g(x.0, DIGITS),
        format_g(x.1, DIGITS),
        format_g(y.0, DIGITS),
        format_g(y.1, DIGITS)
    );
    let lines = point_lines(&surface, &found, [a.name(), b.name()]);
    let header = if found.points.is_empty() && found.singular.is_empty() {
        format!("no extrema found on {} in {range}", search.constraint)
    } else {
        format!("extrema on {} in {range}:", search.constraint)
    };
    let info = |text: String| Message { level: Level::Info, text };
    let mut messages = vec![info(header)];
    messages.extend(lines.iter().cloned().map(info));
    Outcome { doc: doc.clone(), messages, value: Some(lines.join("\n")) }
}

/// One line per point: `(x, y) ≈ (1, 1), z ≈ 2, λ ≈ 0.5: max`; then the singular points of
/// the constraint, then a line saying so if more were found than are kept.
fn point_lines(surface: &Equation, found: &ConstrainedExtrema, names: [&str; 2]) -> Vec<String> {
    let number = |v: f64| format_g(v, DIGITS);
    let at = |p: [f64; 2]| format!("({}, {}) ≈ ({}, {})", names[0], names[1], number(p[0]), number(p[1]));
    let mut lines: Vec<String> = found
        .points
        .iter()
        .map(|p| {
            format!(
                "{}, {} ≈ {}, λ ≈ {}: {}",
                at(p.at),
                surface.output,
                number(p.value),
                number(p.lambda),
                constrained_word(p.verdict)
            )
        })
        .collect();
    lines.extend(found.singular.iter().map(|p| {
        format!(
            "{}, {} ≈ {}: singular point of the constraint (its gradient is 0)",
            at(p.at),
            surface.output,
            number(p.value)
        )
    }));
    if found.truncated {
        lines.push(format!(
            "more than {MAX_CONSTRAINED_POINTS} found: these are the first {MAX_CONSTRAINED_POINTS}"
        ));
    }
    lines
}

/// The surface of `extrema(f, g = c)` and its search.
fn read_call(doc: &Document, text: &str) -> Result<(Equation, ConstrainedSurface), String> {
    let (args, rest) =
        text.trim().strip_prefix("extrema").and_then(split_tuple).ok_or_else(|| USAGE.to_string())?;
    if !rest.is_empty() || args.len() != 2 || args.iter().any(|a| a.trim().is_empty()) {
        return Err(USAGE.to_string());
    }
    let row = function_row(doc, args[0])?;
    let surface = parse_equation_with(&row, doc.resolved()).map_err(|e| e.to_string())?;
    let search = ConstrainedSurface::new(&surface, args[1], doc.resolved()).map_err(|e| e.to_string())?;
    Ok((surface, search))
}
