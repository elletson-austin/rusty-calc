//! Text drawn over the 2D view with egui's painter: grid numbers, axis names, plot labels,
//! and the hover readout. The readout's content comes from `render::readout` (pure); this
//! only places and draws it.

use document::{Color, Plane, format_g};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect};
use mathcore::Point;
use render::{GridLabels, Range, ReadoutLine};

const TEXT: Color32 = Color32::from_rgb(200, 200, 200);

/// Maps plane coordinates (h right, v up) to screen points inside `rect`.
#[derive(Debug, Clone, Copy)]
pub struct PlaneToScreen {
    pub rect: Rect,
    pub h_range: Range,
    pub v_range: Range,
}

impl PlaneToScreen {
    pub fn point(&self, h: f64, v: f64) -> Pos2 {
        let (h0, h1) = self.h_range;
        let (v0, v1) = self.v_range;
        let x = f64::from(self.rect.left()) + (h - h0) / (h1 - h0) * f64::from(self.rect.width());
        let y = f64::from(self.rect.bottom()) - (v - v0) / (v1 - v0) * f64::from(self.rect.height());
        Pos2::new(x as f32, y as f32)
    }
}

pub fn color32([r, g, b]: Color) -> Color32 {
    let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgb(byte(r), byte(g), byte(b))
}

/// A grid value as a short label: 0.30000000000000004 → "0.3", -0 → "0".
fn number(value: f64) -> String {
    let tidy: f64 = format!("{value:.10}").parse().expect("a formatted f64 parses");
    format_g(tidy + 0.0, 6)
}

/// Grid numbers along the bottom and left, and the axis names.
pub fn grid_labels(painter: &egui::Painter, map: PlaneToScreen, plane: Plane, labels: &GridLabels) {
    let rect = map.rect;
    let small = FontId::proportional(12.0);
    for &h in &labels.h {
        let at = map.point(h, map.v_range.0);
        if rect.x_range().contains(at.x) {
            painter.text(
                Pos2::new(at.x, rect.bottom() - 11.0),
                Align2::CENTER_CENTER,
                number(h),
                small.clone(),
                TEXT,
            );
        }
    }
    for &v in &labels.v {
        let at = map.point(map.h_range.0, v);
        if rect.y_range().contains(at.y) {
            painter.text(
                Pos2::new(rect.left() + 4.0, at.y),
                Align2::LEFT_CENTER,
                number(v),
                small.clone(),
                TEXT,
            );
        }
    }
    let (h_axis, v_axis, _) = plane.axes();
    let bold = FontId::proportional(15.0);
    painter.text(
        rect.right_bottom() + egui::vec2(-18.0, -30.0),
        Align2::CENTER_CENTER,
        h_axis.name(),
        bold.clone(),
        TEXT,
    );
    painter.text(rect.left_top() + egui::vec2(48.0, 14.0), Align2::CENTER_CENTER, v_axis.name(), bold, TEXT);
}

/// Each plot's text next to the end of its curve, if that end is in view.
pub fn plot_labels(
    painter: &egui::Painter,
    map: PlaneToScreen,
    plane: Plane,
    labels: &[(String, Color, Point)],
) {
    let (h_axis, v_axis, _) = plane.axes();
    for (text, color, anchor) in labels {
        let (h, v) = (anchor[h_axis.index()], anchor[v_axis.index()]);
        let inside =
            (map.h_range.0..=map.h_range.1).contains(&h) && (map.v_range.0..=map.v_range.1).contains(&v);
        if inside {
            let at = map.point(h, v) + egui::vec2(0.0, -14.0);
            painter.text(at, Align2::RIGHT_CENTER, text, FontId::proportional(13.0), color32(*color));
        }
    }
}

/// A dot on each curve at the cursor, and the readout lines in a box at the top right.
pub fn readout(painter: &egui::Painter, map: PlaneToScreen, lines: &[ReadoutLine]) {
    for line in lines {
        if let (Some((h, v)), Some(color)) = (line.marker, line.color) {
            let at = map.point(h, v);
            painter.circle(at, 4.0, color32(color), egui::Stroke::new(1.5, Color32::from_gray(20)));
        }
    }

    let font = FontId::monospace(13.0);
    let galleys: Vec<_> = lines
        .iter()
        .map(|line| {
            let color = line.color.map_or(Color32::from_gray(220), color32);
            painter.layout_no_wrap(line.text.clone(), font.clone(), color)
        })
        .collect();
    let pad = 8.0;
    let width = galleys.iter().map(|g| g.size().x).fold(0.0, f32::max) + 2.0 * pad;
    let height = galleys.iter().map(|g| g.size().y).sum::<f32>() + 2.0 * pad;
    let rect = map.rect;
    let bg = Rect::from_min_size(
        Pos2::new(rect.right() - width - 10.0, rect.top() + 10.0),
        egui::vec2(width, height),
    );
    painter.rect_filled(bg, 4.0, Color32::from_black_alpha(170));
    let mut y = bg.top() + pad;
    for galley in galleys {
        let line_height = galley.size().y;
        painter.galley(Pos2::new(bg.left() + pad, y), galley, Color32::PLACEHOLDER);
        y += line_height;
    }
}
