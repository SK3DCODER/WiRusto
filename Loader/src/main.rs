#![cfg_attr(windows, windows_subsystem = "windows")]
#[path = "../../shared/fonts.rs"]
#[allow(dead_code)]
mod fonts;
#[cfg(any(windows, test))]
mod install;
#[cfg(windows)]
mod native;
use eframe::egui::*;
use std::sync::mpsc;
#[path = "../../shared/appearance.rs"]
#[allow(dead_code)]
mod appearance;
#[cfg(windows)]
#[path = "../../shared/console_style.rs"]
mod console_style;
mod updates;
#[cfg(windows)]
fn layout() -> std::io::Result<install::Layout> {
    use std::io::Error;
    Ok(install::Layout {
        root: dirs::data_local_dir()
            .ok_or_else(|| Error::other("LocalAppData"))?
            .join("Programs/WiRusto"),
        programs: dirs::data_dir()
            .ok_or_else(|| Error::other("AppData"))?
            .join("Microsoft/Windows/Start Menu/Programs"),
        desktop: dirs::desktop_dir(),
        taskbar: dirs::data_dir()
            .map(|d| d.join("Microsoft/Internet Explorer/Quick Launch/User Pinned/TaskBar")),
        system: native::originals()?,
    })
}
enum Operation {
    Install,
    Remove,
    EmbeddedUpdate,
    Repair,
    SwitchShortcuts,
    Download(updates::Release),
}
#[derive(Clone, Copy)]
enum App {
    Explorer,
    Tasks,
    Cmd,
    PowerShell,
    Editor,
    Run,
    Bar,
}
impl App {
    const ALL: [(App, &str, char); 7] = [
        (Self::Explorer, "Проводник", '\u{e8b7}'),
        (Self::Tasks, "Диспетчер задач", '\u{e910}'),
        (Self::Cmd, "CMD", '\u{e908}'),
        (Self::PowerShell, "PowerShell", '\u{e908}'),
        (Self::Editor, "Блокнот", '\u{e91c}'),
        (Self::Run, "Выполнить", '\u{e901}'),
        (Self::Bar, "Панель WiRusto", '\u{e91c}'),
    ];
    #[cfg(windows)]
    fn launch(self, settings: bool) -> std::io::Result<()> {
        let (index, mode) = match self {
            Self::Explorer => (0, None),
            Self::Tasks => (1, None),
            Self::Cmd => (2, None),
            Self::PowerShell => (3, None),
            Self::Editor => (4, Some("--editor")),
            Self::Run => (4, Some("--run")),
            Self::Bar => (4, Some("--bar")),
        };
        let layout = layout()?;
        let exe = layout.root.join(install::FILES[index]);
        if !exe.is_file() {
            return Err(std::io::Error::other(format!(
                "Файл не найден: {}. В разделе «Установка» нажмите «Обновить или восстановить».",
                exe.display()
            )));
        }
        let mut child = std::process::Command::new(exe);
        if let Some(mode) = mode {
            child.arg(mode);
        }
        if settings {
            child.arg("--appearance");
        }
        child.spawn().map(drop)
    }
    #[cfg(not(windows))]
    fn launch(self, _: bool) -> std::io::Result<()> {
        Err(std::io::Error::other(
            "Приложения доступны в Windows 10 и 11 x64",
        ))
    }
}
#[cfg(windows)]
fn perform(operation: Operation, switch: bool, desktop: bool) -> std::io::Result<String> {
    let _apt = native::Apartment::init()?;
    let paths = layout()?;
    use std::os::windows::fs::OpenOptionsExt;
    let parent = paths.root.parent().unwrap();
    std::fs::create_dir_all(parent)?;
    // An exclusive, delete-on-close file keeps a second setup from uninstalling mid-copy.
    let _lock = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .custom_flags(0x04000000)
        .open(parent.join(".wirusto-setup.lock"))?;
    let payload = [
        include_bytes!(concat!(env!("OUT_DIR"), "/explorer.exe")).as_slice(),
        include_bytes!(concat!(env!("OUT_DIR"), "/taskmgr.exe")).as_slice(),
        include_bytes!(concat!(env!("OUT_DIR"), "/wirusto-cmd.exe")).as_slice(),
        include_bytes!(concat!(env!("OUT_DIR"), "/wirusto-powershell.exe")).as_slice(),
        include_bytes!(concat!(env!("OUT_DIR"), "/wirusto-desktop.exe")).as_slice(),
    ];
    match operation {
        Operation::Install => {
            let count = paths.install(switch, payload)?;
            let status = if count > 0 {
                format!("Переключено ярлыков: {count}.")
            } else {
                "Системные точки запуска работают как прежде.".into()
            };
            let links = paths
                .repair_shortcuts(desktop)
                .err()
                .map(|e| format!(" Ярлыки: {e}"))
                .unwrap_or_default();
            Ok(format!(
                "WiRusto установлен. Открывайте приложения в разделе «Приложения». {status}{links}"
            ))
        }
        Operation::Remove => {
            paths.uninstall()?;
            Ok("Ярлыки восстановлены. WiRusto удалён.".into())
        }
        Operation::EmbeddedUpdate => {
            paths.update_apps(env!("CARGO_PKG_VERSION"), payload)?;
            let links = paths
                .repair_shortcuts(desktop)
                .err()
                .map(|e| format!(" Ярлыки: {e}"))
                .unwrap_or_default();
            Ok(format!(
                "Установлена версия {}.{links}",
                env!("CARGO_PKG_VERSION")
            ))
        }
        Operation::Repair => {
            paths.repair_shortcuts(desktop)?;
            Ok("Ярлыки WiRusto восстановлены.".into())
        }
        Operation::SwitchShortcuts => {
            let n = paths.switch_shortcuts()?;
            Ok(if n > 0 {
                format!("Переключено ярлыков: {n}. Если значок открывает Windows, закрепите запущенное приложение WiRusto.")
            } else {
                "Новых подходящих ярлыков нет. Чтобы закрепить WiRusto, сначала откройте нужное приложение.".into()
            })
        }
        Operation::Download(release) => {
            let data = updates::download(&release)?;
            paths.update_apps(&release.version, updates::payload(&data)?)?;
            Ok(format!("Установлена версия {}", release.version))
        }
    }
}
#[cfg(not(windows))]
fn perform(operation: Operation, _: bool, _: bool) -> std::io::Result<String> {
    if let Operation::Download(release) = operation {
        let _ = release.version;
    }
    Err(std::io::Error::other(
        "Установка доступна в Windows 10 и 11 x64",
    ))
}

fn installed() -> bool {
    #[cfg(windows)]
    return layout().is_ok_and(|l| l.root.join("wirusto.owner").is_file());
    #[cfg(not(windows))]
    false
}
#[derive(Default)]
struct Setup {
    switch: bool,
    desktop: bool,
    open_after_install: bool,
    start_after_job: bool,
    console_settings: Option<bool>,
    show_apps_after_job: bool,
    remove: bool,
    confirm: bool,
    msg: String,
    error: bool,
    page: usize,
    style: appearance::Appearance,
    releases: Vec<updates::Release>,
    pending: Option<updates::Release>,
    updates_state: String,
    fetch: Option<mpsc::Receiver<std::io::Result<Vec<updates::Release>>>>,
    rx: Option<mpsc::Receiver<std::io::Result<String>>>,
}
fn installed_version() -> Option<String> {
    #[cfg(windows)]
    return std::fs::read_to_string(layout().ok()?.root.join("installed")).ok();
    #[cfg(not(windows))]
    None
}
#[cfg(windows)]
fn terminal_style(ui: &mut Ui, ps: bool) {
    let name = if ps { "PowerShell" } else { "CMD" };
    ui.collapsing(name,|ui|{
        let id=Id::new(("console",ps));
        let (mut enabled,mut fg,mut bg)=ui.ctx().data_mut(|d|d.get_temp(id).unwrap_or_else(||console_style::load(ps).map_or((false,7,0),|(fg,bg)|(true,fg,bg))));
        ui.checkbox(&mut enabled,"Свои цвета интерактивной консоли");
        ui.add_enabled_ui(enabled,|ui|{
            for (label,value) in [("Текст",&mut fg),("Фон",&mut bg)]{
                let names=["Чёрный","Синий","Зелёный","Бирюзовый","Красный","Пурпурный","Жёлтый","Серый","Тёмно-серый","Ярко-синий","Ярко-зелёный","Ярко-бирюзовый","Ярко-красный","Ярко-пурпурный","Ярко-жёлтый","Белый"];
                ComboBox::from_id_salt(label).selected_text(names[usize::from(*value)]).show_ui(ui,|ui|{
                    for (i,name) in names.iter().enumerate(){ui.selectable_value(value,i as u8,*name);}
                });
            }
        });
        ui.ctx().data_mut(|d|d.insert_temp(id,(enabled,fg,bg)));
        if ui.button("Сохранить цвета").clicked(){
            let status=console_style::save(ps,enabled.then_some((fg,bg))).map(|_|"Применится при новом запуске".to_owned()).unwrap_or_else(|e|e.to_string());
            ui.ctx().data_mut(|d|d.insert_temp(id.with("status"),status));
        }
        if let Some(status)=ui.ctx().data_mut(|d|d.get_temp::<String>(id.with("status"))){ui.weak(status);}
        ui.weak("Шрифт, материал окна и прозрачность задаются в настройках Windows Terminal или свойств консоли.");
    });
}
impl Setup {
    fn check(&mut self, ctx: &Context) {
        if self.fetch.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.fetch = Some(rx);
        self.updates_state = "Проверка версий…".into();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(updates::list());
            ctx.request_repaint();
        });
    }
    fn operation(&mut self, ctx: &Context, operation: Operation) {
        let (tx, rx) = mpsc::channel();
        let switch = self.switch;
        let desktop = self.desktop;
        self.start_after_job = matches!(&operation, Operation::Install) && self.open_after_install;
        self.show_apps_after_job = matches!(
            &operation,
            Operation::Install
                | Operation::EmbeddedUpdate
                | Operation::Repair
                | Operation::Download(_)
        );
        let ctx = ctx.clone();
        self.error = false;
        self.msg = "Выполняется…".into();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(perform(operation, switch, desktop));
            ctx.request_repaint();
        });
    }
    fn apps_page(&mut self, ui: &mut Ui, ctx: &Context) {
        ui.heading("Приложения WiRusto");
        if !self.remove {
            ui.weak("Сначала установите WiRusto.");
            if ui.button("Перейти к установке").clicked() {
                self.page = 0;
            }
            return;
        }
        ui.weak("Пуск → Все приложения → WiRusto");
        let current = installed_version();
        if current.as_deref() != Some(env!("CARGO_PKG_VERSION")) {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!(
                    "Установлено: {}",
                    current.as_deref().unwrap_or("версия неизвестна")
                ));
                if ui
                    .button(format!("Установить {}", env!("CARGO_PKG_VERSION")))
                    .on_hover_text("Перед обновлением закройте приложения WiRusto")
                    .clicked()
                {
                    self.operation(ctx, Operation::EmbeddedUpdate);
                }
            });
        }

        #[cfg(windows)]
        if ui.button("Открыть папку установки").clicked() {
            let result =
                layout().and_then(|l| std::process::Command::new(&l.system[0]).arg(l.root).spawn());
            if let Err(e) = result {
                self.error = true;
                self.msg = e.to_string();
            }
        }
        for (app, name, icon) in App::ALL {
            ui.horizontal(|ui| {
                let (row, _) = ui.allocate_exact_size(vec2(184., 32.), Sense::hover());
                fonts::row(ui.painter(), row, icon, name, ui.visuals().text_color());
                let open = ui.button("Открыть").clicked();
                let style = ui.button("Оформление").clicked();
                if style && matches!(app, App::Cmd | App::PowerShell) {
                    self.page = 1;
                    self.console_settings = Some(matches!(app, App::PowerShell));
                } else if open || style {
                    if let Err(e) = app.launch(style) {
                        self.error = true;
                        self.msg = e.to_string();
                    }
                }
            });
        }
    }
    fn install_page(&mut self, ui: &mut Ui, ctx: &Context) {
        ui.heading(if self.remove {
            "Установка WiRusto"
        } else {
            "Установить WiRusto"
        });
        ui.weak("Windows 10 / 11 · x64");
        ui.weak("WiRusto запускается отдельными приложениями. Выход из Windows и перезапуск оболочки не требуются.");
        ui.add_space(14.);
        for (icon, name, desc) in [
            ('\u{e8b7}', "Проводник", "Вкладки, поиск и предпросмотр"),
            (
                '\u{e910}',
                "Диспетчер задач",
                "Процессы и производительность",
            ),
            ('\u{e908}', "Консоли", "CMD и Windows PowerShell"),
            (
                '\u{e91c}',
                "Инструменты",
                "Выполнить, Блокнот и панель запуска",
            ),
        ] {
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.), Sense::hover());
            fonts::row(ui.painter(), row, icon, name, ui.visuals().text_color());
            ui.painter().text(
                row.right_center(),
                Align2::RIGHT_CENTER,
                desc,
                FontId::proportional(12.),
                ui.visuals().weak_text_color(),
            );
            ui.separator();
        }
        ui.add_space(12.);
        if !self.remove {
            ui.radio_value(&mut self.switch, false, "Установить рядом");
            ui.radio_value(
                &mut self.switch,
                true,
                "Переключить ярлыки, включая панель задач",
            );
            ui.checkbox(
                &mut self.desktop,
                "Создать ярлык «Панель WiRusto» на рабочем столе",
            );
            ui.checkbox(
                &mut self.open_after_install,
                "Открыть Проводник WiRusto после установки",
            );
            ui.weak("Копии оригиналов и изменённых ярлыков хранятся в Backup.");
            ui.add_space(8.);
            if ui
                .add_sized(
                    [150., 34.],
                    Button::new(
                        RichText::new("Установить")
                            .color(Color32::from_gray(18))
                            .strong(),
                    )
                    .fill(self.style.accent()),
                )
                .clicked()
            {
                self.operation(ctx, Operation::Install);
            }
        } else if self.confirm {
            ui.label("Восстановить ярлыки и удалить приложения WiRusto?");
            ui.horizontal(|ui| {
                if ui.button("Отмена").clicked() {
                    self.confirm = false;
                }
                if ui.button("Восстановить и удалить").clicked() {
                    self.operation(ctx, Operation::Remove);
                }
            });
        } else {
            ui.checkbox(
                &mut self.desktop,
                "Ярлык панели на рабочем столе при восстановлении",
            );
            if ui.button("Мои приложения").clicked() {
                self.page = 3;
            }
            if ui
                .button("Переключить ярлыки панели задач и «Пуска»")
                .clicked()
            {
                self.operation(ctx, Operation::SwitchShortcuts);
            }
            if ui.button("Восстановить ярлыки").clicked() {
                self.operation(ctx, Operation::Repair);
            }
            if ui
                .button("Обновить или восстановить из этого установщика")
                .clicked()
            {
                self.operation(ctx, Operation::EmbeddedUpdate);
            }
            if ui.button("Удалить…").clicked() {
                self.confirm = true;
            }
        }
    }
    fn update_page(&mut self, ui: &mut Ui, ctx: &Context) {
        ui.heading("Обновления");
        ui.label(format!(
            "Установлено — {}",
            installed_version().as_deref().unwrap_or("нет установки")
        ));
        if ui
            .add_enabled(self.fetch.is_none(), Button::new("Проверить обновления"))
            .clicked()
        {
            self.check(ctx);
        }
        ui.weak(&self.updates_state);
        ui.separator();
        if let Some(release) = self.pending.clone() {
            ui.label(format!(
                "Установить версию {}? Закройте приложения WiRusto.",
                release.version
            ));
            ui.horizontal(|ui| {
                if ui.button("Отказаться").clicked() {
                    self.pending = None;
                }
                if ui.button("Подтвердить").clicked() {
                    self.operation(ctx, Operation::Download(release));
                    self.pending = None;
                }
            });
        } else {
            let current = installed_version();
            for release in &self.releases {
                ui.horizontal(|ui| {
                    ui.label(&release.version);
                    let here = current.as_deref() == Some(release.version.as_str());
                    if ui
                        .add_enabled(
                            self.remove && !here,
                            Button::new(if here {
                                "Установлена"
                            } else {
                                "Выбрать версию"
                            }),
                        )
                        .clicked()
                    {
                        self.pending = Some(release.clone());
                    }
                });
            }
        }
    }
}
impl eframe::App for Setup {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if let Some(rx) = &self.fetch {
            match rx.try_recv() {
                Ok(Ok(releases)) => {
                    self.updates_state = format!("Доступно версий • {}", releases.len());
                    self.releases = releases;
                    self.fetch = None;
                }
                Ok(Err(e)) => {
                    self.updates_state = e.to_string();
                    self.fetch = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.fetch = None;
                    self.updates_state = "Проверка прервана".into();
                }
                _ => {}
            }
        }
        if let Some(rx) = &self.rx {
            if ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            }
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(150))
                }
                result => {
                    self.rx = None;
                    self.confirm = false;
                    self.remove = installed();
                    let result =
                        result.unwrap_or_else(|_| Err(std::io::Error::other("Операция прервана")));
                    self.error = result.is_err();
                    self.msg = result.unwrap_or_else(|e| e.to_string());
                    if !self.error && self.show_apps_after_job {
                        self.page = 3;
                        if self.start_after_job {
                            if let Err(e) = App::Explorer.launch(false) {
                                self.error = true;
                                self.msg.push_str(&format!(" Автозапуск: {e}"));
                            }
                        }
                    }
                }
            }
        }
        self.style.apply(ctx);
        let visuals = ctx.style().visuals.clone();
        SidePanel::left("setup-nav")
            .resizable(false)
            .exact_width(194.)
            .frame(
                Frame::none()
                    .fill(self.style.surface(visuals.extreme_bg_color))
                    .inner_margin(16.),
            )
            .show(ctx, |ui| {
                ui.label(RichText::new("WiRusto").size(25.).strong());
                ui.weak(format!("Установщик {}", env!("CARGO_PKG_VERSION")));
                ui.add_space(20.);
                for (i, (icon, title)) in [
                    ('\u{e91c}', "Установка"),
                    ('\u{e900}', "Оформление"),
                    ('\u{e72c}', "Обновления"),
                    ('\u{e91c}', "Приложения"),
                ]
                .into_iter()
                .enumerate()
                {
                    if ui
                        .add_sized(
                            [ui.available_width(), 36.],
                            Button::new(fonts::label(&format!("{icon}   {title}")))
                                .selected(self.page == i),
                        )
                        .clicked()
                    {
                        self.page = i;
                    }
                }
            });
        CentralPanel::default()
            .frame(
                Frame::none()
                    .fill(self.style.surface(visuals.panel_fill))
                    .inner_margin(24.),
            )
            .show(ctx, |ui| {
                if !self.msg.is_empty() {
                    ui.colored_label(
                        if self.error {
                            Color32::LIGHT_RED
                        } else {
                            self.style.accent()
                        },
                        &self.msg,
                    );
                    ui.separator();
                }
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if self.rx.is_some() {
                            ui.disable();
                        }
                        match self.page {
                            1 => {
                                #[cfg(windows)]
                                if let Some(ps) = self.console_settings {
                                    if ui.button("← Назад к приложениям").clicked()
                                    {
                                        self.console_settings = None;
                                        self.page = 3;
                                    }
                                    ui.heading(if ps {
                                        "Оформление PowerShell"
                                    } else {
                                        "Оформление CMD"
                                    });
                                    terminal_style(ui, ps);
                                    return;
                                }
                                ui.heading("Оформление установщика");
                                self.style.panel(ui, "setup");
                                #[cfg(windows)]
                                {
                                    ui.separator();
                                    ui.heading("Консоли");
                                    terminal_style(ui, false);
                                    terminal_style(ui, true);
                                }
                            }
                            2 => self.update_page(ui, ctx),
                            3 => self.apps_page(ui, ctx),
                            _ => self.install_page(ui, ctx),
                        }
                    });
            });
    }
}
fn main() -> eframe::Result<()> {
    let viewport = ViewportBuilder::default();
    #[cfg(windows)]
    let viewport = viewport.with_icon(IconData {
        rgba: include_bytes!(concat!(env!("OUT_DIR"), "/app.rgba")).to_vec(),
        width: 64,
        height: 64,
    });
    let opts = eframe::NativeOptions {
        viewport: viewport
            .with_inner_size([850., 590.])
            .with_min_inner_size([680., 480.])
            .with_transparent(true),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "WiRusto",
        opts,
        Box::new(|cc| {
            fonts::install(&cc.egui_ctx);
            let mut visuals = Visuals::dark();
            visuals.override_text_color = Some(Color32::from_rgb(227, 232, 243));
            visuals.extreme_bg_color = Color32::from_rgb(20, 25, 36);
            visuals.panel_fill = Color32::from_rgb(28, 34, 48);
            visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(37, 45, 63);
            visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(48, 62, 83);
            cc.egui_ctx.set_visuals(visuals);
            let mut app = Setup {
                remove: installed(),
                page: if installed() { 3 } else { 0 },
                desktop: true,
                open_after_install: true,
                style: appearance::Appearance::load("setup"),
                ..Default::default()
            };
            app.check(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
}
