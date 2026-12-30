use crate::settings::Theme;
use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, Rounding, Stroke, Visuals,
};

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
                sidebar: Color32::WHITE,
                ribbon: Color32::from_rgb(239, 244, 249),
                tabbar: Color32::from_rgb(220, 232, 246),
                status: Color32::WHITE,
                border: Color32::from_rgb(231, 231, 231),
                text: Color32::from_rgb(28, 28, 28),
                text_dim: Color32::from_rgb(100, 100, 100),
                hover: Color32::from_rgb(244, 244, 244),
                select: Color32::from_rgb(215, 235, 252),
                select_border: Color32::from_rgb(153, 209, 255),
                accent: Color32::from_rgb(0, 103, 192),
                input_bg: Color32::WHITE,
                bar_bg: Color32::from_rgb(230, 230, 230),
                bar_fill: Color32::from_rgb(38, 160, 218),
                bar_full: Color32::from_rgb(218, 38, 38),
            },
            Theme::Dark => Self {
                bg: Color32::from_rgb(32, 32, 32),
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
                accent: Color32::from_rgb(96, 205, 255),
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
        defs.font_data
            .insert("segoe".to_owned(), FontData::from_owned(bytes));
        defs.families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "segoe".to_owned());
        defs.families
            .entry(FontFamily::Monospace)
            .or_default()
            .push("segoe".to_owned());
    }
    // This subset uses the same code points as Segoe Fluent Icons.
    defs.font_data.insert(
        "fluent".into(),
        FontData::from_static(include_bytes!("../assets/fluent-subset.ttf")),
    );
    defs.families
        .insert(FontFamily::Name("fluent".into()), vec!["fluent".into()]);
    defs.families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "fluent".into());
    ctx.set_fonts(defs);
}

pub fn apply(ctx: &egui::Context, p: Palette, theme: Theme) {
    let mut v = match theme {
        Theme::Light => Visuals::light(),
        Theme::Dark => Visuals::dark(),
    };
    v.panel_fill = p.bg;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, p.border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1_f32, p.text_dim);
    v.window_fill = p.bg;
    v.window_rounding = Rounding::same(5.);
    v.menu_rounding = Rounding::same(5.);
    v.window_stroke = Stroke::new(1.0_f32, p.border);
    v.widgets.noninteractive.rounding = Rounding::same(5.);
    v.widgets.inactive.rounding = Rounding::same(5.);
    v.widgets.hovered.rounding = Rounding::same(5.);
    v.widgets.active.rounding = Rounding::same(5.);
    v.widgets.inactive.bg_fill = Color32::TRANSPARENT;
    v.widgets.hovered.bg_fill = p.hover;
    v.widgets.active.bg_fill = p.select;
    v.selection.bg_fill = p.select;
    v.selection.stroke = Stroke::new(1.0_f32, p.select_border);
    v.override_text_color = Some(p.text);
    v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    v.widgets.hovered.weak_bg_fill = p.hover;
    v.widgets.active.weak_bg_fill = p.select;
    v.extreme_bg_color = p.input_bg;
    ctx.set_visuals(v);
}
