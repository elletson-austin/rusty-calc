//! The 2D view's legend panel, top right: the cursor's x, then a row per plot (a short line
//! in its color, its formula, its value at the cursor right-aligned), and a dot on each curve
//! at the cursor. What it says comes from `render::legend` (pure); this only lays it out and
//! paints it, in egui's Monospace family.

use std::sync::Arc;

use eframe::egui::{self, Color32, FontId, Galley, Pos2, Rect, Stroke};
use render::Legend;

use super::overlay::{PlaneToScreen, color32};

const FONT_SIZE: f32 = 13.0;
const PAD: f32 = 8.0;
/// The panel's distance from the view's corner.
const MARGIN: f32 = 10.0;
/// The line before each formula: how long, and the space after it.
const SWATCH: f32 = 18.0;
const GAP: f32 = 8.0;
/// Between a formula and its value.
const COLUMN_GAP: f32 = 18.0;
const HEADER_GAP: f32 = 4.0;

const HEADER_COLOR: Color32 = Color32::from_gray(200);
const VALUE_COLOR: Color32 = Color32::from_gray(230);
const PANEL: Color32 = Color32::from_black_alpha(170);

fn font() -> FontId {
    FontId::monospace(FONT_SIZE)
}

/// The seam for decision 3 (typeset formulas, view-2d.md): a formula's text laid out as one
/// galley. Today it is plain text; the `typeset` crate's boxes will replace this function (and
/// its width and height with them), nothing else.
fn formula_galley(painter: &egui::Painter, formula: &str, color: Color32) -> Arc<Galley> {
    painter.layout_no_wrap(formula.to_string(), font(), color)
}

/// A dot on each curve at the cursor, then the panel.
pub fn legend(painter: &egui::Painter, map: PlaneToScreen, legend: &Legend) {
    for row in &legend.rows {
        if let Some((h, v)) = row.marker {
            let at = map.point(h, v);
            painter.circle(at, 4.0, color32(row.color), Stroke::new(1.5, Color32::from_gray(20)));
        }
    }

    let header =
        legend.header.as_ref().map(|text| painter.layout_no_wrap(text.clone(), font(), HEADER_COLOR));
    let rows: Vec<(Arc<Galley>, Option<Arc<Galley>>)> = legend
        .rows
        .iter()
        .map(|row| {
            let formula = formula_galley(painter, &row.formula, VALUE_COLOR);
            let value =
                row.value.as_ref().map(|text| painter.layout_no_wrap(text.clone(), font(), VALUE_COLOR));
            (formula, value)
        })
        .collect();
    if header.is_none() && rows.is_empty() {
        return;
    }

    let formula_width = rows.iter().map(|(f, _)| f.size().x).fold(0.0, f32::max);
    let value_width = rows.iter().filter_map(|(_, v)| v.as_ref()).map(|v| v.size().x).fold(0.0, f32::max);
    let header_width = header.as_ref().map_or(0.0, |h| h.size().x);
    let row_width =
        SWATCH + GAP + formula_width + if value_width > 0.0 { COLUMN_GAP + value_width } else { 0.0 };
    let width = row_width.max(header_width) + 2.0 * PAD;
    let header_height = header.as_ref().map_or(0.0, |h| h.size().y + HEADER_GAP);
    let rows_height: f32 = rows.iter().map(|(f, _)| f.size().y).sum();
    let height = header_height + rows_height + 2.0 * PAD;

    let rect = map.rect;
    let panel = Rect::from_min_size(
        Pos2::new(rect.right() - width - MARGIN, rect.top() + MARGIN),
        egui::vec2(width, height),
    );
    painter.rect_filled(panel, 4.0, PANEL);

    let mut y = panel.top() + PAD;
    if let Some(header) = header {
        let height = header.size().y;
        painter.galley(Pos2::new(panel.left() + PAD, y), header, HEADER_COLOR);
        y += height + HEADER_GAP;
    }
    for (row, (formula, value)) in legend.rows.iter().zip(rows) {
        let line_height = formula.size().y;
        let middle = y + line_height / 2.0;
        let left = panel.left() + PAD;
        painter.line_segment(
            [Pos2::new(left, middle), Pos2::new(left + SWATCH, middle)],
            Stroke::new(2.5, color32(row.color)),
        );
        painter.galley(Pos2::new(left + SWATCH + GAP, y), formula, VALUE_COLOR);
        if let Some(value) = value {
            let x = panel.right() - PAD - value.size().x;
            painter.galley(Pos2::new(x, y), value, VALUE_COLOR);
        }
        y += line_height;
    }
}
