use std::path::PathBuf;
use eframe::egui::{self, Color32, Context, Frame, Margin, Rounding, Sense, Shadow, Stroke, Vec2, Window};
use sysinfo::Pid;
use crate::model::fmt_kb;
use crate::settings::Lang;
use crate::theme::Palette;

pub struct PropsDialog {
    pub pid: Pid,
    pub name: String,
    pub path: PathBuf,
    pub tab: usize,
    pub size_bytes: u64,
    pub readonly: bool,
    pub hidden: bool,
    pub orig_readonly: bool,
    pub orig_hidden: bool,
    pub selected_group: usize,
}

impl PropsDialog {
    pub fn open(pid: Pid, name: String, path: PathBuf) -> Self {
        let meta = std::fs::metadata(&path).ok();
        let size_bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let readonly = meta.as_ref().is_some_and(|m| m.permissions().readonly());
        Self {
            pid,
            name,
            path,
            tab: 0,
            size_bytes,
            readonly,
            hidden: false,
            orig_readonly: readonly,
            orig_hidden: false,
            selected_group: 0,
        }
    }

    fn apply(&mut self) {
        if let Ok(meta) = std::fs::metadata(&self.path) {
            let mut perms = meta.permissions();
            perms.set_readonly(self.readonly);
            let _ = std::fs::set_permissions(&self.path, perms);
        }
        self.orig_readonly = self.readonly;
        self.orig_hidden = self.hidden;
    }
}

pub fn show(ctx: &Context, dlg: &mut Option<PropsDialog>, lang: Lang, pal: Palette) {
    let Some(state) = dlg.as_mut() else { return };
    let mut keep_open = true;
    let mut close_clicked = false;
    let title = format!("{}: {}", lang.t("Свойства", "Properties"), state.name);
    let border_col = if pal.dark {
        Color32::from_rgb(100, 100, 100)
    } else {
        Color32::from_rgb(150, 150, 150)
    };
    let dirty = state.readonly != state.orig_readonly || state.hidden != state.orig_hidden;

    Window::new(title)
        .open(&mut keep_open)
        .resizable(false)
        .collapsible(false)
        .fixed_size(Vec2::new(380.0, 420.0))
        .frame(
            Frame::window(&ctx.style())
                .fill(pal.bg)
                .stroke(Stroke::new(1.0, border_col))
                .shadow(Shadow {
                    offset: Vec2::new(0.0, 4.0),
                    blur: 14.0,
                    spread: 0.0,
                    color: Color32::from_black_alpha(70),
                })
                .rounding(Rounding::ZERO)
                .inner_margin(Margin::same(12.0)),
        )
        .show(ctx, |ui| {
            let tabs = if lang == Lang::Ru {
                ["Общие", "Безопасность", "Подробно", "Предыдущие версии"]
            } else {
                ["General", "Security", "Details", "Previous Versions"]
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (i, label) in tabs.iter().enumerate() {
                    let active = state.tab == i;
                    let btn = egui::Button::new(egui::RichText::new(*label).size(11.5).color(pal.text))
                        .fill(if active { pal.bg } else { pal.tab_inactive })
                        .stroke(Stroke::new(1.0, border_col))
                        .rounding(Rounding::ZERO);
                    if ui.add(btn).clicked() {
                        state.tab = i;
                    }
                }
            });
            ui.separator();

            let dir = state.path.parent().map(|p| p.display().to_string()).unwrap_or_default();
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| match state.tab {
                0 => {
                    ui.label(egui::RichText::new(&state.name).strong().size(13.0));
                    ui.separator();
                    egui::Grid::new("props_gen").num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
                        ui.label(lang.t("Тип файла:", "Type of file:"));
                        ui.label(lang.t("Приложение (.exe)", "Application (.exe)"));
                        ui.end_row();
                        ui.label(lang.t("Расположение:", "Location:"));
                        ui.label(&dir);
                        ui.end_row();
                        ui.label(lang.t("Размер:", "Size:"));
                        ui.label(format!("{} ({} {})", fmt_kb(state.size_bytes), state.size_bytes, lang.t("байт", "bytes")));
                        ui.end_row();
                        ui.label("PID:");
                        ui.label(state.pid.as_u32().to_string());
                        ui.end_row();
                    });
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(lang.t("Атрибуты:", "Attributes:"));
                        ui.checkbox(&mut state.readonly, lang.t("Только чтение", "Read-only"));
                        ui.checkbox(&mut state.hidden, lang.t("Скрытый", "Hidden"));
                    });
                }
                1 => {
                    ui.label(format!("{} {}", lang.t("Имя объекта:", "Object name:"), state.path.display()));
                    ui.add_space(6.0);
                    ui.label(lang.t("Группы или пользователи:", "Group or user names:"));
                    let groups = [
                        lang.t("СИСТЕМА", "SYSTEM"),
                        lang.t("Администраторы", "Administrators"),
                        lang.t("Пользователи", "Users"),
                    ];
                    Frame::none().stroke(Stroke::new(1.0, border_col)).inner_margin(Margin::same(2.0)).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        for (i, g) in groups.iter().enumerate() {
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0), Sense::click());
                            if resp.clicked() {
                                state.selected_group = i;
                            }
                            if state.selected_group == i {
                                ui.painter().rect_filled(r, 0.0, Color32::from_rgb(0, 120, 215));
                            } else if resp.hovered() {
                                ui.painter().rect_filled(r, 0.0, pal.hover);
                            }
                            let tc = if state.selected_group == i { Color32::WHITE } else { pal.text };
                            ui.painter().text(
                                egui::pos2(r.left() + 6.0, r.center().y),
                                egui::Align2::LEFT_CENTER,
                                *g,
                                egui::FontId::proportional(12.0),
                                tc,
                            );
                        }
                    });
                    ui.add_space(8.0);
                    ui.label(format!("{}: {}", lang.t("Разрешения для группы", "Permissions for"), groups[state.selected_group]));
                    let full = state.selected_group < 2;
                    Frame::none().stroke(Stroke::new(1.0, border_col)).inner_margin(Margin::same(6.0)).show(ui, |ui| {
                        egui::Grid::new("props_sec").num_columns(3).spacing([22.0, 4.0]).show(ui, |ui| {
                            ui.label("");
                            ui.label(lang.t("Разрешить", "Allow"));
                            ui.label(lang.t("Запретить", "Deny"));
                            ui.end_row();
                            for (perm, allow) in [
                                (lang.t("Полный доступ", "Full control"), full),
                                (lang.t("Изменение", "Modify"), full),
                                (lang.t("Чтение и выполнение", "Read & execute"), true),
                                (lang.t("Чтение", "Read"), true),
                                (lang.t("Запись", "Write"), full),
                            ] {
                                ui.label(perm);
                                ui.label(if allow { "✓" } else { "" });
                                ui.label("");
                                ui.end_row();
                            }
                        });
                    });
                }
                2 => {
                    egui::Grid::new("props_det").num_columns(2).spacing([20.0, 6.0]).show(ui, |ui| {
                        ui.label(lang.t("Свойство", "Property"));
                        ui.label(lang.t("Значение", "Value"));
                        ui.end_row();
                        for (k, v) in [
                            (lang.t("Имя файла", "File name"), state.name.clone()),
                            (lang.t("Тип", "Type"), lang.t("Приложение", "Application").to_owned()),
                            (lang.t("Размер", "Size"), fmt_kb(state.size_bytes)),
                            (lang.t("Путь", "Path"), state.path.display().to_string()),
                            ("PID", state.pid.as_u32().to_string()),
                        ] {
                            ui.label(k);
                            ui.label(v);
                            ui.end_row();
                        }
                    });
                }
                _ => {
                    ui.label(lang.t(
                        "Предыдущие версии можно получить из истории файлов или точек восстановления.",
                        "Previous versions come from File History or from restore points.",
                    ));
                    ui.add_space(16.0);
                    ui.vertical_centered(|ui| {
                        ui.colored_label(
                            pal.text_dim,
                            lang.t("Предыдущие версии не обнаружены", "There are no previous versions available"),
                        );
                    });
                }
            });

            ui.add_space(8.0);
            ui.separator();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let apply_btn = egui::Button::new(
                    egui::RichText::new(lang.t("Применить", "Apply"))
                        .color(if dirty { pal.text } else { pal.btn_disabled_text }),
                )
                .fill(pal.btn_bg)
                .stroke(Stroke::new(1.0, pal.btn_border))
                .rounding(Rounding::ZERO);
                if ui.add_enabled(dirty, apply_btn).clicked() {
                    state.apply();
                }
                if ui.button(lang.t("Отмена", "Cancel")).clicked() {
                    close_clicked = true;
                }
                if ui.button("OK").clicked() {
                    if dirty {
                        state.apply();
                    }
                    close_clicked = true;
                }
            });
        });

    if !keep_open || close_clicked {
        *dlg = None;
    }
}
