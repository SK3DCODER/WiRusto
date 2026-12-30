use eframe::egui::{self, Context, Rounding, Stroke, Vec2, Window};
use crate::theme::Palette;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Rate { Fast, Medium, Slow }
impl Rate {
    pub fn seconds(self) -> f32 {
        match self { Self::Fast => 1.0, Self::Medium => 2.0, Self::Slow => 4.0 }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lang { Ru, En }
impl Lang {
    pub fn t<'a>(self, ru: &'a str, en: &'a str) -> &'a str {
        match self { Self::Ru => ru, Self::En => en }
    }
}

fn cfg_path() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("APPDATA").unwrap_or_else(|_| ".".to_owned())).join("taskmgr_rs.cfg")
}

pub fn load() -> (Rate, bool, Lang) {
    let (mut rate, mut dark, mut lang) = (Rate::Medium, false, Lang::Ru);
    if let Ok(text) = std::fs::read_to_string(cfg_path()) {
        for line in text.lines() {
            if let Some(v) = line.strip_prefix("rate=") {
                rate = match v.trim() { "fast" => Rate::Fast, "slow" => Rate::Slow, _ => Rate::Medium };
            } else if let Some(v) = line.strip_prefix("dark=") {
                dark = v.trim() == "1";
            } else if let Some(v) = line.strip_prefix("lang=") {
                lang = if v.trim() == "en" { Lang::En } else { Lang::Ru };
            }
        }
    }
    (rate, dark, lang)
}

pub fn save(rate: Rate, dark: bool, lang: Lang) {
    let r = match rate { Rate::Fast => "fast", Rate::Medium => "medium", Rate::Slow => "slow" };
    let d = if dark { "1" } else { "0" };
    let l = if lang == Lang::En { "en" } else { "ru" };
    let _ = std::fs::write(cfg_path(), format!("rate={r}\ndark={d}\nlang={l}\n"));
}

pub fn show(ctx: &Context, open: &mut bool, rate: &mut Rate, dark: &mut bool, lang: &mut Lang, pal: Palette) {
    Window::new(lang.t("Параметры", "Settings"))
        .open(open)
        .resizable(false)
        .collapsible(false)
        .fixed_size(Vec2::new(260.0, 150.0))
        .frame(egui::Frame::window(&ctx.style()).fill(pal.bg).stroke(Stroke::new(1.0, pal.border)).rounding(Rounding::ZERO).inner_margin(egui::Margin::same(12.0)))
        .show(ctx, |ui| {
            egui::Grid::new("settings_grid").num_columns(2).spacing([14.0, 10.0]).show(ui, |ui| {
                ui.label(lang.t("Обновление:", "Update speed:"));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    chip(ui, *rate == Rate::Fast, lang.t("Быстр.", "Fast"), pal).then(|| *rate = Rate::Fast);
                    chip(ui, *rate == Rate::Medium, lang.t("Сред.", "Med"), pal).then(|| *rate = Rate::Medium);
                    chip(ui, *rate == Rate::Slow, lang.t("Низк.", "Low"), pal).then(|| *rate = Rate::Slow);
                });
                ui.end_row();
                ui.label(lang.t("Тема:", "Theme:"));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    chip(ui, !*dark, lang.t("Светлая", "Light"), pal).then(|| *dark = false);
                    chip(ui, *dark, lang.t("Тёмная", "Dark"), pal).then(|| *dark = true);
                });
                ui.end_row();
                ui.label(lang.t("Язык:", "Language:"));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    chip(ui, *lang == Lang::Ru, "RU", pal).then(|| *lang = Lang::Ru);
                    chip(ui, *lang == Lang::En, "EN", pal).then(|| *lang = Lang::En);
                });
                ui.end_row();
            });
        });
}

fn chip(ui: &mut egui::Ui, active: bool, text: &str, pal: Palette) -> bool {
    let fill = if active { pal.selected } else { pal.btn_bg };
    let border = if active { egui::Color32::from_rgb(0, 120, 215) } else { pal.btn_border };
    ui.add(egui::Button::new(egui::RichText::new(text).color(pal.text).size(12.0)).fill(fill).stroke(Stroke::new(1.0, border)).rounding(Rounding::ZERO).min_size(Vec2::new(42.0, 22.0))).clicked()
}
