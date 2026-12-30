use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use sysinfo::Pid;
use crate::icons::IconCache;
use crate::model::{fmt_kb, fmt_mb, Proc, ServiceRow, StartupRow};
use crate::theme::Palette;

pub fn show_details(ui: &mut egui::Ui, rows: &[Proc], selected: &mut Option<Pid>, icons: &mut IconCache, pal: Palette) {
    let w = ui.available_width();
    let cols = [
        ("Имя", 240.0, false),
        ("ИД процесса", 95.0, true),
        ("Состояние", 110.0, false),
        ("ЦП", 65.0, true),
        ("Память (активный...)", 150.0, true),
    ];
    let (hdr, _) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(hdr, 0.0, pal.bg);
    let mut x = hdr.left();
    for (title, cw, right) in cols {
        let cr = Rect::from_min_size(Pos2::new(x, hdr.top()), Vec2::new(cw, 26.0));
        let tx = if right { cr.right() - 8.0 } else { cr.left() + 8.0 };
        let al = if right { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER };
        p.text(Pos2::new(tx, cr.center().y), al, title, FontId::proportional(12.0), pal.text);
        x += cw;
        p.line_segment([Pos2::new(x, cr.top()), Pos2::new(x, cr.bottom())], Stroke::new(1.0, pal.grid));
    }
    p.line_segment([Pos2::new(hdr.left(), hdr.bottom()), Pos2::new(hdr.right(), hdr.bottom())], Stroke::new(1.0, pal.border));

    egui::ScrollArea::vertical().id_salt("details_scroll").auto_shrink([false, false]).show(ui, |ui| {
        for proc_item in rows {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::click());
            if resp.clicked() { *selected = Some(proc_item.pid); }
            let is_sel = *selected == Some(proc_item.pid);
            let bg = if is_sel { pal.selected } else if resp.hovered() { pal.hover } else { pal.bg };
            let p = ui.painter();
            p.rect_filled(rect, 0.0, bg);
            let icon_rect = Rect::from_min_size(Pos2::new(rect.left() + 6.0, rect.center().y - 8.0), Vec2::new(16.0, 16.0));
            let ctx = ui.ctx().clone();
            if let Some(tex) = icons.get(&ctx, proc_item.exe.as_deref()) {
                p.image(tex.id(), icon_rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            } else {
                let ir = icon_rect.shrink(1.0);
                p.rect_filled(ir, 0.0, Color32::from_rgb(245, 247, 250));
                p.rect_filled(Rect::from_min_size(ir.min, Vec2::new(ir.width(), 3.5)), 0.0, Color32::from_rgb(80, 130, 190));
                p.rect_stroke(ir, 0.0, Stroke::new(1.0, Color32::from_rgb(130, 145, 165)));
            }
            p.text(Pos2::new(rect.left() + 26.0, rect.center().y), Align2::LEFT_CENTER, &proc_item.name, FontId::proportional(12.0), pal.text);
            let vals = [
                (proc_item.pid.as_u32().to_string(), 95.0, true),
                ("Выполняется".to_owned(), 110.0, false),
                (format!("{:02}", proc_item.cpu.round() as u32), 65.0, true),
                (fmt_kb(proc_item.mem), 150.0, true),
            ];
            let mut rx = rect.left() + 240.0;
            for (val, cw, right) in vals {
                let cr = Rect::from_min_size(Pos2::new(rx, rect.top()), Vec2::new(cw, 22.0));
                let tx = if right { cr.right() - 8.0 } else { cr.left() + 8.0 };
                let al = if right { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER };
                p.text(Pos2::new(tx, cr.center().y), al, val, FontId::proportional(12.0), pal.text);
                rx += cw;
            }
            resp.context_menu(|ui| {
                if ui.button("Снять задачу").clicked() {
                    *selected = Some(proc_item.pid);
                    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("ctx_kill"), proc_item.pid.as_u32()));
                    ui.close_menu();
                }
                if ui.button("Завершить дерево процессов").clicked() {
                    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("ctx_kill"), proc_item.pid.as_u32()));
                    ui.close_menu();
                }
                ui.separator();
                ui.menu_button("Задать приоритет", |ui| {
                    for p in ["Реального времени", "Высокий", "Выше среднего", "Средний", "Ниже среднего", "Низкий"] {
                        if ui.button(p).clicked() { ui.close_menu(); }
                    }
                });
                ui.separator();
                let has_exe = proc_item.exe.is_some();
                if ui.add_enabled(has_exe, egui::Button::new("Открыть расположение файла")).clicked() {
                    if let Some(exe) = &proc_item.exe {
                        let _ = std::process::Command::new("explorer").arg(format!("/select,{}", exe.display())).spawn();
                    }
                    ui.close_menu();
                }
                if ui.button("Поиск в Интернете").clicked() {
                    let url = format!("https://www.google.com/search?q={}", proc_item.name.replace(' ', "+"));
                    let _ = std::process::Command::new("cmd").args(["/C", "start", "", &url]).spawn();
                    ui.close_menu();
                }
                if ui.add_enabled(has_exe, egui::Button::new("Свойства")).clicked() {
                    if let Some(exe) = &proc_item.exe {
                        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("ctx_props"), (proc_item.pid.as_u32(), proc_item.name.clone(), exe.clone())));
                    }
                    ui.close_menu();
                }
                ui.menu_button("Копировать...", |ui| {
                    if ui.button("Копировать имя").clicked() {
                        ui.ctx().copy_text(proc_item.name.clone());
                        ui.close_menu();
                    }
                    if ui.add_enabled(has_exe, egui::Button::new("Копировать путь")).clicked() {
                        if let Some(exe) = &proc_item.exe {
                            ui.ctx().copy_text(exe.display().to_string());
                        }
                        ui.close_menu();
                    }
                });
            });
        }
    });
}

pub fn show_users(ui: &mut egui::Ui, rows: &[Proc], cpu_pct: f32, pal: Palette) {
    let w = ui.available_width();
    let user = std::env::var("USERNAME").unwrap_or_else(|_| "user".to_owned());
    let total_mem: u64 = rows.iter().map(|r| r.mem).sum();
    let (hdr, _) = ui.allocate_exact_size(Vec2::new(w, 46.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(hdr, 0.0, pal.bg);
    let mut x = hdr.left();
    for (title, tot, cw, right) in [
        ("Пользователь", None, 260.0, false),
        ("Состояние", None, 130.0, false),
        ("ЦП", Some(format!("{cpu_pct:.0}%")), 80.0, true),
        ("Память", Some(fmt_mb(total_mem)), 110.0, true),
    ] {
        let cr = Rect::from_min_size(Pos2::new(x, hdr.top()), Vec2::new(cw, 46.0));
        if let Some(t) = tot {
            p.text(Pos2::new(cr.right() - 8.0, cr.top() + 18.0), Align2::RIGHT_CENTER, t, FontId::proportional(14.0), pal.text);
        }
        let tx = if right { cr.right() - 8.0 } else { cr.left() + 8.0 };
        let al = if right { Align2::RIGHT_BOTTOM } else { Align2::LEFT_BOTTOM };
        p.text(Pos2::new(tx, cr.bottom() - 6.0), al, title, FontId::proportional(12.0), pal.text);
        x += cw;
        p.line_segment([Pos2::new(x, cr.top() + 2.0), Pos2::new(x, cr.bottom() - 2.0)], Stroke::new(1.0, pal.grid));
    }
    p.line_segment([Pos2::new(hdr.left(), hdr.bottom()), Pos2::new(hdr.right(), hdr.bottom())], Stroke::new(1.0, pal.border));

    let (row, _) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::hover());
    let p = ui.painter();
    p.text(Pos2::new(row.left() + 12.0, row.center().y), Align2::LEFT_CENTER, format!("{user} ({})", rows.len()), FontId::proportional(12.0), pal.text);
    let cpu_r = Rect::from_min_size(Pos2::new(row.left() + 390.0, row.top()), Vec2::new(80.0, 26.0));
    p.rect_filled(cpu_r, 0.0, pal.heat(cpu_pct / 50.0));
    p.text(Pos2::new(cpu_r.right() - 8.0, cpu_r.center().y), Align2::RIGHT_CENTER, format!("{cpu_pct:.1}%").replace('.', ","), FontId::proportional(12.0), pal.text);
    let mem_r = Rect::from_min_size(Pos2::new(row.left() + 470.0, row.top()), Vec2::new(110.0, 26.0));
    p.rect_filled(mem_r, 0.0, pal.heat(0.45));
    p.text(Pos2::new(mem_r.right() - 8.0, mem_r.center().y), Align2::RIGHT_CENTER, fmt_mb(total_mem), FontId::proportional(12.0), pal.text);
}

pub fn show_services(ui: &mut egui::Ui, services: &[ServiceRow], pal: Palette) {
    let w = ui.available_width();
    let cols = [("Имя", 220.0), ("Описание", 380.0), ("Состояние", 120.0)];
    let (hdr, _) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(hdr, 0.0, pal.bg);
    let mut x = hdr.left();
    for (title, cw) in cols {
        p.text(Pos2::new(x + 8.0, hdr.center().y), Align2::LEFT_CENTER, title, FontId::proportional(12.0), pal.text);
        x += cw;
        p.line_segment([Pos2::new(x, hdr.top()), Pos2::new(x, hdr.bottom())], Stroke::new(1.0, pal.grid));
    }
    p.line_segment([Pos2::new(hdr.left(), hdr.bottom()), Pos2::new(hdr.right(), hdr.bottom())], Stroke::new(1.0, pal.border));

    egui::ScrollArea::vertical().id_salt("svc_scroll").auto_shrink([false, false]).show(ui, |ui| {
        for s in services {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::hover());
            let p = ui.painter();
            if resp.hovered() { p.rect_filled(rect, 0.0, pal.hover); }
            let gc = Pos2::new(rect.left() + 14.0, rect.center().y);
            let gear_col = Color32::from_rgb(95, 130, 165);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let p1 = Pos2::new(gc.x + a.cos() * 3.8, gc.y + a.sin() * 3.8);
                let p2 = Pos2::new(gc.x + a.cos() * 6.0, gc.y + a.sin() * 6.0);
                p.line_segment([p1, p2], Stroke::new(1.8, gear_col));
            }
            p.circle_stroke(gc, 4.0, Stroke::new(1.4, gear_col));
            p.circle_filled(gc, 1.8, pal.bg);
            let short_name = if s.name.chars().count() > 24 {
                format!("{}...", s.name.chars().take(24).collect::<String>())
            } else {
                s.name.clone()
            };
            p.text(Pos2::new(rect.left() + 26.0, rect.center().y), Align2::LEFT_CENTER, short_name, FontId::proportional(12.0), pal.text);
            p.text(Pos2::new(rect.left() + 228.0, rect.center().y), Align2::LEFT_CENTER, &s.display, FontId::proportional(12.0), pal.text_dim);
            p.text(Pos2::new(rect.left() + 608.0, rect.center().y), Align2::LEFT_CENTER, &s.state, FontId::proportional(12.0), if s.state == "Выполняется" { Color32::from_rgb(0, 128, 0) } else { pal.text_dim });
        }
    });
}

pub fn show_startup(
    ui: &mut egui::Ui,
    items: &[StartupRow],
    selected: &mut Option<usize>,
    icons: &mut IconCache,
    bios_secs: Option<f32>,
    lang: crate::settings::Lang,
    pal: Palette,
) {
    let w = ui.available_width();
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(10.0);
            let txt = match bios_secs {
                Some(s) => format!("{}: {:.1} {}", lang.t("Длительность последнего запуска BIOS", "Last BIOS time"), s, lang.t("с", "s")),
                None => format!("{}: —", lang.t("Длительность последнего запуска BIOS", "Last BIOS time")),
            };
            ui.colored_label(Color32::from_rgb(0, 70, 140), txt);
        });
    });
    let cols = [
        (lang.t("Имя", "Name"), 220.0),
        (lang.t("Область", "Scope"), 180.0),
        (lang.t("Состояние", "Status"), 100.0),
        (lang.t("Влияние на запуск", "Startup impact"), 130.0),
    ];
    let (hdr, _) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(hdr, 0.0, pal.bg);
    let mut x = hdr.left();
    for (title, cw) in cols {
        p.text(Pos2::new(x + 8.0, hdr.center().y), Align2::LEFT_CENTER, title, FontId::proportional(12.0), pal.text);
        x += cw;
        p.line_segment([Pos2::new(x, hdr.top()), Pos2::new(x, hdr.bottom())], Stroke::new(1.0, pal.grid));
    }
    p.line_segment([Pos2::new(hdr.left(), hdr.bottom()), Pos2::new(hdr.right(), hdr.bottom())], Stroke::new(1.0, pal.border));

    if items.is_empty() {
        ui.add_space(20.0);
        ui.vertical_centered(|ui| {
            ui.colored_label(pal.text_dim, lang.t("Элементы автозагрузки не найдены", "No startup items found"));
        });
        return;
    }
    egui::ScrollArea::vertical().id_salt("startup_scroll").auto_shrink([false, false]).show(ui, |ui| {
        for (i, it) in items.iter().enumerate() {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 23.0), Sense::click());
            if resp.clicked() {
                *selected = Some(i);
            }
            let is_sel = *selected == Some(i);
            let p = ui.painter();
            if is_sel {
                p.rect_filled(rect, 0.0, pal.selected);
            } else if resp.hovered() {
                p.rect_filled(rect, 0.0, pal.hover);
            }
            let status = if it.enabled {
                lang.t("Включено", "Enabled")
            } else {
                lang.t("Отключено", "Disabled")
            };
            let impact = if it.enabled {
                lang.t("Не измерено", "Not measured")
            } else {
                lang.t("Нет", "None")
            };
            let icon_rect = Rect::from_min_size(Pos2::new(rect.left() + 6.0, rect.center().y - 8.0), Vec2::new(16.0, 16.0));
            let cmd_path = it.command.trim().trim_start_matches('"').split('"').next().unwrap_or("");
            let cmd_exe = cmd_path.split(".exe").next().map(|s| format!("{s}.exe"));
            let exe_ref = cmd_exe.as_deref().map(std::path::Path::new).filter(|p| p.exists());
            let ctx = ui.ctx().clone();
            if let Some(tex) = icons.get(&ctx, exe_ref) {
                p.image(tex.id(), icon_rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            } else {
                let ir = icon_rect.shrink(1.0);
                p.rect_filled(ir, 0.0, Color32::from_rgb(245, 247, 250));
                p.rect_filled(Rect::from_min_size(ir.min, Vec2::new(ir.width(), 3.5)), 0.0, Color32::from_rgb(80, 130, 190));
                p.rect_stroke(ir, 0.0, Stroke::new(1.0, Color32::from_rgb(130, 145, 165)));
            }
            p.text(Pos2::new(rect.left() + 26.0, rect.center().y), Align2::LEFT_CENTER, &it.name, FontId::proportional(12.0), pal.text);
            p.text(Pos2::new(rect.left() + 228.0, rect.center().y), Align2::LEFT_CENTER, &it.scope, FontId::proportional(11.5), pal.text_dim);
            p.text(Pos2::new(rect.left() + 408.0, rect.center().y), Align2::LEFT_CENTER, status, FontId::proportional(12.0), pal.text);
            p.text(Pos2::new(rect.left() + 508.0, rect.center().y), Align2::LEFT_CENTER, impact, FontId::proportional(12.0), pal.text_dim);
        }
    });
}

pub fn show_history(ui: &mut egui::Ui, rows: &[Proc], cleared: &mut bool, pal: Palette) {
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label("Использование ресурсов для учетной записи текущего пользователя.");
    });
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        if ui.link("Удалить журнал использования").clicked() {
            *cleared = true;
        }
    });
    ui.add_space(6.0);
    let w = ui.available_width();
    let (hdr, _) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(hdr, 0.0, pal.bg);
    let mut x = hdr.left();
    for (title, cw) in [("Имя", 260.0), ("ЦП", 90.0), ("Память", 120.0)] {
        p.text(Pos2::new(x + 8.0, hdr.center().y), Align2::LEFT_CENTER, title, FontId::proportional(12.0), pal.text);
        x += cw;
        p.line_segment([Pos2::new(x, hdr.top()), Pos2::new(x, hdr.bottom())], Stroke::new(1.0, pal.grid));
    }
    p.line_segment([Pos2::new(hdr.left(), hdr.bottom()), Pos2::new(hdr.right(), hdr.bottom())], Stroke::new(1.0, pal.border));

    if *cleared {
        ui.add_space(20.0);
        ui.vertical_centered(|ui| { ui.colored_label(pal.text_dim, "Данные отсутствуют"); });
        return;
    }
    let apps: Vec<&Proc> = rows.iter().filter(|r| r.is_app).collect();
    egui::ScrollArea::vertical().id_salt("hist_scroll").auto_shrink([false, false]).show(ui, |ui| {
        for r in apps {
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::hover());
            let p = ui.painter();
            if resp.hovered() { p.rect_filled(rect, 0.0, pal.hover); }
            p.text(Pos2::new(rect.left() + 8.0, rect.center().y), Align2::LEFT_CENTER, &r.name, FontId::proportional(12.0), pal.text);
            p.text(Pos2::new(rect.left() + 268.0, rect.center().y), Align2::LEFT_CENTER, format!("{:.1}%", r.cpu).replace('.', ","), FontId::proportional(12.0), pal.text);
            p.text(Pos2::new(rect.left() + 358.0, rect.center().y), Align2::LEFT_CENTER, fmt_mb(r.mem), FontId::proportional(12.0), pal.text);
        }
    });
}
