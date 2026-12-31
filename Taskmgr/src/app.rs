use crate::{
    fonts::{self, label},
    icons::IconCache,
    model::{self, History, Proc, Service, Sort, Startup},
    settings::{self, Lang, Rate},
    theme::{glyph, Palette},
};
use eframe::egui::*;
use std::{
    io,
    time::{Duration, Instant},
};
use sysinfo::{Networks, Pid, ProcessesToUpdate, System, Users};

const PAGES: [(char, &str, &str); 8] = [
    ('\u{e910}', "Процессы", "Processes"),
    ('\u{e911}', "Производительность", "Performance"),
    ('\u{e90d}', "Журнал приложений", "App history"),
    ('\u{e912}', "Автозагрузка", "Startup apps"),
    ('\u{e90f}', "Пользователи", "Users"),
    ('\u{e913}', "Подробности", "Details"),
    ('\u{e90e}', "Службы", "Services"),
    ('\u{e900}', "Параметры", "Settings"),
];
pub struct TaskManager {
    pub appearance_open: bool,
    pub appearance: crate::appearance::Appearance,
    pub sys: System,
    users: Users,
    net: Networks,
    pub rows: Vec<Proc>,
    pub hist: History,
    pub icons: IconCache,
    pub services: Vec<Service>,
    pub startup: Vec<Startup>,
    pub service: Option<String>,
    pub tab: usize,
    pub perf: usize,
    pub logical: bool,
    pub cores: Vec<std::collections::VecDeque<f32>>,
    pub expanded: bool,
    pub search: String,
    pub selected: Option<(Pid, u64)>,
    pub sort: Sort,
    pub desc: bool,
    pub collapsed: [bool; 3],
    pub groups: std::collections::HashSet<String>,
    pub widths: [f32; 4],
    pub lang: Lang,
    pub rate: Rate,
    pub dark: bool,
    pub always_top: bool,
    pub error: String,
    pub confirm: Option<(Pid, u64, String)>,
    pub run: Option<String>,
    last: Instant,
    pub force: bool,
    #[cfg(windows)]
    times: Option<[u64; 3]>,
    first: bool,
    inventory: Instant,
}
impl TaskManager {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        fonts::install(&cc.egui_ctx);
        let (rate, dark, lang) = settings::load();
        let mut app = Self {
            appearance_open: std::env::args_os().skip(1).any(|arg| arg == "--appearance"),
            appearance: crate::appearance::Appearance::load("taskmgr"),
            sys: System::new(),
            users: Users::new_with_refreshed_list(),
            net: Networks::new_with_refreshed_list(),
            rows: vec![],
            hist: History::default(),
            icons: IconCache::new(),
            services: vec![],
            startup: vec![],
            service: None,
            tab: 0,
            perf: 0,
            logical: false,
            cores: Vec::new(),
            expanded: false,
            search: String::new(),
            selected: None,
            sort: Sort::Name,
            desc: false,
            collapsed: [false; 3],
            groups: Default::default(),
            widths: [108., 81., 103., 113.],
            lang,
            rate,
            dark,
            always_top: false,
            error: String::new(),
            confirm: None,
            run: None,
            last: Instant::now(),
            force: true,
            #[cfg(windows)]
            times: None,
            first: true,
            inventory: Instant::now(),
        };
        app.refresh(&cc.egui_ctx);
        app
    }
    pub fn tr(&self, ru: &'static str, en: &'static str) -> &'static str {
        self.lang.t(ru, en)
    }
    fn title(&self, i: usize) -> &'static str {
        self.tr(PAGES[i].1, PAGES[i].2)
    }
    pub fn change(&mut self, i: usize) {
        if i != self.tab {
            self.search.clear();
            self.error.clear();
            self.tab = i;
            self.selected = None;
            self.service = None;
            self.force = true;
        }
    }
    pub fn report(&mut self, r: io::Result<()>) {
        self.error = r.err().map(|e| e.to_string()).unwrap_or_default()
    }
    pub fn current(&self) -> Option<&Proc> {
        let key = self.selected?;
        self.rows.iter().find(|p| (p.pid, p.start) == key)
    }
    pub fn end(&mut self) {
        if let Some(p) = self.current() {
            if p.pid.as_u32() <= 4 || p.pid.as_u32() == std::process::id() {
                self.error = self
                    .tr("Завершение недоступно", "End task unavailable")
                    .into();
                return;
            }
            self.confirm = Some((p.pid, p.start, p.name.clone()));
        }
    }
    fn refresh(&mut self, ctx: &Context) {
        let elapsed = self.last.elapsed().as_secs_f32();
        let interval = if ctx.input(|i| i.viewport().minimized == Some(true)) {
            self.rate.seconds().max(4.)
        } else {
            self.rate.seconds()
        };
        let due = self.force || elapsed >= interval;
        if due {
            if self.force || self.inventory.elapsed().as_secs() >= 10 {
                #[cfg(windows)]
                match self.tab {
                    6 => match crate::windows::services() {
                        Ok(s) => self.services = s,
                        Err(e) => self.error = e.to_string(),
                    },
                    3 => self.startup = crate::windows::startup(),
                    _ => {}
                }
                self.inventory = Instant::now();
            }
            if self.first || elapsed >= 0.2 {
                if self.first || self.tab == 1 && self.perf == 0 {
                    self.sys.refresh_cpu_all()
                } else {
                    self.sys.refresh_cpu_usage()
                }
                self.sys.refresh_memory();
                let dt = if self.first { 0. } else { elapsed };
                self.rows = model::read(&mut self.sys, &self.users, dt);
                model::sort(&mut self.rows, self.sort, self.desc);
                if self.force {
                    self.net.refresh_list();
                }
                self.net.refresh();
                let net = if dt > 0. {
                    self.net
                        .values()
                        .map(|n| n.received() + n.transmitted())
                        .sum::<u64>() as f32
                        / dt
                } else {
                    0.
                };
                self.cores.resize_with(self.sys.cpus().len(), || {
                    std::collections::VecDeque::with_capacity(60)
                });
                for (samples, cpu) in self.cores.iter_mut().zip(self.sys.cpus()) {
                    if samples.len() == 60 {
                        samples.pop_front();
                    }
                    samples.push_back(cpu.cpu_usage().clamp(0., 100.));
                }
                let cpu = self.sys.global_cpu_usage();
                #[cfg(windows)]
                let cpu = crate::windows::times()
                    .and_then(|now| {
                        self.times
                            .replace(now)
                            .and_then(|old| model::busy_percent(old, now))
                    })
                    .unwrap_or(cpu);
                self.hist.push(
                    &self.rows,
                    dt,
                    cpu.clamp(0., 100.),
                    self.sys.used_memory() as f32 * 100. / self.sys.total_memory().max(1) as f32,
                    net,
                );
                if self.selected.is_some() && self.current().is_none() {
                    self.selected = None
                }
                self.first = false;
                self.last = Instant::now();
            }
            self.force = false;
        }
        if interval.is_finite() {
            ctx.request_repaint_after(Duration::from_secs_f32(
                (interval - self.last.elapsed().as_secs_f32()).max(0.02),
            ))
        }
    }
    fn header(&mut self, ui: &mut Ui, p: Palette) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            if ui.add_sized([43., 32.], Button::new(glyph('☰'))).clicked() {
                self.expanded = !self.expanded
            }
            let w = ui.available_width();
            let (title, _) =
                ui.allocate_exact_size(vec2((w * 0.27).clamp(170., 320.), 30.), Sense::hover());
            fonts::row(
                ui.painter(),
                title,
                '\u{e922}',
                self.tr("Диспетчер задач WiRusto", "WiRusto Task Manager"),
                p.text,
            );
            if matches!(self.tab, 0 | 2 | 3 | 4 | 5 | 6) {
                let width = (w * 0.36).min(414.);
                Frame::none()
                    .fill(p.bg)
                    .rounding(5.)
                    .stroke(Stroke::new(1_f32, p.border))
                    .inner_margin(Margin::symmetric(8., 4.))
                    .show(ui, |ui| {
                        ui.set_width(width - 16.);
                        ui.label(glyph('\u{e721}').color(p.dim));
                        let hint = if matches!(self.tab, 0 | 5) {
                            self.tr("Поиск по имени или ИД процесса", "Search by name or PID")
                        } else {
                            self.tr("Поиск", "Search")
                        };
                        let r = ui.add(
                            TextEdit::singleline(&mut self.search)
                                .id(Id::new("task-search"))
                                .frame(false)
                                .hint_text(hint)
                                .desired_width(width - 70.),
                        );
                        if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
                            r.request_focus()
                        }
                        if r.changed() {
                            self.selected = None;
                            self.service = None
                        }
                        if !self.search.is_empty()
                            && (ui.small_button("×").clicked()
                                || r.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape)))
                        {
                            self.search.clear()
                        }
                    });
            }
            crate::caption::controls(ui, p.rail, p.hover, p.text);
        });
    }
    fn nav(&mut self, ui: &mut Ui, p: Palette, wide: bool) {
        for (i, (icon, _, _)) in PAGES.iter().enumerate() {
            if i == 7 {
                ui.add_space((ui.available_height() - 41.).max(0.))
            }
            let (r, res) = ui.allocate_exact_size(vec2(ui.available_width(), 37.), Sense::click());
            if i == self.tab || res.hovered() {
                ui.painter()
                    .rect_filled(r, 5., if i == self.tab { p.selected } else { p.hover });
            }
            if i == self.tab {
                ui.painter().rect_filled(
                    Rect::from_center_size(r.left_center() + vec2(1.5, 0.), vec2(3., 17.)),
                    2.,
                    p.accent,
                );
            }
            let title = self.title(i);
            fonts::row(
                ui.painter(),
                r.shrink2(vec2(10., 0.)),
                *icon,
                if wide { title } else { "" },
                p.text,
            );
            if res.clicked() {
                self.change(i)
            }
            if !wide {
                res.on_hover_text(title);
            }
        }
    }
    fn actions(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.set_height(36.);
            ui.label(RichText::new(self.title(self.tab)).size(16.).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button(glyph('\u{e92b}'), |ui| {
                    if ui
                        .button(label(self.tr(
                            "\u{e900}  Оформление WiRusto",
                            "\u{e900}  WiRusto appearance",
                        )))
                        .clicked()
                    {
                        self.appearance_open = true;
                        ui.close_menu();
                    }
                    if ui
                        .button(label(
                            self.tr("\u{e72c}   Обновить     F5", "\u{e72c}   Refresh     F5"),
                        ))
                        .clicked()
                    {
                        self.force = true;
                        ui.close_menu()
                    }
                    if ui
                        .button(label(
                            self.tr("\u{e900}   Параметры", "\u{e900}   Settings"),
                        ))
                        .clicked()
                    {
                        self.change(7);
                        ui.close_menu()
                    }
                });
                if matches!(self.tab, 0 | 5) {
                    let end = self.tr("\u{e916}  Завершить задачу", "\u{e916}  End task");
                    if ui
                        .add_enabled(self.current().is_some(), Button::new(label(end)))
                        .clicked()
                    {
                        self.end()
                    }
                    ui.separator();
                }
                if self.tab == 2 {
                    if ui
                        .button(label(self.tr(
                            "\u{e74d}  Удалить журнал",
                            "\u{e74d}  Delete usage history",
                        )))
                        .clicked()
                    {
                        self.hist.usage.clear()
                    }
                } else if self.tab == 1 && self.rate == Rate::Paused {
                    if ui
                        .button(self.tr("Возобновить обновление", "Resume updates"))
                        .clicked()
                    {
                        self.rate = Rate::Medium;
                        settings::save(self.rate, self.dark, self.lang);
                        self.force = true;
                    }
                } else if self.tab == 3 {
                    #[cfg(windows)]
                    if ui
                        .button(label(self.tr(
                            "\u{e900}  Параметры Windows",
                            "\u{e900}  Startup settings",
                        )))
                        .clicked()
                    {
                        self.report(crate::windows::run("ms-settings:startupapps"))
                    }
                } else if self.tab == 6 {
                    #[cfg(windows)]
                    if ui
                        .button(label(
                            self.tr("\u{e90e}  Открыть службы", "\u{e90e}  Open Services"),
                        ))
                        .clicked()
                    {
                        self.report(crate::windows::run("services.msc"))
                    }
                } else if self.tab != 7
                    && ui
                        .button(label(self.tr(
                            "\u{e901}  Запустить новую задачу",
                            "\u{e901}  Run new task",
                        )))
                        .clicked()
                {
                    self.run = Some(String::new())
                }
            });
        });
    }
    fn dialogs(&mut self, ctx: &Context) {
        let esc = ctx.input(|i| i.key_pressed(Key::Escape));
        if let Some((pid, start, name)) = self.confirm.clone() {
            Window::new(self.tr("Завершить задачу?", "End task?"))
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .resizable(false)
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.label(format!("{name}  ·  PID {pid}"));
                    ui.label(self.tr(
                        "Несохранённые данные могут быть потеряны.",
                        "Unsaved data may be lost.",
                    ));
                    ui.horizontal(|ui| {
                        if esc || ui.button(self.tr("Отмена", "Cancel")).clicked() {
                            self.confirm = None
                        }
                        if ui.button(self.tr("Завершить", "End task")).clicked() {
                            self.sys
                                .refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
                            if !self
                                .sys
                                .process(pid)
                                .is_some_and(|p| p.start_time() == start && p.kill())
                            {
                                self.error = self
                                    .tr(
                                        "Процесс сменился или недоступен",
                                        "Process changed or access denied",
                                    )
                                    .into()
                            }
                            self.confirm = None;
                            self.force = true;
                        }
                    });
                });
        }
        if let Some(mut value) = self.run.take() {
            let mut open = !esc;
            Window::new(self.tr("Создание задачи", "Create new task"))
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(self.tr("Открыть", "Open"));
                    let field = ui.add(TextEdit::singleline(&mut value).desired_width(345.));
                    field.request_focus();
                    ui.horizontal(|ui| {
                        if ui.button(self.tr("Отмена", "Cancel")).clicked() {
                            open = false
                        }
                        if ui
                            .add_enabled(!value.trim().is_empty(), Button::new("OK"))
                            .clicked()
                            || (!value.trim().is_empty()
                                && ctx.input(|i| i.key_pressed(Key::Enter)))
                        {
                            #[cfg(windows)]
                            let result = crate::windows::run(&value);
                            #[cfg(not(windows))]
                            let result = std::process::Command::new(value.trim()).spawn().map(drop);
                            self.report(result);
                            open = false;
                        }
                    });
                });
            if open {
                self.run = Some(value)
            }
        }
    }
}
impl eframe::App for TaskManager {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let mut p = Palette::get(self.dark);
        p.accent = self.appearance.accent();
        if ctx.style().visuals.widgets.inactive.weak_bg_fill != Color32::TRANSPARENT
            || ctx.style().visuals.panel_fill != p.bg
            || ctx.style().visuals.dark_mode != p.dark
        {
            p.apply(ctx)
        }
        self.appearance.apply(ctx);
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::Comma)) {
            self.appearance_open = !self.appearance_open;
        }

        let surface = self.appearance;
        let modal = self.run.is_some() || self.confirm.is_some();
        if !modal {
            if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::Tab)) {
                self.change((self.tab + 1) % 7);
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::Tab)) {
                self.change((self.tab + 6) % 7);
            }
            if ctx.input(|i| i.key_pressed(Key::F5)) {
                self.force = true
            }
            if !ctx.wants_keyboard_input()
                && ctx.input(|i| i.key_pressed(Key::Delete))
                && matches!(self.tab, 0 | 5)
            {
                self.end()
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::N)) {
                self.run = Some(String::new())
            }
        }
        self.refresh(ctx);
        let wide = self.expanded && ctx.screen_rect().width() >= 860.;
        TopBottomPanel::top("title")
            .frame(
                Frame::none()
                    .fill(surface.surface(p.rail))
                    .inner_margin(Margin::symmetric(4., 5.)),
            )
            .show(ctx, |ui| {
                if modal {
                    ui.disable()
                }
                self.header(ui, p)
            });
        SidePanel::left("sections")
            .exact_width(if wide { 222. } else { 50. })
            .resizable(false)
            .frame(Frame::none().fill(surface.surface(p.rail)).inner_margin(5.))
            .show(ctx, |ui| {
                if modal {
                    ui.disable()
                }
                self.nav(ui, p, wide)
            });
        CentralPanel::default()
            .frame(
                Frame::none()
                    .rounding(Rounding {
                        nw: 9.,
                        ..Default::default()
                    })
                    .fill(surface.surface(p.bg))
                    .inner_margin(Margin::symmetric(13., 5.)),
            )
            .show(ctx, |ui| {
                if modal {
                    ui.disable()
                }
                self.actions(ui);
                ui.separator();
                if !self.error.is_empty() {
                    ui.horizontal(|ui| {
                        if ui.small_button("×").clicked() {
                            self.error.clear()
                        }
                        ui.colored_label(Color32::LIGHT_RED, &self.error);
                    });
                }
                ui.push_id(self.tab, |ui| match self.tab {
                    0 | 5 => self.processes(ui, p),
                    1 => self.performance(ui, p),
                    7 => self.settings(ui, p),
                    _ => self.other(ui, p),
                });
            });
        self.dialogs(ctx);
        if self.appearance_open {
            self.appearance
                .dialog(ctx, "taskmgr", &mut self.appearance_open);
        }
        crate::caption::resize(ctx);
    }
}
