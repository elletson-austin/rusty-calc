//! The legend panel, top right: in 3D only a modulus surface's key and value. In 2D: the cursor's x, then a row per plot (a short line
//! in its color, its formula, its value at the cursor right-aligned), and a dot on each curve
//! at the cursor. What it says comes from `render::legend` (pure); this only lays it out and
//! paints it. The formulas are typeset (view-2d.md, decision 3) by the app's one painter, in
//! the editor's mono font: italic variables, upright function names, real superscripts and
//! stacked fractions.

use std::sync::Arc;

use document::Document;
use eframe::egui::{self, Color32, FontId, Galley, Pos2, Rect, Stroke};
use render::{Legend, LegendPicture};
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
/// Over a picture, whose colors and numbers would read through it.
const PICTURE_PANEL: Color32 = Color32::from_black_alpha(230);
/// A picture's bar: how wide at least, how high, and the size of the words around it.
const BAR_WIDTH: f32 = 220.0;
const BAR_HEIGHT: f32 = 10.0;
const BAR_FONT: f32 = 11.0;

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
    picture: Option<PreparedPicture>,
}

/// A picture's part, laid out: the counts along its bar, what black means, and the cursor's
/// point.
struct PreparedPicture {
    marks: Vec<(f32, Arc<Galley>)>,
    inside: Arc<Galley>,
    /// Where `inside` starts: after its swatch, when it has one.
    inside_x: f32,
    at: Option<Arc<Galley>>,
}

impl PreparedPicture {
    fn new(painter: &egui::Painter, picture: &LegendPicture) -> PreparedPicture {
        let text = |text: String, color| painter.layout_no_wrap(text, FontId::monospace(BAR_FONT), color);
        PreparedPicture {
            marks: picture
                .bar
                .marks
                .iter()
                .map(|(at, words)| (*at as f32, text(words.clone(), HEADER_COLOR)))
                .collect(),
            inside: text(picture.bar.inside_label.clone(), HEADER_COLOR),
            inside_x: picture.bar.inside.map_or(0.0, |_| SWATCH + GAP),
            at: picture.at.clone().map(|at| text(at, VALUE_COLOR)),
        }
    }

    fn width(&self) -> f32 {
        let inside = self.inside_x + self.inside.size().x;
        BAR_WIDTH.max(inside).max(self.at.as_ref().map_or(0.0, |g| g.size().x))
    }

    fn height(&self) -> f32 {
        let marks = self.marks.first().map_or(0.0, |(_, g)| g.size().y);
        let at = self.at.as_ref().map_or(0.0, |g| g.size().y + ROW_GAP);
        BAR_HEIGHT + marks + ROW_GAP + self.inside.size().y + at + HEADER_GAP
    }

    /// Drawn with its top left corner at `at`, `width` wide.
    fn paint(self, painter: &egui::Painter, at: Pos2, width: f32, picture: &LegendPicture) {
        let colors = &picture.bar.colors;
        let part = width / colors.len().max(1) as f32;
        for (i, color) in colors.iter().enumerate() {
            let left = Pos2::new(at.x + i as f32 * part, at.y);
            let strip = Rect::from_min_size(left, egui::vec2(part + 0.5, BAR_HEIGHT));
            painter.rect_filled(strip, 0.0, color32(*color));
        }
        let mut y = at.y + BAR_HEIGHT;
        let mut taken = f32::NEG_INFINITY;
        let mut mark_height = 0.0;
        for (along, galley) in self.marks {
            let size = galley.size();
            let x = (at.x + along * width - size.x / 2.0).clamp(at.x, at.x + width - size.x);
            mark_height = size.y;
            // a number that would run into the one before is left out
            if x > taken + 3.0 {
                taken = x + size.x;
                painter.galley(Pos2::new(x, y), galley, HEADER_COLOR);
            }
        }
        y += mark_height + ROW_GAP;
        let height = self.inside.size().y;
        if let Some(color) = picture.bar.inside {
            let square = Rect::from_min_size(Pos2::new(at.x, y + 1.0), egui::vec2(SWATCH, height - 2.0));
            let edge = Stroke::new(1.0, HEADER_COLOR);
            painter.rect(square, 0.0, color32(color), edge, egui::StrokeKind::Inside);
        }
        painter.galley(Pos2::new(at.x + self.inside_x, y), self.inside, HEADER_COLOR);
        y += height + ROW_GAP;
        if let Some(galley) = self.at {
            painter.galley(Pos2::new(at.x, y), galley, VALUE_COLOR);
        }
    }
}

/// A dot where a value is read, in its plot's color.
pub fn dot(painter: &egui::Painter, at: Pos2, color: document::Color) {
    painter.circle(at, 4.0, color32(color), Stroke::new(1.5, Color32::from_gray(20)));
}

/// A dot on each curve at the cursor (a 2D view's).
pub fn markers(painter: &egui::Painter, map: PlaneToScreen, legend: &Legend) {
    for row in &legend.rows {
        if let Some((h, v)) = row.marker {
            dot(painter, map.point(h, v), row.color);
        }
    }
}

/// The panel, in the top right of `rect`. `doc`: the definitions the formulas are read
/// against.
pub fn legend(painter: &egui::Painter, rect: Rect, legend: &Legend, doc: &Document) {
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
            let picture = row.picture.as_ref().map(|p| PreparedPicture::new(painter, p));
            Prepared { formula, value, ascent, descent, picture }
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
    let picture_width =
        rows.iter().filter_map(|r| r.picture.as_ref()).map(PreparedPicture::width).fold(0.0, f32::max);
    let width = row_width.max(header_width).max(picture_width) + 2.0 * PAD;
    let header_height = header.as_ref().map_or(0.0, |h| h.size().y + HEADER_GAP);
    let rows_height: f32 = rows
        .iter()
        .map(|r| r.ascent + r.descent + ROW_GAP + r.picture.as_ref().map_or(0.0, PreparedPicture::height))
        .sum();
    let height = header_height + rows_height + 2.0 * PAD;

    let panel = Rect::from_min_size(
        Pos2::new(rect.right() - width - MARGIN, rect.top() + MARGIN),
        egui::vec2(width, height),
    );
    let over_picture = legend.rows.iter().any(|row| row.picture.is_some());
    painter.rect_filled(panel, 4.0, if over_picture { PICTURE_PANEL } else { PANEL });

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
        if let (Some(laid), Some(picture)) = (prepared.picture, &row.picture) {
            let height = laid.height();
            laid.paint(painter, Pos2::new(left, y), width - 2.0 * PAD, picture);
            y += height;
        }
    }
}
