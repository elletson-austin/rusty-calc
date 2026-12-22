//! Which row each line belongs to: the one rule for blocks, shared by reading and removing.

use super::Line;

/// For each line, the row it would belong to if indented: the nearest line above it that
/// isn't indented, blank or a comment (so blank lines and comments don't end a block).
/// `None` if there's none. The one rule for "which row", shared by reading and removing;
/// one pass, so a long block costs no more than its length.
pub(crate) fn rows(lines: &[Line]) -> Vec<Option<usize>> {
    let mut last_row = None;
    let mut rows = Vec::with_capacity(lines.len());
    for (i, line) in lines.iter().enumerate() {
        rows.push(last_row);
        let text = line.text.trim();
        if line.indent == 0 && !text.is_empty() && !text.starts_with('#') {
            last_row = Some(i);
        }
    }
    rows
}

/// The row an indented line `i` belongs to (see `rows`).
pub(crate) fn row_of(lines: &[Line], i: usize) -> Option<usize> {
    rows(lines)[i]
}

/// The lines that belong to row `i`: the indented lines after it whose row it is.
pub(crate) fn block_of(lines: &[Line], i: usize) -> Vec<usize> {
    let rows = rows(lines);
    (i + 1..lines.len()).filter(|&j| lines[j].indent > 0 && rows[j] == Some(i)).collect()
}

/// The lines indented twice under line `i` (indented once): those after it, up to the next
/// line that isn't indented twice, blank or a comment.
pub(crate) fn nested_under(lines: &[Line], i: usize) -> Vec<usize> {
    let ends = |l: &Line| {
        let text = l.text.trim();
        l.indent < 2 && !text.is_empty() && !text.starts_with('#')
    };
    let end = (i + 1..lines.len()).find(|&j| ends(&lines[j])).unwrap_or(lines.len());
    (i + 1..end).filter(|&j| lines[j].indent >= 2).collect()
}
