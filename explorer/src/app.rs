use crate::fs_ops::{self, Drive, Entry};
use crate::icons::IconCache;
use crate::settings::{self, Lang, Settings, Theme, ViewMode};
use crate::theme::{self, Palette};
use eframe::egui::{self, Align, Color32, Layout, Margin, Rect, Rounding, Sense, Stroke, Vec2};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
enum RibbonTab {
    Home,
    Share,
    View,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortCol {
    Name,
    Date,
    Type,
    Size,
}

#[derive(Clone)]
struct Clip {
    paths: Vec<PathBuf>,
    cut: bool,
}

pub struct Explorer {
    settings: Settings,
    ribbon: RibbonTab,
    show_ribbon: bool,
    show_settings: bool,
    current: Option<PathBuf>,
    history: Vec<Option<PathBuf>>,
    hist_idx: usize,
    entries: Vec<Entry>,
    drives: Vec<Drive>,
    selected: Option<PathBuf>,
    search: String,
    addr_edit: bool,
    addr_text: String,
    sort_col: SortCol,
    sort_asc: bool,
    clip: Option<Clip>,
    renaming: Option<PathBuf>,
    rename_buf: String,
    status_msg: String,
    icons: IconCache,
}

impl Explorer {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        let settings = settings::load();
        let drives = fs_ops::list_drives();
        let mut app = Self {
            settings,
            ribbon: RibbonTab::Home,
            show_ribbon: true,
            show_settings: false,
            current: None,
            history: vec![None],
            hist_idx: 0,
            entries: Vec::new(),
            drives,
            selected: None,
            search: String::new(),
            addr_edit: false,
            addr_text: String::new(),
            sort_col: SortCol::Name,
            sort_asc: true,
            clip: None,
            renaming: None,
            rename_buf: String::new(),
            status_msg: String::new(),
            icons: IconCache::new(),
        };
        app.refresh();
        app
    }

    fn tr(&self, ru: &'static str, en: &'static str) -> &'static str {
        match self.settings.lang {
            Lang::Ru => ru,
            Lang::En => en,
        }
    }

    fn navigate(&mut self, target: Option<PathBuf>) {
        if self.current == target {
            self.refresh();
            return;
        }
        self.history.truncate(self.hist_idx + 1);
        self.history.push(target.clone());
        self.hist_idx = self.history.len() - 1;
        self.current = target;
        self.selected = None;
        self.renaming = None;
        self.search.clear();
        self.addr_edit = false;
        self.refresh();
    }

    fn refresh(&mut self) {
        self.drives = fs_ops::list_drives();
        if let Some(p) = self.current.clone() {
            self.entries = fs_ops::read_dir(&p, self.settings.show_hidden, &self.search);
            self.sort_entries();
        } else {
            self.entries.clear();
        }
    }

    fn sort_entries(&mut self) {
        let asc = self.sort_asc;
        let col = self.sort_col;
        self.entries.sort_by(|a, b| {
            let dir_ord = b.is_dir.cmp(&a.is_dir);
            if dir_ord != std::cmp::Ordering::Equal {
                return dir_ord;
            }
            let ord = match col {
                SortCol::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                SortCol::Date => a.modified.cmp(&b.modified),
                SortCol::Type => a.ext.cmp(&b.ext),
                SortCol::Size => a.size.cmp(&b.size),
            };
            if asc { ord } else { ord.reverse() }
        });
    }

    fn go_up(&mut self) {
        let next = match &self.current {
            Some(p) => p.parent().map(|pp| pp.to_path_buf()),
            None => None,
        };
        self.navigate(next);
    }

    fn create_folder(&mut self) {
        let Some(dir) = self.current.clone() else { return };
        let base = self.tr("Новая папка", "New folder");
        let dst = fs_ops::unique_name(&dir, base);
        if std::fs::create_dir(&dst).is_ok() {
            self.refresh();
            self.selected = Some(dst.clone());
            self.renaming = Some(dst.clone());
            self.rename_buf = dst
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
        }
    }

    fn delete_selected(&mut self) {
        let Some(p) = self.selected.clone() else { return };
        if let Err(e) = fs_ops::remove_path(&p) {
            self.status_msg = e.to_string();
        } else {
            self.selected = None;
            self.refresh();
        }
    }

    fn paste_clip(&mut self) {
        let Some(dir) = self.current.clone() else { return };
        let Some(clip) = self.clip.clone() else { return };
        for src in &clip.paths {
            let Some(name) = src.file_name().map(|n| n.to_string_lossy().to_string()) else {
                continue;
            };
            let dst = fs_ops::unique_name(&dir, &name);
            let res = if clip.cut {
                std::fs::rename(src, &dst)
            } else {
                fs_ops::copy_recursive(src, &dst)
            };
            if let Err(e) = res {
                self.status_msg = e.to_string();
            }
        }
        if clip.cut {
            self.clip = None;
        }
        self.refresh();
    }

    fn display_name(&self, e: &Entry) -> String {
        if e.is_dir || self.settings.show_ext {
            return e.name.clone();
        }
        Path::new(&e.name)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| e.name.clone())
    }

    fn draw_tab_bar(&mut self, ui: &mut egui::Ui, p: Palette) {
        egui::Frame::none()
            .fill(p.tabbar)
            .inner_margin(Margin::symmetric(0.0, 0.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let file_rect = egui::Frame::none()
                        .fill(p.accent)
                        .inner_margin(Margin::symmetric(12.0, 3.0))
                        .show(ui, |ui| {
                            ui.menu_button(
                                egui::RichText::new(self.tr("Файл", "File"))
                                    .color(Color32::WHITE)
                                    .size(12.0),
                                |ui| {
                                    if ui.button(self.tr("Новая папка", "New folder")).clicked() {
                                        self.create_folder();
                                        ui.close_menu();
                                    }
                                    if ui.button(self.tr("Открыть PowerShell здесь", "Open PowerShell here")).clicked() {
                                        if let Some(d) = &self.current {
                                            fs_ops::open_terminal(d);
                                        }
                                        ui.close_menu();
                                    }
                                    ui.separator();
                                    if ui.button(self.tr("Параметры", "Options")).clicked() {
                                        self.show_settings = true;
                                        ui.close_menu();
                                    }
                                    if ui.button(self.tr("Закрыть", "Close")).clicked() {
                                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                                    }
                                },
                            );
                        });
                    let _ = file_rect;

                    let tabs = [
                        (RibbonTab::Home, self.tr("Главная", "Home")),
                        (RibbonTab::Share, self.tr("Поделиться", "Share")),
                        (RibbonTab::View, self.tr("Вид", "View")),
                    ];
                    for (t, label) in tabs {
                        let active = self.ribbon == t && self.show_ribbon;
                        let resp = ui.add(
                            egui::Button::new(
                                egui::RichText::new(label)
                                    .color(if active { p.accent } else { p.text })
                                    .size(12.0),
                            )
                            .fill(if active { p.ribbon } else { Color32::TRANSPARENT })
                            .stroke(if active {
                                Stroke::new(1.0_f32, p.border)
                            } else {
                                Stroke::NONE
                            })
                            .min_size(Vec2::new(72.0, 24.0)),
                        );
                        if resp.clicked() {
                            if self.ribbon == t {
                                self.show_ribbon = !self.show_ribbon;
                            } else {
                                self.ribbon = t;
                                self.show_ribbon = true;
                            }
                        }
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(6.0);
                        let arrow = if self.show_ribbon { "▲" } else { "▼" };
                        if ui.small_button(arrow).clicked() {
                            self.show_ribbon = !self.show_ribbon;
                        }
                        if ui.small_button(self.tr("Настройки", "Settings")).clicked() {
                            self.show_settings = !self.show_settings;
                        }
                    });
                });
            });
    }

    fn draw_ribbon(&mut self, ui: &mut egui::Ui, p: Palette) {
        if !self.show_ribbon {
            return;
        }
        egui::Frame::none()
            .fill(p.ribbon)
            .stroke(Stroke::new(1.0_f32, p.border))
            .inner_margin(Margin::symmetric(8.0, 6.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    match self.ribbon {
                        RibbonTab::Home => {
                            let has_sel = self.selected.is_some();
                            let in_dir = self.current.is_some();
                            if ui.add_enabled(has_sel, egui::Button::new(self.tr("Копировать", "Copy"))).clicked() {
                                if let Some(s) = self.selected.clone() {
                                    self.clip = Some(Clip { paths: vec![s], cut: false });
                                }
                            }
                            if ui.add_enabled(has_sel, egui::Button::new(self.tr("Вырезать", "Cut"))).clicked() {
                                if let Some(s) = self.selected.clone() {
                                    self.clip = Some(Clip { paths: vec![s], cut: true });
                                }
                            }
                            if ui.add_enabled(in_dir && self.clip.is_some(), egui::Button::new(self.tr("Вставить", "Paste"))).clicked() {
                                self.paste_clip();
                            }
                            ui.separator();
                            if ui.add_enabled(in_dir, egui::Button::new(self.tr("Новая папка", "New folder"))).clicked() {
                                self.create_folder();
                            }
                            if ui.add_enabled(has_sel, egui::Button::new(self.tr("Переименовать", "Rename"))).clicked() {
                                if let Some(s) = self.selected.clone() {
                                    self.rename_buf = s.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                                    self.renaming = Some(s);
                                }
                            }
                            if ui.add_enabled(has_sel, egui::Button::new(self.tr("Удалить", "Delete"))).clicked() {
                                self.delete_selected();
                            }
                            ui.separator();
                            if ui.add_enabled(has_sel, egui::Button::new(self.tr("Открыть", "Open"))).clicked() {
                                if let Some(s) = self.selected.clone() {
                                    if s.is_dir() {
                                        self.navigate(Some(s));
                                    } else {
                                        fs_ops::open_path(&s);
                                    }
                                }
                            }
                        }
                        RibbonTab::Share => {
                            let has_sel = self.selected.is_some();
                            if ui.add_enabled(has_sel, egui::Button::new(self.tr("Копировать путь", "Copy path"))).clicked() {
                                if let Some(s) = &self.selected {
                                    ui.output_mut(|o| o.copied_text = s.to_string_lossy().to_string());
                                }
                            }
                            if ui.button(self.tr("Открыть PowerShell", "Open PowerShell")).clicked() {
                                if let Some(d) = &self.current {
                                    fs_ops::open_terminal(d);
                                }
                            }
                        }
                        RibbonTab::View => {
                            let mut changed = false;
                            if ui.selectable_label(self.settings.view == ViewMode::Details, self.tr("Таблица", "Details")).clicked() {
                                self.settings.view = ViewMode::Details;
                                changed = true;
                            }
                            if ui.selectable_label(self.settings.view == ViewMode::Icons, self.tr("Значки", "Icons")).clicked() {
                                self.settings.view = ViewMode::Icons;
                                changed = true;
                            }
                            if ui.selectable_label(self.settings.view == ViewMode::List, self.tr("Список", "List")).clicked() {
                                self.settings.view = ViewMode::List;
                                changed = true;
                            }
                            ui.separator();
                            let lbl_ext = self.tr("Расширения имен файлов", "File name extensions");
                            if ui.checkbox(&mut self.settings.show_ext, lbl_ext).changed() {
                                changed = true;
                            }
                            let lbl_hid = self.tr("Скрытые элементы", "Hidden items");
                            if ui.checkbox(&mut self.settings.show_hidden, lbl_hid).changed() {
                                changed = true;
                                self.refresh();
                            }
                            ui.separator();
                            if ui.button(self.tr("Параметры", "Options")).clicked() {
                                self.show_settings = true;
                            }
                            if changed {
                                settings::save(&self.settings);
                            }
                        }
                    }
                });
            });
    }

    fn draw_nav_bar(&mut self, ui: &mut egui::Ui, p: Palette) {
        egui::Frame::none()
            .fill(p.bg)
            .inner_margin(Margin::symmetric(6.0, 5.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if ui.add_enabled(self.hist_idx > 0, egui::Button::new("←").min_size(Vec2::new(24.0, 22.0))).clicked() {
                        self.hist_idx -= 1;
                        self.current = self.history[self.hist_idx].clone();
                        self.selected = None;
                        self.refresh();
                    }
                    if ui.add_enabled(self.hist_idx + 1 < self.history.len(), egui::Button::new("→").min_size(Vec2::new(24.0, 22.0))).clicked() {
                        self.hist_idx += 1;
                        self.current = self.history[self.hist_idx].clone();
                        self.selected = None;
                        self.refresh();
                    }
                    if ui.add_enabled(self.current.is_some(), egui::Button::new("↑").min_size(Vec2::new(24.0, 22.0))).clicked() {
                        self.go_up();
                    }
                    if ui.add(egui::Button::new("↻").min_size(Vec2::new(24.0, 22.0))).clicked() {
                        self.refresh();
                    }

                    let search_w = 190.0;
                    let addr_w = (ui.available_width() - search_w - 8.0).max(120.0);
                    egui::Frame::none()
                        .fill(p.input_bg)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .inner_margin(Margin::symmetric(6.0, 2.0))
                        .show(ui, |ui| {
                            ui.set_min_width(addr_w);
                            ui.set_max_width(addr_w);
                            if self.addr_edit {
                                let resp = ui.add(
                                    egui::TextEdit::singleline(&mut self.addr_text)
                                        .desired_width(addr_w - 8.0)
                                        .frame(false),
                                );
                                if resp.lost_focus() {
                                    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                        let t = self.addr_text.trim().to_string();
                                        if t.is_empty() {
                                            self.navigate(None);
                                        } else {
                                            let pb = PathBuf::from(&t);
                                            if pb.is_dir() {
                                                self.navigate(Some(pb));
                                            }
                                        }
                                    }
                                    self.addr_edit = false;
                                }
                            } else {
                                let r = ui.horizontal(|ui| {
                                    if ui.selectable_label(false, self.tr("Этот компьютер", "This PC")).clicked() {
                                        self.navigate(None);
                                    }
                                    if let Some(cur) = self.current.clone() {
                                        let mut acc = PathBuf::new();
                                        for comp in cur.components() {
                                            acc.push(comp.as_os_str());
                                            let seg = comp.as_os_str().to_string_lossy().to_string();
                                            if seg == "\\" || seg == "/" {
                                                continue;
                                            }
                                            ui.label(egui::RichText::new("›").color(p.text_dim));
                                            let target = acc.clone();
                                            if ui.selectable_label(false, seg).clicked() {
                                                self.navigate(Some(target));
                                            }
                                        }
                                    }
                                    let avail = ui.available_size();
                                    let (_, click_r) = ui.allocate_space(Vec2::new(avail.x.max(12.0), 18.0));
                                    if ui.interact(click_r, ui.id().with("addr_click"), Sense::click()).clicked() {
                                        self.addr_text = self
                                            .current
                                            .as_ref()
                                            .map(|c| c.to_string_lossy().to_string())
                                            .unwrap_or_default();
                                        self.addr_edit = true;
                                    }
                                });
                                let _ = r;
                            }
                        });

                    egui::Frame::none()
                        .fill(p.input_bg)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .inner_margin(Margin::symmetric(6.0, 2.0))
                        .show(ui, |ui| {
                            let hint = self.tr("Поиск", "Search");
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.search)
                                    .hint_text(hint)
                                    .desired_width(search_w - 16.0)
                                    .frame(false),
                            );
                            if resp.changed() {
                                self.refresh();
                            }
                        });
                });
            });
    }

    fn draw_sidebar(&mut self, ui: &mut egui::Ui, p: Palette) {
        let mut target: Option<Option<PathBuf>> = None;
        egui::ScrollArea::vertical().id_salt("sidebar").show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add_space(4.0);
            let folders: [(&str, &str, &str); 6] = [
                ("Desktop", "Рабочий стол", "Desktop"),
                ("Downloads", "Загрузки", "Downloads"),
                ("Documents", "Документы", "Documents"),
                ("Pictures", "Изображения", "Pictures"),
                ("Music", "Музыка", "Music"),
                ("Videos", "Видео", "Videos"),
            ];
            for (sub, ru, en) in folders {
                if let Some(path) = fs_ops::user_folder(sub) {
                    let active = self.current.as_ref() == Some(&path);
                    let resp = ui.selectable_label(active, format!("  {}", self.tr(ru, en)));
                    if resp.clicked() {
                        target = Some(Some(path));
                    }
                }
            }
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(4.0);
            let pc_active = self.current.is_none();
            if ui.selectable_label(pc_active, format!("  {}", self.tr("Этот компьютер", "This PC"))).clicked() {
                target = Some(None);
            }
            for d in &self.drives {
                let active = self.current.as_ref() == Some(&d.root);
                let label = format!("    {} ({})", self.tr("Локальный диск", "Local Disk"), d.letter);
                if ui.selectable_label(active, label).clicked() {
                    target = Some(Some(d.root.clone()));
                }
            }
            let _ = p;
        });
        if let Some(t) = target {
            self.navigate(t);
        }
    }

    fn draw_this_pc(&mut self, ui: &mut egui::Ui, p: Palette) {
        let mut nav: Option<PathBuf> = None;
        egui::ScrollArea::vertical().id_salt("this_pc").show(ui, |ui| {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(self.tr("Папки", "Folders")).size(13.0).color(p.accent));
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(10.0, 10.0);
                for (sub, ru, en) in [
                    ("Desktop", "Рабочий стол", "Desktop"),
                    ("Downloads", "Загрузки", "Downloads"),
                    ("Documents", "Документы", "Documents"),
                    ("Pictures", "Изображения", "Pictures"),
                    ("Music", "Музыка", "Music"),
                    ("Videos", "Видео", "Videos"),
                ] {
                    if let Some(path) = fs_ops::user_folder(sub) {
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(180.0, 44.0), Sense::click());
                        if resp.hovered() {
                            ui.painter().rect_filled(rect, Rounding::ZERO, p.hover);
                        }
                        if let Some(ic) = self.icons.get(ui.ctx(), &path, true) {
                            ui.painter().image(
                                ic.id(),
                                Rect::from_min_size(rect.min + Vec2::new(8.0, 14.0), Vec2::splat(16.0)),
                                Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        }
                        ui.painter().text(
                            rect.min + Vec2::new(32.0, 22.0),
                            egui::Align2::LEFT_CENTER,
                            self.tr(ru, en),
                            egui::FontId::proportional(13.0),
                            p.text,
                        );
                        if resp.double_clicked() || resp.clicked() {
                            nav = Some(path);
                        }
                    }
                }
            });

            ui.add_space(16.0);
            ui.label(
                egui::RichText::new(self.tr("Устройства и диски", "Devices and drives"))
                    .size(13.0)
                    .color(p.accent),
            );
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(12.0, 12.0);
                for d in &self.drives {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(235.0, 62.0), Sense::click());
                    let is_sel = self.selected.as_ref() == Some(&d.root);
                    if is_sel {
                        ui.painter().rect_filled(rect, Rounding::ZERO, p.select);
                        ui.painter().rect_stroke(rect, Rounding::ZERO, Stroke::new(1.0_f32, p.select_border));
                    } else if resp.hovered() {
                        ui.painter().rect_filled(rect, Rounding::ZERO, p.hover);
                    }
                    ui.painter().text(
                        rect.min + Vec2::new(12.0, 16.0),
                        egui::Align2::LEFT_CENTER,
                        format!("{} ({})", self.tr("Локальный диск", "Local Disk"), d.letter),
                        egui::FontId::proportional(12.5),
                        p.text,
                    );
                    let bar = Rect::from_min_size(rect.min + Vec2::new(12.0, 28.0), Vec2::new(210.0, 12.0));
                    ui.painter().rect_filled(bar, Rounding::ZERO, p.bar_bg);
                    let used_frac = if d.total > 0 {
                        ((d.total.saturating_sub(d.free)) as f32 / d.total as f32).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let fill_col = if used_frac > 0.9 { p.bar_full } else { p.bar_fill };
                    let fill_r = Rect::from_min_size(bar.min, Vec2::new(bar.width() * used_frac, bar.height()));
                    ui.painter().rect_filled(fill_r, Rounding::ZERO, fill_col);
                    let info = format!(
                        "{} {} {}",
                        fs_ops::fmt_size(d.free),
                        self.tr("свободно из", "free of"),
                        fs_ops::fmt_size(d.total)
                    );
                    ui.painter().text(
                        rect.min + Vec2::new(12.0, 50.0),
                        egui::Align2::LEFT_CENTER,
                        info,
                        egui::FontId::proportional(11.0),
                        p.text_dim,
                    );
                    if resp.clicked() {
                        self.selected = Some(d.root.clone());
                    }
                    if resp.double_clicked() {
                        nav = Some(d.root.clone());
                    }
                }
            });
        });
        if let Some(p) = nav {
            self.navigate(Some(p));
        }
    }

    fn draw_entry_menu(&mut self, ui: &mut egui::Ui, e: &Entry) {
        if ui.button(self.tr("Открыть", "Open")).clicked() {
            if e.is_dir {
                self.navigate(Some(e.path.clone()));
            } else {
                fs_ops::open_path(&e.path);
            }
            ui.close_menu();
        }
        ui.separator();
        if ui.button(self.tr("Вырезать", "Cut")).clicked() {
            self.clip = Some(Clip { paths: vec![e.path.clone()], cut: true });
            ui.close_menu();
        }
        if ui.button(self.tr("Копировать", "Copy")).clicked() {
            self.clip = Some(Clip { paths: vec![e.path.clone()], cut: false });
            ui.close_menu();
        }
        if ui.button(self.tr("Копировать путь", "Copy path")).clicked() {
            ui.output_mut(|o| o.copied_text = e.path.to_string_lossy().to_string());
            ui.close_menu();
        }
        ui.separator();
        if ui.button(self.tr("Переименовать", "Rename")).clicked() {
            self.rename_buf = e.name.clone();
            self.renaming = Some(e.path.clone());
            ui.close_menu();
        }
        if ui.button(self.tr("Удалить", "Delete")).clicked() {
            self.selected = Some(e.path.clone());
            self.delete_selected();
            ui.close_menu();
        }
    }

    fn draw_dir(&mut self, ui: &mut egui::Ui, p: Palette) {
        let mut open_dir: Option<PathBuf> = None;
        let mut do_rename: Option<(PathBuf, String)> = None;
        let entries = self.entries.clone();

        match self.settings.view {
            ViewMode::Details => {
                let w = ui.available_width();
                let name_w = (w * 0.48).max(160.0);
                let date_w = (w * 0.22).max(110.0);
                let type_w = (w * 0.14).max(70.0);
                let size_w = (w - name_w - date_w - type_w - 20.0).max(70.0);

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for (col, title, cw) in [
                        (SortCol::Name, self.tr("Имя", "Name"), name_w),
                        (SortCol::Date, self.tr("Дата изменения", "Date modified"), date_w),
                        (SortCol::Type, self.tr("Тип", "Type"), type_w),
                        (SortCol::Size, self.tr("Размер", "Size"), size_w),
                    ] {
                        let arrow = if self.sort_col == col {
                            if self.sort_asc { " ▲" } else { " ▼" }
                        } else {
                            ""
                        };
                        let resp = ui.add_sized(
                            [cw, 22.0],
                            egui::Button::new(
                                egui::RichText::new(format!("{title}{arrow}"))
                                    .size(11.5)
                                    .color(p.text_dim),
                            )
                            .fill(Color32::TRANSPARENT),
                        );
                        if resp.clicked() {
                            if self.sort_col == col {
                                self.sort_asc = !self.sort_asc;
                            } else {
                                self.sort_col = col;
                                self.sort_asc = true;
                            }
                            self.sort_entries();
                        }
                    }
                });
                ui.separator();

                egui::ScrollArea::vertical().id_salt("dir_details").show(ui, |ui| {
                    for e in &entries {
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w - 8.0, 22.0), Sense::click());
                        let is_sel = self.selected.as_ref() == Some(&e.path);
                        if is_sel {
                            ui.painter().rect_filled(rect, Rounding::ZERO, p.select);
                            ui.painter().rect_stroke(rect, Rounding::ZERO, Stroke::new(1.0_f32, p.select_border));
                        } else if resp.hovered() {
                            ui.painter().rect_filled(rect, Rounding::ZERO, p.hover);
                        }
                        if let Some(ic) = self.icons.get(ui.ctx(), &e.path, e.is_dir) {
                            let tint = if e.is_hidden {
                                Color32::from_rgba_unmultiplied(255, 255, 255, 160)
                            } else {
                                Color32::WHITE
                            };
                            ui.painter().image(
                                ic.id(),
                                Rect::from_min_size(rect.min + Vec2::new(6.0, 3.0), Vec2::splat(16.0)),
                                Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                tint,
                            );
                        }
                        if self.renaming.as_ref() == Some(&e.path) {
                            let edit_rect = Rect::from_min_size(rect.min + Vec2::new(26.0, 1.0), Vec2::new(name_w - 30.0, 20.0));
                            let r = ui.put(edit_rect, egui::TextEdit::singleline(&mut self.rename_buf));
                            if r.lost_focus() {
                                if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                                    do_rename = Some((e.path.clone(), self.rename_buf.clone()));
                                }
                                self.renaming = None;
                            }
                        } else {
                            let disp = self.display_name(e);
                            let tc = if e.is_hidden { p.text_dim } else { p.text };
                            ui.painter().text(
                                rect.min + Vec2::new(28.0, 11.0),
                                egui::Align2::LEFT_CENTER,
                                disp,
                                egui::FontId::proportional(12.0),
                                tc,
                            );
                        }
                        let mut x = rect.min.x + name_w;
                        ui.painter().text(
                            egui::pos2(x + 4.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            fs_ops::fmt_date(e.modified),
                            egui::FontId::proportional(11.5),
                            p.text_dim,
                        );
                        x += date_w;
                        let kind = if e.is_dir {
                            self.tr("Папка с файлами", "File folder").to_string()
                        } else if e.ext.is_empty() {
                            self.tr("Файл", "File").to_string()
                        } else {
                            format!("{} {}", self.tr("Файл", "File"), e.ext)
                        };
                        ui.painter().text(
                            egui::pos2(x + 4.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            kind,
                            egui::FontId::proportional(11.5),
                            p.text_dim,
                        );
                        x += type_w;
                        if !e.is_dir {
                            ui.painter().text(
                                egui::pos2(x + size_w - 8.0, rect.center().y),
                                egui::Align2::RIGHT_CENTER,
                                fs_ops::fmt_size(e.size),
                                egui::FontId::proportional(11.5),
                                p.text_dim,
                            );
                        }
                        if resp.clicked() {
                            self.selected = Some(e.path.clone());
                        }
                        if resp.double_clicked() {
                            if e.is_dir {
                                open_dir = Some(e.path.clone());
                            } else {
                                fs_ops::open_path(&e.path);
                            }
                        }
                        resp.context_menu(|ui| self.draw_entry_menu(ui, e));
                    }
                });
            }
            ViewMode::Icons | ViewMode::List => {
                let cell = if self.settings.view == ViewMode::Icons {
                    Vec2::new(110.0, 64.0)
                } else {
                    Vec2::new(200.0, 24.0)
                };
                egui::ScrollArea::vertical().id_salt("dir_grid").show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                        for e in &entries {
                            let (rect, resp) = ui.allocate_exact_size(cell, Sense::click());
                            let is_sel = self.selected.as_ref() == Some(&e.path);
                            if is_sel {
                                ui.painter().rect_filled(rect, Rounding::ZERO, p.select);
                                ui.painter().rect_stroke(rect, Rounding::ZERO, Stroke::new(1.0_f32, p.select_border));
                            } else if resp.hovered() {
                                ui.painter().rect_filled(rect, Rounding::ZERO, p.hover);
                            }
                            if let Some(ic) = self.icons.get(ui.ctx(), &e.path, e.is_dir) {
                                let pos = if self.settings.view == ViewMode::Icons {
                                    egui::pos2(rect.center().x - 12.0, rect.min.y + 8.0)
                                } else {
                                    rect.min + Vec2::new(6.0, 4.0)
                                };
                                let sz = if self.settings.view == ViewMode::Icons {
                                    Vec2::splat(24.0)
                                } else {
                                    Vec2::splat(16.0)
                                };
                                ui.painter().image(
                                    ic.id(),
                                    Rect::from_min_size(pos, sz),
                                    Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            }
                            let disp = self.display_name(e);
                            let short: String = disp.chars().take(18).collect();
                            if self.settings.view == ViewMode::Icons {
                                ui.painter().text(
                                    egui::pos2(rect.center().x, rect.max.y - 16.0),
                                    egui::Align2::CENTER_CENTER,
                                    short,
                                    egui::FontId::proportional(11.5),
                                    p.text,
                                );
                            } else {
                                ui.painter().text(
                                    rect.min + Vec2::new(28.0, 12.0),
                                    egui::Align2::LEFT_CENTER,
                                    short,
                                    egui::FontId::proportional(12.0),
                                    p.text,
                                );
                            }
                            if resp.clicked() {
                                self.selected = Some(e.path.clone());
                            }
                            if resp.double_clicked() {
                                if e.is_dir {
                                    open_dir = Some(e.path.clone());
                                } else {
                                    fs_ops::open_path(&e.path);
                                }
                            }
                            resp.context_menu(|ui| self.draw_entry_menu(ui, e));
                        }
                    });
                });
            }
        }

        if let Some((old, new_name)) = do_rename {
            let trimmed = new_name.trim();
            if !trimmed.is_empty() {
                if let Some(parent) = old.parent() {
                    let dst = parent.join(trimmed);
                    if std::fs::rename(&old, &dst).is_ok() {
                        self.selected = Some(dst);
                        self.refresh();
                    }
                }
            }
        }
        if let Some(d) = open_dir {
            self.navigate(Some(d));
        }
    }

    fn draw_status_bar(&mut self, ui: &mut egui::Ui, p: Palette) {
        egui::Frame::none()
            .fill(p.status)
            .stroke(Stroke::new(1.0_f32, p.border))
            .inner_margin(Margin::symmetric(8.0, 3.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let count = if self.current.is_some() {
                        self.entries.len()
                    } else {
                        self.drives.len()
                    };
                    ui.label(
                        egui::RichText::new(format!(
                            "{}: {}",
                            self.tr("Элементов", "Items"),
                            count
                        ))
                        .size(11.5)
                        .color(p.text_dim),
                    );
                    if !self.status_msg.is_empty() {
                        ui.separator();
                        ui.label(egui::RichText::new(&self.status_msg).size(11.5).color(p.bar_full));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let mut changed = false;
                        if ui.selectable_label(self.settings.view == ViewMode::Icons, "⊞").clicked() {
                            self.settings.view = ViewMode::Icons;
                            changed = true;
                        }
                        if ui.selectable_label(self.settings.view == ViewMode::Details, "☰").clicked() {
                            self.settings.view = ViewMode::Details;
                            changed = true;
                        }
                        if changed {
                            settings::save(&self.settings);
                        }
                    });
                });
            });
    }

    fn draw_settings_window(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            return;
        }
        let mut open = self.show_settings;
        let mut changed = false;
        let title = self.tr("Параметры проводника", "Folder Options");
        egui::Window::new(title)
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .default_width(260.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(self.tr("Тема:", "Theme:"));
                    if ui.selectable_label(self.settings.theme == Theme::Light, self.tr("Светлая", "Light")).clicked() {
                        self.settings.theme = Theme::Light;
                        changed = true;
                    }
                    if ui.selectable_label(self.settings.theme == Theme::Dark, self.tr("Тёмная", "Dark")).clicked() {
                        self.settings.theme = Theme::Dark;
                        changed = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(self.tr("Язык:", "Language:"));
                    if ui.selectable_label(self.settings.lang == Lang::Ru, "RU").clicked() {
                        self.settings.lang = Lang::Ru;
                        changed = true;
                    }
                    if ui.selectable_label(self.settings.lang == Lang::En, "EN").clicked() {
                        self.settings.lang = Lang::En;
                        changed = true;
                    }
                });
                ui.separator();
                let lbl_ext = self.tr("Показывать расширения файлов", "Show file extensions");
                if ui.checkbox(&mut self.settings.show_ext, lbl_ext).changed() {
                    changed = true;
                }
                let lbl_hid = self.tr("Показывать скрытые файлы", "Show hidden files");
                if ui.checkbox(&mut self.settings.show_hidden, lbl_hid).changed() {
                    changed = true;
                    self.refresh();
                }
            });
        self.show_settings = open;
        if changed {
            settings::save(&self.settings);
        }
    }
}

impl eframe::App for Explorer {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let p = Palette::from_theme(self.settings.theme);
        theme::apply(ctx, p, self.settings.theme);

        egui::TopBottomPanel::top("tabbar")
            .exact_height(26.0)
            .frame(egui::Frame::none().fill(p.tabbar))
            .show(ctx, |ui| self.draw_tab_bar(ui, p));

        if self.show_ribbon {
            egui::TopBottomPanel::top("ribbon")
                .frame(egui::Frame::none().fill(p.ribbon))
                .show(ctx, |ui| self.draw_ribbon(ui, p));
        }

        egui::TopBottomPanel::top("navbar")
            .frame(egui::Frame::none().fill(p.bg))
            .show(ctx, |ui| self.draw_nav_bar(ui, p));

        egui::TopBottomPanel::bottom("statusbar")
            .frame(egui::Frame::none().fill(p.status))
            .show(ctx, |ui| self.draw_status_bar(ui, p));

        egui::SidePanel::left("sidebar")
            .resizable(true)
            .default_width(190.0)
            .width_range(130.0..=360.0)
            .frame(
                egui::Frame::none()
                    .fill(p.sidebar)
                    .stroke(Stroke::new(1.0_f32, p.border)),
            )
            .show(ctx, |ui| self.draw_sidebar(ui, p));

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(p.bg).inner_margin(Margin::same(6.0)))
            .show(ctx, |ui| {
                if self.current.is_none() {
                    self.draw_this_pc(ui, p);
                } else {
                    self.draw_dir(ui, p);
                }
            });

        self.draw_settings_window(ctx);
    }
}
