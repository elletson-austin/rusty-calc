//! Focus on hover in a 2D view: the curve under the cursor is drawn brighter and wider (a draw
//! item, `Frame::with_focus`) and its zeros, extrema and crossings are marked here, with small
//! labels. What the marks are comes from `render::focus` (pure, bounded); this keeps them
//! between frames, recomputing only when the hovered curve, the view or the plots change, and
//! paints them.

use document::{Document, ObjectId, Plane, Plot};
use eframe::egui::{self, Color32, FontId, Pos2, Stroke};
use render::Range;
use render::focus::{Mark, MarkKind, focus_marks};

use super::overlay::{PlaneToScreen, color32, with_halo};

/// What the marks were computed from: the same key, the same marks.
#[derive(PartialEq)]
struct Key {
    id: ObjectId,
    plane: Plane,
    h_range: Range,
    v_range: Range,
    plots: Vec<Plot>,
}

#[derive(Default)]
pub struct FocusMarks {
    cached: Option<(Key, Vec<Mark>)>,
}

impl FocusMarks {
    /// The marks on plot `id` in this view: the cached ones while nothing they depend on changed.
    pub fn marks(
        &mut self,
        doc: &Document,
        id: ObjectId,
        plane: Plane,
        h_range: Range,
        v_range: Range,
    ) -> &[Mark] {
        let plots: Vec<Plot> = doc.visible_plots().map(|(_, p)| p.clone()).collect();
        let key = Key { id, plane, h_range, v_range, plots };
        if self.cached.as_ref().is_none_or(|(k, _)| *k != key) {
            let marks = match doc.plot(id) {
                Some(target) => {
                    let others = doc.visible_plots().filter(|(i, _)| *i != id).map(|(_, p)| p);
                    focus_marks(target, others, plane, h_range, v_range)
                }
                None => Vec::new(),
            };
            self.cached = Some((key, marks));
        }
        self.cached.as_ref().map_or(&[], |(_, marks)| &marks[..])
    }
}

const LABEL_COLOR: Color32 = Color32::from_gray(235);

/// A dot at each mark with its label up and to the right: a white dot for a zero, the curve's
/// color for an extremum, a ring for a crossing.
pub fn paint(painter: &egui::Painter, map: PlaneToScreen, marks: &[Mark], color: document::Color) {
    let rect = map.rect;
    for mark in marks {
        let at = map.point(mark.point.0, mark.point.1);
        if !rect.contains(at) {
            continue;
        }
        let outline = Stroke::new(1.5, Color32::from_gray(20));
        match mark.kind {
            MarkKind::Zero => {
                painter.circle(at, 4.5, Color32::WHITE, outline);
            }
            MarkKind::Maximum | MarkKind::Minimum => {
                painter.circle(at, 4.5, color32(color), Stroke::new(1.5, Color32::WHITE));
            }
            MarkKind::Crossing => {
                painter.circle(at, 5.0, Color32::from_gray(20), Stroke::new(2.0, Color32::WHITE));
            }
        }
        let galley = painter.layout_no_wrap(mark.label.clone(), FontId::proportional(11.0), LABEL_COLOR);
        let size = galley.size();
        // up and to the right, or the other way when that would leave the view
        let mut top_left = at + egui::vec2(7.0, -7.0 - size.y);
        if top_left.x + size.x > rect.right() - 2.0 {
            top_left.x = at.x - 7.0 - size.x;
        }
        if top_left.y < rect.top() + 2.0 {
            top_left.y = at.y + 7.0;
        }
        with_halo(painter, Pos2::new(top_left.x, top_left.y), galley, LABEL_COLOR);
    }
}
