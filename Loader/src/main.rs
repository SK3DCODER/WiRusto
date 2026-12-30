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
        system: native::originals()?,
    })
}
#[cfg(windows)]
fn perform(
    remove: bool,
    switch: bool,
    release: Option<updates::Release>,
) -> std::io::Result<String> {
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
    if let Some(release) = release {
        let data = updates::download(&release)?;
        paths.update_apps(&release.version, updates::payload(&data)?)?;
        return Ok(format!("Установлена версия {}", release.version));
    }
    if remove {
        paths.uninstall()?;
        return Ok("Ярлыки восстановлены. WiRusto удалён.".into());
    }
    let n = paths.install(
        switch,
        [
            include_bytes!(concat!(env!("OUT_DIR"), "/explorer.exe")),
            include_bytes!(concat!(env!("OUT_DIR"), "/taskmgr.exe")),
            include_bytes!(concat!(env!("OUT_DIR"), "/wirusto-cmd.exe")),
            include_bytes!(concat!(env!("OUT_DIR"), "/wirusto-powershell.exe")),
            include_bytes!(concat!(env!("OUT_DIR"), "/wirusto-desktop.exe")),
        ],
    )?;
    Ok(format!("Готово. Пуск / WiRusto. Заменено ярлыков — {n}."))
}
#[cfg(not(windows))]
fn perform(_: bool, _: bool, _: Option<updates::Release>) -> std::io::Result<String> {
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
    fn operation(&mut self, ctx: &Context, release: Option<updates::Release>) {
        let (tx, rx) = mpsc::channel();
        let remove = self.remove;
        let switch = self.switch;
        let ctx = ctx.clone();
        self.error = false;
        self.msg = "Выполняется…".into();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(perform(remove, switch, release));
            ctx.request_repaint();
        });
    }
    fn install_page(&mut self, ui: &mut Ui, ctx: &Context) {
        ui.heading(if self.remove {
            "Установка WiRusto"
        } else {
            "Установить WiRusto"
        });
        ui.weak("Windows 10 / 11 · x64");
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
            ui.radio_value(&mut self.switch, true, "Переключить подходящие ярлыки");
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
                self.operation(ctx, None);
            }
        } else if self.confirm {
            ui.label("Восстановить ярлыки и удалить приложения WiRusto?");
            ui.horizontal(|ui| {
                if ui.button("Отмена").clicked() {
                    self.confirm = false;
                }
                if ui.button("Восстановить и удалить").clicked() {
                    self.operation(ctx, None);
                }
            });
        } else if ui.button("Удалить…").clicked() {
            self.confirm = true;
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
                    self.operation(ctx, Some(release));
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
                style: appearance::Appearance::load("setup"),
                ..Default::default()
            };
            app.check(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
}
