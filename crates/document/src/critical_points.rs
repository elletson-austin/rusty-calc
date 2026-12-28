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
    Cause, Coverage, CriticalPoints, CriticalSurface, CriticalVolume, Definitions, Equation, ExactCritical,
    ExactCriticalSpace, Expr, Extremum, MAX_CRITICAL_POINTS, ToldPoints, Verdict, parse_equation_with,
    split_tuple, verdict_word,
};

use crate::actions::{Level, Message, Outcome, fail};
use crate::document::Document;
use crate::format::format_g;
use crate::function_shortcut::function_row;
use crate::held::{told_number, told_word, untold, unvalued, whole};
use crate::plot::MAX_PLOT_COST;
use crate::points_list::{Cell, PointList, exact_row, exact_value, line, words, xyz};
use crate::space_search::{box_words, value_name};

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
    let (x, y) = (doc.window().view[a.index()], doc.window().view[b.index()]);
    let found = match search.find(x, y) {
        Ok(found) => found,
        Err(e) => return fail(doc, e.to_string()),
    };
    let ranges_words = format!(
        "{} ≤ {a} ≤ {}, {} ≤ {b} ≤ {}",
        format_g(x.0, DIGITS),
        format_g(x.1, DIGITS),
        format_g(y.0, DIGITS),
        format_g(y.1, DIGITS)
    );
    let range = format!("{ranges_words}, approximate");
    let told = match search.told(&surface.text, doc.resolved(), &found, x, y) {
        Ok(told) => told,
        Err(e) => return fail(doc, e.to_string()),
    };
    let mut lines = point_lines(&surface, &found, [a.name(), b.name()], told.as_ref());
    let none = found.points.is_empty();
    let mut coverage = found.coverage.clone();
    let mut curve = found.curves.reason(&surface.output.to_string(), none);
    if let Some(told) = &told {
        if !whole(told) && coverage == Coverage::All {
            coverage = Coverage::Some(Cause::ErrorHidesPoint.into());
        }
        curve = curve.map(unvalued);
    }
    // "all" and "no" only where the proof says so; else what was found, and why no more
    let header = match (curve, &coverage) {
        (Some(why), _) if none => format!("can't tell: {why}, in {range}"),
        (Some(why), _) => {
            lines.push(format!("can't tell: {why}"));
            format!("critical points found in {range}:")
        }
        (None, Coverage::All) if none => format!("no critical points in {ranges_words}"),
        (None, Coverage::All) => format!("all the critical points in {range}:"),
        (None, Coverage::Some(why)) if none => format!("no critical points found in {range}: {why}"),
        (None, Coverage::Some(why)) => {
            lines.push(format!("not proven to be all the critical points: {why}"));
            format!("critical points found in {range}:")
        }
    };
    let mut messages = vec![info(header)];
    messages.extend(lines.iter().cloned().map(info));
    Outcome { doc: doc.clone(), messages, value: Some(lines.join("\n")) }
}

/// `critical(f)` of a function of three variables: one line per point, as for a surface but
/// over a box; `name` names the value.
fn in_space(doc: &Document, search: &CriticalVolume, name: &str, text: &str) -> Outcome<Option<String>> {
    let ranges = doc.window().bounds;
    let f = f_of(text, "critical");
    match space_list(search, name, ranges, &f, doc.resolved()) {
        Ok(list) => answered(doc, &list),
        Err(why) => fail(doc, why),
    }
}

/// The critical points of a function of three variables: exact over all of space, else
/// searched in the box `ranges`.
pub(crate) fn space_list(
    search: &CriticalVolume,
    name: &str,
    ranges: [(f64, f64); 3],
    f: &str,
    defs: &Definitions,
) -> Result<PointList, String> {
    let list = |header: String, rows: Vec<Vec<Cell>>| Ok(PointList { header, rows, searched: false });
    match search.exact() {
        Ok(Verdict::Found(exact)) => {
            let found = &exact.value;
            let many = if found.infinite() { ", infinitely many" } else { "" };
            let header = format!("critical points, exact{}{many}:", found.methods.after_exact());
            return list(header, space_rows(found, name));
        }
        Ok(Verdict::None(proof)) => {
            let header = format!("no critical points, exact{}", proof.methods().after_exact());
            return list(header, Vec::new());
        }
        Ok(Verdict::CantTell(_)) | Err(_) => {}
    }
    if search.cost() > MAX_PLOT_COST {
        return Err(format!("critical points: too slow to search, {name} is too long"));
    }
    let found = search.find(ranges).map_err(|e| e.to_string())?;
    let range = format!("{}, approximate", box_words(ranges));
    let none = found.points.is_empty();
    let number = |v: f64| words(format_g(v, DIGITS));
    let row = |at: Vec<Cell>, value: Cell, word: String| {
        vec![
            xyz(),
            Cell::Relation('≈'),
            Cell::Tuple(at),
            words(", "),
            Cell::Name(name.to_string()),
            Cell::Relation('≈'),
            value,
            words(format!(": {word}")),
        ]
    };
    let told = search.told(f, defs, &found).map_err(|e| e.to_string())?;
    let mut rows: Vec<Vec<Cell>> = match &told {
        Some(told) => told
            .points
            .iter()
            .zip(&found.points)
            .map(|(point, p)| match point {
                Ok(point) => row(
                    point.at.iter().map(|&v| words(told_number(v))).collect(),
                    words(told_number(point.value)),
                    told_word(point, verdict_word(&p.verdict)),
                ),
                Err(why) => vec![words(untold(why))],
            })
            .collect(),
        None => found
            .points
            .iter()
            .map(|p| row(p.at.map(number).to_vec(), number(p.value), verdict_word(&p.verdict).to_string()))
            .collect(),
    };
    rows.dedup();
    let mut curve = found.shapes.reason(name, none);
    if told.is_some() {
        curve = curve.map(unvalued);
    }
    let header = match curve {
        Some(why) if none => format!("can't tell: {why}, in {range}"),
        None if none => format!("no critical points found in {range}"),
        Some(why) => {
            rows.push(vec![words(format!("can't tell: {why}"))]);
            format!("critical points found in {range}:")
        }
        None => format!("critical points found in {range}:"),
    };
    if found.truncated {
        rows.push(vec![words(format!(
            "more than {MAX_CRITICAL_POINTS} found: these are the first {MAX_CRITICAL_POINTS}"
        ))]);
    }
    Ok(PointList { header, rows, searched: true })
}

/// One row per exact point in space, as `exact_lines`.
fn space_rows(found: &ExactCriticalSpace, name: &str) -> Vec<Vec<Cell>> {
    found
        .points
        .iter()
        .map(|p| {
            let outcomes =
                p.outcomes.iter().map(|o| outcome_cells(name, &o.value, &o.verdict, &p.indices)).collect();
            exact_row(&["x", "y", "z"], &p.at, &p.indices, outcomes)
        })
        .collect()
}

/// The value at a point and what the point is: `z = -1: min`.
fn outcome_cells(name: &str, value: &Expr, verdict: &Verdict<Extremum>, indices: &[String]) -> Vec<Cell> {
    let mut cells = exact_value(name, value, indices);
    cells.push(words(format!(": {}", verdict_word(verdict))));
    cells
}

/// f of the call `text`, `critical(f)` or `extrema(f, g = c)`.
pub(crate) fn f_of(text: &str, call: &str) -> String {
    let args = text.trim().strip_prefix(call).and_then(split_tuple);
    args.and_then(|(args, _)| args.first().map(|f| f.trim().to_string())).unwrap_or_default()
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

/// One line per exact point: `(x, y) = (1, 1), z = -1: min`, a long one with its decimals
/// (`≈ (…)`). A family says its whole numbers in braces and lists each (height, verdict) its
/// indices give: `(x, y) = (pi/2 + pi*m, pi/2 + pi*k) {m, k in Z}, z = 1: max, or z = -1: min`.
fn exact_lines(surface: &Equation, found: &ExactCritical, names: [&str; 2]) -> Vec<String> {
    let name = surface.output.to_string();
    let rows = found.points.iter().map(|p| {
        let outcomes =
            p.outcomes.iter().map(|o| outcome_cells(&name, &o.value, &o.verdict, &p.indices)).collect();
        exact_row(&names, &p.at, &p.indices, outcomes)
    });
    rows.map(|row| line(&row)).collect()
}

/// One line per point: `(x, y) ≈ (0, 0), f ≈ 1: max`, then a line saying so if more were
/// found than are kept. `names` are the surface's inputs; its output names the height.
fn point_lines(
    surface: &Equation,
    found: &CriticalPoints,
    names: [&str; 2],
    told: Option<&ToldPoints>,
) -> Vec<String> {
    let number = |v: f64| format_g(v, DIGITS);
    let line = |at: [String; 2], value: String, word: String| {
        let [a, b] = at;
        format!("({}, {}) ≈ ({a}, {b}), {} ≈ {value}: {word}", names[0], names[1], surface.output)
    };
    let mut lines: Vec<String> = match told {
        Some(told) => told
            .points
            .iter()
            .zip(&found.points)
            .map(|(point, p)| match point {
                Ok(point) => line(
                    [told_number(point.at[0]), told_number(point.at[1])],
                    told_number(point.value),
                    told_word(point, verdict_word(&p.verdict)),
                ),
                Err(why) => untold(why),
            })
            .collect(),
        None => found
            .points
            .iter()
            .map(|p| {
                let at = [number(p.at[0]), number(p.at[1])];
                line(at, number(p.value), verdict_word(&p.verdict).to_string())
            })
            .collect(),
    };
    lines.dedup();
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
    Ok(found.map(|search| (search, value_name(text, doc.resolved()))))
}

/// A list as the command bar prints it: its header, then a line per point.
pub(crate) fn answered(doc: &Document, list: &PointList) -> Outcome<Option<String>> {
    let info = |text: String| Message { level: Level::Info, text };
    let lines = list.lines();
    let mut messages = vec![info(list.header.clone())];
    messages.extend(lines.iter().cloned().map(info));
    Outcome { doc: doc.clone(), messages, value: Some(lines.join("\n")) }
}
