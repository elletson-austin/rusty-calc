//! One row's cell of the display column (docs/design/display.md): the line as it would be
//! written by hand, painted with the bundled math font, or an error's message. The cell is as
//! tall as its display, so a Σ or a matrix makes its row taller.

use document::display::Display;
use eframe::egui;

use typeset::{AtomKind, Layout, Math};

use crate::display_math::{list_rows, math_of, pieces_of, words_of};
use crate::messages::{self, Severity};
use crate::typeset_paint::Typeface;

/// The size a display is set at, in points; a wider one wraps, and a piece still too wide shrinks to `MIN_SIZE`.
const TEXT_SIZE: f32 = 17.0;
const MIN_SIZE: f32 = 10.0;
/// Space around a display, and the least height of a cell (a plain row's).
const PAD: f32 = 3.0;
pub const MIN_HEIGHT: f32 = 18.0;
/// The display's ink: lighter than the rows' own text, so the math stands out beside it.
const DISPLAY_COLOR: egui::Color32 = egui::Color32::from_gray(222);
/// A row's type caption (R3h): smaller, in a quiet grey, so the display stays what's read.
const CAPTION_SIZE: f32 = 13.0;
const CAPTION_COLOR: egui::Color32 = egui::Color32::from_gray(135);

/// How far the lines after the first are indented, the space between lines, and the most
/// lines a display is wrapped to (the last holds the rest, shrunk or clipped).
const INDENT: f32 = 18.0;
const LINE_GAP: f32 = 4.0;
const MAX_LINES: usize = 12;
/// The most lines a cell holds: a list is many displays, each wrapped to `MAX_LINES`.
const MAX_CELL_LINES: usize = 48;

/// `math` laid out in `width`: on one line when it fits, else broken between its pieces
/// (`pieces_of`: before `+`, `−`, `=`, after commas; a sentence too long for a line between
/// its words), each line filled as far as it goes.
/// A piece too wide for a line alone shrinks to `MIN_SIZE`, then clips (the old behavior).
fn wrapped(typeface: &Typeface, math: &Math, width: f32) -> Vec<Layout> {
    let whole = typeface.layout(math, TEXT_SIZE);
    if whole.width <= width {
        return vec![whole];
    }
    // the pieces and their widths; one too wide for an indented line of its own is cut into
    // its words, when it has some (a sentence; a header's numbers)
    let mut pieces = Vec::new();
    for piece in pieces_of(math) {
        let piece_width = typeface.layout(&piece, TEXT_SIZE).width;
        if piece_width <= width - INDENT {
            pieces.push((piece, piece_width));
        } else {
            pieces.extend(words_of(&piece).into_iter().map(|word| {
                let width = typeface.layout(&word, TEXT_SIZE).width;
                (word, width)
            }));
        }
    }
    if pieces.len() < 2 {
        return vec![typeface.layout_within(math, TEXT_SIZE, MIN_SIZE, width)];
    }
    let mut lines: Vec<Vec<Math>> = vec![Vec::new()];
    let mut filled = 0.0_f32;
    for (piece, piece_width) in pieces {
        let room = if lines.len() == 1 { width } else { width - INDENT };
        let can_break = !lines.last().is_some_and(Vec::is_empty) && lines.len() < MAX_LINES;
        if can_break && filled + piece_width > room {
            lines.push(Vec::new());
            filled = 0.0;
        }
        filled += piece_width;
        if let Some(line) = lines.last_mut() {
            line.push(piece);
        }
    }
    lines
        .into_iter()
        .enumerate()
        .map(|(i, line)| {
            let room = if i == 0 { width } else { width - INDENT };
            typeface.layout_within(&Math::row(line), TEXT_SIZE, MIN_SIZE, room)
        })
        .collect()
}

/// Whether a row has anything to put in the column.
pub fn has_cell(display: &Display) -> bool {
    match display {
        Display::Nothing => false,
        Display::Error(_) | Display::Shown(_) => true,
    }
}

/// Draws the cell, `width` wide, with the row's type `caption` under its display when it has
/// one (R3h, decision 8: `f : ℝ² → ℝ`, small and grey). True when a display was clicked (the
/// row takes the cursor).
pub fn show(ui: &mut egui::Ui, id: egui::Id, width: f32, display: &Display, caption: Option<&str>) -> bool {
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
            // a list (an `equilibria` line's points) starts each row on a line of its own;
            // a row's own wrapped lines are indented under it
            let rows = list_rows(shown).unwrap_or_else(|| vec![math_of(shown)]);
            let lines: Vec<(Layout, bool)> = rows
                .iter()
                .flat_map(|row| {
                    let lines = wrapped(&typeface, row, width - 2.0 * PAD);
                    lines.into_iter().enumerate().map(|(i, line)| (line, i > 0))
                })
                .take(MAX_CELL_LINES)
                .collect();
            let caption = caption.map(|text| {
                let math = caption_math(text);
                typeface.layout_within(&math, CAPTION_SIZE, CAPTION_SIZE, width - 2.0 * PAD)
            });
            let text_height: f32 = lines.iter().map(|(line, _)| line.height()).sum::<f32>()
                + LINE_GAP * (lines.len().saturating_sub(1)) as f32
                + caption.as_ref().map_or(0.0, |c| c.height() + LINE_GAP);
            let height = (text_height + 2.0 * PAD).max(MIN_HEIGHT);
            let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
            if ui.is_rect_visible(rect) {
                let painter = ui.painter().with_clip_rect(rect);
                let mut top = rect.top() + (height - text_height) / 2.0;
                for (line, indented) in &lines {
                    let indent = if *indented { INDENT } else { 0.0 };
                    typeface.paint(
                        &painter,
                        egui::pos2(rect.left() + PAD + indent, top),
                        line,
                        DISPLAY_COLOR,
                    );
                    top += line.height() + LINE_GAP;
                }
                if let Some(caption) = &caption {
                    typeface.paint(&painter, egui::pos2(rect.left() + PAD, top), caption, CAPTION_COLOR);
                }
            }
            response.on_hover_cursor(egui::CursorIcon::Text).clicked()
        }
    }
}

/// A type caption as math: the name italic (`f`, before ` : ` or ` ∈ `), the rest upright,
/// and a matrix's shape raised, ℝ^(2×2) as ℝ with 2×2 above it.
fn caption_math(text: &str) -> Math {
    let mut parts = Vec::new();
    let mut rest = text;
    if let Some(at) = [" : ", " ∈ "].iter().find_map(|sign| rest.find(sign)) {
        parts.push(Math::atom(AtomKind::Ident, &rest[..at]));
        rest = &rest[at..];
    }
    // each `^(…)` raises what's in it over the letter before it (bounded by the text's length)
    while let Some(at) = rest.find("^(") {
        let Some(close) = rest[at..].find(')').map(|c| at + c) else { break };
        let mut before = rest[..at].chars();
        let base = before.next_back().map(String::from).unwrap_or_default();
        parts.push(Math::atom(AtomKind::Upright, before.as_str()));
        parts.push(Math::superscript(
            Math::atom(AtomKind::Upright, &base),
            Math::atom(AtomKind::Upright, &rest[at + 2..close]),
        ));
        rest = &rest[close + 1..];
    }
    parts.push(Math::atom(AtomKind::Upright, rest));
    Math::row(parts)
}
