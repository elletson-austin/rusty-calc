//! The single-line command input, with history (↑/↓).
//!
//! `History` is plain data with pure-ish methods, so it's unit-tested without a window.
//! `show` draws the input and returns a line when one is submitted.

use eframe::egui;

/// Typed lines, oldest first, and where ↑/↓ has browsed to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct History {
    entries: Vec<String>,
    /// `entries.len()` means "past the newest": a blank input.
    index: usize,
}

impl History {
    /// Record a submitted line (not repeating the one just before it) and stop browsing.
    /// Returns the trimmed line, or `None` if it was blank.
    pub fn submit(&mut self, text: &str) -> Option<String> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        if self.entries.last().map(String::as_str) != Some(text) {
            self.entries.push(text.to_string());
        }
        self.index = self.entries.len();
        Some(text.to_string())
    }

    /// ↑: the previous line, if there's history.
    pub fn older(&mut self) -> Option<&str> {
        if self.entries.is_empty() {
            return None;
        }
        self.index = self.index.saturating_sub(1);
        Some(&self.entries[self.index])
    }

    /// ↓: the next line, or "" when moving past the newest one.
    pub fn newer(&mut self) -> Option<&str> {
        if self.entries.is_empty() {
            return None;
        }
        self.index = (self.index + 1).min(self.entries.len());
        Some(self.entries.get(self.index).map_or("", String::as_str))
    }
}

/// What the command bar keeps between frames.
#[derive(Debug, Clone, Default)]
pub struct CommandBar {
    pub text: String,
    pub history: History,
}

pub const HINT: &str = "Type an equation or command (try: help)";
/// The command bar's name for screen readers (and tests).
pub const NAME: &str = "Command";

impl CommandBar {
    /// Draw the input; the submitted line if Enter was pressed this frame.
    pub fn show(&mut self, ui: &mut egui::Ui) -> Option<String> {
        let id = egui::Id::unique("command bar");
        let output = egui::TextEdit::singleline(&mut self.text)
            .id(id)
            .hint_text(HINT)
            .font(egui::TextStyle::Monospace)
            .desired_width(f32::INFINITY)
            .show(ui);
        let response = output.response.response.accessible_name(NAME);

        if response.has_focus() {
            let (up, down) =
                ui.input(|i| (i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown)));
            let recalled = if up {
                self.history.older()
            } else if down {
                self.history.newer()
            } else {
                None
            };
            if let Some(line) = recalled {
                self.text = line.to_string();
                move_cursor_to_end(ui.ctx(), id, &self.text);
            }
        }

        if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            response.request_focus(); // keep typing: Enter shouldn't leave the bar
            let line = self.history.submit(&self.text);
            self.text.clear();
            return line;
        }
        None
    }
}

fn move_cursor_to_end(ctx: &egui::Context, id: egui::Id, text: &str) {
    if let Some(mut state) = egui::text_edit::TextEditState::load(ctx, id) {
        let end = egui::text::CCursor::new(text.chars().count());
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(end)));
        state.store(ctx, id);
    }
}

#[cfg(test)]
mod tests {
    use super::History;

    #[test]
    fn up_and_down_browse_history() {
        let mut history = History::default();
        history.submit("x^2");
        history.submit("view xy");
        assert_eq!(history.older(), Some("view xy"));
        assert_eq!(history.older(), Some("x^2"));
        assert_eq!(history.older(), Some("x^2")); // stays at the oldest
        assert_eq!(history.newer(), Some("view xy"));
        assert_eq!(history.newer(), Some("")); // past the newest: blank
        assert_eq!(history.newer(), Some(""));
    }

    #[test]
    fn blank_lines_and_repeats_are_not_recorded() {
        let mut history = History::default();
        assert_eq!(history.submit("   "), None);
        assert_eq!(history.submit(" x^2 "), Some("x^2".to_string()));
        history.submit("x^2");
        assert_eq!(history.older(), Some("x^2"));
        assert_eq!(history.older(), Some("x^2")); // only one entry
    }

    #[test]
    fn empty_history_recalls_nothing() {
        let mut history = History::default();
        assert_eq!(history.older(), None);
        assert_eq!(history.newer(), None);
    }
}
