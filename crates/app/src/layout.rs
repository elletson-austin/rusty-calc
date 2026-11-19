//! Small layout helpers shared by the panels.

use eframe::egui;

/// A one-line row laid out right to left: the first widgets added go at the right end,
/// and a text box added last (with `desired_width(f32::INFINITY)`) fills what's left.
///
/// A plain `with_layout(right_to_left)` would claim all the remaining height of a
/// vertical panel; this row is exactly one line tall.
pub fn right_to_left_row<R>(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let size = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(size, egui::Layout::right_to_left(egui::Align::Center), add_contents).inner
}
