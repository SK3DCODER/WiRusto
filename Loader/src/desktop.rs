#![cfg_attr(windows, windows_subsystem = "windows")]
#[path = "../../shared/appearance.rs"]
#[allow(dead_code)]
mod appearance;
#[path = "../../shared/fonts.rs"]
#[allow(dead_code)]
mod fonts;
#[path = "../../shared/launch.rs"]
mod launch;
use eframe::egui::*;
use std::{fs, io, path::PathBuf, process::Command};

#[derive(PartialEq)]
enum Mode {
    Run,
    Editor,
    Bar,
}
struct Desktop {
    mode: Mode,
    appearance: appearance::Appearance,
    style_open: bool,
    style_sized: bool,
    path: String,
    text: String,
    status: String,
    dirty: bool,
    first: bool,
}
fn run(text: &str) -> io::Result<()> {
    let value = text.trim();
    let (file, args) = if std::path::Path::new(value).is_file() {
        (value, vec![])
    } else {
        let (file, rest) = if let Some(quoted) = value.strip_prefix('"') {
            quoted
                .split_once('"')
                .ok_or(io::Error::other("Закройте кавычки"))?
        } else {
            value.split_once(char::is_whitespace).unwrap_or((value, ""))
        };
        let mut items = Vec::new();
        let mut buf = String::new();
        let mut quote = false;
        let mut started = false;
        for c in rest.chars() {
            if c == '"' {
                quote = !quote;
                started = true;
            } else if c.is_whitespace() && !quote {
                if started {
                    items.push(std::mem::take(&mut buf));
                    started = false;
                }
            } else {
                buf.push(c);
                started = true;
            }
        }
        if quote {
            return Err(io::Error::other("Закройте кавычки"));
        }
        if started {
            items.push(buf)
        }
        (file, items)
    };
    if file.is_empty() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Command::new(launch::resolve(file.as_ref()))
        .args(args)
        .spawn()
        .map(drop)
}
impl Desktop {
    fn open(&mut self) -> io::Result<()> {
        if self.dirty {
            return Err(io::Error::other("Сначала сохраните изменения"));
        }
        let bytes = fs::read(self.path.trim())?;
        let text = String::from_utf8(bytes).map_err(io::Error::other)?;
        self.text = text;
        Ok(())
    }
    fn save(&mut self) -> io::Result<()> {
        let path = PathBuf::from(self.path.trim());
        let name = path.file_name().ok_or(io::ErrorKind::InvalidInput)?;
        let mut candidate = name.to_os_string();
        candidate.push(".wirusto-tmp");
        let temp = path.with_file_name(candidate);
        use std::io::Write;
        let mut f = fs::File::create_new(&temp)?;
        let written = f.write_all(self.text.as_bytes()).and_then(|_| f.sync_all());
        drop(f);
        if let Err(e) = written.and_then(|_| fs::rename(&temp, &path)) {
            let _ = fs::remove_file(&temp);
            return Err(e);
        }
        self.dirty = false;
        Ok(())
    }
    fn editor(&mut self, ui: &mut Ui, ctx: &Context) {
        let mut open = false;
        let mut save = ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S));
        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.path)
                    .hint_text("Путь к файлу")
                    .desired_width((ui.available_width() - 180.).max(110.)),
            );
            open = ui.button("Открыть").clicked();
            save |= ui.button("Сохранить").clicked();
            if ui
                .small_button(fonts::label("\u{e900}"))
                .on_hover_text("Настройки Блокнота")
                .clicked()
            {
                self.style_open = true;
            }
        });
        if open || save {
            self.status = (if open { self.open() } else { self.save() })
                .map(|_| {
                    if open {
                        "Файл открыт".to_string()
                    } else {
                        "Сохранено".to_string()
                    }
                })
                .unwrap_or_else(|e| e.to_string());
        }
        ui.separator();
        ui.label(if self.dirty {
            "Есть несохранённые изменения"
        } else {
            &self.status
        });
        ScrollArea::vertical()
            .auto_shrink([false; 2])
            .show(ui, |ui| {
                self.dirty |= ui
                    .add(
                        TextEdit::multiline(&mut self.text)
                            .font(TextStyle::Monospace)
                            .desired_rows(18)
                            .desired_width(f32::INFINITY),
                    )
                    .changed();
            });
    }
}
impl eframe::App for Desktop {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if self.dirty && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.status = "Сохраните изменения или закройте без сохранения".into();
        }
        let profile = match self.mode {
            Mode::Editor => "editor",
            Mode::Bar => "bar",
            Mode::Run => "run",
        };
        self.appearance.apply(ctx);
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::Comma)) {
            self.style_open = !self.style_open;
        }
        if self.mode != Mode::Editor && self.style_open != self.style_sized {
            self.style_sized = self.style_open;
            let size = if self.style_open {
                vec2(510., 515.)
            } else if self.mode == Mode::Bar {
                vec2(505., 68.)
            } else {
                vec2(450., 180.)
            };
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
        }
        CentralPanel::default()
            .frame(
                Frame::default()
                    .inner_margin(8.)
                    .fill(self.appearance.surface(ctx.style().visuals.panel_fill)),
            )
            .show(ctx, |ui| {
                if self.style_open && self.mode != Mode::Editor {
                    if ui.button("← Назад").clicked() {
                        self.style_open = false;
                    }
                    ScrollArea::vertical().show(ui, |ui| self.appearance.panel(ui, profile));
                    return;
                }
                match self.mode {
                    Mode::Editor => {
                        if self.dirty
                            && self.status.starts_with("Сохраните изменения")
                            && ui.button("Закрыть без сохранения").clicked()
                        {
                            self.dirty = false;
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }
                        self.editor(ui, ctx);
                    }
                    Mode::Run => {
                        ui.horizontal(|ui| {
                            ui.heading("Выполнить");
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .small_button(fonts::label("\u{e900}"))
                                    .on_hover_text("Настройки приложения")
                                    .clicked()
                                {
                                    self.style_open = true;
                                }
                            });
                        });
                        ui.label("Имя программы или путь к исполняемому файлу");
                        let r = ui
                            .add(TextEdit::singleline(&mut self.path).desired_width(f32::INFINITY));
                        if self.first {
                            r.request_focus();
                            self.first = false;
                        }
                        ui.horizontal(|ui| {
                            if ui.button("Запустить").clicked()
                                || r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
                            {
                                match run(&self.path) {
                                    Ok(()) => ctx.send_viewport_cmd(ViewportCommand::Close),
                                    Err(e) => {
                                        self.status = e.to_string();
                                        r.request_focus();
                                    }
                                }
                            }
                            if ui.button("Отмена").clicked()
                                || ui.input(|i| i.key_pressed(Key::Escape))
                            {
                                ctx.send_viewport_cmd(ViewportCommand::Close);
                            }
                        });
                        ui.label(&self.status);
                    }
                    Mode::Bar => {
                        ui.horizontal_wrapped(|ui| {
                            let base = std::env::current_exe().unwrap_or_default();
                            for (label, name, arg) in [
                                ("Проводник", "WiRusto Explorer.exe", ""),
                                ("Задачи", "WiRusto Task Manager.exe", ""),
                                ("CMD", "WiRusto CMD.exe", ""),
                                ("PowerShell", "WiRusto PowerShell.exe", ""),
                                ("Блокнот", "WiRusto Desktop.exe", "--editor"),
                                ("Выполнить", "WiRusto Desktop.exe", "--run"),
                            ] {
                                if ui.button(label).clicked() {
                                    let mut app = Command::new(base.with_file_name(name));
                                    if !arg.is_empty() {
                                        app.arg(arg);
                                    }
                                    self.status =
                                        app.spawn().err().map_or(String::new(), |e| e.to_string());
                                }
                            }
                            if ui
                                .small_button(fonts::label("\u{e900}"))
                                .on_hover_text("Настройки панели WiRusto")
                                .clicked()
                            {
                                self.style_open = true;
                            }
                        });
                        if !self.status.is_empty() {
                            ui.label(&self.status);
                        }
                    }
                }
            });
        if self.style_open && self.mode == Mode::Editor {
            self.appearance.dialog(ctx, profile, &mut self.style_open);
        }
    }
}
fn main() -> eframe::Result<()> {
    let style_open = std::env::args_os().skip(1).any(|arg| arg == "--appearance");
    let mut args = std::env::args().skip(1).filter(|arg| arg != "--appearance");
    let (mode, title, size) = match args.next().as_deref() {
        Some("--editor") => (Mode::Editor, "WiRusto Блокнот", [672., 485.]),
        Some("--bar") => (Mode::Bar, "Панель WiRusto", [505., 68.]),
        _ => (Mode::Run, "WiRusto Выполнить", [450., 180.]),
    };
    let viewport = ViewportBuilder::default()
        .with_inner_size(size)
        .with_transparent(true)
        .with_resizable(mode == Mode::Editor);
    let viewport = if mode == Mode::Bar {
        viewport.with_always_on_top()
    } else {
        viewport
    };
    eframe::run_native(
        title,
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(move |cc| {
            fonts::install(&cc.egui_ctx);
            cc.egui_ctx.set_visuals(Visuals::dark());
            Ok(Box::new(Desktop {
                appearance: appearance::Appearance::load(match mode {
                    Mode::Editor => "editor",
                    Mode::Bar => "bar",
                    Mode::Run => "run",
                }),
                style_open,
                style_sized: false,
                mode,
                path: args.next().unwrap_or_default(),
                text: String::new(),
                status: String::new(),
                dirty: false,
                first: true,
            }))
        }),
    )
}
