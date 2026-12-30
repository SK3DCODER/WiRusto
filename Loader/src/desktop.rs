#![cfg_attr(windows, windows_subsystem = "windows")]
#[path = "../../shared/fonts.rs"]
#[allow(dead_code)]
mod fonts;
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
    Command::new(file).args(args).spawn().map(drop)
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
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if self.dirty && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.status = "Сохраните изменения или закройте без сохранения".into();
        }
        CentralPanel::default().show(ctx, |ui| match self.mode {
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
                ui.heading("Выполнить");
                ui.label("Имя программы или путь к исполняемому файлу");
                let r = ui.add(TextEdit::singleline(&mut self.path).desired_width(f32::INFINITY));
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
                    if ui.button("Отмена").clicked() || ui.input(|i| i.key_pressed(Key::Escape))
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
                });
                if !self.status.is_empty() {
                    ui.label(&self.status);
                }
            }
        });
    }
}
fn main() -> eframe::Result<()> {
    let mut args = std::env::args().skip(1);
    let (mode, title, size) = match args.next().as_deref() {
        Some("--editor") => (Mode::Editor, "WiRusto Блокнот", [672., 485.]),
        Some("--bar") => (Mode::Bar, "Панель WiRusto", [505., 76.]),
        _ => (Mode::Run, "WiRusto Выполнить", [408., 156.]),
    };
    let viewport = ViewportBuilder::default()
        .with_inner_size(size)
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
