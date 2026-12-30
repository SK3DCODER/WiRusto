use std::collections::{BTreeMap, HashSet};
use eframe::egui::{self, Align2, CursorIcon, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use sysinfo::Pid;
use crate::icons::IconCache;
use crate::model::{fmt_disk, fmt_mb, Proc, ProcGroup, SortCol};
use crate::settings::Lang;
use crate::theme::Palette;

pub struct Totals {
    pub cpu_pct: f32,
    pub mem_pct: f32,
    pub disk_pct: f32,
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    rows: &[Proc],
    totals: Totals,
    selected: &mut Option<Pid>,
    expanded: &mut HashSet<String>,
    icons: &mut IconCache,
    col_widths: &mut [f32; 5],
    sort_col: &mut SortCol,
    sort_desc: &mut bool,
    lang: Lang,
    pal: Palette,
) {
    let w = ui.available_width();
    let header_h = 46.0;
    let status_w = col_widths[0].max(60.0);
    let cpu_w = col_widths[1].max(56.0);
    let mem_w = col_widths[2].max(70.0);
    let disk_w = col_widths[3].max(64.0);
    let net_w = col_widths[4].max(64.0);
    let name_w = (w - status_w - cpu_w - mem_w - disk_w - net_w).max(160.0);

    let (hdr_rect, _) = ui.allocate_exact_size(Vec2::new(w, header_h), Sense::hover());
    let p = ui.painter();
    p.rect_filled(hdr_rect, 0.0, pal.bg);

    let mut x = hdr_rect.left();
    let cols: [(f32, &str, Option<String>, SortCol, bool, Option<usize>); 6] = [
        (name_w, lang.t("Имя", "Name"), None, SortCol::Name, false, Some(0)),
        (status_w, lang.t("Состояние", "Status"), None, SortCol::Status, false, Some(0)),
        (cpu_w, lang.t("ЦП", "CPU"), Some(format!("{:.0}%", totals.cpu_pct)), SortCol::Cpu, true, Some(1)),
        (mem_w, lang.t("Память", "Memory"), Some(format!("{:.0}%", totals.mem_pct)), SortCol::Mem, true, Some(2)),
        (disk_w, lang.t("Диск", "Disk"), Some(format!("{:.0}%", totals.disk_pct)), SortCol::Disk, true, Some(3)),
        (net_w, lang.t("Сеть", "Network"), Some("0%".to_owned()), SortCol::Disk, true, Some(4)),
    ];

    for (ci, (cw, label, total_opt, col_id, right_align, resize_idx)) in cols.iter().enumerate() {
        let cr = Rect::from_min_size(Pos2::new(x, hdr_rect.top()), Vec2::new(*cw, header_h));
        let resp = ui.interact(cr, ui.id().with(("hdr", *label)), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(cr, 0.0, pal.hover);
        }
        if resp.clicked() && *label != "Сеть" {
            if *sort_col == *col_id {
                *sort_desc = !*sort_desc;
            } else {
                *sort_col = *col_id;
                *sort_desc = !matches!(col_id, SortCol::Name);
            }
        }
        let p = ui.painter();
        if *sort_col == *col_id && *label != "Сеть" {
            let cx = cr.center().x;
            let cy = cr.top() + 8.0;
            let st = Stroke::new(1.2, pal.text_dim);
            if *sort_desc {
                p.line_segment([Pos2::new(cx - 4.0, cy - 2.0), Pos2::new(cx, cy + 2.0)], st);
                p.line_segment([Pos2::new(cx, cy + 2.0), Pos2::new(cx + 4.0, cy - 2.0)], st);
            } else {
                p.line_segment([Pos2::new(cx - 4.0, cy + 2.0), Pos2::new(cx, cy - 2.0)], st);
                p.line_segment([Pos2::new(cx, cy - 2.0), Pos2::new(cx + 4.0, cy + 2.0)], st);
            }
        }
        if let Some(tot) = total_opt {
            p.text(Pos2::new(cr.right() - 8.0, cr.top() + 18.0), Align2::RIGHT_CENTER, tot, FontId::proportional(16.0), pal.text);
        }
        let lx = if *right_align { cr.right() - 8.0 } else { cr.left() + 8.0 };
        let la = if *right_align { Align2::RIGHT_BOTTOM } else { Align2::LEFT_BOTTOM };
        p.text(Pos2::new(lx, cr.bottom() - 6.0), la, *label, FontId::proportional(12.0), pal.text);
        x += cw;
        p.line_segment([Pos2::new(x, cr.top() + 2.0), Pos2::new(x, cr.bottom() - 2.0)], Stroke::new(1.0, pal.grid));

        if ci > 0 {
            if let Some(ri) = resize_idx {
                let div_rect = Rect::from_center_size(Pos2::new(cr.left(), cr.center().y), Vec2::new(8.0, header_h));
                let drag = ui.interact(div_rect, ui.id().with(("div", ci)), Sense::drag());
                if drag.hovered() || drag.dragged() {
                    ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                }
                if drag.dragged() {
                    let dx = drag.drag_delta().x;
                    if *ri + 1 < col_widths.len() {
                        let new_cur = (col_widths[*ri] - dx).clamp(56.0, 260.0);
                        let delta = new_cur - col_widths[*ri];
                        col_widths[*ri] = new_cur;
                        col_widths[*ri + 1] = (col_widths[*ri + 1] - delta).clamp(56.0, 260.0);
                    } else {
                        col_widths[*ri] = (col_widths[*ri] - dx).clamp(56.0, 260.0);
                    }
                }
            }
        }
    }
    ui.painter().line_segment(
        [Pos2::new(hdr_rect.left(), hdr_rect.bottom()), Pos2::new(hdr_rect.right(), hdr_rect.bottom())],
        Stroke::new(1.0, pal.border),
    );

    let apps = group_rows(rows.iter().filter(|r| r.group == ProcGroup::App));
    let bg = group_rows(rows.iter().filter(|r| r.group == ProcGroup::Background));
    let sys_g = group_rows(rows.iter().filter(|r| r.group == ProcGroup::System));

    egui::ScrollArea::vertical()
        .id_salt("proc_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            draw_section(ui, lang.t("Приложения", "Apps"), &apps, selected, expanded, icons, w, name_w, status_w, cpu_w, mem_w, disk_w, net_w, lang, pal);
            draw_section(ui, lang.t("Фоновые процессы", "Background processes"), &bg, selected, expanded, icons, w, name_w, status_w, cpu_w, mem_w, disk_w, net_w, lang, pal);
            draw_section(ui, lang.t("Процессы Windows", "Windows processes"), &sys_g, selected, expanded, icons, w, name_w, status_w, cpu_w, mem_w, disk_w, net_w, lang, pal);
        });
}

fn group_rows<'a>(iter: impl Iterator<Item = &'a Proc>) -> Vec<(String, Vec<&'a Proc>)> {
    let mut map: BTreeMap<String, (String, Vec<&'a Proc>)> = BTreeMap::new();
    for p in iter {
        let key = p.name.to_lowercase();
        map.entry(key)
            .or_insert_with(|| (p.name.clone(), Vec::new()))
            .1
            .push(p);
    }
    map.into_values().collect()
}

#[allow(clippy::too_many_arguments)]
fn draw_section(
    ui: &mut egui::Ui,
    title: &str,
    groups: &[(String, Vec<&Proc>)],
    selected: &mut Option<Pid>,
    expanded: &mut HashSet<String>,
    icons: &mut IconCache,
    w: f32,
    name_w: f32,
    status_w: f32,
    cpu_w: f32,
    mem_w: f32,
    disk_w: f32,
    net_w: f32,
    lang: Lang,
    pal: Palette,
) {
    let label = format!("{title} ({})", groups.len());
    draw_group_header(ui, &label, w, name_w, status_w, cpu_w, mem_w, disk_w, net_w, pal);
    for (name, items) in groups {
        if items.len() == 1 {
            draw_row(ui, items[0], false, false, false, selected, icons, w, name_w, status_w, cpu_w, mem_w, disk_w, net_w, lang, pal);
        } else {
            let key = format!("{title}:{}", name.to_lowercase());
            let is_open = expanded.contains(&key);
            let sum_cpu: f32 = items.iter().map(|i| i.cpu).sum();
            let sum_mem: u64 = items.iter().map(|i| i.mem).sum();
            let sum_disk: u64 = items.iter().map(|i| i.disk_bps).sum();
            let agg = Proc {
                pid: items[0].pid,
                name: format!("{name} ({})", items.len()),
                exe: items[0].exe.clone(),
                cpu: sum_cpu.clamp(0.0, 100.0),
                mem: sum_mem,
                disk_bps: sum_disk,
                is_app: items[0].is_app,
                group: items[0].group,
            };
            if draw_group_row(ui, &agg, is_open, selected, icons, w, name_w, status_w, cpu_w, mem_w, disk_w, net_w, lang, pal) {
                if is_open {
                    expanded.remove(&key);
                } else {
                    expanded.insert(key);
                }
            }
            if is_open {
                for child in items {
                    draw_row(ui, child, true, false, false, selected, icons, w, name_w, status_w, cpu_w, mem_w, disk_w, net_w, lang, pal);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_group_header(
    ui: &mut egui::Ui,
    title: &str,
    w: f32,
    name_w: f32,
    status_w: f32,
    cpu_w: f32,
    mem_w: f32,
    disk_w: f32,
    net_w: f32,
    pal: Palette,
) {
    let h = 28.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 0.0, pal.bg);
    p.text(Pos2::new(rect.left() + 8.0, rect.center().y), Align2::LEFT_CENTER, title, FontId::proportional(14.0), pal.group_blue);
    let mut x = rect.left() + name_w + status_w;
    for cw in [cpu_w, mem_w, disk_w, net_w] {
        let cr = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(cw, h));
        p.rect_filled(cr, 0.0, pal.heat(0.0));
        p.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], Stroke::new(1.0, pal.grid));
        x += cw;
    }
    p.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], Stroke::new(1.0, pal.grid));
}

#[allow(clippy::too_many_arguments)]
fn draw_group_row(
    ui: &mut egui::Ui,
    agg: &Proc,
    is_open: bool,
    selected: &mut Option<Pid>,
    icons: &mut IconCache,
    w: f32,
    name_w: f32,
    status_w: f32,
    cpu_w: f32,
    mem_w: f32,
    disk_w: f32,
    net_w: f32,
    lang: Lang,
    pal: Palette,
) -> bool {
    draw_row(ui, agg, false, true, is_open, selected, icons, w, name_w, status_w, cpu_w, mem_w, disk_w, net_w, lang, pal)
}

#[allow(clippy::too_many_arguments)]
fn draw_row(
    ui: &mut egui::Ui,
    proc_item: &Proc,
    indented: bool,
    has_chevron: bool,
    is_open: bool,
    selected: &mut Option<Pid>,
    icons: &mut IconCache,
    w: f32,
    name_w: f32,
    status_w: f32,
    cpu_w: f32,
    mem_w: f32,
    disk_w: f32,
    net_w: f32,
    lang: Lang,
    pal: Palette,
) -> bool {
    let h = 24.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let mut toggled = false;
    if resp.clicked() {
        let local_x = resp.interact_pointer_pos().map(|p| p.x - rect.left()).unwrap_or(100.0);
        if has_chevron && local_x < 22.0 {
            toggled = true;
        } else {
            *selected = Some(proc_item.pid);
        }
    }
    let is_sel = *selected == Some(proc_item.pid);
    let is_hov = resp.hovered();
    let p = ui.painter();
    p.rect_filled(rect, 0.0, if is_sel { pal.selected } else if is_hov { pal.hover } else { pal.bg });

    let x0 = rect.left();
    if has_chevron {
        let cx = x0 + 11.0;
        let cy = rect.center().y;
        let st = Stroke::new(1.2, pal.text_dim);
        if is_open {
            p.line_segment([Pos2::new(cx - 3.5, cy - 1.5), Pos2::new(cx, cy + 2.0)], st);
            p.line_segment([Pos2::new(cx, cy + 2.0), Pos2::new(cx + 3.5, cy - 1.5)], st);
        } else {
            p.line_segment([Pos2::new(cx - 1.5, cy - 3.5), Pos2::new(cx + 2.0, cy)], st);
            p.line_segment([Pos2::new(cx + 2.0, cy), Pos2::new(cx - 1.5, cy + 3.5)], st);
        }
    }
    let text_x = if indented { x0 + 54.0 } else { x0 + 40.0 };
    let icon_rect = Rect::from_min_size(Pos2::new(text_x - 20.0, rect.center().y - 8.0), Vec2::new(16.0, 16.0));
    let ctx = ui.ctx().clone();
    if let Some(tex) = icons.get(&ctx, proc_item.exe.as_deref()) {
        p.image(tex.id(), icon_rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), egui::Color32::WHITE);
    } else {
        let ir = icon_rect.shrink(1.0);
        p.rect_filled(ir, 0.0, egui::Color32::from_rgb(245, 247, 250));
        p.rect_filled(Rect::from_min_size(ir.min, Vec2::new(ir.width(), 3.5)), 0.0, egui::Color32::from_rgb(80, 130, 190));
        p.rect_stroke(ir, 0.0, Stroke::new(1.0, egui::Color32::from_rgb(130, 145, 165)));
    }
    p.text(Pos2::new(text_x, rect.center().y), Align2::LEFT_CENTER, &proc_item.name, FontId::proportional(12.0), pal.text);

    resp.context_menu(|ui| {
        if ui.button(lang.t("Снять задачу", "End task")).clicked() {
            *selected = Some(proc_item.pid);
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("ctx_kill"), proc_item.pid.as_u32()));
            ui.close_menu();
        }
        ui.separator();
        let has_exe = proc_item.exe.is_some();
        if ui.add_enabled(has_exe, egui::Button::new(lang.t("Открыть расположение файла", "Open file location"))).clicked() {
            if let Some(exe) = &proc_item.exe {
                let _ = std::process::Command::new("explorer")
                    .arg(format!("/select,{}", exe.display()))
                    .spawn();
            }
            ui.close_menu();
        }
        if ui.add_enabled(has_exe, egui::Button::new(lang.t("Свойства", "Properties"))).clicked() {
            if let Some(exe) = &proc_item.exe {
                ui.ctx().data_mut(|d| {
                    d.insert_temp(
                        egui::Id::new("ctx_props"),
                        (proc_item.pid.as_u32(), proc_item.name.clone(), exe.clone()),
                    );
                });
            }
            ui.close_menu();
        }
        ui.separator();
        ui.menu_button(lang.t("Копировать...", "Copy..."), |ui| {
            if ui.button(lang.t("Копировать имя", "Copy name")).clicked() {
                ui.ctx().copy_text(proc_item.name.clone());
                ui.close_menu();
            }
            if ui.add_enabled(has_exe, egui::Button::new(lang.t("Копировать путь", "Copy path"))).clicked() {
                if let Some(exe) = &proc_item.exe {
                    ui.ctx().copy_text(exe.display().to_string());
                }
                ui.close_menu();
            }
        });
        if ui.button(lang.t("Поиск в интернете", "Search online")).clicked() {
            let url = format!("https://www.google.com/search?q={}", proc_item.name.replace(' ', "+"));
            let _ = std::process::Command::new("cmd").args(["/C", "start", "", &url]).spawn();
            ui.close_menu();
        }
    });

    let mut x = x0 + name_w + status_w;
    let metrics = [
        (cpu_w, if proc_item.cpu < 0.05 { "0%".to_owned() } else { format!("{:.1}%", proc_item.cpu).replace('.', ",") }, proc_item.cpu / 50.0),
        (mem_w, fmt_mb(proc_item.mem), (proc_item.mem as f32) / (1024.0 * 1024.0 * 1500.0)),
        (disk_w, fmt_disk(proc_item.disk_bps), (proc_item.disk_bps as f32) / (1024.0 * 1024.0 * 50.0)),
        (net_w, "0 Мбит/с".to_owned(), 0.0),
    ];
    for (cw, text, ratio) in metrics {
        let cr = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(cw, h));
        let bg = if is_sel { pal.selected } else if is_hov { pal.hover } else { pal.heat(ratio) };
        p.rect_filled(cr, 0.0, bg);
        p.text(Pos2::new(cr.right() - 8.0, cr.center().y), Align2::RIGHT_CENTER, text, FontId::proportional(12.0), pal.text);
        p.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], Stroke::new(1.0, pal.grid));
        x += cw;
    }
    p.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], Stroke::new(1.0, pal.grid));
    toggled
}
