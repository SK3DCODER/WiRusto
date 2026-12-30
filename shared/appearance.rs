use eframe::egui::*;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq)]
pub struct Appearance {
    mode: u8,
    opacity: u8,
    accent: Color32,
    background: Option<Color32>,
    radius: u8,
    font: u8,
    spacing: u8,
    animation: u16,
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            mode: 0,
            opacity: 100,
            accent: Color32::from_rgb(72, 142, 224),
            background: None,
            radius: 7,
            font: 13,
            spacing: 5,
            animation: 85,
        }
    }
}
impl Appearance {
    fn path(profile: &str) -> PathBuf {
        let root = std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
            .unwrap_or_else(std::env::temp_dir);
        root.join("WiRusto")
            .join(format!("{profile}-appearance.txt"))
    }
    pub fn load(profile: &str) -> Self {
        let Ok(data) = std::fs::read_to_string(Self::path(profile)) else {
            return Self::default();
        };
        let mut values = data
            .split_whitespace()
            .filter_map(|v| v.parse::<u16>().ok());
        let mut result = Self::default();
        if let [Some(mode), Some(opacity), Some(red), Some(green), Some(blue), Some(radius), Some(font), Some(spacing), Some(animation)] =
            std::array::from_fn(|_| values.next())
        {
            result = Self {
                mode: mode.min(2) as u8,
                opacity: opacity.clamp(65, 100) as u8,
                accent: Color32::from_rgb(
                    red.min(255) as u8,
                    green.min(255) as u8,
                    blue.min(255) as u8,
                ),
                background: match (values.next(), values.next(), values.next()) {
                    (Some(r), Some(g), Some(b)) if r < 256 && g < 256 && b < 256 => {
                        Some(Color32::from_rgb(r as u8, g as u8, b as u8))
                    }
                    _ => None,
                },
                radius: radius.min(18) as u8,
                font: font.clamp(11, 20) as u8,
                spacing: spacing.clamp(2, 10) as u8,
                animation: animation.min(420),
            };
        }
        result
    }
    fn save(self, profile: &str) -> std::io::Result<()> {
        let path = Self::path(profile);
        std::fs::create_dir_all(path.parent().unwrap())?;
        let mut data = format!(
            "{} {} {} {} {} {} {} {} {}",
            self.mode,
            self.opacity,
            self.accent.r(),
            self.accent.g(),
            self.accent.b(),
            self.radius,
            self.font,
            self.spacing,
            self.animation
        );
        if let Some(color) = self.background {
            use std::fmt::Write;
            let _ = write!(data, " {} {} {}", color.r(), color.g(), color.b());
        }
        data.push('\n');
        std::fs::write(path, data)
    }
    pub fn surface(self, base: Color32) -> Color32 {
        let base = self.background.unwrap_or(base);
        let color = match self.mode {
            1 => base.lerp_to_gamma(self.accent, 0.08),
            2 => base.lerp_to_gamma(self.accent, 0.19),
            _ => base,
        };
        Color32::from_rgba_unmultiplied(
            color.r(),
            color.g(),
            color.b(),
            (u16::from(self.opacity) * 255 / 100) as u8,
        )
    }
    pub fn accent(self) -> Color32 {
        self.accent
    }
    pub fn apply(self, ctx: &Context) {
        let s = ctx.style();
        if s.animation_time == self.animation as f32 / 1000.
            && s.spacing.item_spacing.y == f32::from(self.spacing)
            && s.visuals.window_rounding == Rounding::same(f32::from(self.radius))
            && s.visuals.hyperlink_color == self.accent
            && s.text_styles.get(&TextStyle::Body)
                == Some(&FontId::proportional(f32::from(self.font)))
        {
            return;
        }
        ctx.style_mut(|s| {
            s.animation_time = self.animation as f32 / 1000.;
            s.spacing.item_spacing.y = f32::from(self.spacing);
            for text in [TextStyle::Body, TextStyle::Button] {
                s.text_styles
                    .insert(text, FontId::proportional(f32::from(self.font)));
            }
            s.visuals.window_rounding = Rounding::same(f32::from(self.radius));
            s.visuals.menu_rounding = s.visuals.window_rounding;
            s.visuals.selection.bg_fill = self.accent.gamma_multiply(0.55);
            s.visuals.hyperlink_color = self.accent;
        });
    }
    pub fn panel(&mut self, ui: &mut Ui, profile: &str) {
        let mut draft = ui.ctx().data_mut(|d| {
            d.get_temp(Id::new(("style draft", profile)))
                .unwrap_or(*self)
        });
        ui.label("Материал");
        ui.horizontal_wrapped(|ui| {
            for (i, name) in ["Сплошной", "Тонированный", "Жидкое стекло"]
                .into_iter()
                .enumerate()
            {
                ui.selectable_value(&mut draft.mode, i as u8, name);
            }
        });
        ui.add(
            Slider::new(&mut draft.opacity, 65..=100)
                .suffix(" %")
                .text("Непрозрачность"),
        );
        ui.add(Slider::new(&mut draft.radius, 0..=18).text("Скругление"));
        ui.add(Slider::new(&mut draft.font, 11..=20).text("Размер текста"));
        ui.add(Slider::new(&mut draft.spacing, 2..=10).text("Интервалы"));
        ui.add(
            Slider::new(&mut draft.animation, 0..=420)
                .suffix(" мс")
                .text("Анимации"),
        );
        ui.horizontal(|ui| {
            ui.color_edit_button_srgba(&mut draft.accent);
            ui.label("Акцент");
        });
        ui.horizontal(|ui| {
            let mut custom = draft.background.is_some();
            if ui.checkbox(&mut custom, "Свой фон").changed() {
                draft.background = custom.then_some(ui.visuals().panel_fill);
            }
            if let Some(bg) = &mut draft.background {
                ui.color_edit_button_srgba(bg);
            }
        });
        let (preview, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::hover());
        ui.painter()
            .rect_filled(preview, 4., draft.surface(ui.visuals().panel_fill));
        ui.painter()
            .circle_filled(preview.left_center() + vec2(17., 0.), 6., draft.accent);
        ui.painter().text(
            preview.left_center() + vec2(31., 0.),
            Align2::LEFT_CENTER,
            "Предпросмотр",
            FontId::proportional(f32::from(draft.font)),
            ui.visuals().text_color(),
        );
        let status = Id::new(("style saved", profile));
        ui.horizontal(|ui| {
            if ui.button("Сбросить").clicked() {
                draft = Self::default();
            }
            if ui.button("Применить").clicked() {
                let msg = match draft.save(profile) {
                    Ok(()) => {
                        *self = draft;
                        self.apply(ui.ctx());
                        "Оформление сохранено".into()
                    }
                    Err(e) => e.to_string(),
                };
                ui.ctx().data_mut(|d| d.insert_temp(status, msg));
            }
        });
        if let Some(msg) = ui.ctx().data_mut(|d| d.get_temp::<String>(status)) {
            ui.weak(msg);
        }
        ui.ctx()
            .data_mut(|d| d.insert_temp(Id::new(("style draft", profile)), draft));
    }
    pub fn dialog(&mut self, ctx: &Context, profile: &str, open: &mut bool) {
        Window::new(match profile {
            "explorer" => "Оформление · Проводник WiRusto",
            "taskmgr" => "Оформление · Диспетчер задач WiRusto",
            "editor" => "Оформление · Блокнот WiRusto",
            _ => "Оформление WiRusto",
        })
        .open(open)
        .default_width(386.)
        .collapsible(false)
        .show(ctx, |ui| self.panel(ui, profile));
    }
}
