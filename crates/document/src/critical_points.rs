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
    CriticalPoints, CriticalSurface, CriticalVolume, Equation, ExactCritical, ExactCriticalSpace,
    MAX_CRITICAL_POINTS, Verdict, parse_equation_with, split_tuple, verdict_word,
};

use crate::actions::{Level, Message, Outcome, fail};
use crate::document::Document;
use crate::format::format_g;
use crate::function_shortcut::function_row;
use crate::plot::MAX_PLOT_COST;
use crate::points_list::{Cell, PointList, words, xyz};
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
    let mut lines = point_lines(&surface, &found, [a.name(), b.name()]);
    let none = found.points.is_empty();
    let header = match found.curves.reason(&surface.output.to_string(), none) {
        Some(why) if none => format!("can't tell: {}, in {range}", why.detail),
        None if none => format!("no critical points found in {range}"),
        Some(why) => {
            lines.push(format!("can't tell: {}", why.detail));
            format!("critical points found in {range}:")
        }
        None => format!("critical points found in {range}:"),
    };
    let mut messages = vec![info(header)];
    messages.extend(lines.iter().cloned().map(info));
    Outcome { doc: doc.clone(), messages, value: Some(lines.join("\n")) }
}

/// `critical(f)` of a function of three variables: one line per point, as for a surface but
/// over a box; `name` names the value.
fn in_space(doc: &Document, search: &CriticalVolume, name: &str) -> Outcome<Option<String>> {
    let ranges = doc.window().bounds;
    match space_list(search, name, ranges) {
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
    let mut rows: Vec<Vec<Cell>> = found
        .points
        .iter()
        .map(|p| {
            vec![
                xyz(),
                Cell::Relation('≈'),
                Cell::Tuple(p.at.map(number).to_vec()),
                words(", "),
                Cell::Name(name.to_string()),
                Cell::Relation('≈'),
                number(p.value),
                words(format!(": {}", verdict_word(&p.verdict))),
            ]
        })
        .collect();
    let header = match found.shapes.reason(name, none) {
        Some(why) if none => format!("can't tell: {}, in {range}", why.detail),
        None if none => format!("no critical points found in {range}"),
        Some(why) => {
            rows.push(vec![words(format!("can't tell: {}", why.detail))]);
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
            let at = p.at.iter().cloned().map(Cell::Formula).collect();
            let mut row = vec![xyz(), Cell::Relation('='), Cell::Tuple(at)];
            if !p.indices.is_empty() {
                row.push(Cell::Family(p.indices.clone()));
            }
            for (i, o) in p.outcomes.iter().enumerate() {
                row.extend([
                    words(if i == 0 { ", " } else { ", or " }),
                    Cell::Name(name.to_string()),
                    Cell::Relation('='),
                    Cell::Formula(o.value.clone()),
                    words(format!(": {}", verdict_word(&o.verdict))),
                ]);
            }
            row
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
