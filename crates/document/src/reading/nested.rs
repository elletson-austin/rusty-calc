//! Lines indented twice (docs/design/equilibria.md): they add to the `equilibria` line
//! above them, drawing the same system's equilibria another way (`eigenvectors`).

use super::{Item, Line, LineReading, Shape, Style};

/// The deepest a line is indented: a row, a line drawing it, and a line adding to that one
/// (`eigenvectors` under `equilibria`).
pub const MAX_INDENT: u8 = 2;

/// What a line indented twice can say: it adds to the `equilibria` line above it.
pub const NESTED_USAGE: &str =
    "a line indented twice adds to the equilibria line above it: eigenvectors, separatrices";

/// A line indented twice: it adds to the `equilibria` line it's under (`read` checks that it
/// is), drawing the same system's equilibria another way.
pub(super) fn nested_shape(word: &str, rest: &str) -> Shape {
    if word == "eigenvectors" && rest.is_empty() {
        Shape::Indented { style: Style::Eigenvectors, own: None }
    } else if word == "separatrices" && rest.is_empty() {
        Shape::Indented { style: Style::Separatrices, own: None }
    } else {
        Shape::Error(NESTED_USAGE.to_string())
    }
}

/// For each line, the line it would add to if indented twice: the nearest line above it
/// indented once, if no row comes between them (blank lines, comments and other
/// twice-indented lines don't count). One pass, as `rows`.
pub(super) fn parents(lines: &[Line]) -> Vec<Option<usize>> {
    let mut last = None;
    let mut parents = Vec::with_capacity(lines.len());
    for (i, line) in lines.iter().enumerate() {
        parents.push(last);
        let text = line.text.trim();
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        if line.indent == 0 {
            last = None;
        } else if line.indent == 1 {
            last = Some(i);
        }
    }
    parents
}

/// A twice-indented line's check: the line it adds to (`parent`) is an `equilibria` line
/// that draws. `None` when it is; else the message.
pub(super) fn nested_problem(
    style: &Style,
    parent: Option<usize>,
    shapes: &[Shape],
    readings: &[LineReading],
) -> Option<String> {
    let word = style.short_form_word();
    let Some(parent) = parent else {
        return Some(format!("{word} goes under an equilibria line, indented once more"));
    };
    let n = parent + 1;
    let is_equilibria = matches!(shapes[parent], Shape::Indented { style: Style::Equilibria, own: None });
    if !is_equilibria {
        Some(format!("{word} goes under an equilibria line; line {n} isn't one"))
    } else if matches!(readings[parent].item, Item::Plot(_)) {
        None
    } else {
        Some(format!("line {n} has an error"))
    }
}
