use std::collections::HashSet;
use std::time::{Duration, Instant};
use eframe::egui::{self, Align2, FontId, Frame, Margin, Pos2, Rect, Sense, Stroke, Vec2};
use sysinfo::{Pid, System};
use crate::{
    icons::IconCache,
    model::{self, History, SortCol},
    other_tabs,
    perf_tab::{self, PerfItem},
    process_tab,
    props_dialog::{self, PropsDialog},
    settings::{self, Lang, Rate},
    theme::{self, Palette},
};

const TABS_RU: [&str; 7] = [
    "Процессы",
    "Производительность",
    "Журнал приложений",
    "Автозагрузка",
    "Пользователи",
    "Подробности",
    "Службы",
];

const TABS_EN: [&str; 7] = [
    "Processes",
    "Performance",
    "App history",
    "Startup",
    "Users",
    "Details",
    "Services",
];

pub struct TaskManager {
    sys: System,
    rows: Vec<model::Proc>,
    services: Vec<model::ServiceRow>,
    startup: Vec<model::StartupRow>,
    startup_sel: Option<usize>,
    bios_secs: Option<f32>,
    hist_cleared: bool,
    hist: History,
    tab: usize,
    perf_item: PerfItem,
    selected: Option<Pid>,
    expanded: HashSet<String>,
    icons: IconCache,
    col_widths: [f32; 5],
    sort_col: SortCol,
    sort_desc: bool,
    rate: Rate,
    dark: bool,
    lang: Lang,
    settings_open: bool,
    run_open: bool,
    run_cmd: String,
    props_dlg: Option<PropsDialog>,
    last: Instant,
}

impl TaskManager {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::setup_fonts(&cc.egui_ctx);
        let (rate, dark, lang) = settings::load();
        let pal = Palette::get(dark);
        theme::apply_visuals(&cc.egui_ctx, pal);

        let mut sys = model::init_system();
        let mut rows = model::read_processes(&mut sys, 1.0);
        model::sort_processes(&mut rows, SortCol::Name, false);
        let services = model::read_services();
        let startup = model::read_startup();
        let bios_secs = model::read_bios_time_secs();
        let mut hist = History::new();
        let mem_pct = if sys.total_memory() > 0 {
            sys.used_memory() as f32 * 100.0 / sys.total_memory() as f32
        } else {
            0.0
        };
        hist.push(model::read_cpu_pct(&sys, &rows), mem_pct, 0.0);

        Self {
            sys,
            rows,
            services,
            startup,
            startup_sel: None,
            bios_secs,
            hist_cleared: false,
            hist,
            tab: 0,
            perf_item: PerfItem::Cpu,
            selected: None,
            expanded: HashSet::new(),
            icons: IconCache::new(),
            col_widths: [110.0, 78.0, 96.0, 88.0, 88.0],
            sort_col: SortCol::Name,
            sort_desc: false,
            rate,
            dark,
            lang,
            settings_open: false,
            run_open: false,
            run_cmd: String::new(),
            props_dlg: None,
            last: Instant::now(),
        }
    }

    fn refresh(&mut self, ctx: &egui::Context) {
        let interval = Duration::from_secs_f32(self.rate.seconds());
        let elapsed = self.last.elapsed();
        if elapsed >= interval {
            self.sys.refresh_cpu_all();
            self.sys.refresh_memory();
            self.rows = model::read_processes(&mut self.sys, elapsed.as_secs_f32());
            model::sort_processes(&mut self.rows, self.sort_col, self.sort_desc);
            let mem_pct = if self.sys.total_memory() > 0 {
                self.sys.used_memory() as f32 * 100.0 / self.sys.total_memory() as f32
            } else {
                0.0
            };
            self.hist.push(model::read_cpu_pct(&self.sys, &self.rows), mem_pct, 0.0);
            self.last = Instant::now();
        }
        ctx.request_repaint_after(interval);
    }
}

impl eframe::App for TaskManager {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.refresh(ctx);
        let pal = Palette::get(self.dark);
        theme::apply_visuals(ctx, pal);

        egui::TopBottomPanel::top("menu")
            .frame(Frame::none().fill(pal.bg).inner_margin(Margin::symmetric(6.0, 2.0)))
            .show_separator_line(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let v = ui.visuals_mut();
                    v.widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                    v.widgets.inactive.bg_fill = egui::Color32::TRANSPARENT;
                    v.widgets.inactive.bg_stroke = Stroke::NONE;
                    v.widgets.hovered.weak_bg_fill = pal.hover;
                    v.widgets.hovered.bg_fill = pal.hover;
                    v.widgets.hovered.bg_stroke = Stroke::NONE;
                    v.widgets.active.weak_bg_fill = pal.selected;
                    v.widgets.active.bg_fill = pal.selected;
                    v.widgets.active.bg_stroke = Stroke::NONE;
                    v.widgets.open.weak_bg_fill = pal.selected;
                    v.widgets.open.bg_fill = pal.selected;
                    v.widgets.open.bg_stroke = Stroke::NONE;
                    ui.menu_button(self.lang.t("Файл", "File"), |ui| {
                        if ui.button(self.lang.t("Выполнить новую задачу", "Run new task")).clicked() {
                            self.run_open = true;
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button(self.lang.t("Выход", "Exit")).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                    ui.menu_button(self.lang.t("Параметры", "Options"), |ui| {
                        if ui.button(self.lang.t("Настройки", "Settings")).clicked() {
                            self.settings_open = true;
                            ui.close_menu();
                        }
                    });
                    ui.menu_button(self.lang.t("Вид", "View"), |ui| {
                        if ui.button(self.lang.t("Обновить сейчас", "Refresh now")).clicked() {
                            self.last = Instant::now() - Duration::from_secs(60);
                            ui.close_menu();
                        }
                    });
                });
            });

        egui::TopBottomPanel::top("tabs")
            .frame(Frame::none().fill(pal.bg).inner_margin(Margin { left: 4.0, right: 4.0, top: 4.0, bottom: 0.0 }))
            .show_separator_line(false)
            .show(ctx, |ui| {
                let h = 26.0;
                let w = ui.available_width();
                let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
                let p = ui.painter();
                let mut x = rect.left();
                let tabs = if self.lang == Lang::Ru { &TABS_RU } else { &TABS_EN };
                for (i, label) in tabs.iter().enumerate() {
                    let galley = p.layout_no_wrap((*label).to_owned(), FontId::proportional(12.0), pal.text);
                    let tw = galley.size().x + 18.0;
                    let active = self.tab == i;
                    let tr = Rect::from_min_max(
                        Pos2::new(x, if active { rect.top() } else { rect.top() + 3.0 }),
                        Pos2::new(x + tw, rect.bottom()),
                    );
                    let resp = ui.interact(tr, ui.id().with(label), Sense::click());
                    if resp.clicked() {
                        self.tab = i;
                    }
                    let bg = if active { pal.bg } else if resp.hovered() { pal.hover } else { pal.tab_inactive };
                    p.rect_filled(tr, 0.0, bg);
                    p.line_segment([tr.left_top(), tr.right_top()], Stroke::new(1.0, pal.border));
                    p.line_segment([tr.left_top(), tr.left_bottom()], Stroke::new(1.0, pal.border));
                    p.line_segment([tr.right_top(), tr.right_bottom()], Stroke::new(1.0, pal.border));
                    if !active {
                        p.line_segment([tr.left_bottom(), tr.right_bottom()], Stroke::new(1.0, pal.border));
                    }
                    p.text(tr.center(), Align2::CENTER_CENTER, *label, FontId::proportional(12.0), pal.text);
                    x += tw;
                }
                p.line_segment([Pos2::new(x, rect.bottom()), Pos2::new(rect.right(), rect.bottom())], Stroke::new(1.0, pal.border));
            });

        egui::TopBottomPanel::bottom("bottom")
            .frame(Frame::none().fill(pal.bar_bg).inner_margin(Margin::symmetric(10.0, 8.0)))
            .show_separator_line(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.colored_label(
                        pal.text_dim,
                        format!(
                            "{}: {}   {}: {:.0} {}",
                            self.lang.t("Процессов", "Processes"),
                            self.rows.len(),
                            self.lang.t("Обновление", "Refresh"),
                            self.rate.seconds(),
                            self.lang.t("с", "s")
                        ),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let show_kill = self.tab == 0 || self.tab == 5;
                        if show_kill {
                            let enabled = self.selected.is_some();
                            let btn = egui::Button::new(
                                egui::RichText::new(self.lang.t("Снять задачу", "End task"))
                                    .color(if enabled { pal.text } else { pal.btn_disabled_text }),
                            )
                            .fill(pal.btn_bg)
                            .stroke(Stroke::new(1.0, pal.btn_border))
                            .rounding(0.0)
                            .min_size(Vec2::new(88.0, 21.0));
                            if ui.add_enabled(enabled, btn).clicked() {
                                if let Some(pid) = self.selected.take() {
                                    model::end_process(&mut self.sys, pid);
                                    self.rows.retain(|r| r.pid != pid);
                                    self.last = Instant::now() - Duration::from_secs(60);
                                }
                            }
                        } else if self.tab == 3 {
                            let enabled = self.startup_sel.is_some();
                            let lbl = match self.startup_sel.and_then(|i| self.startup.get(i)) {
                                Some(it) if !it.enabled => self.lang.t("Включить", "Enable"),
                                _ => self.lang.t("Отключить", "Disable"),
                            };
                            let btn = egui::Button::new(
                                egui::RichText::new(lbl)
                                    .color(if enabled { pal.text } else { pal.btn_disabled_text }),
                            )
                            .fill(pal.btn_bg)
                            .stroke(Stroke::new(1.0, pal.btn_border))
                            .rounding(0.0)
                            .min_size(Vec2::new(88.0, 21.0));
                            if ui.add_enabled(enabled, btn).clicked() {
                                if let Some(i) = self.startup_sel {
                                    if let Some(it) = self.startup.get_mut(i) {
                                        it.enabled = !it.enabled;
                                    }
                                }
                            }
                        }
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(Frame::none().fill(pal.bg).inner_margin(Margin::same(0.0)))
            .show(ctx, |ui| {
                let cpu_pct = model::read_cpu_pct(&self.sys, &self.rows);
                let mem_pct = if self.sys.total_memory() > 0 {
                    self.sys.used_memory() as f32 * 100.0 / self.sys.total_memory() as f32
                } else {
                    0.0
                };
                match self.tab {
                    0 => {
                        let prev_col = self.sort_col;
                        let prev_desc = self.sort_desc;
                        process_tab::show(
                            ui,
                            &self.rows,
                            process_tab::Totals { cpu_pct, mem_pct, disk_pct: 0.0 },
                            &mut self.selected,
                            &mut self.expanded,
                            &mut self.icons,
                            &mut self.col_widths,
                            &mut self.sort_col,
                            &mut self.sort_desc,
                            self.lang,
                            pal,
                        );
                        if prev_col != self.sort_col || prev_desc != self.sort_desc {
                            model::sort_processes(&mut self.rows, self.sort_col, self.sort_desc);
                        }
                        if let Some(pid_u32) = ctx.data_mut(|d| d.remove_temp::<u32>(egui::Id::new("ctx_kill"))) {
                            let pid = Pid::from_u32(pid_u32);
                            model::end_process(&mut self.sys, pid);
                            self.rows.retain(|r| r.pid != pid);
                            if self.selected == Some(pid) { self.selected = None; }
                            self.last = Instant::now() - Duration::from_secs(60);
                        }
                        if let Some((pid_u32, name, path)) =
                            ctx.data_mut(|d| d.remove_temp::<(u32, String, std::path::PathBuf)>(egui::Id::new("ctx_props")))
                        {
                            self.props_dlg = Some(PropsDialog::open(Pid::from_u32(pid_u32), name, path));
                        }
                    }
                    1 => perf_tab::show(ui, &self.sys, &self.hist, &mut self.perf_item, self.rows.len(), self.lang, pal),
                    2 => other_tabs::show_history(ui, &self.rows, &mut self.hist_cleared, pal),
                    3 => other_tabs::show_startup(ui, &self.startup, &mut self.startup_sel, &mut self.icons, self.bios_secs, self.lang, pal),
                    4 => other_tabs::show_users(ui, &self.rows, cpu_pct, pal),
                    5 => other_tabs::show_details(ui, &self.rows, &mut self.selected, &mut self.icons, pal),
                    _ => other_tabs::show_services(ui, &self.services, pal),
                }
            });

        if self.settings_open {
            let prev = (self.rate, self.dark, self.lang);
            settings::show(ctx, &mut self.settings_open, &mut self.rate, &mut self.dark, &mut self.lang, pal);
            if (self.rate, self.dark, self.lang) != prev {
                settings::save(self.rate, self.dark, self.lang);
            }
        }
        if self.run_open {
            let mut keep = true;
            let mut close = false;
            egui::Window::new(self.lang.t("Создание задачи", "Create new task"))
                .open(&mut keep)
                .resizable(false)
                .collapsible(false)
                .fixed_size(Vec2::new(320.0, 96.0))
                .frame(Frame::window(&ctx.style()).fill(pal.bg).stroke(Stroke::new(1.0, pal.border)).rounding(0.0).inner_margin(Margin::same(12.0)))
                .show(ctx, |ui| {
                    ui.label(self.lang.t("Открыть:", "Open:"));
                    ui.add(egui::TextEdit::singleline(&mut self.run_cmd).desired_width(f32::INFINITY));
                    ui.add_space(6.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(self.lang.t("Отмена", "Cancel")).clicked() {
                            close = true;
                        }
                        if ui.button("OK").clicked() {
                            let cmd = self.run_cmd.trim().to_owned();
                            if !cmd.is_empty() {
                                let _ = std::process::Command::new("cmd").args(["/C", "start", "", &cmd]).spawn();
                            }
                            self.run_cmd.clear();
                            close = true;
                        }
                    });
                });
            if !keep || close {
                self.run_open = false;
            }
        }
        props_dialog::show(ctx, &mut self.props_dlg, self.lang, pal);
    }
}
