#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod brand;
mod config;
mod donation;
mod i18n;
mod library;
mod lyrics;
mod metadata;
mod playlists;
mod storage;
mod system_integration;
mod ui;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(brand::NAME)
        .with_inner_size([1120.0, 720.0])
        .with_min_inner_size([860.0, 540.0])
        .with_drag_and_drop(true);
    if let Some((rgba, width, height)) = brand::logo(256) {
        viewport = viewport.with_icon(egui::IconData { rgba, width, height });
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        brand::NAME,
        options,
        Box::new(|cc| Ok(Box::new(ui::App::new(cc)))),
    )
}
