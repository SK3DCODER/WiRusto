#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
#[path = "../../shared/appearance.rs"]
mod appearance;
#[path = "../../shared/caption.rs"]
mod caption;
#[path = "../../shared/fonts.rs"]
mod fonts;
mod fs_ops;
mod icons;
mod preview;
mod search;
mod selection;
mod settings;
#[cfg(windows)]
mod shell;
mod theme;
mod transfer;

use eframe::egui;

fn load_icon() -> egui::IconData {
    let rgba = include_bytes!("../assets/explorer.rgba").to_vec();
    egui::IconData {
        rgba,
        width: 64,
        height: 64,
    }
}

fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Проводник WiRusto")
            .with_decorations(false)
            .with_transparent(true)
            .with_icon(load_icon())
            .with_inner_size([1020.0, 620.0])
            .with_min_inner_size([640.0, 400.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Проводник WiRusto",
        opts,
        Box::new(|cc| Ok(Box::new(app::Explorer::new(cc)))),
    )
}
