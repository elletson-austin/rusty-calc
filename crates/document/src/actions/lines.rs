//! Actions on the editor's lines: text, insert, remove, indent, split, join, paste.

use super::*;

// ---- lines (the editor) -------------------------------------------------------------
//
// Typing in the editor is never refused (the E1 design): a line that stops working shows
// its error in the gutter instead. These change the document and say nothing in the log.

/// A change with no message.
pub(super) fn quietly<T>(doc: Document, value: T) -> Outcome<T> {
    Outcome { doc, messages: vec![], value }
}

/// Set line `id`'s text, as typed.
#[must_use]
pub fn set_line_text(doc: &Document, id: ObjectId, text: &str) -> Outcome {
    match doc.with_line_text(id, text) {
        Some(new_doc) => quietly(new_doc, ()),
        None => fail(doc, "That line no longer exists."),
    }
}

/// Insert a line at `index` (past the end: at the end), indented `indent` levels (at most
/// `MAX_INDENT`), with the next palette color. The value is its id.
#[must_use]
pub fn insert_line(doc: &Document, index: usize, indent: u8, text: &str) -> Outcome<ObjectId> {
    let line = Line::new(indent.min(crate::reading::MAX_INDENT), text, next_color(doc));
    let (new_doc, id) = doc.insert_line(index, line);
    quietly(new_doc, id)
}

/// Remove line `id`. A row takes the lines indented under it.
#[must_use]
pub fn remove_line(doc: &Document, id: ObjectId) -> Outcome {
    match doc.remove_line(id) {
        Some(new_doc) => quietly(new_doc, ()),
        None => fail(doc, "That line no longer exists."),
    }
}

/// Indent line `id` (Tab) or outdent it (Shift+Tab), to `indent` levels, at most `MAX_INDENT`.
#[must_use]
pub fn set_indent(doc: &Document, id: ObjectId, indent: u8) -> Outcome {
    let Some(line) = doc.line(id) else {
        return fail(doc, "That line no longer exists.");
    };
    let line = Line { indent: indent.min(crate::reading::MAX_INDENT), ..line.clone() };
    quietly(doc.with_line(id, line).expect("the line exists"), ())
}

/// The byte index of character `column` in `text` (past the end: the end). Cursors count
/// characters; strings are cut at bytes.
pub(super) fn byte_at(text: &str, column: usize) -> usize {
    text.char_indices().nth(column).map_or(text.len(), |(i, _)| i)
}

/// Enter: line `id` is cut at the cursor (`column`, in characters), and what was after it
/// becomes a new line below, with the same indent. The value is the new line's id.
#[must_use]
pub fn split_line(doc: &Document, id: ObjectId, column: usize) -> Outcome<Option<ObjectId>> {
    let Some(line) = doc.line(id) else {
        return fail(doc, "That line no longer exists.");
    };
    let at = byte_at(&line.text, column);
    let before = Line { text: line.text[..at].to_string(), ..line.clone() };
    let after = Line::new(line.indent, &line.text[at..], next_color(doc));
    let (new_doc, ids) = doc.splice(id, vec![before, after]).expect("the line exists");
    quietly(new_doc, Some(ids[1]))
}

/// Backspace at the start of line `id`: its text is added to the end of the line above, and
/// it goes (only it: lines indented under it stay, under the line above). The value is the
/// line above and where the two met (the cursor's place), or `None` for the first line.
#[must_use]
pub fn join_with_previous(doc: &Document, id: ObjectId) -> Outcome<Option<(ObjectId, usize)>> {
    let (Some(line), Some(above)) = (doc.line(id), doc.line_above(id)) else {
        return quietly(doc.clone(), None);
    };
    let upper = doc.line(above).expect("the line above exists");
    let column = upper.text.chars().count();
    let joined = Line { text: format!("{}{}", upper.text, line.text), ..upper.clone() };
    let new_doc = doc.with_line(above, joined).and_then(|d| d.delete_line(id)).expect("both lines exist");
    quietly(new_doc, Some((above, column)))
}

/// Paste `text` into line `id` at the cursor (`column`, in characters). Several lines
/// become lines: the first joins the text before the cursor, the last the text after it,
/// and each one after the first is indented by its leading whitespace, as in a file. The
/// value is where the cursor ends up: a line and a column, at the end of what was pasted.
#[must_use]
pub fn paste(doc: &Document, id: ObjectId, column: usize, text: &str) -> Outcome<Option<(ObjectId, usize)>> {
    let Some(line) = doc.line(id) else {
        return fail(doc, "That line no longer exists.");
    };
    let at = byte_at(&line.text, column);
    let (before, after) = line.text.split_at(at);
    let pieces: Vec<&str> = text.lines().take(crate::reading::MAX_LINES).collect();
    let Some((last, _)) = pieces.split_last().filter(|(_, rest)| !rest.is_empty()) else {
        // one line: just text
        let new = format!("{before}{text}{after}");
        let new_doc = doc.with_line_text(id, &new).expect("the line exists");
        return quietly(new_doc, Some((id, column + text.chars().count())));
    };
    let mut lines = vec![Line { text: format!("{before}{}", pieces[0]), ..line.clone() }];
    for (i, piece) in pieces.iter().enumerate().skip(1) {
        let (indent, rest) = indent_of(piece);
        let text = if i == pieces.len() - 1 { format!("{rest}{after}") } else { rest.to_string() };
        lines.push(Line::new(indent, text, next_color(doc)));
    }
    let column = indent_of(last).1.chars().count();
    let (new_doc, ids) = doc.splice(id, lines).expect("the line exists");
    quietly(new_doc, Some((*ids.last().expect("several lines"), column)))
}

/// A line's indent, read from its leading whitespace (as a file's lines are: a level per
/// 4 spaces, rounded up, a tab counting as 4), and the rest of it.
pub(crate) fn indent_of(text: &str) -> (u8, &str) {
    let rest = text.trim_start_matches([' ', '\t']);
    let width: usize = text[..text.len() - rest.len()].chars().map(|c| if c == '\t' { 4 } else { 1 }).sum();
    (u8::try_from(width.div_ceil(4)).unwrap_or(u8::MAX), rest)
}

/// Set line `id`'s color (the gutter dot, and its plot's).
#[must_use]
pub fn set_color(doc: &Document, id: ObjectId, color: Color) -> Outcome {
    let Some(line) = doc.line(id) else {
        return fail(doc, "That line no longer exists.");
    };
    let line = Line { color, ..line.clone() };
    quietly(doc.with_line(id, line).expect("the line exists"), ())
}
