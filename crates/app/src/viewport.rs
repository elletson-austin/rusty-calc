//! The viewport: where the plots are drawn. A placeholder until P4 adds the wgpu renderer;
//! for now it says which view is active and what would be drawn.

use document::{Document, ViewMode};
use eframe::egui;

pub fn show(ui: &mut egui::Ui, doc: &Document) {
    let view = match doc.view().mode {
        ViewMode::ThreeD => "3D view".to_string(),
        ViewMode::Plane(plane) => format!("2D view ({} plane)", plane.name().to_uppercase()),
    };
    let plots = doc.plots().count();
    ui.centered_and_justified(|ui| {
        ui.label(
            egui::RichText::new(format!(
                "{view}\n{plots} plot(s)\n\nDrawing arrives with the wgpu viewport (P4)."
            ))
            .weak(),
        );
    });
}
