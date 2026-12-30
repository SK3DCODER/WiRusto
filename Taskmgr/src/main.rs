#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
#[path = "../../shared/appearance.rs"]
mod appearance;
#[path = "../../shared/caption.rs"]
mod caption;
#[path = "../../shared/fonts.rs"]
mod fonts;
mod icons;
mod model;
mod other_tabs;
mod perf_tab;
mod process_tab;
mod settings;
mod theme;
#[cfg(windows)]
mod windows;

fn main() -> eframe::Result {
    let icon = eframe::egui::IconData {
        rgba: include_bytes!("../assets/taskmgr.rgba").to_vec(),
        width: 64,
        height: 64,
    };
    eframe::run_native(
        "Диспетчер задач WiRusto",
        eframe::NativeOptions {
            viewport: eframe::egui::ViewportBuilder::default()
                .with_decorations(false)
                .with_transparent(true)
                .with_inner_size([1024.0, 660.0])
                .with_min_inner_size([680.0, 440.0])
                .with_icon(icon),
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(app::TaskManager::new(cc)))),
    )
}
