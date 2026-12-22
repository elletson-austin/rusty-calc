//! What the editor's keys do (E3): a key, the lines and where the cursor is → an edit.
//!
//! Pure and unit-tested without a window. The editor widget asks `edit_for` before a line's
//! text box sees a key; if there's an edit, the widget takes the key and runs the matching
//! document action (`split_line`, `join_with_previous`, `set_indent`), or moves the cursor.
//! Keys with no edit here (Backspace in the middle of a line, …) are the text box's.

/// A key the editor may handle itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Enter,
    Backspace,
    Delete,
    Tab,
    ShiftTab,
    Up,
    Down,
}

/// What a line looks like to the keys: its indent and its length in characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineShape {
    pub indent: u8,
    pub chars: usize,
}

/// Where the cursor is: a line (`lines.len()` is the empty slot after the last line) and a
/// column, in characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caret {
    pub line: usize,
    pub column: usize,
}

/// What a key does, by line index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    /// Cut the line at the column; the rest becomes a new line below (Enter).
    Split { line: usize, column: usize },
    /// Add the line to the end of the one above, and remove it (Backspace at the start,
    /// Delete at the end of the line above).
    JoinWithPrevious { line: usize },
    /// Indent or outdent the line (Tab, Shift+Tab, Backspace at the start of an indented line).
    SetIndent { line: usize, indent: u8 },
    /// Add an empty line after the last one, the cursor staying in the empty slot below it
    /// (Enter in the slot, as on the empty last line of a text editor).
    AddBlankLine,
    /// Make the empty slot a line at this indent, the cursor in it (Tab in the slot).
    StartLine { indent: u8 },
    /// Move the cursor (↑, ↓, Backspace in the empty slot).
    MoveTo(Caret),
}

/// The edit `key` makes at `caret`, or `None` if it's the text box's to handle.
pub fn edit_for(key: Key, lines: &[LineShape], caret: Caret) -> Option<Edit> {
    let Caret { line, column } = caret;
    let slot = line >= lines.len(); // the empty slot after the last line
    let shape = lines.get(line).copied();
    let end_of = |i: usize| lines.get(i).map_or(0, |l: &LineShape| l.chars);
    match key {
        Key::Enter if slot => Some(Edit::AddBlankLine),
        Key::Enter => Some(Edit::Split { line, column }),
        Key::Backspace if column > 0 => None,
        Key::Backspace if slot => {
            let last = lines.len().checked_sub(1)?;
            Some(Edit::MoveTo(Caret { line: last, column: end_of(last) }))
        }
        Key::Backspace => match shape {
            Some(s) if s.indent > 0 => Some(Edit::SetIndent { line, indent: s.indent - 1 }),
            _ if line > 0 => Some(Edit::JoinWithPrevious { line }),
            _ => None,
        },
        Key::Delete => match shape {
            Some(s) if column >= s.chars && line + 1 < lines.len() => {
                Some(Edit::JoinWithPrevious { line: line + 1 })
            }
            _ => None,
        },
        // in the slot, Tab starts the line the slot stands for, indented, as typing starts one
        Key::Tab if slot => Some(Edit::StartLine { indent: 1 }),
        Key::Tab => {
            shape.map(|s| Edit::SetIndent { line, indent: (s.indent + 1).min(document::reading::MAX_INDENT) })
        }
        Key::ShiftTab => shape.map(|s| Edit::SetIndent { line, indent: s.indent.saturating_sub(1) }),
        Key::Up => {
            let above = line.min(lines.len()).checked_sub(1)?;
            Some(Edit::MoveTo(Caret { line: above, column: column.min(end_of(above)) }))
        }
        Key::Down if slot => None,
        Key::Down => Some(Edit::MoveTo(Caret { line: line + 1, column: column.min(end_of(line + 1)) })),
    }
}

#[cfg(test)]
mod tests {
    use super::{Caret, Edit, Key, LineShape, edit_for};

    /// Three lines: `a = 2` (5 chars), `z = x*y` (7), and an indented `plot` (4).
    const LINES: [LineShape; 3] = [
        LineShape { indent: 0, chars: 5 },
        LineShape { indent: 0, chars: 7 },
        LineShape { indent: 1, chars: 4 },
    ];

    fn at(line: usize, column: usize) -> Caret {
        Caret { line, column }
    }

    fn edit(key: Key, caret: Caret) -> Option<Edit> {
        edit_for(key, &LINES, caret)
    }

    #[test]
    fn enter_splits_the_line_at_the_cursor() {
        assert_eq!(edit(Key::Enter, at(1, 3)), Some(Edit::Split { line: 1, column: 3 }));
        assert_eq!(edit(Key::Enter, at(1, 7)), Some(Edit::Split { line: 1, column: 7 }));
        assert_eq!(edit(Key::Enter, at(0, 0)), Some(Edit::Split { line: 0, column: 0 }));
        assert_eq!(edit(Key::Enter, at(3, 0)), Some(Edit::AddBlankLine), "the empty slot: a blank line");
        assert_eq!(edit_for(Key::Enter, &[], at(0, 0)), Some(Edit::AddBlankLine), "an empty document");
        // Tab in the slot starts an indented line; Shift+Tab there has nothing to outdent
        assert_eq!(edit(Key::Tab, at(3, 0)), Some(Edit::StartLine { indent: 1 }));
        assert_eq!(edit_for(Key::Tab, &[], at(0, 0)), Some(Edit::StartLine { indent: 1 }));
        assert_eq!(edit(Key::ShiftTab, at(3, 0)), None);
    }

    #[test]
    fn backspace_at_the_start_outdents_then_joins() {
        assert_eq!(edit(Key::Backspace, at(1, 2)), None, "in the middle: the text box's");
        assert_eq!(edit(Key::Backspace, at(2, 0)), Some(Edit::SetIndent { line: 2, indent: 0 }));
        assert_eq!(edit(Key::Backspace, at(1, 0)), Some(Edit::JoinWithPrevious { line: 1 }));
        assert_eq!(edit(Key::Backspace, at(0, 0)), None, "nothing above the first line");
        assert_eq!(
            edit(Key::Backspace, at(3, 0)),
            Some(Edit::MoveTo(at(2, 4))),
            "the slot: back to the last line"
        );
        assert_eq!(edit_for(Key::Backspace, &[], at(0, 0)), None, "no lines at all");
    }

    #[test]
    fn delete_at_the_end_joins_the_next_line_on() {
        assert_eq!(edit(Key::Delete, at(0, 5)), Some(Edit::JoinWithPrevious { line: 1 }));
        assert_eq!(edit(Key::Delete, at(0, 2)), None, "in the middle: the text box's");
        assert_eq!(edit(Key::Delete, at(2, 4)), None, "nothing after the last line");
    }

    #[test]
    fn tab_indents_once_and_shift_tab_outdents() {
        assert_eq!(edit(Key::Tab, at(1, 3)), Some(Edit::SetIndent { line: 1, indent: 1 }));
        assert_eq!(
            edit(Key::Tab, at(2, 0)),
            Some(Edit::SetIndent { line: 2, indent: 2 }),
            "twice: under equilibria"
        );
        assert_eq!(edit(Key::ShiftTab, at(2, 0)), Some(Edit::SetIndent { line: 2, indent: 0 }));
        assert_eq!(edit(Key::ShiftTab, at(0, 0)), Some(Edit::SetIndent { line: 0, indent: 0 }));
        assert_eq!(edit(Key::Tab, at(3, 0)), Some(Edit::StartLine { indent: 1 }), "the slot starts a line");
    }

    #[test]
    fn up_and_down_move_between_lines_keeping_the_column() {
        assert_eq!(edit(Key::Up, at(1, 6)), Some(Edit::MoveTo(at(0, 5))), "clamped to a shorter line");
        assert_eq!(edit(Key::Up, at(0, 2)), None, "nothing above the first line");
        assert_eq!(edit(Key::Down, at(0, 3)), Some(Edit::MoveTo(at(1, 3))));
        assert_eq!(edit(Key::Down, at(2, 3)), Some(Edit::MoveTo(at(3, 0))), "into the empty slot");
        assert_eq!(edit(Key::Down, at(3, 0)), None);
        assert_eq!(edit(Key::Up, at(3, 0)), Some(Edit::MoveTo(at(2, 0))));
    }
}
