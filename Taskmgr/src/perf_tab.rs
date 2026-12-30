use crate::{
    app::TaskManager,
    model::{fmt_uptime, speed},
    theme::Palette,
};
use eframe::egui::*;
use std::collections::VecDeque;
fn graph(
    ui: &Ui,
    r: Rect,
    data: &VecDeque<f32>,
    color: Color32,
    scale: f32,
    grid: bool,
    p: Palette,
) {
    let painter = ui
        .painter()
        .with_clip_rect(ui.clip_rect().intersect(r.expand(1.)));
    painter.rect_filled(
        r,
        0.,
        if p.dark {
            Color32::from_gray(57)
        } else {
            Color32::WHITE
        },
    );
    if grid {
        for i in 1..12 {
            painter.vline(
                r.left() + i as f32 * r.width() / 12.,
                r.y_range(),
                Stroke::new(1_f32, p.border),
            );
        }
        for i in 1..10 {
            painter.hline(
                r.x_range(),
                r.top() + i as f32 * r.height() / 10.,
                Stroke::new(1_f32, p.border),
            );
        }
    }
    let mut points = Vec::with_capacity(60);
    for i in 0usize..60 {
        let val = i.checked_sub(60 - data.len()).map_or(0., |n| data[n]);
        let pt = pos2(
            r.left() + r.width() * i as f32 / 59.,
            r.bottom() - r.height() * (val / scale).clamp(0., 1.),
        );
        if let Some(&prev) = points.last() {
            let prev: Pos2 = prev;
            if pt.y < r.bottom() || prev.y < r.bottom() {
                painter.add(Shape::convex_polygon(
                    vec![prev, pt, pos2(pt.x, r.bottom()), pos2(prev.x, r.bottom())],
                    color.gamma_multiply(0.28),
                    Stroke::NONE,
                ));
            }
        }
        points.push(pt);
    }
    painter.add(Shape::line(points, Stroke::new(1.4_f32, color)));
    painter.rect_stroke(r, 0., Stroke::new(1_f32, color));
}
impl TaskManager {
    pub fn performance(&mut self, ui: &mut Ui, p: Palette) {
        let titles = [
            self.tr("ЦП", "CPU"),
            self.tr("Память", "Memory"),
            self.tr("Диск", "Disk"),
            self.tr("Сеть", "Network"),
        ];
        let colors = if p.dark {
            [
                Color32::from_rgb(90, 201, 233),
                Color32::from_rgb(160, 156, 255),
                Color32::from_rgb(137, 212, 105),
                Color32::from_rgb(245, 146, 188),
            ]
        } else {
            [
                Color32::from_rgb(32, 130, 175),
                Color32::from_rgb(126, 68, 186),
                Color32::from_rgb(68, 143, 33),
                Color32::from_rgb(196, 78, 128),
            ]
        };
        let current = self
            .hist
            .samples
            .each_ref()
            .map(|s| s.back().copied().unwrap_or_default());
        let scale = |i: usize| {
            if i < 2 {
                100.
            } else {
                self.hist.samples[i].iter().copied().fold(1024., f32::max) * 1.1
            }
        };
        let freq = self
            .sys
            .cpus()
            .first()
            .map_or(0., |c| c.frequency() as f32 / 1000.);
        let total = self.sys.total_memory() as f32 / 1073741824.;
        let used = self.sys.used_memory() as f32 / 1073741824.;
        let values = [
            format!("{:.0}%  {freq:.2} GHz", current[0]),
            format!("{used:.1}/{total:.1} GB  ({:.0}%)", current[1]),
            speed(current[2]),
            speed(current[3]),
        ];
        let (bounds, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let width = (bounds.width() * 0.28).clamp(174., 212.);
        for i in 0..4 {
            let r =
                Rect::from_min_size(bounds.min + vec2(0., i as f32 * 63. + 4.), vec2(width, 61.));
            let response = ui.interact(r, ui.id().with(i), Sense::click());
            if response.clicked() {
                self.perf = i
            }
            if response.hovered() || self.perf == i {
                ui.painter()
                    .rect_filled(r, 4., if self.perf == i { p.selected } else { p.hover });
            }
            graph(
                ui,
                Rect::from_min_size(r.min + vec2(7., 10.), vec2(53., 41.)),
                &self.hist.samples[i],
                colors[i],
                scale(i),
                false,
                p,
            );
            let paint = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
            paint.text(
                r.min + vec2(69., 10.),
                Align2::LEFT_TOP,
                titles[i],
                FontId::proportional(15.),
                p.text,
            );
            paint.text(
                r.min + vec2(69., 33.),
                Align2::LEFT_TOP,
                &values[i],
                FontId::proportional(12.),
                p.dim,
            );
        }
        let i = self.perf;
        let main = Rect::from_min_max(
            bounds.min + vec2(width + 21., 10.),
            bounds.max - vec2(12., 8.),
        );
        let paint = ui.painter();
        let t = paint.text(
            main.min,
            Align2::LEFT_TOP,
            titles[i],
            FontId::proportional(26.),
            p.text,
        );
        let detail = match i {
            0 => self.sys.cpus().first().map_or("", |c| c.brand()).to_owned(),
            1 => format!("{total:.1} GB"),
            2 => self.tr("Ввод-вывод процессов", "Process I/O").into(),
            _ => self.tr("Все адаптеры", "All adapters").into(),
        };
        paint
            .with_clip_rect(Rect::from_min_max(
                pos2(t.right() + 8., main.top()),
                main.max,
            ))
            .text(
                main.right_top() + vec2(0., 14.),
                Align2::RIGHT_CENTER,
                detail,
                FontId::proportional(13.),
                p.text,
            );
        let r = Rect::from_min_max(main.min + vec2(0., 55.), main.max - vec2(0., 129.));
        paint.text(
            r.min - vec2(0., 5.),
            Align2::LEFT_BOTTOM,
            if i < 2 {
                self.tr("Использование", "Utilization")
            } else {
                self.tr("Скорость передачи", "Transfer rate")
            },
            FontId::proportional(12.),
            p.dim,
        );
        paint.text(
            r.right_top() - vec2(0., 5.),
            Align2::RIGHT_BOTTOM,
            if i < 2 {
                "100%".into()
            } else {
                speed(scale(i))
            },
            FontId::proportional(12.),
            p.dim,
        );
        if i == 0 {
            let response = ui.interact(r, ui.id().with("cpu_graph"), Sense::click());
            if response.double_clicked() {
                self.logical = !self.logical;
            }
            let mut choice = self.logical;
            response.context_menu(|ui| {
                for (logical, name) in [
                    (false, self.tr("Общая нагрузка", "Overall utilization")),
                    (true, self.tr("Логические процессоры", "Logical processors")),
                ] {
                    if ui.selectable_label(choice == logical, name).clicked() {
                        choice = logical;
                        ui.close_menu();
                    }
                }
            });
            self.logical = choice;
        }
        if i == 0 && self.logical && !self.cores.is_empty() {
            let n = self.cores.len();
            let cols = ((n as f32 * r.aspect_ratio()).sqrt().round() as usize).clamp(1, n);
            let size = r.size() / vec2(cols as f32, n.div_ceil(cols) as f32);
            for (index, data) in self.cores.iter().enumerate() {
                let cell = Rect::from_min_size(
                    r.min + size * vec2((index % cols) as f32, (index / cols) as f32),
                    size,
                )
                .shrink(1.5);
                graph(ui, cell, data, colors[0], 100., cell.width() > 95., p);
                if ui.rect_contains_pointer(cell) {
                    show_tooltip_at_pointer(
                        ui.ctx(),
                        ui.layer_id(),
                        ui.id().with("cpu_tip"),
                        |ui| {
                            ui.label(format!(
                                "{} {index} · {:.1}%",
                                titles[0],
                                data.back().copied().unwrap_or_default()
                            ));
                        },
                    );
                }
            }
        } else {
            graph(ui, r, &self.hist.samples[i], colors[i], scale(i), true, p);
        }
        paint.text(
            r.left_bottom() + vec2(0., 3.),
            Align2::LEFT_TOP,
            self.tr("Последние 60 замеров", "Last 60 samples"),
            FontId::proportional(12.),
            p.dim,
        );
        let fields = match i {
            0 => vec![
                (
                    self.tr("Использование", "Utilization"),
                    format!("{:.0}%", current[0]),
                ),
                (self.tr("Скорость", "Speed"), format!("{freq:.2} GHz")),
                (
                    self.tr("Процессы", "Processes"),
                    self.rows.len().to_string(),
                ),
                (
                    self.tr("Время работы", "Up time"),
                    fmt_uptime(sysinfo::System::uptime()),
                ),
                (
                    self.tr("Логические ЦП", "Logical CPUs"),
                    self.sys.cpus().len().to_string(),
                ),
            ],
            1 => vec![
                (self.tr("Используется", "In use"), format!("{used:.1} GB")),
                (
                    self.tr("Доступно", "Available"),
                    format!("{:.1} GB", self.sys.available_memory() as f32 / 1073741824.),
                ),
                (self.tr("Загрузка", "Usage"), format!("{:.0}%", current[1])),
            ],
            _ => vec![
                (self.tr("Сейчас", "Current"), values[i].clone()),
                (self.tr("Пик", "Peak"), speed(scale(i) / 1.1)),
            ],
        };
        for (j, (title, val)) in fields.iter().enumerate() {
            let pos =
                r.left_bottom() + vec2((j % 3) as f32 * r.width() / 3., 26. + (j / 3) as f32 * 50.);
            paint.text(
                pos,
                Align2::LEFT_TOP,
                title,
                FontId::proportional(12.),
                p.dim,
            );
            paint.text(
                pos + vec2(0., 16.),
                Align2::LEFT_TOP,
                val,
                FontId::proportional(if r.width() > 480. { 19. } else { 15. }),
                p.text,
            );
        }
    }
}
