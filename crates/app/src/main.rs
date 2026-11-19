use eframe::egui;
use rusty_calc::{CalcApp, app::TITLE};

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default().with_title(TITLE).with_inner_size([1280.0, 800.0]),
        ..Default::default()
    };
    eframe::run_native(TITLE, options, Box::new(|_cc| Ok(Box::new(CalcApp::default()))))
}
