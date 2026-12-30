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
const BG: Color32 = Color32::from_rgb(22, 24, 31);
const CARD: Color32 = Color32::from_rgb(34, 37, 46);
const DIM: Color32 = Color32::from_rgb(171, 178, 197);
const ACC: Color32 = Color32::from_rgb(139, 191, 255);
const WHITE: Color32 = Color32::from_rgb(244, 246, 255);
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
fn perform(remove: bool, switch: bool) -> std::io::Result<String> {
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
fn perform(_: bool, _: bool) -> std::io::Result<String> {
    Err(std::io::Error::other("Установка доступна в Windows 11 x64"))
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
    rx: Option<mpsc::Receiver<std::io::Result<String>>>,
}
fn label(p: &Painter, at: Pos2, s: &str, size: f32, c: Color32) {
    p.text(at, Align2::LEFT_CENTER, s, FontId::proportional(size), c);
}
fn symbol(p: &Painter, c: Pos2, i: usize) {
    let at = |x, y| c + vec2(x, y);
    let rect = |x, y, w, h, col| {
        p.rect_filled(Rect::from_center_size(at(x, y), vec2(w, h)), 2., col);
    };
    match i {
        0 => {
            rect(-5., -6., 10., 6., Color32::from_rgb(240, 156, 60));
            rect(0., 1., 22., 15., Color32::from_rgb(255, 200, 82));
            rect(0., -2., 18., 3., WHITE);
            rect(0., 4., 22., 10., Color32::from_rgb(255, 208, 89));
        }
        1 => {
            rect(0., 0., 22., 18., Color32::from_rgb(56, 111, 184));
            p.add(Shape::line(
                vec![
                    at(-9., 3.),
                    at(-5., 3.),
                    at(-2., -5.),
                    at(2., 5.),
                    at(5., -1.),
                    at(9., -1.),
                ],
                Stroke::new(1.7_f32, Color32::from_rgb(161, 240, 255)),
            ));
        }
        2 => {
            rect(0., 0., 23., 18., Color32::from_rgb(108, 115, 139));
            rect(0., 0., 21., 16., BG);
            p.add(Shape::line(
                vec![at(-7., -4.), at(-3., 0.), at(-7., 4.)],
                Stroke::new(1.6_f32, WHITE),
            ));
            p.line_segment([at(-1., 4.), at(6., 4.)], Stroke::new(1.5_f32, WHITE));
        }
        _ => {
            for (dy, color) in [
                (8., Color32::from_rgb(130, 114, 249)),
                (0., Color32::from_rgb(81, 148, 255)),
                (-8., Color32::from_rgb(107, 218, 255)),
            ] {
                p.add(Shape::convex_polygon(
                    vec![at(-19., dy), at(0., dy - 9.), at(19., dy), at(0., dy + 9.)],
                    color,
                    Stroke::NONE,
                ));
            }
        }
    }
}
impl eframe::App for Setup {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if let Some(rx) = &self.rx {
            if ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            }
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(80))
                }
                r => {
                    self.rx = None;
                    self.remove = installed();
                    self.confirm = false;
                    let result =
                        r.unwrap_or_else(|_| Err(std::io::Error::other("Операция прервана")));
                    self.error = result.is_err();
                    self.msg = result.unwrap_or_else(|e| e.to_string());
                }
            }
        }
        CentralPanel::default()
            .frame(Frame::none().fill(BG))
            .show(ctx, |ui| self.panel(ui, ctx));
    }
}
impl Setup {
    fn panel(&mut self, ui: &mut Ui, ctx: &Context) {
        let p = ui.painter().clone();
        let busy = self.rx.is_some();
        if busy {
            ui.disable();
        }
        let w = ui.available_width();
        let area = |x, y, width, h| Rect::from_min_size(pos2(x, y), vec2(width, h));
        symbol(&p, pos2(43., 42.), 3);
        label(&p, pos2(77., 32.), "WiRusto", 23., WHITE);
        label(&p, pos2(78., 56.), "Набор для Windows 11", 13., DIM);
        p.text(
            pos2(w - 25., 42.),
            Align2::RIGHT_CENTER,
            "v0.2.0   /   x64",
            FontId::proportional(12.),
            DIM,
        );
        p.rect_filled(area(24., 84., w - 48., 145.), 10., CARD);
        for (i, (name, desc)) in [
            ("Проводник", "Файлы и папки"),
            ("Диспетчер задач", "Процессы и нагрузка"),
            ("Командная строка", "CMD и PowerShell"),
            ("Рабочий стол", "Блокнот, запуск и панель"),
        ]
        .iter()
        .enumerate()
        {
            let y = 102. + i as f32 * 36.;
            symbol(&p, pos2(50., y), i);
            label(&p, pos2(76., y), name, 14., WHITE);
            p.text(
                pos2(w - 40., y),
                Align2::RIGHT_CENTER,
                desc,
                FontId::proportional(12.),
                DIM,
            );
            if i < 3 {
                p.line_segment(
                    [pos2(76., y + 18.), pos2(w - 40., y + 18.)],
                    Stroke::new(1_f32, Color32::from_white_alpha(16)),
                );
            }
        }
        if !self.remove {
            let half = (w - 48.) / 2.;
            p.rect_filled(area(24., 239., w - 48., 38.), 8., CARD);
            for (i, title) in ["Установить рядом", "Заменить ярлыки"].iter().enumerate()
            {
                let r = area(27. + half * i as f32, 242., half - 6., 32.);
                let res = ui
                    .interact(r, Id::new(i), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                if res.clicked() {
                    self.switch = i == 1;
                    self.msg.clear();
                }
                let active = self.switch == (i == 1);
                if active || res.hovered() {
                    p.rect_filled(
                        r,
                        6.,
                        if active {
                            Color32::from_rgb(52, 71, 102)
                        } else {
                            Color32::from_white_alpha(10)
                        },
                    );
                }
                p.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    *title,
                    FontId::proportional(13.),
                    if active { ACC } else { WHITE },
                );
            }
        } else {
            label(
                &p,
                pos2(24., 257.),
                if self.confirm {
                    "Восстановить ярлыки и удалить WiRusto?"
                } else {
                    "Управление установкой"
                },
                16.,
                WHITE,
            );
        }
        let hint=match(self.remove,self.switch){
 (true,_)=>"Перед удалением закройте приложения WiRusto.\nСистемные файлы останутся на месте.",
 (false,true)=>"Переключим стандартные ярлыки в «Пуске» и на рабочем\nстоле. Оригиналы и ярлыки сохраним в Backup.",
 _=>"Добавим папку WiRusto в меню «Пуск» и сохраним копии\nоригинальных EXE. Системные ярлыки не изменятся."
 };
        ui.put(
            area(24., 286., w - 48., 48.),
            Label::new(RichText::new(hint).size(13.).color(DIM))
                .wrap()
                .halign(Align::Min),
        );
        let line = if busy {
            "Выполняется…"
        } else if self.msg.is_empty() {
            "%LocalAppData%\\Programs\\WiRusto"
        } else {
            &self.msg
        };
        ui.put(
            area(24., 338., w - 48., 32.),
            Label::new(RichText::new(line).size(12.).color(if self.error {
                Color32::LIGHT_RED
            } else {
                ACC
            }))
            .truncate()
            .halign(Align::Min),
        )
        .on_hover_text(line);
        p.line_segment(
            [pos2(0., 380.), pos2(w, 380.)],
            Stroke::new(1_f32, Color32::from_white_alpha(22)),
        );
        if ui
            .put(
                area(24., 397., 106., 34.),
                Button::new(if self.confirm {
                    "Отмена"
                } else {
                    "Закрыть"
                })
                .fill(CARD)
                .rounding(6.),
            )
            .clicked()
        {
            if self.confirm {
                self.confirm = false
            } else {
                ctx.send_viewport_cmd(ViewportCommand::Close)
            }
        }
        let title = if busy {
            "Подождите…"
        } else if self.confirm {
            "Да, удалить"
        } else if self.remove {
            "Удалить…"
        } else {
            "Установить"
        };
        if ui
            .put(
                area(w - 183., 397., 159., 34.),
                Button::new(RichText::new(title).size(14.).color(BG))
                    .fill(if self.confirm {
                        Color32::LIGHT_RED
                    } else {
                        ACC
                    })
                    .rounding(6.),
            )
            .clicked()
        {
            if self.remove && !self.confirm {
                self.confirm = true;
            } else {
                let (tx, rx) = mpsc::channel();
                self.rx = Some(rx);
                let (remove, switch) = (self.remove, self.switch);
                std::thread::spawn(move || {
                    let _ = tx.send(perform(remove, switch));
                });
                ctx.request_repaint();
            }
        }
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
            .with_inner_size([448., 448.])
            .with_resizable(false)
            .with_maximize_button(false),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "WiRusto",
        opts,
        Box::new(|cc| {
            fonts::install(&cc.egui_ctx);
            cc.egui_ctx.set_visuals(Visuals::dark());
            Ok(Box::new(Setup {
                remove: installed(),
                ..Default::default()
            }))
        }),
    )
}
