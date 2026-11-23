//! Text drawn over the view with egui's painter: the labels meshes carry (grid numbers,
//! plot names), axis names, and the hover readout. What the text says and where it's
//! anchored comes from `render` (pure); this only places and draws it.

use document::{Color, Plane};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect};
use render::{Frame, Label, Place, Range, ReadoutLine};

const TEXT: Color32 = Color32::from_rgb(200, 200, 200);
/// The view's background (gpu.rs's clear colour, 0.1 grey), behind numbers on lines.
const BACKGROUND: Color32 = Color32::from_gray(26);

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

/// The labels that came with this frame's meshes, each placed by its `Place`. A label
/// whose anchor is out of view (or behind the camera) isn't drawn.
pub fn labels<'a>(
    painter: &egui::Painter,
    rect: Rect,
    frame: &Frame,
    labels: impl Iterator<Item = &'a Label>,
) {
    for label in labels {
        let Some((x, y)) = frame.world_to_screen(label.anchor) else { continue };
        let at = rect.min + egui::vec2(x as f32, y as f32);
        let color = color32(label.color);
        match label.place {
            Place::BottomEdge if rect.x_range().contains(at.x) => {
                let pos = Pos2::new(at.x, rect.bottom() - 11.0);
                painter.text(pos, Align2::CENTER_CENTER, &label.text, FontId::proportional(12.0), color);
            }
            Place::LeftEdge if rect.y_range().contains(at.y) => {
                let pos = Pos2::new(rect.left() + 4.0, at.y);
                painter.text(pos, Align2::LEFT_CENTER, &label.text, FontId::proportional(12.0), color);
            }
            Place::AboveLeft if rect.expand(0.5).contains(at) => {
                let pos = at + egui::vec2(0.0, -14.0);
                painter.text(pos, Align2::RIGHT_CENTER, &label.text, FontId::proportional(13.0), color);
            }
            Place::Dot if rect.contains(at) => {
                painter.circle(at, 5.0, color, egui::Stroke::new(1.5, Color32::from_gray(20)));
            }
            Place::OnLine if rect.contains(at) => {
                // the number over a patch of the background, so the line breaks around it
                let font = FontId::proportional(12.0);
                let galley = painter.layout_no_wrap(label.text.clone(), font, color);
                let patch = Rect::from_center_size(at, galley.size() + egui::vec2(6.0, 2.0));
                painter.rect_filled(patch, 3.0, BACKGROUND);
                painter.galley(patch.center() - galley.size() / 2.0, galley, color);
            }
            Place::Center if rect.contains(at) => {
                painter.text(at, Align2::CENTER_CENTER, &label.text, FontId::proportional(12.0), color);
            }
            Place::Name if rect.contains(at) => {
                painter.text(at, Align2::CENTER_CENTER, &label.text, FontId::proportional(15.0), color);
            }
            Place::BottomEdge
            | Place::LeftEdge
            | Place::AboveLeft
            | Place::Dot
            | Place::OnLine
            | Place::Center
            | Place::Name => {} // out of view
        }
    }
}

/// The plane's axis names: the horizontal one at the bottom right, the vertical at the top left.
pub fn axis_names(painter: &egui::Painter, rect: Rect, plane: Plane) {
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
