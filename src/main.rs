// Do not open a console window behind the app in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod db;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([860.0, 520.0])
            .with_min_inner_size([680.0, 320.0]),
        ..Default::default()
    };
    eframe::run_native(
        "ISAPIFREXITIP Manager",
        options,
        Box::new(|_cc| Ok(Box::new(app::App::new()))),
    )
}
