//! The colorbar of a filled contour in a 2D view: a vertical strip at the view's right edge,
//! one block per band in its colour (heights in proportion to the values they cover), the
//! least value at the foot and the greatest at the top. What it shows comes from
//! `render::colorbar` (pure), computed over the sampling window the bands were cut from, and
//! kept between frames while the plot and the window stay the same.

use document::{Document, ObjectId, Plot, PlotKind, format_g};
use eframe::egui::{self, Color32, FontId, Pos2, Rect, Stroke};
use render::{Colorbar, Region, SampleWindow};

use super::overlay::color32;

const BAR_WIDTH: f32 = 14.0;
const BAR_HEIGHT: f32 = 170.0;
const MARGIN: f32 = 10.0;
/// Between the bar's foot and the view's bottom: clear of the horizontal axis's name.
const FOOT: f32 = 56.0;
const PAD: f32 = 6.0;
const PANEL: Color32 = Color32::from_black_alpha(170);
const TEXT: Color32 = Color32::from_gray(230);

#[derive(Default)]
pub struct ColorbarCache {
    cached: Option<((Plot, SampleWindow), Option<Colorbar>)>,
}

impl ColorbarCache {
    /// The colorbar of the document's last visible contour (drawn over the others), over `window`.
    pub fn bar(&mut self, doc: &Document, window: SampleWindow) -> Option<(ObjectId, &Colorbar)> {
        let (id, plot) =
            doc.visible_plots().filter(|(_, p)| matches!(p.kind(), PlotKind::Contour { .. })).last()?;
        let key = (plot.clone(), window);
        if self.cached.as_ref().is_none_or(|(k, _)| *k != key) {
            let region =
                Region::Plane { plane: window.plane, h_range: window.h_range, v_range: window.v_range };
            let bar = render::colorbar(plot, region);
            self.cached = Some((key, bar));
        }
        self.cached.as_ref().and_then(|(_, bar)| bar.as_ref()).map(|bar| (id, bar))
    }
}

/// Paint `bar` in the view's bottom right corner.
pub fn paint(painter: &egui::Painter, rect: Rect, bar: &Colorbar) {
    let font = FontId::proportional(12.0);
    let text = |value: f64| format_g(value + 0.0, 4);
    let (low, high) = (
        painter.layout_no_wrap(text(bar.min), font.clone(), TEXT),
        painter.layout_no_wrap(text(bar.max), font, TEXT),
    );
    let label_width = low.size().x.max(high.size().x);
    let width = label_width + 6.0 + BAR_WIDTH + 2.0 * PAD;
    let panel = Rect::from_min_size(
        Pos2::new(rect.right() - MARGIN - width, rect.bottom() - FOOT - BAR_HEIGHT - 2.0 * PAD),
        egui::vec2(width, BAR_HEIGHT + 2.0 * PAD),
    );
    painter.rect_filled(panel, 4.0, PANEL);
    let strip = Rect::from_min_size(
        Pos2::new(panel.right() - PAD - BAR_WIDTH, panel.top() + PAD),
        egui::vec2(BAR_WIDTH, BAR_HEIGHT),
    );
    let span = (bar.max - bar.min).max(f64::MIN_POSITIVE);
    let y_of = |value: f64| strip.bottom() - ((value - bar.min) / span) as f32 * BAR_HEIGHT;
    for &(color, lo, hi) in &bar.bands {
        let block = Rect::from_min_max(Pos2::new(strip.left(), y_of(hi)), Pos2::new(strip.right(), y_of(lo)));
        if block.height() > 0.0 {
            painter.rect_filled(block, 0.0, color32(color));
        }
    }
    painter.rect_stroke(strip, 0.0, Stroke::new(1.0, Color32::from_gray(120)), egui::StrokeKind::Outside);
    let right = strip.left() - 6.0;
    let low_height = low.size().y;
    painter.galley(Pos2::new(right - low.size().x, strip.bottom() - low_height), low, TEXT);
    painter.galley(Pos2::new(right - high.size().x, strip.top()), high, TEXT);
}
