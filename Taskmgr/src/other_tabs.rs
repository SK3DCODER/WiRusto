use crate::{
    app::TaskManager,
    fonts::label,
    model,
    settings::{self, Lang, Rate},
    theme::Palette,
};
use eframe::egui::*;
use std::collections::BTreeMap;
impl TaskManager {
    pub fn settings(&mut self, ui: &mut Ui, p: Palette) {
        let old = (self.rate, self.dark, self.lang);
        ScrollArea::vertical().show(ui, |ui| {
            if ui.button("Оформление WiRusto…").clicked() {
                self.appearance_open = true;
            }
            ui.add_space(10.);
            ui.strong(self.tr("Общие", "General"));
            ui.add_space(6.);
            Frame::none()
                .fill(p.rail)
                .rounding(6.)
                .inner_margin(14.)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 11.;
                    ui.label(label(self.tr(
                        "\u{e90d}   Скорость обновления данных",
                        "\u{e90d}   Real-time update speed",
                    )));
                    ui.horizontal_wrapped(|ui| {
                        for (rate, text) in [
                            (Rate::Fast, self.tr("Высокая", "High")),
                            (Rate::Medium, self.tr("Обычная", "Normal")),
                            (Rate::Slow, self.tr("Низкая", "Low")),
                            (Rate::Paused, self.tr("Приостановлено", "Paused")),
                        ] {
                            ui.selectable_value(&mut self.rate, rate, text);
                        }
                    });
                    ui.separator();
                    let on_top = self.tr("Поверх остальных окон", "Always on top");
                    if ui.checkbox(&mut self.always_top, on_top).changed() {
                        ui.ctx().send_viewport_cmd(ViewportCommand::WindowLevel(
                            if self.always_top {
                                WindowLevel::AlwaysOnTop
                            } else {
                                WindowLevel::Normal
                            },
                        ))
                    }
                });
            ui.add_space(15.);
            ui.strong(self.tr("Персонализация", "Personalization"));
            ui.add_space(6.);
            Frame::none()
                .fill(p.rail)
                .rounding(6.)
                .inner_margin(14.)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(self.tr("Тема приложения", "App theme"));
                        let light = self.tr("Светлая", "Light");
                        let dark = self.tr("Тёмная", "Dark");
                        ui.selectable_value(&mut self.dark, false, light);
                        ui.selectable_value(&mut self.dark, true, dark);
                    });
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(self.tr("Язык", "Language"));
                        ui.selectable_value(&mut self.lang, Lang::Ru, "Русский");
                        ui.selectable_value(&mut self.lang, Lang::En, "English");
                    });
                });
        });
        if old != (self.rate, self.dark, self.lang) {
            settings::save(self.rate, self.dark, self.lang);
            self.force = true;
            ui.ctx().request_repaint()
        }
    }
    pub fn other(&mut self, ui: &mut Ui, p: Palette) {
        ui.spacing_mut().scroll = style::ScrollStyle::solid();
        let q = self.search.trim().to_lowercase();
        let state = self.tr("Состояние", "Status");
        let name = self.tr("Имя", "Name");
        let headers = match self.tab {
            2 => [
                name,
                self.tr("Время ЦП, с", "CPU time, s"),
                self.tr("Ввод-вывод, МБ", "I/O, MB"),
                "",
            ],
            3 => [
                name,
                state,
                self.tr("Область", "Scope"),
                self.tr("Команда", "Command"),
            ],
            4 => [
                self.tr("Пользователь", "User"),
                self.tr("Процессы", "Processes"),
                self.tr("ЦП", "CPU"),
                self.tr("Память", "Memory"),
            ],
            _ => [name, "PID", state, self.tr("Описание", "Description")],
        };
        let w = ui.available_width() - ui.spacing().scroll.allocated_width() - 12.;
        let widths = if self.tab == 2 {
            [w * 0.5, w * 0.22, w * 0.28, 0.]
        } else if self.tab == 4 {
            [w * 0.4, w * 0.2, w * 0.2, w * 0.2]
        } else {
            [w * 0.27, w * 0.17, w * 0.2, w * 0.36]
        };
        let draw = |ui: &mut Ui, r: Rect, values: [&str; 4], color: Color32| {
            let mut x = r.left();
            for (value, width) in values.into_iter().zip(widths) {
                if width == 0. {
                    continue;
                }
                let cell = Rect::from_min_size(pos2(x, r.top()), vec2(width, r.height()));
                ui.painter()
                    .with_clip_rect(cell.intersect(ui.clip_rect()))
                    .text(
                        cell.left_center() + vec2(8., 0.),
                        Align2::LEFT_CENTER,
                        value,
                        FontId::proportional(13.),
                        color,
                    );
                x += width;
                ui.painter()
                    .vline(x, r.y_range(), Stroke::new(1_f32, p.border));
            }
        };
        ui.spacing_mut().item_spacing.y = 0.;
        let (r, _) = ui.allocate_exact_size(vec2(w, 32.), Sense::hover());
        draw(ui, r, headers, p.dim);
        ui.separator();
        let mut users = BTreeMap::new();
        if self.tab == 4 {
            for row in &self.rows {
                let data = users.entry(&row.user).or_insert((0, 0., 0u64));
                data.0 += 1;
                data.1 += row.cpu;
                data.2 += row.mem;
            }
        }
        let usage: Vec<_> = if self.tab == 2 {
            self.hist.usage.iter().collect()
        } else {
            vec![]
        };
        let users: Vec<_> = users.into_iter().collect();
        let count = match self.tab {
            2 => usage.len(),
            3 => self.startup.len(),
            4 => users.len(),
            _ => self.services.len(),
        };
        let filtered: Vec<_> = (0..count)
            .filter(|&i| {
                q.is_empty()
                    || match self.tab {
                        2 => usage[i].0.to_lowercase().contains(&q),
                        3 => {
                            self.startup[i].name.to_lowercase().contains(&q)
                                || self.startup[i].command.to_lowercase().contains(&q)
                        }
                        4 => users[i].0.to_lowercase().contains(&q),
                        _ => {
                            self.services[i].name.to_lowercase().contains(&q)
                                || self.services[i].display.to_lowercase().contains(&q)
                                || self.services[i].pid.to_string() == q
                        }
                    }
            })
            .collect();
        if filtered.is_empty() {
            ui.add_space(20.);
            ui.weak(if cfg!(not(windows)) && matches!(self.tab, 3 | 6) {
                self.tr("Доступно в Windows", "Available on Windows")
            } else {
                self.tr("Нет данных", "No data")
            });
        }
        #[cfg(windows)]
        let mut action = None;
        #[cfg(windows)]
        let mut startup_action = None;
        ScrollArea::vertical().auto_shrink([false, true]).show_rows(
            ui,
            29.,
            filtered.len(),
            |ui, range| {
                for index in range {
                    let i = filtered[index];
                    let (r, res) = ui.allocate_exact_size(vec2(w, 29.), Sense::click());
                    if res.hovered() {
                        ui.painter().rect_filled(r, 3., p.hover);
                    }
                    match self.tab {
                        2 => {
                            let (key, (secs, bytes)) = usage[i];
                            draw(
                                ui,
                                r,
                                [key, &format!("{secs:.2}"), &model::mem(*bytes), ""],
                                p.text,
                            )
                        }
                        3 => {
                            let row = &self.startup[i];
                            let status = match row.enabled {
                                None => "—",
                                Some(true) => self.lang.t("Включено", "Enabled"),
                                Some(false) => self.lang.t("Отключено", "Disabled"),
                            };
                            draw(
                                ui,
                                r,
                                [
                                    &row.name,
                                    status,
                                    if row.machine {
                                        self.lang.t("Все", "All users")
                                    } else {
                                        self.lang.t("Текущий", "Current")
                                    },
                                    &row.command,
                                ],
                                p.text,
                            );
                            #[cfg(windows)]
                            if let Some(enabled) = row.enabled {
                                let title = if enabled {
                                    self.lang.t("Отключить", "Disable")
                                } else {
                                    self.lang.t("Включить", "Enable")
                                };
                                let r = Rect::from_min_size(
                                    r.min + vec2(widths[0], 0.),
                                    vec2(widths[1], r.height()),
                                )
                                .shrink2(vec2(3., 2.));
                                let toggle = ui
                                    .interact(r, ui.id().with(("approval", i)), Sense::click())
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .on_hover_text(title);
                                ui.painter().rect_stroke(
                                    r,
                                    4.,
                                    Stroke::new(
                                        1_f32,
                                        if toggle.hovered() { p.accent } else { p.border },
                                    ),
                                );
                                if toggle.clicked() {
                                    startup_action = Some(i);
                                }
                                res.context_menu(|ui| {
                                    if ui.button(title).clicked() {
                                        startup_action = Some(i);
                                        ui.close_menu();
                                    }
                                });
                            }
                            res.on_hover_text(&row.command);
                        }
                        4 => {
                            let (key, (n, cpu, mem)) = users[i];
                            draw(
                                ui,
                                r,
                                [
                                    key,
                                    &n.to_string(),
                                    &format!("{cpu:.1}%"),
                                    &format!("{} MB", model::mem(mem)),
                                ],
                                p.text,
                            );
                        }
                        _ => {
                            let row = &self.services[i];
                            if res.clicked() || res.secondary_clicked() {
                                self.service = Some(row.name.clone())
                            }
                            if self.service.as_ref() == Some(&row.name) {
                                ui.painter().rect_filled(r, 3., p.selected);
                            }
                            let state = match row.state {
                                1 => self.lang.t("Остановлена", "Stopped"),
                                4 => self.lang.t("Работает", "Running"),
                                7 => self.lang.t("Пауза", "Paused"),
                                _ => self.lang.t("Переход", "Pending"),
                            };
                            let pid = if row.pid > 0 {
                                row.pid.to_string()
                            } else {
                                String::new()
                            };
                            draw(ui, r, [&row.name, &pid, state, &row.display], p.text);
                            #[cfg(windows)]
                            res.context_menu(|ui| {
                                if matches!(row.state, 1 | 4)
                                    && ui
                                        .button(label(if row.state == 1 {
                                            self.lang.t("\u{e915}  Запустить", "\u{e915}  Start")
                                        } else {
                                            self.lang.t("\u{e916}  Остановить", "\u{e916}  Stop")
                                        }))
                                        .clicked()
                                {
                                    action = Some((row.name.clone(), row.state == 1));
                                    ui.close_menu()
                                }
                            });
                            res.on_hover_text(&row.display);
                        }
                    }
                }
            },
        );
        #[cfg(windows)]
        if let Some(i) = startup_action {
            self.report(crate::windows::set_startup(&self.startup[i]));
            self.startup = crate::windows::startup();
        }
        #[cfg(windows)]
        if let Some((name, start)) = action {
            self.report(crate::windows::service_action(&name, start));
            self.force = true;
        }
    }
}
