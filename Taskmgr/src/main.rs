#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod icons;
mod model;
mod other_tabs;
mod perf_tab;
mod process_tab;
mod props_dialog;
mod settings;
mod theme;

fn main() -> eframe::Result {
    let icon = eframe::egui::IconData {
        rgba: include_bytes!("../assets/taskmgr.rgba").to_vec(),
        width: 64,
        height: 64,
    };
    eframe::run_native(
        "Диспетчер задач",
        eframe::NativeOptions {
            viewport: eframe::egui::ViewportBuilder::default()
                .with_inner_size([920.0, 620.0])
                .with_min_inner_size([680.0, 440.0])
                .with_icon(icon),
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(app::TaskManager::new(cc)))),
    )
}
