//! `critical(f)`, and the check behind the `critical points` line (docs/design/
//! critical-points.md, front S). Pure actions like the others; this file exists because
//! `actions.rs` is at its length cap.
//!
//! `critical(f)` prints one line per critical point of the surface `f`: exactly when ∇f = 0
//! can be solved (`critical points, exact (isolation):` then `(x, y) = (1, 1), z = -1:
//! min`, over the whole plane), else over the view's ranges, `(x, y) ≈ (0, 0), z ≈ 1: max`,
//! after a line that says the range and that the answer is approximate. Nothing in the
//! document changes.
//!
//! A function of three variables (`f(x, y, z)`, or an expression in x, y and z) is answered
//! the same way, over all of space or the view's box: `(x, y, z) = (1, 1, 1), f = 1: saddle`.
//! There is nothing to draw it under, so there is no `critical points` line for it.

use mathcore::{
    Axis, CriticalPoints, CriticalSurface, CriticalVolume, Equation, ExactCritical, ExactCriticalSpace,
    MAX_CRITICAL_POINTS, Verdict, parse_equation_with, split_tuple, verdict_word,
};

use crate::actions::{Level, Message, Outcome, fail};
use crate::document::Document;
use crate::format::format_g;
use crate::function_shortcut::function_row;
use crate::plot::MAX_PLOT_COST;

const USAGE: &str = "Usage: critical(f), where f is a surface z = f(x, y) or the name of f(x, y)";
/// Significant digits in a printed coordinate or height.
const DIGITS: usize = 6;

/// Refuses a surface whose critical-point search would be too slow to run on every change
/// of the view (`Plot::new`'s check for `PlotKind::Critical`), or whose partials can't be
/// worked out.
pub(crate) fn check_search(surface: &Equation) -> mathcore::Result<()> {
    let search = CriticalSurface::new(surface)?;
    if search.cost() > MAX_PLOT_COST {
        return Err(mathcore::MathError::new(format!(
            "'{}' is too slow to search for critical points: about {:.0} million evaluations (the limit is {:.0} million)",
            surface.text,
            search.cost() / 1e6,
            MAX_PLOT_COST / 1e6
        )));
    }
    Ok(())
}

/// `text` is the whole call, `critical(f)`. One info message for the range, then one per
/// point; the value is those lines joined, for tests and scripts.
#[must_use]
pub fn critical(doc: &Document, text: &str) -> Outcome<Option<String>> {
    match read_volume(doc, text) {
        Ok(Some((search, name))) => return in_space(doc, &search, &name),
        Ok(None) => {}
        Err(why) => return fail(doc, why),
    }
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
            let mut messages = vec![info(exact_header(&exact.value))];
            messages.extend(lines.iter().cloned().map(info));
            return Outcome { doc: doc.clone(), messages, value: Some(lines.join("\n")) };
        }
        Ok(Verdict::None(proof)) => {
            let messages = vec![info(format!("no critical points, exact{}", proof.methods().after_exact()))];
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
    let header = if found.points.is_empty() {
        format!("no critical points found in {range}")
    } else {
        format!("critical points in {range}:")
    };
    let mut messages = vec![info(header)];
    messages.extend(lines.iter().cloned().map(info));
    Outcome { doc: doc.clone(), messages, value: Some(lines.join("\n")) }
}

/// `critical(f)` of a function of three variables: one line per point, as for a surface but
/// over a box; `name` names the value.
fn in_space(doc: &Document, search: &CriticalVolume, name: &str) -> Outcome<Option<String>> {
    let info = |text: String| Message { level: Level::Info, text };
    let answered = |header: String, lines: Vec<String>| {
        let mut messages = vec![info(header)];
        messages.extend(lines.iter().cloned().map(info));
        Outcome { doc: doc.clone(), messages, value: Some(lines.join("\n")) }
    };
    match search.exact() {
        Ok(Verdict::Found(exact)) => {
            let found = &exact.value;
            let many = if found.infinite() { ", infinitely many" } else { "" };
            let header = format!("critical points, exact{}{many}:", found.methods.after_exact());
            return answered(header, space_lines(found, name));
        }
        Ok(Verdict::None(proof)) => {
            let header = format!("no critical points, exact{}", proof.methods().after_exact());
            return answered(header, Vec::new());
        }
        Ok(Verdict::CantTell(_)) | Err(_) => {}
    }
    if search.cost() > MAX_PLOT_COST {
        return fail(doc, format!("critical points: too slow to search, {name} is too long"));
    }
    let ranges = Axis::ALL.map(|a| doc.view().range_in(a));
    let found = match search.find(ranges) {
        Ok(found) => found,
        Err(e) => return fail(doc, e.to_string()),
    };
    let range: Vec<String> = Axis::ALL
        .iter()
        .zip(ranges)
        .map(|(a, (lo, hi))| format!("{} ≤ {a} ≤ {}", format_g(lo, DIGITS), format_g(hi, DIGITS)))
        .collect();
    let range = format!("{}, approximate", range.join(", "));
    let header = if found.points.is_empty() {
        format!("no critical points found in {range}")
    } else {
        format!("critical points in {range}:")
    };
    let number = |v: f64| format_g(v, DIGITS);
    let mut lines: Vec<String> = found
        .points
        .iter()
        .map(|p| {
            let [x, y, z] = p.at.map(number);
            format!("(x, y, z) ≈ ({x}, {y}, {z}), {name} ≈ {}: {}", number(p.value), verdict_word(&p.verdict))
        })
        .collect();
    if found.truncated {
        lines.push(format!(
            "more than {MAX_CRITICAL_POINTS} found: these are the first {MAX_CRITICAL_POINTS}"
        ));
    }
    answered(header, lines)
}

/// One line per exact point in space, as `exact_lines`.
fn space_lines(found: &ExactCriticalSpace, name: &str) -> Vec<String> {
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
                .map(|o| format!("{name} = {}: {}", o.value, verdict_word(&o.verdict)))
                .collect();
            let [x, y, z] = &p.at;
            format!("(x, y, z) = ({x}, {y}, {z}){family}, {}", outcomes.join(", or "))
        })
        .collect()
}

/// The line before an exact answer, saying how it was found: `critical points, exact
/// (isolation):`, `critical points, exact (resultants), infinitely many:`.
fn exact_header(found: &ExactCritical) -> String {
    let how = found.methods.after_exact();
    if found.infinite() {
        format!("critical points, exact{how}, infinitely many:")
    } else {
        format!("critical points, exact{how}:")
    }
}

/// One line per exact point: `(x, y) = (1, 1), z = -1: min`. A family says its whole numbers
/// in braces and lists each (height, verdict) its indices give:
/// `(x, y) = (pi/2 + pi*m, pi/2 + pi*k) {m, k in Z}, z = 1: max, or z = -1: min`.
fn exact_lines(surface: &Equation, found: &ExactCritical, names: [&str; 2]) -> Vec<String> {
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
                .map(|o| format!("{} = {}: {}", surface.output, o.value, verdict_word(&o.verdict)))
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

/// One line per point: `(x, y) ≈ (0, 0), f ≈ 1: max`, then a line saying so if more were
/// found than are kept. `names` are the surface's inputs; its output names the height.
fn point_lines(surface: &Equation, found: &CriticalPoints, names: [&str; 2]) -> Vec<String> {
    let number = |v: f64| format_g(v, DIGITS);
    let mut lines: Vec<String> = found
        .points
        .iter()
        .map(|p| {
            format!(
                "({}, {}) ≈ ({}, {}), {} ≈ {}: {}",
                names[0],
                names[1],
                number(p.at[0]),
                number(p.at[1]),
                surface.output,
                number(p.value),
                verdict_word(&p.verdict)
            )
        })
        .collect();
    if found.truncated {
        lines.push(format!(
            "more than {MAX_CRITICAL_POINTS} found: these are the first {MAX_CRITICAL_POINTS}"
        ));
    }
    lines
}

/// The surface of `critical(f)` and its search.
fn read_call(doc: &Document, text: &str) -> Result<(Equation, CriticalSurface), String> {
    let (args, rest) =
        text.trim().strip_prefix("critical").and_then(split_tuple).ok_or_else(|| USAGE.to_string())?;
    if !rest.is_empty() || args.len() != 1 || args[0].trim().is_empty() {
        return Err(USAGE.to_string());
    }
    let row = function_row(doc, args[0])?;
    let surface = parse_equation_with(&row, doc.resolved()).map_err(|e| e.to_string())?;
    let search = CriticalSurface::new(&surface).map_err(|e| e.to_string())?;
    Ok((surface, search))
}

/// `critical(f)`'s f where it has three variables, and what to call its value.
fn read_volume(doc: &Document, text: &str) -> Result<Option<(CriticalVolume, String)>, String> {
    let Some((args, rest)) = text.trim().strip_prefix("critical").and_then(split_tuple) else {
        return Ok(None);
    };
    if !rest.is_empty() || args.len() != 1 {
        return Ok(None);
    }
    let text = args[0].trim();
    let found = CriticalVolume::read(text, doc.resolved()).map_err(|e| e.to_string())?;
    let named = doc.resolved().order().iter().any(|defined| defined == text);
    Ok(found.map(|search| (search, if named { text.to_string() } else { "f".to_string() })))
}
