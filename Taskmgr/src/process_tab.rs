use crate::{
    app::TaskManager,
    fonts::label,
    model::{self, Group, Sort},
    theme::Palette,
};
use eframe::egui::*;

enum Line {
    Heading(usize, usize),
    Item(usize),
    Bundle(usize, usize, f32, u64, u64),
}
impl TaskManager {
    pub fn processes(&mut self, ui: &mut Ui, p: Palette) {
        let details = self.tab == 5;
        let w = ui.available_width() - 10.;
        let cpu = self.hist.samples[0].back().copied().unwrap_or_default();
        let mem = self.hist.samples[1].back().copied().unwrap_or_default();
        let disk = self.hist.samples[2].back().copied().unwrap_or_default();
        let limit = (w - 175.).max(300.);
        let mut widths = self.widths;
        let sum = widths.iter().sum::<f32>();
        if sum > limit {
            for width in &mut widths {
                *width *= limit / sum;
            }
        }
        let cols = if details {
            vec![
                (Sort::Name, self.tr("Имя", "Name"), w - 432.),
                (Sort::Pid, "PID", 68.),
                (Sort::Status, self.tr("Состояние", "Status"), 96.),
                (Sort::User, self.tr("Пользователь", "User"), 105.),
                (Sort::Cpu, self.tr("ЦП", "CPU"), 66.),
                (Sort::Mem, self.tr("Память", "Memory"), 97.),
            ]
        } else {
            vec![
                (
                    Sort::Name,
                    self.tr("Имя", "Name"),
                    w - widths.iter().sum::<f32>(),
                ),
                (Sort::Status, self.tr("Состояние", "Status"), widths[0]),
                (Sort::Cpu, self.tr("ЦП", "CPU"), widths[1]),
                (Sort::Mem, self.tr("Память", "Memory"), widths[2]),
                (Sort::Disk, self.tr("Диск", "Disk"), widths[3]),
            ]
        };
        let h = if details { 28. } else { 52. };
        let (header, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        let mut x = header.left();
        for (i, &(col, title, width)) in cols.iter().enumerate() {
            let r = Rect::from_min_size(pos2(x, header.top()), vec2(width, h));
            x += width;
            let response = ui.interact(r, ui.id().with(("col", i)), Sense::click());
            if !details && i > 0 {
                let divider = Rect::from_center_size(r.left_center(), vec2(6., h));
                let drag = ui
                    .interact(divider, ui.id().with(("resize", i)), Sense::drag())
                    .on_hover_cursor(CursorIcon::ResizeHorizontal);
                if drag.dragged() {
                    self.widths = widths;
                    self.widths[i - 1] = (width - drag.drag_delta().x).clamp(65., 220.);
                }
                if drag.double_clicked() {
                    self.widths[i - 1] = [108., 81., 103., 113.][i - 1]
                }
            }
            if response.clicked() {
                self.desc = if self.sort == col {
                    !self.desc
                } else {
                    matches!(col, Sort::Cpu | Sort::Mem | Sort::Disk)
                };
                self.sort = col;
                model::sort(&mut self.rows, self.sort, self.desc)
            }
            let paint = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
            if response.hovered() {
                paint.rect_filled(r, 3., p.hover);
            }
            let metric = matches!(col, Sort::Cpu | Sort::Mem | Sort::Disk);
            if metric && !details {
                let value = match col {
                    Sort::Cpu => format!("{cpu:.0}%"),
                    Sort::Mem => format!("{mem:.0}%"),
                    _ => model::speed(disk),
                };
                paint.text(
                    r.right_top() + vec2(-7., 4.),
                    Align2::RIGHT_TOP,
                    value,
                    FontId::proportional(16.),
                    p.text,
                );
            }
            if self.sort == col {
                paint.text(
                    r.left_top() + vec2(if metric { 9. } else { width - 9. }, 8.),
                    Align2::CENTER_CENTER,
                    if self.desc { "↓" } else { "↑" },
                    FontId::proportional(11.),
                    p.dim,
                );
            }
            paint.text(
                if metric {
                    r.right_bottom() - vec2(7., 5.)
                } else {
                    r.left_bottom() + vec2(7., -5.)
                },
                if metric {
                    Align2::RIGHT_BOTTOM
                } else {
                    Align2::LEFT_BOTTOM
                },
                title,
                FontId::proportional(13.),
                p.text,
            );
            ui.painter()
                .vline(x, r.y_range(), Stroke::new(1_f32, p.border));
        }
        ui.painter().hline(
            header.x_range(),
            header.bottom(),
            Stroke::new(1_f32, p.border),
        );
        let filter = self.search.trim().to_lowercase();
        let mut lines = Vec::with_capacity(self.rows.len() + 3);
        for (id, group) in [Group::App, Group::Background, Group::System]
            .into_iter()
            .enumerate()
        {
            let from = lines.len();
            if !details {
                lines.push(Line::Heading(id, 0))
            }
            for (i, row) in self.rows.iter().enumerate() {
                if !details && row.group != group {
                    continue;
                }
                if !filter.is_empty()
                    && !row.lower.contains(&filter)
                    && !row.pid.to_string().contains(&filter)
                    && !row.user.to_lowercase().contains(&filter)
                {
                    continue;
                }
                lines.push(Line::Item(i))
            }
            if details {
                break;
            }
            let n = lines.len() - from - 1;
            // Keep metric sorts in numerical order. Fold adjacent same-name
            // processes only in the name view and never in Details.
            if n > 1 && self.sort == Sort::Name && filter.is_empty() && !self.collapsed[id] {
                let items: Vec<_> = lines
                    .drain(from + 1..)
                    .filter_map(|line| {
                        if let Line::Item(i) = line {
                            Some(i)
                        } else {
                            None
                        }
                    })
                    .collect();
                for chunk in items.chunk_by(|a, b| self.rows[*a].lower == self.rows[*b].lower) {
                    if chunk.len() > 1 {
                        let (cpu, mem, io) =
                            chunk.iter().fold((0., 0u64, 0u64), |(cpu, mem, io), &i| {
                                let row = &self.rows[i];
                                (
                                    cpu + row.cpu,
                                    mem.saturating_add(row.mem),
                                    io.saturating_add(row.disk),
                                )
                            });
                        lines.push(Line::Bundle(chunk[0], chunk.len(), cpu, mem, io));
                        if !self.groups.contains(&self.rows[chunk[0]].lower) {
                            continue;
                        }
                    }
                    lines.extend(chunk.iter().copied().map(Line::Item));
                }
            }
            if n == 0 {
                lines.pop();
            } else {
                lines[from] = Line::Heading(id, n);
                if self.collapsed[id] {
                    lines.truncate(from + 1)
                }
            }
        }
        if lines.is_empty() {
            ui.weak(self.tr("Совпадений нет", "No matches"));
            return;
        }
        let mut context = None;
        ui.spacing_mut().item_spacing.y = 0.;
        let row_h = if details { 24. } else { 31. };
        ScrollArea::vertical()
            .id_salt(("rows", self.tab))
            .show_rows(ui, row_h, lines.len(), |ui, range| {
                for n in range {
                    let (r, res) = ui.allocate_exact_size(vec2(w, row_h), Sense::click());
                    let Line::Item(idx) = lines[n] else {
                        if let Line::Bundle(idx, count, group_cpu, group_mem, group_io) = lines[n] {
                            let row = &self.rows[idx];
                            let expanded = self.groups.contains(&row.lower);
                            if res.clicked() {
                                if expanded {
                                    self.groups.remove(&row.lower);
                                } else {
                                    self.groups.insert(row.lower.clone());
                                }
                                self.selected = None;
                            }
                            if res.hovered() {
                                ui.painter().rect_filled(r, 4., p.hover);
                            }
                            let arrow = if expanded { '˅' } else { '\u{e91e}' };
                            let name_cell = Rect::from_min_size(r.min, vec2(cols[0].2, row_h));
                            let arrow_rect = Rect::from_min_size(r.min, vec2(22., row_h));
                            crate::fonts::row(ui.painter(), arrow_rect, arrow, "", p.text);
                            let icon_at = r.left_center() + vec2(32., 0.);
                            if let Some(tex) = self.icons.get(ui.ctx(), row.exe.as_deref()) {
                                ui.painter().image(
                                    tex.id(),
                                    Rect::from_center_size(icon_at, Vec2::splat(16.)),
                                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                    Color32::WHITE,
                                );
                            } else {
                                ui.painter().text(
                                    icon_at,
                                    Align2::CENTER_CENTER,
                                    '\u{e91c}',
                                    FontId::new(16., FontFamily::Name("fluent".into())),
                                    p.accent,
                                );
                            }
                            ui.painter()
                                .with_clip_rect(name_cell.intersect(ui.clip_rect()))
                                .text(
                                    r.left_center() + vec2(48., 0.),
                                    Align2::LEFT_CENTER,
                                    format!("{} ({count})", row.name),
                                    FontId::proportional(13.),
                                    p.text,
                                );
                            let mut x = r.left() + cols[0].2 + cols[1].2;
                            for (j, (value, ratio)) in [
                                (format!("{group_cpu:.1}%"), group_cpu / 100.),
                                (
                                    format!("{} {}", model::mem(group_mem), self.tr("МБ", "MB")),
                                    group_mem as f32 / self.sys.total_memory().max(1) as f32,
                                ),
                                (
                                    model::speed(group_io as f32),
                                    group_io as f32 / disk.max(1.),
                                ),
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                let cell = Rect::from_min_size(
                                    pos2(x, r.top()),
                                    vec2(widths[j + 1], row_h),
                                );
                                let paint =
                                    ui.painter().with_clip_rect(ui.clip_rect().intersect(cell));
                                paint.rect_filled(cell, 0., p.heat(ratio));
                                paint.text(
                                    cell.right_center() - vec2(7., 0.),
                                    Align2::RIGHT_CENTER,
                                    value,
                                    FontId::proportional(13.),
                                    p.text,
                                );
                                x += widths[j + 1];
                            }
                        }
                        if let Line::Heading(id, count) = lines[n] {
                            let text = [
                                self.tr("Приложения", "Apps"),
                                self.tr("Фоновые процессы", "Background processes"),
                                self.tr("Процессы Windows", "Windows processes"),
                            ][id];
                            if res.clicked() {
                                self.collapsed[id] = !self.collapsed[id]
                            }
                            let arrow = if self.collapsed[id] { '\u{e91e}' } else { '˅' };
                            crate::fonts::row(
                                ui.painter(),
                                r,
                                arrow,
                                &format!("{text} ({count})"),
                                p.text,
                            );
                        }
                        continue;
                    };
                    let row = &self.rows[idx];
                    let key = (row.pid, row.start);
                    if res.clicked() || res.secondary_clicked() {
                        self.selected = Some(key)
                    }
                    if res.secondary_clicked() || res.context_menu_opened() {
                        context = Some((res.clone(), key))
                    }
                    let active = self.selected == Some(key);
                    if active || res.hovered() {
                        ui.painter()
                            .rect_filled(r, 4., if active { p.selected } else { p.hover });
                    }
                    let mut x = r.left();
                    for &(col, _, width) in &cols {
                        let cell = Rect::from_min_size(pos2(x, r.top()), vec2(width, row_h));
                        x += width;
                        let paint = ui.painter().with_clip_rect(cell.intersect(ui.clip_rect()));
                        let metric = matches!(col, Sort::Cpu | Sort::Mem | Sort::Disk);
                        if metric && !details {
                            let heat = match col {
                                Sort::Cpu => row.cpu / 100.,
                                Sort::Mem => row.mem as f32 / self.sys.total_memory().max(1) as f32,
                                _ => row.disk as f32 / disk.max(1.),
                            };
                            paint.rect_filled(
                                cell,
                                0.,
                                p.heat(
                                    heat + if active {
                                        0.16
                                    } else if res.hovered() {
                                        0.05
                                    } else {
                                        0.
                                    },
                                ),
                            );
                        }
                        let value = match col {
                            Sort::Name => {
                                let at = cell.left_center() + vec2(16., 0.);
                                if let Some(tex) = self.icons.get(ui.ctx(), row.exe.as_deref()) {
                                    paint.image(
                                        tex.id(),
                                        Rect::from_center_size(at, Vec2::splat(16.)),
                                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                        Color32::WHITE,
                                    );
                                } else {
                                    paint.text(
                                        at,
                                        Align2::CENTER_CENTER,
                                        '\u{e91c}',
                                        FontId::new(16., FontFamily::Name("fluent".into())),
                                        p.accent,
                                    );
                                }
                                paint.text(
                                    cell.left_center() + vec2(31., 0.),
                                    Align2::LEFT_CENTER,
                                    &row.name,
                                    FontId::proportional(13.),
                                    p.text,
                                );
                                ui.painter()
                                    .vline(x, r.y_range(), Stroke::new(1_f32, p.border));
                                continue;
                            }
                            Sort::Status => {
                                if !details && matches!(row.status.as_str(), "Run" | "Runnable") {
                                    String::new()
                                } else if matches!(row.status.as_str(), "Run" | "Runnable") {
                                    self.tr("Работает", "Running").into()
                                } else {
                                    row.status.clone()
                                }
                            }
                            Sort::User => row.user.clone(),
                            Sort::Pid => row.pid.to_string(),
                            Sort::Cpu => format!("{:.1}%", row.cpu),
                            Sort::Mem => format!("{} {}", model::mem(row.mem), self.tr("МБ", "MB")),
                            Sort::Disk => model::speed(row.disk as f32),
                        };
                        let (at, align) = if metric {
                            (cell.right_center() - vec2(7., 0.), Align2::RIGHT_CENTER)
                        } else {
                            (cell.left_center() + vec2(7., 0.), Align2::LEFT_CENTER)
                        };
                        paint.text(at, align, value, FontId::proportional(13.), p.text);
                        ui.painter()
                            .vline(x, r.y_range(), Stroke::new(1_f32, p.border));
                    }
                    if res.hovered() {
                        res.on_hover_text(format!("{}  ·  PID {}", row.name, row.pid));
                    }
                }
            });
        if let Some((res, key)) = context {
            res.context_menu(|ui| {
                if self.selected != Some(key) || self.current().is_none() {
                    ui.close_menu();
                    return;
                }
                if ui
                    .button(label(
                        self.tr("\u{e916}  Завершить задачу", "\u{e916}  End task"),
                    ))
                    .clicked()
                {
                    self.end();
                    ui.close_menu()
                }
                if !details
                    && ui
                        .button(label(self.tr(
                            "\u{e913}  Перейти к подробностям",
                            "\u{e913}  Go to details",
                        )))
                        .clicked()
                {
                    self.change(5);
                    self.selected = Some(key);
                    self.search = key.0.to_string();
                    ui.close_menu()
                }
                if let Some(path) = self.current().and_then(|row| row.exe.clone()) {
                    if ui
                        .button(label(self.tr(
                            "\u{e906}  Открыть расположение файла",
                            "\u{e906}  Open file location",
                        )))
                        .clicked()
                    {
                        #[cfg(windows)]
                        let r = std::process::Command::new("explorer.exe")
                            .arg("/select,")
                            .arg(&path)
                            .spawn();
                        #[cfg(not(windows))]
                        let r = std::process::Command::new("xdg-open")
                            .arg(path.parent().unwrap_or(&path))
                            .spawn();
                        self.report(r.map(drop));
                        ui.close_menu()
                    }
                    if ui
                        .button(label(
                            self.tr("\u{e909}  Копировать путь", "\u{e909}  Copy path"),
                        ))
                        .clicked()
                    {
                        ui.ctx().copy_text(path.display().to_string());
                        ui.close_menu()
                    }
                    #[cfg(windows)]
                    if ui
                        .button(label(self.tr("\u{e905}  Свойства", "\u{e905}  Properties")))
                        .clicked()
                    {
                        self.report(crate::windows::properties(&path));
                        ui.close_menu()
                    }
                }
            });
        }
    }
}
