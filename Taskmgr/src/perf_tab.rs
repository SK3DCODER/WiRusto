use std::collections::VecDeque;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use sysinfo::System;
use crate::model::{fmt_gb, fmt_uptime, History};
use crate::settings::Lang;
use crate::theme::Palette;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PerfItem {
    Cpu,
    Memory,
}

pub fn show(
    ui: &mut egui::Ui,
    sys: &System,
    hist: &History,
    selected: &mut PerfItem,
    proc_count: usize,
    lang: Lang,
    pal: Palette,
) {
    let total_w = ui.available_width();
    let total_h = ui.available_height();
    let side_w = 220.0;

    let cpu_pct = sys.global_cpu_usage();
    let cpu_brand = sys.cpus().first().map(|c| c.brand()).unwrap_or("CPU");
    let cpu_freq = sys.cpus().first().map(|c| c.frequency()).unwrap_or(0) as f64 / 1000.0;
    let total_mem = sys.total_memory();
    let used_mem = sys.used_memory();
    let mem_pct = if total_mem > 0 { used_mem as f32 * 100.0 / total_mem as f32 } else { 0.0 };

    let blue = Color32::from_rgb(17, 125, 187);
    let purple = Color32::from_rgb(139, 18, 174);

    let (full_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, total_h), Sense::hover());
    let side_rect = Rect::from_min_size(full_rect.min, Vec2::new(side_w, total_h));
    let main_rect = Rect::from_min_max(Pos2::new(full_rect.left() + side_w, full_rect.top()), full_rect.max);

    let p = ui.painter();
    p.rect_filled(full_rect, 0.0, pal.bg);
    p.line_segment(
        [Pos2::new(side_rect.right(), side_rect.top()), Pos2::new(side_rect.right(), side_rect.bottom())],
        Stroke::new(1.0, pal.border),
    );

    let cards = [
        (
            PerfItem::Cpu,
            lang.t("ЦП", "CPU"),
            format!("{cpu_pct:.0}%  {cpu_freq:.2} {}", lang.t("ГГц", "GHz")).replace('.', ","),
            blue,
            &hist.cpu,
        ),
        (
            PerfItem::Memory,
            lang.t("Память", "Memory"),
            format!("{}/{} {} ({mem_pct:.0}%)", fmt_gb(used_mem), fmt_gb(total_mem), lang.t("ГБ", "GB")),
            purple,
            &hist.mem,
        ),
    ];

    for (idx, (id, title, sub, color, data)) in cards.iter().enumerate() {
        let cr = Rect::from_min_size(
            Pos2::new(side_rect.left() + 4.0, side_rect.top() + 8.0 + idx as f32 * 68.0),
            Vec2::new(side_w - 8.0, 62.0),
        );
        let resp = ui.interact(cr, ui.id().with(title), Sense::click());
        if resp.clicked() {
            *selected = *id;
        }
        if *selected == *id {
            p.rect_filled(cr, 0.0, pal.sidebar_sel);
        } else if resp.hovered() {
            p.rect_filled(cr, 0.0, pal.hover);
        }
        let mini = Rect::from_min_size(Pos2::new(cr.left() + 8.0, cr.top() + 10.0), Vec2::new(56.0, 42.0));
        draw_graph(p, mini, data, *color, pal, false);
        p.text(Pos2::new(mini.right() + 10.0, cr.top() + 14.0), Align2::LEFT_TOP, *title, FontId::proportional(14.0), pal.text);
        p.text(Pos2::new(mini.right() + 10.0, cr.top() + 34.0), Align2::LEFT_TOP, sub, FontId::proportional(11.0), pal.text_dim);
    }

    let pad = 20.0;
    let inner = main_rect.shrink(pad);
    let (title, right_label, color, data) = match *selected {
        PerfItem::Cpu => (lang.t("ЦП", "CPU"), cpu_brand.to_owned(), blue, &hist.cpu),
        PerfItem::Memory => (lang.t("Память", "Memory"), format!("{} {}", fmt_gb(total_mem), lang.t("ГБ", "GB")), purple, &hist.mem),
    };

    p.text(Pos2::new(inner.left(), inner.top()), Align2::LEFT_TOP, title, FontId::proportional(24.0), pal.text);
    p.text(Pos2::new(inner.right(), inner.top() + 8.0), Align2::RIGHT_TOP, right_label, FontId::proportional(14.0), pal.text);

    p.text(Pos2::new(inner.left(), inner.top() + 40.0), Align2::LEFT_TOP, lang.t("Используется %", "% Utilization"), FontId::proportional(11.0), pal.text_dim);
    p.text(Pos2::new(inner.right(), inner.top() + 40.0), Align2::RIGHT_TOP, "100%", FontId::proportional(11.0), pal.text_dim);

    let graph_h = (inner.height() - 220.0).max(160.0);
    let graph_rect = Rect::from_min_size(Pos2::new(inner.left(), inner.top() + 56.0), Vec2::new(inner.width(), graph_h));
    draw_graph(p, graph_rect, data, color, pal, true);

    p.text(Pos2::new(graph_rect.left(), graph_rect.bottom() + 4.0), Align2::LEFT_TOP, lang.t("60 секунд", "60 seconds"), FontId::proportional(11.0), pal.text_dim);
    p.text(Pos2::new(graph_rect.right(), graph_rect.bottom() + 4.0), Align2::RIGHT_TOP, "0", FontId::proportional(11.0), pal.text_dim);

    let sy = graph_rect.bottom() + 28.0;
    match *selected {
        PerfItem::Cpu => {
            draw_stat(p, inner.left(), sy, lang.t("Использование", "Utilization"), &format!("{cpu_pct:.0}%"), pal);
            draw_stat(p, inner.left() + 140.0, sy, lang.t("Скорость", "Speed"), &format!("{cpu_freq:.2} {}", lang.t("ГГц", "GHz")).replace('.', ","), pal);
            draw_stat(p, inner.left(), sy + 56.0, lang.t("Процессы", "Processes"), &proc_count.to_string(), pal);
            draw_stat(p, inner.left() + 140.0, sy + 56.0, lang.t("Логических ЦП", "Logical processors"), &sys.cpus().len().to_string(), pal);
            draw_stat(p, inner.left(), sy + 112.0, lang.t("Время работы", "Up time"), &fmt_uptime(System::uptime()), pal);
        }
        PerfItem::Memory => {
            draw_stat(p, inner.left(), sy, lang.t("Используется", "In use"), &format!("{} {}", fmt_gb(used_mem), lang.t("ГБ", "GB")), pal);
            draw_stat(p, inner.left() + 150.0, sy, lang.t("Доступно", "Available"), &format!("{} {}", fmt_gb(total_mem.saturating_sub(used_mem)), lang.t("ГБ", "GB")), pal);
            draw_stat(p, inner.left(), sy + 56.0, lang.t("Всего", "Total"), &format!("{} {}", fmt_gb(total_mem), lang.t("ГБ", "GB")), pal);
            draw_stat(p, inner.left() + 150.0, sy + 56.0, lang.t("Загрузка", "Usage"), &format!("{mem_pct:.0}%"), pal);
        }
    }
}

fn draw_stat(p: &egui::Painter, x: f32, y: f32, label: &str, val: &str, pal: Palette) {
    p.text(Pos2::new(x, y), Align2::LEFT_TOP, label, FontId::proportional(11.0), pal.text_dim);
    p.text(Pos2::new(x, y + 16.0), Align2::LEFT_TOP, val, FontId::proportional(20.0), pal.text);
}

fn draw_graph(p: &egui::Painter, rect: Rect, data: &VecDeque<f32>, color: Color32, pal: Palette, grid: bool) {
    p.rect_filled(rect, 0.0, pal.bg);
    if grid {
        let gcol = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), if pal.dark { 45 } else { 35 });
        for i in 1..10 {
            let x = rect.left() + rect.width() * i as f32 / 10.0;
            p.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], Stroke::new(1.0, gcol));
            let y = rect.top() + rect.height() * i as f32 / 10.0;
            p.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], Stroke::new(1.0, gcol));
        }
    }
    if data.len() >= 2 {
        let step = rect.width() / (data.len() - 1) as f32;
        let mut pts: Vec<Pos2> = Vec::with_capacity(data.len());
        for (i, v) in data.iter().enumerate() {
            let x = rect.left() + i as f32 * step;
            let y = rect.bottom() - (v.clamp(0.0, 100.0) / 100.0) * rect.height();
            pts.push(Pos2::new(x, y));
        }
        let fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), if pal.dark { 45 } else { 28 });
        let mut poly = pts.clone();
        poly.push(Pos2::new(rect.right(), rect.bottom()));
        poly.push(Pos2::new(rect.left(), rect.bottom()));
        p.add(Shape::convex_polygon(poly, fill, Stroke::NONE));
        p.add(Shape::line(pts, Stroke::new(if grid { 1.4 } else { 1.0 }, color)));
    }
    p.rect_stroke(rect, 0.0, Stroke::new(1.0, color));
}
