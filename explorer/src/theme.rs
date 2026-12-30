use crate::settings::Theme;
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, Rounding, Stroke, Visuals};

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub sidebar: Color32,
    pub ribbon: Color32,
    pub tabbar: Color32,
    pub status: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub hover: Color32,
    pub select: Color32,
    pub select_border: Color32,
    pub accent: Color32,
    pub input_bg: Color32,
    pub bar_bg: Color32,
    pub bar_fill: Color32,
    pub bar_full: Color32,
}

impl Palette {
    pub fn from_theme(t: Theme) -> Self {
        match t {
            Theme::Light => Self {
                bg: Color32::WHITE,
                sidebar: Color32::from_rgb(245, 246, 247),
                ribbon: Color32::from_rgb(245, 246, 247),
                tabbar: Color32::WHITE,
                status: Color32::WHITE,
                border: Color32::from_rgb(218, 220, 224),
                text: Color32::from_rgb(28, 28, 28),
                text_dim: Color32::from_rgb(100, 100, 100),
                hover: Color32::from_rgb(229, 243, 255),
                select: Color32::from_rgb(204, 232, 255),
                select_border: Color32::from_rgb(153, 209, 255),
                accent: Color32::from_rgb(0, 120, 215),
                input_bg: Color32::WHITE,
                bar_bg: Color32::from_rgb(230, 230, 230),
                bar_fill: Color32::from_rgb(38, 160, 218),
                bar_full: Color32::from_rgb(218, 38, 38),
            },
            Theme::Dark => Self {
                bg: Color32::from_rgb(25, 25, 25),
                sidebar: Color32::from_rgb(32, 32, 32),
                ribbon: Color32::from_rgb(45, 45, 45),
                tabbar: Color32::from_rgb(30, 30, 30),
                status: Color32::from_rgb(30, 30, 30),
                border: Color32::from_rgb(60, 60, 60),
                text: Color32::from_rgb(255, 255, 255),
                text_dim: Color32::from_rgb(204, 204, 204),
                hover: Color32::from_rgb(56, 56, 56),
                select: Color32::from_rgb(68, 92, 114),
                select_border: Color32::from_rgb(98, 148, 192),
                accent: Color32::from_rgb(0, 120, 215),
                input_bg: Color32::from_rgb(35, 35, 35),
                bar_bg: Color32::from_rgb(60, 60, 60),
                bar_fill: Color32::from_rgb(38, 160, 218),
                bar_full: Color32::from_rgb(220, 68, 55),
            },
        }
    }
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();
    if let Ok(bytes) = std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf") {
        defs.font_data.insert("segoe".to_owned(), FontData::from_owned(bytes));
        defs.families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "segoe".to_owned());
        defs.families
            .entry(FontFamily::Monospace)
            .or_default()
            .push("segoe".to_owned());
    }
    ctx.set_fonts(defs);
}

pub fn apply(ctx: &egui::Context, p: Palette, theme: Theme) {
    let ppp = ctx.pixels_per_point().round().max(1.0);
    if (ctx.pixels_per_point() - ppp).abs() > 0.01 {
        ctx.set_pixels_per_point(ppp);
    }
    let mut v = match theme {
        Theme::Light => Visuals::light(),
        Theme::Dark => Visuals::dark(),
    };
    v.panel_fill = p.bg;
    v.window_fill = p.bg;
    v.window_rounding = Rounding::ZERO;
    v.menu_rounding = Rounding::ZERO;
    v.window_stroke = Stroke::new(1.0_f32, p.border);
    v.widgets.noninteractive.rounding = Rounding::ZERO;
    v.widgets.inactive.rounding = Rounding::ZERO;
    v.widgets.hovered.rounding = Rounding::ZERO;
    v.widgets.active.rounding = Rounding::ZERO;
    v.widgets.inactive.bg_fill = Color32::TRANSPARENT;
    v.widgets.hovered.bg_fill = p.hover;
    v.widgets.active.bg_fill = p.select;
    v.selection.bg_fill = p.select;
    v.selection.stroke = Stroke::new(1.0_f32, p.select_border);
    ctx.set_visuals(v);
}
