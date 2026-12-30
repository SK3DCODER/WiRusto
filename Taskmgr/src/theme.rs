use eframe::egui::*;
#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub rail: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub border: Color32,
    pub hover: Color32,
    pub selected: Color32,
    pub accent: Color32,
}
impl Palette {
    pub fn get(dark: bool) -> Self {
        let g = |v| Color32::from_gray(v);
        if dark {
            Self {
                dark,
                bg: g(41),
                rail: Color32::from_rgb(28, 32, 41),
                text: g(246),
                dim: g(191),
                border: g(61),
                hover: g(52),
                selected: g(65),
                accent: Color32::from_rgb(100, 202, 247),
            }
        } else {
            Self {
                dark,
                bg: g(255),
                rail: Color32::from_rgb(243, 246, 250),
                text: g(28),
                dim: g(92),
                border: g(231),
                hover: g(246),
                selected: Color32::from_rgb(226, 237, 247),
                accent: Color32::from_rgb(0, 102, 175),
            }
        }
    }
    pub fn heat(self, f: f32) -> Color32 {
        let t = f.clamp(0., 1.).sqrt();
        if self.dark {
            Color32::from_rgb(14, (53. + 67. * t) as u8, (72. + 103. * t) as u8)
        } else {
            Color32::from_rgb((228. - 130. * t) as u8, (245. - 45. * t) as u8, 255)
        }
    }
    pub fn apply(self, ctx: &Context) {
        let mut v = if self.dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        v.panel_fill = self.bg;
        v.window_fill = self.bg;
        v.extreme_bg_color = self.bg;
        v.window_rounding = Rounding::same(8.);
        v.menu_rounding = Rounding::same(6.);
        v.override_text_color = Some(self.text);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, self.border);
        v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        v.widgets.hovered.weak_bg_fill = self.hover;
        v.selection.bg_fill = self.selected;
        v.selection.stroke = Stroke::new(1_f32, self.text);
        v.widgets.inactive.fg_stroke = Stroke::new(1_f32, self.text);
        ctx.set_visuals(v)
    }
}
pub fn glyph(c: char) -> RichText {
    RichText::new(c).font(FontId::new(18., FontFamily::Name("fluent".into())))
}
