//! `extrema(f, g = c)`, and the check behind the `extrema on` line (docs/design/
//! constrained-extrema.md, front S). Pure actions like the others.
//!
//! `extrema(f, g = c)` prints one line per point of the constraint curve g = c in the view
//! where f has a constrained maximum or minimum (Lagrange: ∇f = λ∇g), `(x, y) ≈ (1, 1),
//! z ≈ 2, λ ≈ 0.5: max`, after a line that says the range and that the answer is
//! approximate (or, when the equations can be solved exactly, `(x, y) = (√2/2, √2/2), z = √2,
//! λ = √2/2: max` over the whole plane). Points where g's gradient is 0 are listed apart. Nothing in the document
//! changes.

use mathcore::{
    ConstrainedExtrema, ConstrainedKind, ConstrainedSurface, Equation, ExactConstrained,
    MAX_CONSTRAINED_POINTS, Verdict, constrained_word, parse_equation_with, split_tuple,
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
    // exact first, over the whole plane: found, or none (proven); when the exact method
    // can't tell, the numeric search
    let info = |text: String| Message { level: Level::Info, text };
    match search.exact() {
        Ok(Verdict::Found(exact)) => {
            let lines = exact_lines(&surface, &exact.value, [a.name(), b.name()]);
            let mut messages = vec![info(exact_header(&exact.value, &search.constraint))];
            messages.extend(lines.iter().cloned().map(info));
            return Outcome { doc: doc.clone(), messages, value: Some(lines.join("\n")) };
        }
        Ok(Verdict::None(proof)) => {
            let how = proof.methods().after_exact();
            let messages = vec![info(format!("no extrema on {}, exact{how}", search.constraint))];
            return Outcome { doc: doc.clone(), messages, value: Some(String::new()) };
        }
        Ok(Verdict::CantTell(_)) | Err(_) => {}
    }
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
    let mut messages = vec![info(header)];
    messages.extend(lines.iter().cloned().map(info));
    Outcome { doc: doc.clone(), messages, value: Some(lines.join("\n")) }
}

/// The line before an exact answer, saying how it was found: `extrema on x^2 + y^2 = 1,
/// exact (isolation):`, `…, exact (resultants), infinitely many:`.
fn exact_header(found: &ExactConstrained, constraint: &str) -> String {
    let how = found.methods.after_exact();
    if found.infinite() {
        format!("extrema on {constraint}, exact{how}, infinitely many:")
    } else {
        format!("extrema on {constraint}, exact{how}:")
    }
}

/// One line per exact point: `(x, y) = (1, 1), z = 2, λ = 0.5: max`; a singular point of the
/// constraint says so; a family says its whole numbers in braces and lists each outcome its
/// indices give.
fn exact_lines(surface: &Equation, found: &ExactConstrained, names: [&str; 2]) -> Vec<String> {
    found
        .points
        .iter()
        .map(|p| {
            let family = if p.indices.is_empty() {
                String::new()
            } else {
                format!(" {{{} in Z}}", p.indices.join(", "))
            };
            let outcomes: Vec<String> = p
                .outcomes
                .iter()
                .map(|o| match &o.kind {
                    ConstrainedKind::Regular { lambda, verdict } => {
                        format!(
                            "{} = {}, λ = {lambda}: {}",
                            surface.output,
                            o.value,
                            constrained_word(verdict)
                        )
                    }
                    ConstrainedKind::Singular => format!(
                        "{} = {}: singular point of the constraint (its gradient is 0)",
                        surface.output, o.value
                    ),
                })
                .collect();
            format!(
                "({}, {}) = ({}, {}){family}, {}",
                names[0],
                names[1],
                p.at[0],
                p.at[1],
                outcomes.join(", or ")
            )
        })
        .collect()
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
                constrained_word(&p.verdict)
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
