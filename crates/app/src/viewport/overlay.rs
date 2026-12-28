//! Text drawn over the view with egui's painter: the labels meshes carry (grid numbers,
//! plot names) and axis names. What the text says and where it's
//! anchored comes from `render` (pure); this only places and draws it.

use document::{Color, Plane};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect};
use render::{Frame, Label, Place, Range, label_corners, number_position};

const TEXT: Color32 = Color32::from_rgb(200, 200, 200);
/// The view's background (gpu.rs's clear colour, 0.1 grey), behind numbers on lines.
const BACKGROUND: Color32 = Color32::from_rgb(0x15, 0x16, 0x17); // gpu.rs's BACKGROUND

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

/// The labels that came with this frame's meshes (and the hovered curve's marks'), each
/// placed by its `Place`. A label whose anchor is out of view (or behind the camera) isn't
/// drawn.
pub fn labels<'a>(
    painter: &egui::Painter,
    rect: Rect,
    frame: &Frame,
    labels: impl Iterator<Item = &'a Label>,
) {
    // names beside dots are kept off each other (render's rule)
    let labels: Vec<&Label> = labels.collect();
    let size = (f64::from(rect.width()), f64::from(rect.height()));
    let width = |label: &Label| {
        let galley = painter.layout_no_wrap(label.text.clone(), placed_font(label.place), TEXT);
        f64::from(galley.size().x)
    };
    let corners = label_corners(&labels, |anchor| frame.world_to_screen(anchor), width, size);
    for (label, corner) in labels.into_iter().zip(corners) {
        let Some((x, y)) = frame.world_to_screen(label.anchor) else { continue };
        let at = rect.min + egui::vec2(x as f32, y as f32);
        let color = color32(label.color);
        match label.place {
            Place::AxisH | Place::AxisV => {
                // where the number goes is render's rule (the names beside dots keep off it)
                let galley = painter.layout_no_wrap(label.text.clone(), FontId::proportional(12.0), color);
                let text = (f64::from(galley.size().x), f64::from(galley.size().y));
                if let Some((left, top)) = number_position(label.place, (x, y), text, size) {
                    with_halo(painter, rect.min + egui::vec2(left as f32, top as f32), galley, color);
                }
            }
            Place::AboveLeft if rect.expand(0.5).contains(at) => {
                let Some(corner) = corner else { continue };
                let pos = at + egui::vec2(0.0, corner.down() as f32);
                let align = if corner.is_left() { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER };
                painter.text(pos, align, &label.text, placed_font(label.place), color);
            }
            Place::Mark if rect.expand(0.5).contains(at) => {
                let Some(corner) = corner else { continue };
                let galley = painter.layout_no_wrap(label.text.clone(), placed_font(label.place), color);
                let size = galley.size();
                let left = if corner.is_left() { -size.x } else { 0.0 };
                let top_left = at + egui::vec2(left, corner.down() as f32 - size.y / 2.0);
                with_halo(painter, top_left, galley, color);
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
            Place::AboveLeft | Place::Mark | Place::Dot | Place::OnLine | Place::Center | Place::Name => {} // out of view
        }
    }
}

/// The font of a label `label_corners` places (the others have their own).
fn placed_font(place: Place) -> FontId {
    match place {
        Place::Mark => FontId::proportional(11.0),
        Place::AboveLeft
        | Place::AxisH
        | Place::AxisV
        | Place::Dot
        | Place::OnLine
        | Place::Center
        | Place::Name => FontId::proportional(13.0),
    }
}

/// How far the halo reaches around a number, in points.
const HALO: f32 = 1.5;
/// The halo's color: the view's background, mostly opaque, so a curve under a number is dimmed
/// and the number stays readable.
const HALO_COLOR: Color32 = Color32::from_rgba_premultiplied(24, 24, 24, 230);

/// A number with a dark outline: the text drawn in the halo color 8 times around its place,
/// then once as itself.
pub(super) fn with_halo(
    painter: &egui::Painter,
    top_left: Pos2,
    galley: std::sync::Arc<egui::Galley>,
    color: Color32,
) {
    for (dx, dy) in
        [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (-0.7, -0.7), (0.7, -0.7), (-0.7, 0.7), (0.7, 0.7)]
    {
        let at = top_left + egui::vec2(dx, dy) * HALO;
        painter.galley_with_override_text_color(at, galley.clone(), HALO_COLOR);
    }
    painter.galley(top_left, galley, color);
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
