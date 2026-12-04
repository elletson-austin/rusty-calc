//! The messages under a row (an error, a warning, a note): body-size text with an icon,
//! cut to one line when long, with a click to see all of it.

use eframe::egui;

/// Longer than this (in characters) is cut to one line until clicked.
pub const CUT_AT: usize = 80;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
    Note,
}

impl Severity {
    pub fn icon(self) -> &'static str {
        match self {
            Severity::Error | Severity::Warning => "⚠",
            Severity::Note => "ⓘ",
        }
    }

    pub fn color(self, ui: &egui::Ui) -> egui::Color32 {
        match self {
            Severity::Error => egui::Color32::from_rgb(0xFF, 0x6B, 0x6B),
            Severity::Warning => egui::Color32::from_rgb(0xF0, 0xC0, 0x40),
            Severity::Note => ui.visuals().weak_text_color(),
        }
    }
}

/// The first line of `message`, cut to `CUT_AT` characters with `…`; `None` when it fits
/// whole.
pub fn cut(message: &str) -> Option<String> {
    let first = message.lines().next().unwrap_or("");
    let long_line = first.chars().count() > CUT_AT;
    if !long_line && first.len() == message.trim_end().len() {
        return None;
    }
    let head: String = first.chars().take(CUT_AT).collect();
    Some(format!("{}…", head.trim_end()))
}

/// Show one message. A cut one expands on click (and cuts again on the next); the open
/// state is kept in egui's memory under `id`.
pub fn show(ui: &mut egui::Ui, id: egui::Id, severity: Severity, message: &str) {
    let open_id = id.with("open");
    let open = ui.ctx().data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    let cut_text = cut(message);
    let text = match cut_text.as_deref().filter(|_| !open) {
        Some(short) => short,
        None => message,
    };
    let color = severity.color(ui);
    let rich = egui::RichText::new(format!("{} {text}", severity.icon())).color(color);
    ui.horizontal(|ui| {
        let label = egui::Label::new(rich).wrap_mode(egui::TextWrapMode::Wrap);
        let label = if cut_text.is_some() { label.sense(egui::Sense::click()) } else { label };
        let response = ui.add(label);
        if cut_text.is_some() {
            let response =
                response.on_hover_text(if open { "Click to cut short" } else { "Click to see all" });
            if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if response.clicked() {
                ui.ctx().data_mut(|d| d.insert_temp(open_id, !open));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_message_is_not_cut() {
        assert_eq!(cut("x is not defined"), None);
    }

    #[test]
    fn a_long_message_is_cut_to_one_line() {
        let long = "word ".repeat(40);
        let short = cut(&long).expect("cut");
        assert!(short.chars().count() <= CUT_AT + 1);
        assert!(short.ends_with('…'));
    }

    #[test]
    fn a_message_of_several_lines_shows_its_first() {
        assert_eq!(cut("first\nsecond").as_deref(), Some("first…"));
    }
}
