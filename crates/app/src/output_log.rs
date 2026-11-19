//! The read-only log of what the app did. Errors are red; the newest line stays in view.

use document::{Level, Message};
use eframe::egui;

const INFO: egui::Color32 = egui::Color32::from_rgb(0xF0, 0xF0, 0xF0);
const ERROR: egui::Color32 = egui::Color32::from_rgb(0xFF, 0x6B, 0x6B);

pub fn show(ui: &mut egui::Ui, log: &[Message]) {
    egui::ScrollArea::vertical().auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
        for message in log {
            let color = match message.level {
                Level::Info => INFO,
                Level::Error => ERROR,
            };
            ui.label(egui::RichText::new(&message.text).monospace().color(color));
        }
    });
}
