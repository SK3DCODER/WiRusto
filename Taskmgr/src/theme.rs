use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, Rounding, Stroke, Visuals};

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub bar_bg: Color32,
    pub tab_inactive: Color32,
    pub border: Color32,
    pub grid: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub group_blue: Color32,
    pub hover: Color32,
    pub selected: Color32,
    pub sidebar_sel: Color32,
    pub btn_bg: Color32,
    pub btn_border: Color32,
    pub btn_disabled_text: Color32,
}

impl Palette {
    pub fn get(dark: bool) -> Self {
        if dark {
            Self {
                dark: true,
                bg: Color32::from_rgb(30, 30, 30),
                bar_bg: Color32::from_rgb(40, 40, 40),
                tab_inactive: Color32::from_rgb(45, 45, 45),
                border: Color32::from_rgb(68, 68, 68),
                grid: Color32::from_rgb(52, 52, 52),
                text: Color32::from_rgb(235, 235, 235),
                text_dim: Color32::from_rgb(160, 160, 160),
                group_blue: Color32::from_rgb(102, 178, 255),
                hover: Color32::from_rgb(50, 62, 74),
                selected: Color32::from_rgb(38, 79, 120),
                sidebar_sel: Color32::from_rgb(58, 58, 58),
                btn_bg: Color32::from_rgb(55, 55, 55),
                btn_border: Color32::from_rgb(90, 90, 90),
                btn_disabled_text: Color32::from_rgb(115, 115, 115),
            }
        } else {
            Self {
                dark: false,
                bg: Color32::WHITE,
                bar_bg: Color32::from_rgb(240, 240, 240),
                tab_inactive: Color32::from_rgb(240, 240, 240),
                border: Color32::from_rgb(217, 217, 217),
                grid: Color32::from_rgb(229, 229, 229),
                text: Color32::from_rgb(24, 24, 24),
                text_dim: Color32::from_rgb(100, 100, 100),
                group_blue: Color32::from_rgb(0, 51, 153),
                hover: Color32::from_rgb(229, 243, 255),
                selected: Color32::from_rgb(204, 232, 255),
                sidebar_sel: Color32::from_rgb(218, 218, 218),
                btn_bg: Color32::from_rgb(225, 225, 225),
                btn_border: Color32::from_rgb(173, 173, 173),
                btn_disabled_text: Color32::from_rgb(131, 131, 131),
            }
        }
    }

    pub fn heat(&self, ratio: f32) -> Color32 {
        let r = ratio.clamp(0.0, 1.0);
        if self.dark {
            if r < 0.01 { Color32::from_rgb(44, 42, 34) }
            else if r < 0.15 { Color32::from_rgb(66, 58, 36) }
            else if r < 0.35 { Color32::from_rgb(92, 74, 34) }
            else if r < 0.65 { Color32::from_rgb(122, 88, 28) }
            else { Color32::from_rgb(156, 98, 22) }
        } else if r < 0.002 { Color32::from_rgb(255, 249, 222) }
        else if r < 0.03 { Color32::from_rgb(255, 244, 196) }
        else if r < 0.12 { Color32::from_rgb(252, 235, 166) }
        else if r < 0.30 { Color32::from_rgb(249, 214, 134) }
        else if r < 0.60 { Color32::from_rgb(244, 189, 98) }
        else { Color32::from_rgb(236, 158, 60) }
    }
}

pub fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    if let Ok(bytes) = std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf") {
        fonts.font_data.insert("segoe".to_owned(), FontData::from_owned(bytes));
        if let Some(fam) = fonts.families.get_mut(&FontFamily::Proportional) {
            fam.insert(0, "segoe".to_owned());
        }
        if let Some(fam) = fonts.families.get_mut(&FontFamily::Monospace) {
            fam.push("segoe".to_owned());
        }
    }
    ctx.set_fonts(fonts);
    let ppp = ctx.pixels_per_point();
    if (ppp - ppp.round()).abs() > 0.01 && ppp >= 1.0 {
        ctx.set_pixels_per_point(ppp.round().max(1.0));
    }
}

pub fn apply_visuals(ctx: &egui::Context, p: Palette) {
    let mut v = if p.dark { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = p.bg;
    v.window_fill = p.bg;
    v.window_rounding = Rounding::ZERO;
    v.menu_rounding = Rounding::ZERO;
    v.override_text_color = Some(p.text);
    v.widgets.noninteractive.bg_fill = p.bg;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.noninteractive.rounding = Rounding::ZERO;
    v.widgets.inactive.bg_fill = p.btn_bg;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.btn_border);
    v.widgets.inactive.rounding = Rounding::ZERO;
    v.widgets.hovered.bg_fill = p.hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0, 120, 215));
    v.widgets.hovered.rounding = Rounding::ZERO;
    v.widgets.active.bg_fill = p.selected;
    v.widgets.active.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0, 84, 153));
    v.widgets.active.rounding = Rounding::ZERO;
    v.selection.bg_fill = p.selected;
    v.selection.stroke = Stroke::new(1.0, Color32::from_rgb(0, 120, 215));
    ctx.set_visuals(v);
}
