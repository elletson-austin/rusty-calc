//! The 2D view's legend panel, top right: the cursor's x, then a row per plot (a short line
//! in its color, its formula, its value at the cursor right-aligned), and a dot on each curve
//! at the cursor. What it says comes from `render::legend` (pure); this only lays it out and
//! paints it. The formulas are typeset (view-2d.md, decision 3) by the app's one painter, in
//! the editor's mono font: italic variables, upright function names, real superscripts and
//! stacked fractions.

use std::sync::Arc;

use document::Document;
use eframe::egui::{self, Color32, FontId, Galley, Pos2, Rect, Stroke};
use render::Legend;
use typeset::Layout;

use super::overlay::{PlaneToScreen, color32};
use crate::display_math::label_math;
use crate::typeset_paint::Typeface;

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
/// Between rows, so a stacked fraction does not touch its neighbours.
const ROW_GAP: f32 = 2.0;
/// How far above its baseline a row's swatch sits, in ems: the middle of lower-case letters.
const SWATCH_RISE: f32 = 0.28;

const HEADER_COLOR: Color32 = Color32::from_gray(200);
const VALUE_COLOR: Color32 = Color32::from_gray(230);
const PANEL: Color32 = Color32::from_black_alpha(170);

fn font() -> FontId {
    FontId::monospace(FONT_SIZE)
}

/// Where a galley's first line sits its baseline, from its top.
fn baseline_of(galley: &Galley) -> f32 {
    galley
        .rows
        .first()
        .map_or(galley.size().y, |row| row.pos.y + row.glyphs.first().map_or(row.row.size.y, |g| g.pos.y))
}

/// One row, laid out: its formula (typeset), its value, and its height above and below the
/// baseline both share.
struct Prepared {
    formula: Layout,
    value: Option<Arc<Galley>>,
    ascent: f32,
    descent: f32,
}

/// A dot on each curve at the cursor, then the panel. `doc`: the definitions the formulas
/// are read against.
pub fn legend(painter: &egui::Painter, map: PlaneToScreen, legend: &Legend, doc: &Document) {
    for row in &legend.rows {
        if let Some((h, v)) = row.marker {
            let at = map.point(h, v);
            painter.circle(at, 4.0, color32(row.color), Stroke::new(1.5, Color32::from_gray(20)));
        }
    }

    let typeface = Typeface::mono();
    // a plain line of text, for the rows' least height and the baseline they share
    let line = painter.layout_no_wrap("x".to_string(), font(), VALUE_COLOR);
    let (line_ascent, line_descent) = (baseline_of(&line), line.size().y - baseline_of(&line));

    let header =
        legend.header.as_ref().map(|text| painter.layout_no_wrap(text.clone(), font(), HEADER_COLOR));
    let rows: Vec<Prepared> = legend
        .rows
        .iter()
        .map(|row| {
            let formula = typeface.layout(&label_math(doc, &row.formula), FONT_SIZE);
            let value =
                row.value.as_ref().map(|text| painter.layout_no_wrap(text.clone(), font(), VALUE_COLOR));
            let (mut ascent, mut descent) =
                (line_ascent.max(formula.ascent), line_descent.max(formula.descent));
            if let Some(value) = &value {
                let base = baseline_of(value);
                ascent = ascent.max(base);
                descent = descent.max(value.size().y - base);
            }
            Prepared { formula, value, ascent, descent }
        })
        .collect();
    if header.is_none() && rows.is_empty() {
        return;
    }

    let formula_width = rows.iter().map(|r| r.formula.width).fold(0.0, f32::max);
    let value_width = rows.iter().filter_map(|r| r.value.as_ref()).map(|v| v.size().x).fold(0.0, f32::max);
    let header_width = header.as_ref().map_or(0.0, |h| h.size().x);
    let row_width =
        SWATCH + GAP + formula_width + if value_width > 0.0 { COLUMN_GAP + value_width } else { 0.0 };
    let width = row_width.max(header_width) + 2.0 * PAD;
    let header_height = header.as_ref().map_or(0.0, |h| h.size().y + HEADER_GAP);
    let rows_height: f32 = rows.iter().map(|r| r.ascent + r.descent + ROW_GAP).sum();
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
    for (row, prepared) in legend.rows.iter().zip(rows) {
        let baseline = y + prepared.ascent;
        let left = panel.left() + PAD;
        let swatch_y = baseline - SWATCH_RISE * FONT_SIZE;
        painter.line_segment(
            [Pos2::new(left, swatch_y), Pos2::new(left + SWATCH, swatch_y)],
            Stroke::new(2.5, color32(row.color)),
        );
        let origin = Pos2::new(left + SWATCH + GAP, baseline - prepared.formula.ascent);
        typeface.paint(painter, origin, &prepared.formula, VALUE_COLOR);
        if let Some(value) = prepared.value {
            let x = panel.right() - PAD - value.size().x;
            let top = baseline - baseline_of(&value);
            painter.galley(Pos2::new(x, top), value, VALUE_COLOR);
        }
        y += prepared.ascent + prepared.descent + ROW_GAP;
    }
}
