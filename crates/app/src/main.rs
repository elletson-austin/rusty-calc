use eframe::egui;
use rusty_calc::{CalcApp, app::TITLE, files};

fn main() -> eframe::Result {
    // `rusty-calc hw3.calc` (or double-clicking a file associated with the app) opens it
    #[allow(clippy::disallowed_methods)] // the binary reads its own command line
    let file = std::env::args().nth(1);
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default().with_title(TITLE).with_inner_size([1280.0, 800.0]),
        ..Default::default()
    };
    eframe::run_native(
        TITLE,
        options,
        Box::new(move |cc| {
            let mut app = CalcApp::new(cc);
            if let Some(file) = file {
                app.open(&files::calc_path(&file, &files::startup_folder()));
            }
            Ok(Box::new(app))
        }),
    )
}
