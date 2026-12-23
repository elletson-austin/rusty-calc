//! `equilibria(F)`, the check behind the `equilibria` line, and what the line lists in the
//! display column (docs/design/equilibria.md). Pure, like the actions.
//!
//! `equilibria(x' = y, y' = -x)` prints one line per equilibrium: exactly when F = 0 can be
//! solved (`equilibria, exact (isolation):` then `(x, y) = (0, 0): linear center: can't tell
//! (…); λ = -i, i`), else over the view's x and y ranges, approximate and "found" (a
//! search never says it has them all). Nothing in the document changes.

use mathcore::{
    Axis, Eigen, Equilibria, EquilibriumKind, ExactEquilibria, FoundEquilibria, Verdict, split_tuple,
    system_of,
};

use crate::actions::{Level, Message, Outcome, fail};
use crate::display::EquilibriaList;
use crate::document::Document;
use crate::format::format_g;
use crate::plot::MAX_PLOT_COST;

const USAGE: &str =
    "Usage: equilibria(F), where F is a system of two variables (x' = y, y' = -x) or a named field";
/// Significant digits in a printed coordinate or eigenvalue.
const DIGITS: usize = 6;

/// Refuses a system whose numeric search would be too slow to run on every change of the view.
pub(crate) fn check_search(equilibria: &Equilibria) -> mathcore::Result<()> {
    if equilibria.cost() > MAX_PLOT_COST {
        return Err(mathcore::MathError::new(format!(
            "'{}' is too slow to search for equilibria: about {:.0} million evaluations (the limit is {:.0} million)",
            equilibria.text(),
            equilibria.cost() / 1e6,
            MAX_PLOT_COST / 1e6
        )));
    }
    Ok(())
}

/// What `equilibria` lists: the exact answer, or the search over `x` × `y`.
pub(crate) fn list(
    equilibria: &Equilibria,
    x: (f64, f64),
    y: (f64, f64),
) -> mathcore::Result<EquilibriaList> {
    let names = equilibria.names.clone();
    // exact first: found, or none (proven), which lists no points under its exact header;
    // when the exact method can't tell, the search
    match equilibria.exact() {
        Ok(Verdict::Found(found)) => return Ok(EquilibriaList::Exact { names, found: found.value }),
        Ok(Verdict::None(proof)) => {
            let methods = proof.methods();
            return Ok(EquilibriaList::Exact {
                names,
                found: ExactEquilibria { points: Vec::new(), methods },
            });
        }
        Ok(Verdict::CantTell(_)) | Err(_) => {}
    }
    let found = equilibria.find(x, y)?;
    let eigenvalues = found.points.iter().map(|p| equilibria.eigenvalues_at(p.at)).collect();
    Ok(EquilibriaList::Found { names, range: [x, y], found, eigenvalues })
}

/// `text` is the whole call, `equilibria(F)`. One info message for the header, then one per
/// equilibrium; the value is those lines joined, for tests and scripts.
#[must_use]
pub fn equilibria(doc: &Document, text: &str) -> Outcome<Option<String>> {
    let equilibria = match read_call(doc, text) {
        Ok(read) => read,
        Err(why) => return fail(doc, why),
    };
    let (x, y) = (doc.view().range_in(Axis::X), doc.view().range_in(Axis::Y));
    let listed = match list(&equilibria, x, y) {
        Ok(listed) => listed,
        Err(e) => return fail(doc, e.to_string()),
    };
    let (header, lines) = (header(&listed), lines(&listed));
    let info = |text: String| Message { level: Level::Info, text };
    let mut messages = vec![info(header)];
    messages.extend(lines.iter().cloned().map(info));
    Outcome { doc: doc.clone(), messages, value: Some(lines.join("\n")) }
}

/// The line before the list: `equilibria, exact (isolation):`, `no equilibria, exact`,
/// `equilibria found in -10 ≤ x ≤ 10, -10 ≤ y ≤ 10, approximate:`.
#[must_use]
pub fn header(listed: &EquilibriaList) -> String {
    match listed {
        EquilibriaList::Exact { found, .. } => exact_header(found),
        EquilibriaList::Found { names, range: [x, y], found, .. } => {
            let range = format!(
                "{} ≤ {} ≤ {}, {} ≤ {} ≤ {}, approximate",
                format_g(x.0, DIGITS),
                names[0],
                format_g(x.1, DIGITS),
                format_g(y.0, DIGITS),
                names[1],
                format_g(y.1, DIGITS)
            );
            if found.points.is_empty() {
                format!("no equilibria found in {range}")
            } else {
                format!("equilibria found in {range}:")
            }
        }
    }
}

fn exact_header(found: &ExactEquilibria) -> String {
    let how = match found.method() {
        "" => String::new(),
        method => format!(" ({method})"),
    };
    if found.points.is_empty() {
        format!("no equilibria, exact{how}")
    } else if found.infinite() {
        format!("equilibria, exact{how}, infinitely many:")
    } else {
        format!("equilibria, exact{how}:")
    }
}

/// A kind as a list says it: its label, and why for one that can't be told.
#[must_use]
pub fn kind_words(kind: EquilibriumKind) -> String {
    match kind.reason() {
        Some(reason) => format!("{} ({reason})", kind.label()),
        None => kind.label().to_string(),
    }
}

/// The eigenvalues of an exact outcome, as `eigen` found them: the real ones, then the others.
#[must_use]
pub fn eigenvalues(eigen: &Eigen) -> Vec<mathcore::Expr> {
    eigen.pairs.iter().map(|p| p.value.clone()).chain(eigen.non_real.iter().cloned()).collect()
}

/// One line per equilibrium: `(x, y) = (0, 0): saddle; λ = -1, 1`; a family with its whole
/// numbers in braces and each outcome its indices give; a found one with `≈`.
#[must_use]
pub fn lines(listed: &EquilibriaList) -> Vec<String> {
    match listed {
        EquilibriaList::Exact { names, found } => found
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
                    .map(|o| {
                        let values: Vec<String> =
                            eigenvalues(&o.eigen).iter().map(ToString::to_string).collect();
                        format!("{}; λ = {}", kind_words(o.kind), values.join(", "))
                    })
                    .collect();
                format!(
                    "({}, {}) = ({}, {}){family}: {}",
                    names[0],
                    names[1],
                    p.at[0],
                    p.at[1],
                    outcomes.join(", or ")
                )
            })
            .collect(),
        EquilibriaList::Found { names, found, eigenvalues, .. } => found_lines(names, found, eigenvalues),
    }
}

fn found_lines(names: &[String; 2], found: &FoundEquilibria, eigenvalues: &[[(f64, f64); 2]]) -> Vec<String> {
    let number = |v: f64| format_g(v, DIGITS);
    let mut lines: Vec<String> = found
        .points
        .iter()
        .zip(eigenvalues)
        .map(|(p, values)| {
            format!(
                "({}, {}) ≈ ({}, {}): {}; λ ≈ {}",
                names[0],
                names[1],
                number(p.at[0]),
                number(p.at[1]),
                kind_words(p.kind),
                approximate_eigenvalues(*values)
            )
        })
        .collect();
    if found.truncated {
        lines.push(format!(
            "more than {} found: these are the first {}",
            mathcore::MAX_CRITICAL_POINTS,
            mathcore::MAX_CRITICAL_POINTS
        ));
    }
    lines
}

/// Two eigenvalues as numbers: `-1, 2`, or `-0.1 ± 1.4i` for a complex pair.
#[must_use]
pub fn approximate_eigenvalues(values: [(f64, f64); 2]) -> String {
    let number = |v: f64| format_g(v, DIGITS);
    let [(a, i), (b, _)] = values;
    if i == 0.0 {
        format!("{}, {}", number(a), number(b))
    } else {
        format!("{} ± {}i", number(a), number(i.abs()))
    }
}

/// The system of `equilibria(F)`, ready.
fn read_call(doc: &Document, text: &str) -> Result<Equilibria, String> {
    let (args, rest) =
        text.trim().strip_prefix("equilibria").and_then(split_tuple).ok_or_else(|| USAGE.to_string())?;
    let system = args.iter().map(|a| a.trim()).collect::<Vec<_>>().join(", ");
    if !rest.is_empty() || system.is_empty() {
        return Err(USAGE.to_string());
    }
    let system = system_of(&system, doc.resolved()).map_err(|e| e.to_string())?;
    Equilibria::new(&system).map_err(|e| e.to_string())
}

/// Refuses a system whose separatrices would be too slow to trace on every change of the
/// view: each saddle's four branches, at most `MAX_SEPARATRIX_STEPS` steps each.
pub(crate) fn check_separatrices(equilibria: &Equilibria) -> mathcore::Result<()> {
    let cost = equilibria.separatrix_cost();
    if cost > MAX_PLOT_COST {
        return Err(mathcore::MathError::new(format!(
            "'{}' is too slow to trace separatrices for: about {:.0} million evaluations (the limit is {:.0} million)",
            equilibria.text(),
            cost / 1e6,
            MAX_PLOT_COST / 1e6
        )));
    }
    Ok(())
}
