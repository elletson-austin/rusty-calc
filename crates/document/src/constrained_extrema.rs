//! `extrema(f, g = c)`, and the check behind the `extrema on` line (docs/design/
//! constrained-extrema.md, front S). Pure actions like the others.
//!
//! `extrema(f, g = c)` prints one line per point of the constraint curve g = c in the view
//! where f has a constrained maximum or minimum (Lagrange: ∇f = λ∇g), `(x, y) ≈ (1, 1),
//! z ≈ 2, λ ≈ 0.5: max`, after a line that says the range and that the answer is
//! approximate (or, when the equations can be solved exactly, `(x, y) = (√2/2, √2/2), z = √2,
//! λ = √2/2: max` over the whole plane). Points where g's gradient is 0 are listed apart. Nothing in the document
//! changes.
//!
//! With f or the constraint in x, y and z it is answered over all of space or the view's box:
//! `(x, y, z) = (…), f = 1, λ = 0.5: max`. No `extrema on` line draws these.

use mathcore::{
    ConstrainedExtrema, ConstrainedKind, ConstrainedSurface, ConstrainedVolume, CurveShape, Definitions,
    Equation, ExactConstrained, ExactConstrainedOutcome, ExactConstrainedSpace, MAX_CONSTRAINED_POINTS, Told,
    ToldPoints, Verdict, constrained_word, curve_of_extrema, parse_equation_with, split_tuple,
};

use crate::actions::{Level, Message, Outcome, fail};
use crate::critical_points::{answered, f_of};
use crate::document::Document;
use crate::format::format_g;
use crate::function_shortcut::function_row;
use crate::held::{told_number, told_word, untold, unvalued};
use crate::plot::MAX_PLOT_COST;
use crate::points_list::{Cell, PointList, exact_row, exact_value, line, words, xyz};
use crate::space_search::{box_words, kind_words, value_name};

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
    match read_volume(doc, text) {
        Ok(Some((search, name))) => return in_space(doc, &search, &name, text),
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
    let (x, y) = (doc.window().view[a.index()], doc.window().view[b.index()]);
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
    let told = match search.told(&surface.text, doc.resolved(), &found, x, y) {
        Ok(told) => told,
        Err(e) => return fail(doc, e.to_string()),
    };
    let mut lines = point_lines(&surface, &found, [a.name(), b.name()], told.as_ref());
    let none = found.points.is_empty() && found.singular.is_empty();
    let mut curve = (!found.curves.is_empty())
        .then(|| curve_of_extrema(&surface.output.to_string(), &found.curves, CurveShape::Curve, none));
    if told.is_some() {
        curve = curve.map(unvalued);
    }
    let header = match &curve {
        Some(why) if none => format!("can't tell: {why}, on {} in {range}", search.constraint),
        None if none => format!("no extrema found on {} in {range}", search.constraint),
        None | Some(_) => format!("extrema on {} found in {range}:", search.constraint),
    };
    if let Some(why) = curve.filter(|_| !none) {
        lines.push(format!("can't tell: {why}"));
    }
    let mut messages = vec![info(header)];
    messages.extend(lines.iter().cloned().map(info));
    Outcome { doc: doc.clone(), messages, value: Some(lines.join("\n")) }
}

/// `extrema(f, g = c)` in three variables: one line per point, as for a surface but over a
/// box; `name` names f's value.
fn in_space(doc: &Document, search: &ConstrainedVolume, name: &str, text: &str) -> Outcome<Option<String>> {
    let ranges = doc.window().bounds;
    let f = f_of(text, "extrema");
    match space_list(search, name, ranges, &f, doc.resolved()) {
        Ok(list) => answered(doc, &list),
        Err(why) => fail(doc, why),
    }
}

/// The constrained extrema in x, y and z: exact over all of space, else searched in the box
/// `ranges`.
pub(crate) fn space_list(
    search: &ConstrainedVolume,
    name: &str,
    ranges: [(f64, f64); 3],
    f: &str,
    defs: &Definitions,
) -> Result<PointList, String> {
    let list = |header: String, rows: Vec<Vec<Cell>>| Ok(PointList { header, rows, searched: false });
    let on = &search.constraint;
    match search.exact() {
        Ok(Verdict::Found(exact)) => {
            let found = &exact.value;
            let many = if found.infinite() { ", infinitely many" } else { "" };
            let header = format!("extrema on {on}, exact{}{many}:", found.methods.after_exact());
            return list(header, space_rows(found, name));
        }
        Ok(Verdict::None(proof)) => {
            let header = format!("no extrema on {on}, exact{}", proof.methods().after_exact());
            return list(header, Vec::new());
        }
        Ok(Verdict::CantTell(_)) | Err(_) => {}
    }
    if search.cost() > MAX_PLOT_COST {
        return Err(format!("extrema on {on}: too slow to search, {name} and g are too long"));
    }
    let found = search.find(ranges).map_err(|e| e.to_string())?;
    let range = format!("{}, approximate", box_words(ranges));
    let none = found.points.is_empty() && found.singular.is_empty();
    let told = search.told(f, defs, &found).map_err(|e| e.to_string())?;
    let mut curve = (!found.curves.is_empty())
        .then(|| curve_of_extrema(name, &found.curves, CurveShape::CurveOrSurface, none));
    if told.is_some() {
        curve = curve.map(unvalued);
    }
    let header = if let Some(why) = curve.as_ref().filter(|_| none) {
        format!("can't tell: {why}, on {on} in {range}")
    } else if none {
        format!("no extrema found on {on} in {range}")
    } else {
        format!("extrema on {on} found in {range}:")
    };
    let number = |v: f64| words(format_g(v, DIGITS));
    let at = |p: Vec<Cell>| vec![xyz(), Cell::Relation('≈'), Cell::Tuple(p)];
    let value = |v: Cell| [words(", "), Cell::Name(name.to_string()), Cell::Relation('≈'), v];
    let regular = |p: Vec<Cell>, v: Cell, lambda: Cell, word: String| {
        let mut row = at(p);
        row.extend(value(v));
        row.extend([words(", λ"), Cell::Relation('≈'), lambda]);
        row.push(words(format!(": {word}")));
        row
    };
    let singular = |p: Vec<Cell>, v: Cell| {
        let mut row = at(p);
        row.extend(value(v));
        row.push(words(format!(": {SINGULAR}")));
        row
    };
    let told_at = |p: &Told| p.at.iter().map(|&v| words(told_number(v))).collect::<Vec<_>>();
    let mut rows: Vec<Vec<Cell>> = match &told {
        Some(told) => {
            let points = told.points.iter().zip(&found.points).map(|(point, p)| match point {
                Ok(point) => regular(
                    told_at(point),
                    words(told_number(point.value)),
                    words(told_number(point.lambda)),
                    told_word(point, constrained_word(&p.verdict)),
                ),
                Err(why) => vec![words(untold(why))],
            });
            let flat = told.singular.iter().map(|point| match point {
                Ok(point) => singular(told_at(point), words(told_number(point.value))),
                Err(why) => vec![words(untold(why))],
            });
            points.chain(flat).collect()
        }
        None => {
            let points = found.points.iter().map(|p| {
                let word = constrained_word(&p.verdict).to_string();
                regular(p.at.map(number).to_vec(), number(p.value), number(p.lambda), word)
            });
            let flat = found.singular.iter().map(|&(p, v)| singular(p.map(number).to_vec(), number(v)));
            points.chain(flat).collect()
        }
    };
    rows.dedup();
    if let Some(why) = curve.filter(|_| !none) {
        rows.push(vec![words(format!("can't tell: {why}"))]);
    }
    if found.truncated {
        rows.push(vec![words(format!(
            "more than {MAX_CONSTRAINED_POINTS} found: these are the first {MAX_CONSTRAINED_POINTS}"
        ))]);
    }
    Ok(PointList { header, rows, searched: true })
}

/// What a singular point of the constraint is said to be.
const SINGULAR: &str = "singular point of the constraint (its gradient is 0)";

/// One row per exact point in space, as `exact_lines`.
fn space_rows(found: &ExactConstrainedSpace, name: &str) -> Vec<Vec<Cell>> {
    found
        .points
        .iter()
        .map(|p| {
            let outcomes = p.outcomes.iter().map(|o| outcome_cells(name, o, &p.indices)).collect();
            exact_row(&["x", "y", "z"], &p.at, &p.indices, outcomes)
        })
        .collect()
}

/// f's value at an exact point and what the point is: `z = 2, λ = 0.5: max`.
fn outcome_cells(name: &str, o: &ExactConstrainedOutcome, indices: &[String]) -> Vec<Cell> {
    let mut cells = exact_value(name, &o.value, indices);
    if let ConstrainedKind::Regular { lambda, .. } = &o.kind {
        cells.push(words(", "));
        cells.extend(exact_value("λ", lambda, indices));
    }
    cells.push(words(kind_words(&o.kind)));
    cells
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

/// One line per exact point: `(x, y) = (1, 1), z = 2, λ = 0.5: max`, a long one with its
/// decimals (`≈ (…)`); a singular point of the constraint says so; a family says its whole
/// numbers in braces and lists each outcome its indices give.
fn exact_lines(surface: &Equation, found: &ExactConstrained, names: [&str; 2]) -> Vec<String> {
    let name = surface.output.to_string();
    let rows = found.points.iter().map(|p| {
        let outcomes = p.outcomes.iter().map(|o| outcome_cells(&name, o, &p.indices)).collect();
        exact_row(&names, &p.at, &p.indices, outcomes)
    });
    rows.map(|row| line(&row)).collect()
}

/// One line per point: `(x, y) ≈ (1, 1), z ≈ 2, λ ≈ 0.5: max`; then the singular points of
/// the constraint, then a line saying so if more were found than are kept.
fn point_lines(
    surface: &Equation,
    found: &ConstrainedExtrema,
    names: [&str; 2],
    told: Option<&ToldPoints>,
) -> Vec<String> {
    let number = |v: f64| format_g(v, DIGITS);
    let at = |a: String, b: String| format!("({}, {}) ≈ ({a}, {b})", names[0], names[1]);
    let plain_at = |p: [f64; 2]| at(number(p[0]), number(p[1]));
    let told_at = |p: &Told| at(told_number(p.at[0]), told_number(p.at[1]));
    let regular = |at: String, value: String, lambda: String, word: String| {
        format!("{at}, {} ≈ {value}, λ ≈ {lambda}: {word}", surface.output)
    };
    let singular = |at: String, value: String| format!("{at}, {} ≈ {value}: {SINGULAR}", surface.output);
    let mut lines: Vec<String> = match told {
        Some(told) => {
            let points = told.points.iter().zip(&found.points).map(|(point, p)| match point {
                Ok(point) => regular(
                    told_at(point),
                    told_number(point.value),
                    told_number(point.lambda),
                    told_word(point, constrained_word(&p.verdict)),
                ),
                Err(why) => untold(why),
            });
            let flat = told.singular.iter().map(|point| match point {
                Ok(point) => singular(told_at(point), told_number(point.value)),
                Err(why) => untold(why),
            });
            points.chain(flat).collect()
        }
        None => {
            let points = found.points.iter().map(|p| {
                let word = constrained_word(&p.verdict).to_string();
                regular(plain_at(p.at), number(p.value), number(p.lambda), word)
            });
            let flat = found.singular.iter().map(|p| singular(plain_at(p.at), number(p.value)));
            points.chain(flat).collect()
        }
    };
    lines.dedup();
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

/// `extrema(f, g = c)` where it is in three variables, and what to call f's value.
fn read_volume(doc: &Document, text: &str) -> Result<Option<(ConstrainedVolume, String)>, String> {
    let Some((args, rest)) = text.trim().strip_prefix("extrema").and_then(split_tuple) else {
        return Ok(None);
    };
    if !rest.is_empty() || args.len() != 2 {
        return Ok(None);
    }
    let name = args[0].trim();
    let found = ConstrainedVolume::read(name, args[1], doc.resolved()).map_err(|e| e.to_string())?;
    Ok(found.map(|search| (search, value_name(name, doc.resolved()))))
}
