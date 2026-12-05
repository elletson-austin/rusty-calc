//! One row's cell of the display column (docs/design/display.md): the line as it would be
//! written by hand, painted with the bundled math font, or an error's message. The cell is as
//! tall as its display, so a Σ or a matrix makes its row taller.

use document::display::Display;
use eframe::egui;

use crate::display_math::math_of;
use crate::messages::{self, Severity};
use crate::typeset_paint::Typeface;

/// The size a display is set at, in points; a wider one shrinks to fit, down to `MIN_SIZE`.
const TEXT_SIZE: f32 = 17.0;
const MIN_SIZE: f32 = 10.0;
/// Space around a display, and the least height of a cell (a plain row's).
const PAD: f32 = 3.0;
pub const MIN_HEIGHT: f32 = 18.0;
/// The display's ink: lighter than the rows' own text, so the math stands out beside it.
const DISPLAY_COLOR: egui::Color32 = egui::Color32::from_gray(222);

/// Whether a row has anything to put in the column.
pub fn has_cell(display: &Display) -> bool {
    match display {
        Display::Nothing => false,
        Display::Error(_) | Display::Shown(_) => true,
    }
}

/// Draws the cell, `width` wide. True when a display was clicked (the row takes the cursor).
pub fn show(ui: &mut egui::Ui, id: egui::Id, width: f32, display: &Display) -> bool {
    match display {
        Display::Nothing => false,
        Display::Error(message) => {
            ui.allocate_ui(egui::vec2(width, MIN_HEIGHT), |ui| {
                ui.set_width(width);
                messages::show(ui, id, Severity::Error, message);
            });
            false
        }
        Display::Shown(shown) => {
            let typeface = Typeface::math();
            let layout = typeface.layout_within(&math_of(shown), TEXT_SIZE, MIN_SIZE, width - 2.0 * PAD);
            let height = (layout.height() + 2.0 * PAD).max(MIN_HEIGHT);
            let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
            if ui.is_rect_visible(rect) {
                let origin = egui::pos2(rect.left() + PAD, rect.top() + (height - layout.height()) / 2.0);
                let painter = ui.painter().with_clip_rect(rect);
                typeface.paint(&painter, origin, &layout, DISPLAY_COLOR);
            }
            response.on_hover_cursor(egui::CursorIcon::Text).clicked()
        }
    }
}
