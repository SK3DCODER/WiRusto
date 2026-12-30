use crate::{
    fs_ops::{self, Drive, Entry},
    icons::IconCache,
    settings::{self, Lang, Settings, Theme, ViewMode},
    theme::{self, Palette},
};
use eframe::egui::*;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq)]
enum SortCol {
    Name,
    Date,
    Type,
    Size,
}
#[derive(Clone, PartialEq, Debug)]
enum Location {
    Home,
    Pc,
    Folder(PathBuf),
}
#[derive(Clone)]
struct Tab {
    history: Vec<Location>,
    index: usize,
    search: String,
}
impl Tab {
    fn new(start: Location) -> Self {
        Self {
            history: vec![start],
            index: 0,
            search: String::new(),
        }
    }
    fn current(&self) -> &Location {
        &self.history[self.index]
    }
    fn go(&mut self, to: Location) {
        if self.current() != &to {
            self.history.truncate(self.index + 1);
            self.history.push(to);
            self.index += 1;
        }
        self.search.clear();
    }
}
const FOLDERS: [(&str, &str, char, Color32); 6] = [
    (
        "Desktop",
        "Рабочий стол",
        '\u{e7f4}',
        Color32::from_rgb(24, 155, 209),
    ),
    (
        "Downloads",
        "Загрузки",
        '\u{e896}',
        Color32::from_rgb(0, 163, 134),
    ),
    (
        "Documents",
        "Документы",
        '\u{e8a5}',
        Color32::from_rgb(126, 143, 156),
    ),
    (
        "Pictures",
        "Изображения",
        '\u{eb9f}',
        Color32::from_rgb(35, 143, 232),
    ),
    (
        "Music",
        "Музыка",
        '\u{e8d6}',
        Color32::from_rgb(235, 92, 93),
    ),
    (
        "Videos",
        "Видео",
        '\u{e714}',
        Color32::from_rgb(159, 91, 222),
    ),
];
pub struct Explorer {
    settings: Settings,
    icons: IconCache,
    tabs: Vec<Tab>,
    active: usize,
    entries: Vec<Entry>,
    drives: Vec<Drive>,
    folders: std::collections::HashMap<&'static str, PathBuf>,
    selected: Option<PathBuf>,
    recent: Vec<PathBuf>,
    sort_col: SortCol,
    sort_asc: bool,
    clip: Option<(PathBuf, bool)>,
    address: Option<String>,
    focus_address: bool,
    focus_search: bool,
    show_settings: bool,
    renaming: Option<PathBuf>,
    rename_buf: String,
    focus_name: bool,
    deleting: Option<PathBuf>,
    error: String,
}
impl Explorer {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        let mut s = Self {
            settings: settings::load(),
            icons: IconCache::new(),
            tabs: vec![Tab::new(Location::Home)],
            active: 0,
            entries: vec![],
            drives: Vec::new(),
            folders: Default::default(),
            selected: None,
            recent: vec![],
            sort_col: SortCol::Name,
            sort_asc: true,
            clip: None,
            address: None,
            focus_address: false,
            focus_search: false,
            show_settings: false,
            renaming: None,
            rename_buf: String::new(),
            focus_name: false,
            deleting: None,
            error: String::new(),
        };
        s.refresh();
        s
    }
    fn tr(&self, ru: &'static str, en: &'static str) -> &'static str {
        if self.settings.lang == Lang::Ru {
            ru
        } else {
            en
        }
    }
    fn glyph(&self, c: char) -> RichText {
        RichText::new(c).font(FontId::new(18., FontFamily::Name("fluent".into())))
    }
    fn button(&self, ui: &mut Ui, c: char, label: &str, enabled: bool) -> bool {
        ui.add_enabled(enabled, Button::new(self.glyph(c)).min_size(vec2(32., 30.)))
            .on_hover_text(label)
            .clicked()
    }
    fn current(&self) -> &Location {
        self.tabs[self.active].current()
    }
    fn dir(&self) -> Option<&Path> {
        if let Location::Folder(p) = self.current() {
            Some(p)
        } else {
            None
        }
    }
    fn title(&self, loc: &Location) -> String {
        match loc {
            Location::Home => self.tr("Главная", "Home").into(),
            Location::Pc => self.tr("Этот компьютер", "This PC").into(),
            Location::Folder(p) => p
                .file_name()
                .unwrap_or(p.as_os_str())
                .to_string_lossy()
                .into_owned(),
        }
    }
    fn switch(&mut self, index: usize) {
        self.active = index;
        self.address = None;
        self.selected = None;
        self.error.clear();
        self.refresh()
    }
    fn navigate(&mut self, to: Location) {
        self.tabs[self.active].go(to);
        self.switch(self.active)
    }
    fn history(&mut self, delta: isize) {
        let tab = &mut self.tabs[self.active];
        if let Some(i) = tab
            .index
            .checked_add_signed(delta)
            .filter(|i| *i < tab.history.len())
        {
            tab.index = i;
            tab.search.clear();
            self.switch(self.active)
        }
    }
    fn up(&mut self) {
        if let Some(path) = self.dir() {
            self.navigate(
                path.parent()
                    .map(|p| Location::Folder(p.into()))
                    .unwrap_or(Location::Pc),
            )
        }
    }
    fn new_tab(&mut self, loc: Location) {
        self.tabs.push(Tab::new(loc));
        self.switch(self.tabs.len() - 1)
    }
    fn close_tab(&mut self, i: usize, ctx: &Context) {
        if self.tabs.len() == 1 {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        self.tabs.remove(i);
        self.switch(if i < self.active {
            self.active - 1
        } else {
            self.active.min(self.tabs.len() - 1)
        })
    }
    fn refresh(&mut self) {
        self.entries.clear();
        if let Some(dir) = self.dir() {
            match fs_ops::read_dir(
                dir,
                self.settings.show_hidden,
                &self.tabs[self.active].search,
            ) {
                Ok(rows) => {
                    self.entries = rows;
                    self.sort_entries()
                }
                Err(e) => self.error = e.to_string(),
            }
        } else {
            self.recent.retain(|p| p.is_file());
            self.folders = FOLDERS
                .iter()
                .filter_map(|&(en, ..)| fs_ops::user_folder(en).map(|p| (en, p)))
                .collect();
            self.drives = fs_ops::list_drives()
        }
        if self.entry().is_none() {
            self.selected = None
        }
    }
    fn entry(&self) -> Option<&Entry> {
        let p = self.selected.as_ref()?;
        self.entries.iter().find(|e| &e.path == p)
    }
    fn sort(&mut self, col: SortCol) {
        self.sort_asc = col != self.sort_col || !self.sort_asc;
        self.sort_col = col;
        self.sort_entries()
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
            if asc {
                ord
            } else {
                ord.reverse()
            }
        });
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
    fn report(&mut self, result: std::io::Result<()>) -> bool {
        if let Err(e) = result {
            self.error = e.to_string();
            false
        } else {
            self.error.clear();
            true
        }
    }
    fn open(&mut self, p: PathBuf) {
        if p.is_dir() {
            self.navigate(Location::Folder(p))
        } else if self.report(fs_ops::open_path(&p)) {
            self.recent.retain(|x| x != &p);
            self.recent.insert(0, p);
            self.recent.truncate(20)
        }
    }
    fn rename(&mut self, p: PathBuf) {
        self.rename_buf = p
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        self.renaming = Some(p);
        self.focus_name = true;
    }
    fn create(&mut self, folder: bool) {
        let Some(dir) = self.dir() else { return };
        let name = if folder {
            self.tr("Новая папка", "New folder")
        } else {
            self.tr("Текстовый документ.txt", "Text Document.txt")
        };
        let path = fs_ops::unique_name(dir, name);
        if self.report(if folder {
            std::fs::create_dir(&path)
        } else {
            std::fs::File::create_new(&path).map(drop)
        }) {
            self.tabs[self.active].search.clear();
            self.refresh();
            self.selected = Some(path.clone());
            self.rename(path)
        }
    }
    fn copy(&mut self, ctx: &Context, path: PathBuf, cut: bool) {
        ctx.copy_text(path.display().to_string());
        self.clip = Some((path, cut));
    }
    fn paste(&mut self) {
        let (Some(dir), Some((src, cut))) = (self.dir(), self.clip.clone()) else {
            return;
        };
        if cut && src.parent() == Some(dir) {
            self.clip = None;
            return;
        }
        let Some(name) = src.file_name().and_then(|n| n.to_str()) else {
            self.error = self.tr("Недопустимое имя", "Invalid name").into();
            return;
        };
        let dst = fs_ops::unique_name(dir, name);
        if self.report(if cut {
            std::fs::rename(&src, &dst)
        } else {
            fs_ops::copy_recursive(&src, &dst)
        }) {
            if cut {
                self.clip = None
            }
            self.selected = Some(dst);
            self.refresh()
        }
    }
    fn edit_path(&mut self) {
        self.address = Some(
            self.dir()
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
        );
        self.focus_address = true
    }
    fn shortcuts(&mut self, ctx: &Context) {
        if self.renaming.is_some() || self.deleting.is_some() || self.show_settings {
            return;
        }
        let key = |k| ctx.input(|i| i.key_pressed(k));
        let m = ctx.input(|i| {
            i.events
                .iter()
                .find_map(|ev| match ev {
                    Event::Key {
                        pressed: true,
                        modifiers,
                        ..
                    } => Some(*modifiers),
                    _ => None,
                })
                .unwrap_or(i.modifiers)
        });
        if m.command && key(Key::L) {
            self.edit_path();
            return;
        }
        if m.command && key(Key::F) {
            self.focus_search = true;
            return;
        }
        if ctx.memory(|m| m.has_focus(Id::new("search_field"))) || self.address.is_some() {
            return;
        }
        let events = ctx.input(|i| i.events.clone());
        for event in events {
            match event {
                Event::Copy | Event::Cut => {
                    if let Some(e) = self.entry() {
                        self.copy(ctx, e.path.clone(), matches!(event, Event::Cut))
                    }
                }
                Event::Paste(value)
                    if self
                        .clip
                        .as_ref()
                        .is_some_and(|(p, _)| p.to_string_lossy() == value) =>
                {
                    self.paste()
                }
                _ => {}
            }
        }
        if m.command {
            if key(Key::T) {
                self.new_tab(Location::Home)
            } else if key(Key::W) {
                self.close_tab(self.active, ctx)
            } else if key(Key::Tab) {
                self.switch(
                    (self.active + if m.shift { self.tabs.len() - 1 } else { 1 }) % self.tabs.len(),
                )
            } else if m.shift && key(Key::N) {
                self.create(true)
            }
        } else if m.alt {
            if key(Key::ArrowLeft) {
                self.history(-1)
            } else if key(Key::ArrowRight) {
                self.history(1)
            } else if key(Key::ArrowUp) {
                self.up()
            }
        } else if key(Key::F5) {
            self.error.clear();
            self.refresh()
        } else if key(Key::Backspace) {
            self.history(-1)
        } else if key(Key::Escape) {
            self.selected = None
        } else if let Some(e) = self.entry() {
            let path = e.path.clone();
            if key(Key::Enter) {
                self.open(path)
            } else if key(Key::Delete) {
                self.deleting = Some(path)
            } else if key(Key::F2) {
                self.rename(path)
            }
        }
    }
    fn tabs(&mut self, ui: &mut Ui, p: Palette) {
        let mut activate = None;
        let mut close = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            let space = ui.available_width() - 85. - crate::caption::WIDTH;
            let width = (space / self.tabs.len() as f32).clamp(116., 208.);
            ScrollArea::horizontal()
                .max_width(space)
                .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden)
                .auto_shrink([true, true])
                .show(ui, |ui| {
                    for (i, tab) in self.tabs.iter().enumerate() {
                        let (r, res) = ui.allocate_exact_size(vec2(width, 33.), Sense::click());
                        let active = self.active == i;
                        if active || res.hovered() {
                            ui.painter().rect_filled(
                                r,
                                Rounding {
                                    nw: 8.,
                                    ne: 8.,
                                    ..Default::default()
                                },
                                if active { p.ribbon } else { p.hover },
                            );
                        } else {
                            ui.painter().vline(
                                r.right(),
                                r.shrink(8.).y_range(),
                                Stroke::new(1_f32, p.text_dim.gamma_multiply(0.35)),
                            );
                        }
                        let title = self.title(tab.current());
                        let (c, color) = match tab.current() {
                            Location::Home => ('\u{e80f}', Color32::from_rgb(221, 107, 50)),
                            Location::Pc => ('\u{e7f8}', p.accent),
                            _ => ('\u{e8b7}', Color32::from_rgb(237, 168, 27)),
                        };
                        let paint = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
                        paint.text(
                            r.left_center() + vec2(17., 0.),
                            Align2::CENTER_CENTER,
                            c,
                            FontId::new(18., FontFamily::Name("fluent".into())),
                            color,
                        );
                        let caption =
                            Rect::from_min_max(r.min + vec2(33., 0.), r.max - vec2(33., 0.));
                        paint
                            .with_clip_rect(caption.intersect(ui.clip_rect()))
                            .text(
                                caption.left_center(),
                                Align2::LEFT_CENTER,
                                &title,
                                FontId::proportional(13.),
                                p.text,
                            );
                        let cross = Rect::from_center_size(
                            r.right_center() - vec2(18., 0.),
                            vec2(23., 23.),
                        );
                        let dismiss = ui.interact(cross, res.id.with("dismiss"), Sense::click());
                        if dismiss.hovered() {
                            paint.rect_filled(cross, 4., p.select);
                        }
                        paint.text(
                            cross.center(),
                            Align2::CENTER_CENTER,
                            "×",
                            FontId::proportional(15.),
                            p.text,
                        );
                        if dismiss.clicked() {
                            close = Some(i)
                        }
                        if res.clicked() {
                            activate = Some(i)
                        }
                        if res.middle_clicked() {
                            close = Some(i)
                        }
                        if active
                            && ui
                                .ctx()
                                .input(|i| i.key_pressed(Key::Tab) || i.key_pressed(Key::T))
                        {
                            res.scroll_to_me(None)
                        }
                        res.on_hover_text(title);
                    }
                });
            if self.button(ui, '\u{e710}', self.tr("Новая вкладка", "New tab"), true) {
                self.new_tab(Location::Home)
            }
            crate::caption::controls(ui, p);
        });
        if let Some(i) = close {
            self.close_tab(i, ui.ctx())
        } else if let Some(i) = activate {
            self.switch(i)
        }
    }
    fn navigation(&mut self, ui: &mut Ui, p: Palette) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.;
            let i = self.tabs[self.active].index;
            if self.button(ui, '\u{e72b}', self.tr("Назад", "Back"), i > 0) {
                self.history(-1)
            }
            if self.button(
                ui,
                '\u{e72a}',
                self.tr("Вперёд", "Forward"),
                i + 1 < self.tabs[self.active].history.len(),
            ) {
                self.history(1)
            }
            if self.button(ui, '\u{e74a}', self.tr("Вверх", "Up"), self.dir().is_some()) {
                self.up()
            }
            if self.button(ui, '\u{e72c}', self.tr("Обновить", "Refresh"), true) {
                self.error.clear();
                self.refresh()
            }
            let search_width = (ui.available_width() * 0.29).clamp(150., 340.);
            let w = ui.available_width() - search_width - 6.;
            let field = Frame::none()
                .fill(p.input_bg)
                .rounding(5.)
                .inner_margin(Margin::symmetric(8., 3.));
            field.show(ui, |ui| {
                ui.set_width(w - 16.);
                ui.set_height(26.);
                if let Some(addr) = &mut self.address {
                    let mut output = TextEdit::singleline(addr)
                        .frame(false)
                        .desired_width(f32::INFINITY)
                        .show(ui);
                    let r = output.response;
                    if self.focus_address {
                        r.request_focus();
                        self.focus_address = false;
                        output
                            .state
                            .cursor
                            .set_char_range(Some(text::CCursorRange::two(
                                text::CCursor::new(0),
                                text::CCursor::new(addr.chars().count()),
                            )));
                        output.state.store(ui.ctx(), r.id)
                    }
                    if r.lost_focus() {
                        let value = addr.trim().trim_matches('"').to_owned();
                        self.address = None;
                        if ui.input(|i| i.key_pressed(Key::Enter)) && !value.is_empty() {
                            let path = self.dir().unwrap_or(Path::new("")).join(value);
                            if path.is_absolute() && path.exists() {
                                self.open(path)
                            } else {
                                self.error = self.tr("Путь не найден", "Path not found").into()
                            }
                        }
                    }
                } else {
                    let root = if self.current() == &Location::Home {
                        Location::Home
                    } else {
                        Location::Pc
                    };
                    let icon = if root == Location::Home {
                        '\u{e80f}'
                    } else {
                        '\u{e7f8}'
                    };
                    if ui.button(self.glyph(icon)).clicked() {
                        self.navigate(root)
                    }
                    let mut parts = vec![];
                    if let Some(path) = self.dir() {
                        let mut budget = w - 100.;
                        for a in path.ancestors() {
                            let loc = Location::Folder(a.into());
                            let title = self.title(&loc);
                            let size = ui
                                .painter()
                                .layout_no_wrap(title.clone(), FontId::proportional(14.), p.text)
                                .size()
                                .x
                                + 44.;
                            if size > budget && !parts.is_empty() {
                                break;
                            }
                            budget -= size;
                            parts.push((loc, title));
                        }
                    } else {
                        parts.push((self.current().clone(), self.title(self.current())))
                    }
                    for (loc, name) in parts.into_iter().rev() {
                        ui.label(RichText::new("›").color(p.text_dim));
                        if ui.add(Button::new(name).truncate()).clicked() {
                            self.navigate(loc)
                        }
                    }
                    if ui
                        .allocate_response(vec2(ui.available_width().max(0.), 25.), Sense::click())
                        .on_hover_cursor(CursorIcon::Text)
                        .clicked()
                    {
                        self.edit_path()
                    }
                }
            });
            field.show(ui, |ui| {
                ui.set_width(search_width - 16.);
                ui.set_height(26.);
                ui.label(self.glyph('\u{e721}').color(p.text_dim));
                let hint = format!(
                    "{} {}",
                    self.tr("Поиск в", "Search"),
                    self.title(self.current())
                );
                let q = &mut self.tabs[self.active].search;
                let res = ui.add(
                    TextEdit::singleline(q)
                        .frame(false)
                        .id(Id::new("search_field"))
                        .hint_text(hint)
                        .desired_width((ui.available_width() - 28.).max(30.)),
                );
                if self.focus_search {
                    res.request_focus();
                    self.focus_search = false
                }
                let clear = !q.is_empty()
                    && (ui.small_button("×").clicked()
                        || res.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape)));
                if clear {
                    q.clear()
                }
                if (clear || res.changed()) && self.dir().is_some() {
                    self.refresh()
                }
            });
        });
    }
    fn columns(&self) -> [(SortCol, &'static str); 4] {
        [
            (SortCol::Name, self.tr("Имя", "Name")),
            (SortCol::Date, self.tr("Дата изменения", "Date modified")),
            (SortCol::Type, self.tr("Тип", "Type")),
            (SortCol::Size, self.tr("Размер", "Size")),
        ]
    }
    fn options(&mut self, ui: &mut Ui) {
        ui.visuals_mut().widgets.inactive.bg_stroke =
            Stroke::new(1_f32, Palette::from_theme(self.settings.theme).text_dim);
        let compact = self.tr("Компактный вид", "Compact view");
        ui.checkbox(&mut self.settings.compact, compact);
        let hidden = self.tr("Скрытые элементы", "Hidden items");
        let ext = self.tr("Расширения имён файлов", "File name extensions");
        let sidebar = self.tr("Область навигации", "Navigation pane");
        let info = self.tr("Область сведений", "Details pane");
        ui.checkbox(&mut self.settings.show_hidden, hidden);
        ui.checkbox(&mut self.settings.show_ext, ext);
        ui.checkbox(&mut self.settings.sidebar, sidebar);
        ui.checkbox(&mut self.settings.info, info);
    }
    fn commands(&mut self, ui: &mut Ui) {
        let folder = self.dir().is_some();
        let selected = self.entry().is_some();
        ui.horizontal(|ui| {
            ui.set_height(36.);
            ui.spacing_mut().item_spacing.x = 5.;
            ui.add_enabled_ui(folder, |ui| {
                ui.menu_button(self.tr("⊕  Создать  ˅", "⊕  New  ˅"), |ui| {
                    if ui.button(self.tr("Папку", "Folder")).clicked() {
                        self.create(true);
                        ui.close_menu()
                    }
                    if ui
                        .button(self.tr("Текстовый документ", "Text document"))
                        .clicked()
                    {
                        self.create(false);
                        ui.close_menu()
                    }
                });
            });
            ui.separator();
            for (c, label, cut) in [
                ('\u{e8c6}', self.tr("Вырезать", "Cut"), true),
                ('\u{e8c8}', self.tr("Копировать", "Copy"), false),
            ] {
                if self.button(ui, c, label, selected) {
                    if let Some(path) = self.selected.clone() {
                        self.copy(ui.ctx(), path, cut)
                    }
                }
            }
            if self.button(
                ui,
                '\u{e77f}',
                self.tr("Вставить", "Paste"),
                folder && self.clip.is_some(),
            ) {
                self.paste()
            }
            if self.button(ui, '\u{e8ac}', self.tr("Переименовать", "Rename"), selected)
            {
                if let Some(p) = self.selected.clone() {
                    self.rename(p)
                }
            }
            if self.button(ui, '\u{e74d}', self.tr("Удалить", "Delete"), selected) {
                self.deleting = self.selected.clone()
            }
            ui.separator();
            ui.add_enabled_ui(folder, |ui| {
                ui.menu_button(
                    self.tr("↕  Сортировка  ˅", "↕  Sort  ˅"),
                    |ui| {
                        for (col, name) in self.columns() {
                            if ui.selectable_label(self.sort_col == col, name).clicked() {
                                self.sort(col);
                                ui.close_menu()
                            }
                        }
                        ui.separator();
                        for (asc, label) in [
                            (true, self.tr("По возрастанию", "Ascending")),
                            (false, self.tr("По убыванию", "Descending")),
                        ] {
                            if ui.selectable_label(asc == self.sort_asc, label).clicked() {
                                self.sort_asc = asc;
                                self.sort_entries();
                                ui.close_menu()
                            }
                        }
                    },
                );
            });
            ui.menu_button(self.tr("☰  Вид  ˅", "☰  View  ˅"), |ui| {
                for (mode, name) in [
                    (ViewMode::Icons, self.tr("Крупные значки", "Large icons")),
                    (ViewMode::List, self.tr("Список", "List")),
                    (ViewMode::Details, self.tr("Таблица", "Details")),
                ] {
                    if ui
                        .selectable_label(self.settings.view == mode, name)
                        .clicked()
                    {
                        self.settings.view = mode;
                        ui.close_menu()
                    }
                }
                ui.separator();
                self.options(ui)
            });
            ui.separator();
            ui.menu_button(" ••• ", |ui| {
                if let Some(dir) = self.dir().map(Path::to_owned) {
                    if ui
                        .button(self.tr("Открыть в терминале", "Open in Terminal"))
                        .clicked()
                    {
                        self.report(fs_ops::open_terminal(&dir));
                        ui.close_menu()
                    }
                    if ui.button(self.tr("Копировать путь", "Copy path")).clicked() {
                        ui.ctx().copy_text(
                            self.selected.as_ref().unwrap_or(&dir).display().to_string(),
                        );
                        ui.close_menu()
                    }
                    ui.separator();
                }
                if ui.button(self.tr("Параметры", "Options")).clicked() {
                    self.show_settings = true;
                    ui.close_menu()
                }
            });
            if ui.available_width() > 35. {
                let label = if ui.available_width() > 100. {
                    self.tr("◫  Сведения", "◫  Details")
                } else {
                    "◫"
                };
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .selectable_label(self.settings.info, label)
                        .on_hover_text(self.tr("Сведения", "Details"))
                        .clicked()
                    {
                        self.settings.info = !self.settings.info
                    }
                });
            }
        });
    }
    fn nav_link(&mut self, ui: &mut Ui, loc: Location, icon: char, color: Color32, name: &str) {
        let active = self.current() == &loc;
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 32.), Sense::click());
        let p = Palette::from_theme(self.settings.theme);
        if active || r.hovered() {
            ui.painter()
                .rect_filled(rect, 5., if active { p.select } else { p.hover });
        }
        if active {
            ui.painter().rect_filled(
                Rect::from_center_size(rect.left_center() + vec2(2., 0.), vec2(3., 17.)),
                2.,
                p.accent,
            );
        }
        ui.painter().text(
            rect.left_center() + vec2(22., 0.),
            Align2::CENTER_CENTER,
            icon,
            FontId::new(18., FontFamily::Name("fluent".into())),
            color,
        );
        ui.painter()
            .with_clip_rect(rect.intersect(ui.clip_rect()))
            .text(
                rect.left_center() + vec2(39., 0.),
                Align2::LEFT_CENTER,
                name,
                FontId::proportional(14.),
                p.text,
            );
        if r.clicked() {
            self.navigate(loc)
        } else if r.middle_clicked() {
            self.new_tab(loc)
        }
    }
    fn sidebar(&mut self, ui: &mut Ui, p: Palette) {
        ScrollArea::vertical().show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.;
            self.nav_link(
                ui,
                Location::Home,
                '\u{e80f}',
                Color32::from_rgb(226, 119, 56),
                self.tr("Главная", "Home"),
            );
            ui.add_space(7.);
            ui.separator();
            ui.add_space(7.);
            for (en, ru, c, color) in FOLDERS {
                if let Some(path) = self.folders.get(en).cloned() {
                    self.nav_link(ui, Location::Folder(path), c, color, self.tr(ru, en))
                }
            }
            ui.add_space(7.);
            ui.separator();
            ui.add_space(7.);
            self.nav_link(
                ui,
                Location::Pc,
                '\u{e7f8}',
                p.accent,
                self.tr("Этот компьютер", "This PC"),
            );
            for d in self.drives.clone() {
                self.nav_link(
                    ui,
                    Location::Folder(d.root),
                    '\u{eda2}',
                    p.text_dim,
                    &format!("{} ({})", self.tr("Диск", "Disk"), d.letter),
                )
            }
        });
    }
    fn home(&mut self, ui: &mut Ui, p: Palette) {
        let q = self.tabs[self.active].search.trim().to_lowercase();
        let matches = |s: &str| s.to_lowercase().contains(&q);
        let mut open = None;
        ScrollArea::vertical().show(ui, |ui| {
            if self.current() == &Location::Home {
                ui.add_space(10.);
                CollapsingHeader::new(
                    RichText::new(self.tr("Быстрый доступ", "Quick access")).strong(),
                )
                .default_open(true)
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(10., 8.);
                        for (en, ru, c, color) in FOLDERS {
                            let name = self.tr(ru, en);
                            if !matches(name) {
                                continue;
                            }
                            if let Some(path) = self.folders.get(en).cloned() {
                                let (rect, r) =
                                    ui.allocate_exact_size(vec2(180., 62.), Sense::click());
                                if r.hovered() {
                                    ui.painter().rect_filled(rect, 6., p.hover);
                                }
                                let pos = rect.left_center() + vec2(26., 0.);
                                ui.painter().rect_filled(
                                    Rect::from_min_size(pos - vec2(19., 15.), vec2(19., 8.)),
                                    3.,
                                    Color32::from_rgb(235, 164, 42),
                                );
                                ui.painter().rect_filled(
                                    Rect::from_center_size(pos, vec2(38., 24.)),
                                    3.,
                                    Color32::from_rgb(255, 205, 70),
                                );
                                ui.painter().text(
                                    pos + vec2(13., 8.),
                                    Align2::CENTER_CENTER,
                                    c,
                                    FontId::new(21., FontFamily::Name("fluent".into())),
                                    color,
                                );
                                ui.painter().text(
                                    pos + vec2(34., 0.),
                                    Align2::LEFT_CENTER,
                                    name,
                                    FontId::proportional(14.),
                                    p.text,
                                );
                                if r.clicked() {
                                    open = Some(path)
                                }
                            }
                        }
                    });
                });
                ui.add_space(10.);
                ui.separator();
                ui.add_space(10.);
                CollapsingHeader::new(RichText::new(self.tr("Недавние", "Recent")).strong())
                    .default_open(true)
                    .show(ui, |ui| {
                        let mut count = 0;
                        for path in &self.recent {
                            if matches(&path.display().to_string()) {
                                count += 1;
                                if ui
                                    .selectable_label(false, path.display().to_string())
                                    .clicked()
                                {
                                    open = Some(path.clone())
                                }
                            }
                        }
                        if count == 0 {
                            ui.weak(self.tr(
                                "Здесь появятся файлы, открытые в этом сеансе.",
                                "Files opened in this session will appear here.",
                            ));
                        }
                    });
            } else {
                ui.add_space(8.);
                CollapsingHeader::new(
                    RichText::new(self.tr("Устройства и диски", "Devices and drives")).strong(),
                )
                .default_open(true)
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for d in &self.drives {
                            let title = format!("{} ({})", self.tr("Диск", "Disk"), d.letter);
                            if !matches(&title) {
                                continue;
                            }
                            let (r, res) = ui.allocate_exact_size(vec2(248., 72.), Sense::click());
                            if res.hovered() {
                                ui.painter().rect_filled(r, 5., p.hover);
                            }
                            let x = r.left() + 10.;
                            ui.painter().text(
                                pos2(x, r.top() + 15.),
                                Align2::LEFT_CENTER,
                                title,
                                FontId::proportional(14.),
                                p.text,
                            );
                            if d.total > 0 {
                                let bar =
                                    Rect::from_min_size(pos2(x, r.top() + 31.), vec2(228., 10.));
                                let used = d.total.saturating_sub(d.free) as f32 / d.total as f32;
                                ui.painter().rect_filled(bar, 2., p.bar_bg);
                                ui.painter().rect_filled(
                                    Rect::from_min_size(bar.min, vec2(bar.width() * used, 10.)),
                                    2.,
                                    if used > 0.9 { p.bar_full } else { p.bar_fill },
                                );
                                ui.painter().text(
                                    pos2(x, r.top() + 55.),
                                    Align2::LEFT_CENTER,
                                    format!(
                                        "{} {} {}",
                                        self.size(d.free),
                                        self.tr("свободно из", "free of"),
                                        self.size(d.total)
                                    ),
                                    FontId::proportional(13.),
                                    p.text_dim,
                                );
                            }
                            if res.clicked() {
                                open = Some(d.root.clone())
                            }
                        }
                    });
                });
            }
        });
        if let Some(path) = open {
            self.open(path)
        }
    }
    fn size(&self, n: u64) -> String {
        let s = fs_ops::fmt_size(n);
        if self.settings.lang == Lang::En {
            s.replace("КБ", "KB")
                .replace("МБ", "MB")
                .replace("ГБ", "GB")
                .replace("Б", "B")
        } else {
            s
        }
    }
    fn menu(&mut self, ui: &mut Ui, e: &Entry) {
        if ui.button(self.tr("Открыть", "Open")).clicked() {
            self.open(e.path.clone());
            ui.close_menu()
        }
        if e.is_dir
            && ui
                .button(self.tr("Открыть в новой вкладке", "Open in new tab"))
                .clicked()
        {
            self.new_tab(Location::Folder(e.path.clone()));
            ui.close_menu()
        }
        ui.separator();
        for (cut, name) in [
            (true, self.tr("Вырезать", "Cut")),
            (false, self.tr("Копировать", "Copy")),
        ] {
            if ui.button(name).clicked() {
                self.copy(ui.ctx(), e.path.clone(), cut);
                ui.close_menu()
            }
        }
        if ui.button(self.tr("Копировать путь", "Copy path")).clicked() {
            ui.ctx().copy_text(e.path.display().to_string());
            ui.close_menu()
        }
        if ui.button(self.tr("Переименовать", "Rename")).clicked() {
            self.rename(e.path.clone());
            ui.close_menu()
        }
        if ui.button(self.tr("Удалить", "Delete")).clicked() {
            self.deleting = Some(e.path.clone());
            ui.close_menu()
        }
    }
    fn files(&mut self, ui: &mut Ui, p: Palette) {
        let mode = self.settings.view;
        let icons = mode == ViewMode::Icons;
        let w = (ui.available_width() - 12.).max(80.);
        let widths = if w >= 600. {
            [w - 385., 160., 125., 100.]
        } else if w >= 360. {
            [w - 150., 150., 0., 0.]
        } else {
            [w, 0., 0., 0.]
        };
        ui.spacing_mut().item_spacing = vec2(0., 2.);
        if mode == ViewMode::Details {
            ui.horizontal(|ui| {
                for ((col, label), width) in self.columns().into_iter().zip(widths) {
                    if width == 0. {
                        continue;
                    }
                    let arrow = if col != self.sort_col {
                        ""
                    } else if self.sort_asc {
                        "  ↑"
                    } else {
                        "  ↓"
                    };
                    let (r, res) = ui.allocate_exact_size(vec2(width, 31.), Sense::click());
                    if res.hovered() {
                        ui.painter().rect_filled(r, 3., p.hover);
                    }
                    ui.painter().vline(
                        r.right(),
                        r.shrink(5.).y_range(),
                        Stroke::new(1_f32, p.border),
                    );
                    ui.painter()
                        .with_clip_rect(r.intersect(ui.clip_rect()))
                        .text(
                            r.left_center() + vec2(9., 0.),
                            Align2::LEFT_CENTER,
                            format!("{label}{arrow}"),
                            FontId::proportional(13.),
                            p.text_dim,
                        );
                    if res.clicked() {
                        self.sort(col)
                    }
                }
            });
            ui.separator();
        }
        if self.entries.is_empty() {
            ui.add_space(24.);
            ui.vertical_centered(|ui| {
                ui.weak(if !self.error.is_empty() {
                    self.tr("Не удалось прочитать папку", "Could not read folder")
                } else if self.tabs[self.active].search.is_empty() {
                    self.tr("Эта папка пуста", "This folder is empty")
                } else {
                    self.tr("Ничего не найдено", "No matching items")
                });
            });
            return;
        }
        let cols = match mode {
            ViewMode::Icons => (w / 105.) as usize,
            ViewMode::List => (w / 230.) as usize,
            _ => 1,
        }
        .max(1);
        let h = if icons {
            86.
        } else if self.settings.compact {
            21.
        } else {
            30.
        };
        let mut open = None;
        let mut menu = None;
        ScrollArea::vertical()
            .id_salt((self.active, self.dir(), &self.tabs[self.active].search))
            .show_rows(ui, h, self.entries.len().div_ceil(cols), |ui, rows| {
                for row in rows {
                    ui.horizontal(|ui| {
                        for e in self.entries.iter().skip(row * cols).take(cols) {
                            let (r, res) =
                                ui.allocate_exact_size(vec2(w / cols as f32, h), Sense::click());
                            let active = self.selected.as_ref() == Some(&e.path);
                            if active || res.hovered() {
                                ui.painter().rect_filled(
                                    r,
                                    4.,
                                    if active { p.select } else { p.hover },
                                );
                            }
                            let at = if icons {
                                r.center_top() + vec2(0., 29.)
                            } else {
                                r.left_center() + vec2(17., 0.)
                            };
                            let size = if icons { 42. } else { 17. };
                            let painter = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
                            if let Some(tex) = self.icons.get(ui.ctx(), &e.path, e.is_dir) {
                                painter.image(
                                    tex.id(),
                                    Rect::from_center_size(at, vec2(size, size)),
                                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                    Color32::WHITE,
                                );
                            } else {
                                painter.rect_filled(
                                    Rect::from_center_size(
                                        at,
                                        if e.is_dir {
                                            vec2(size, size * 0.7)
                                        } else {
                                            vec2(size * 0.7, size)
                                        },
                                    ),
                                    2.,
                                    if e.is_dir {
                                        Color32::from_rgb(255, 196, 56)
                                    } else {
                                        p.accent
                                    },
                                );
                            }
                            let color = if e.is_hidden { p.text_dim } else { p.text };
                            let name = self.display_name(e);
                            if icons {
                                painter.text(
                                    r.center_bottom() - vec2(0., 18.),
                                    Align2::CENTER_CENTER,
                                    name,
                                    FontId::proportional(13.),
                                    color,
                                );
                            } else {
                                let values = [
                                    name,
                                    fs_ops::fmt_date(e.modified),
                                    if e.is_dir {
                                        self.tr("Папка", "Folder").into()
                                    } else {
                                        e.ext.clone()
                                    },
                                    if e.is_dir {
                                        String::new()
                                    } else {
                                        self.size(e.size)
                                    },
                                ];
                                let mut x = r.left();
                                for (i, value) in values.into_iter().enumerate() {
                                    if i > 0 && mode != ViewMode::Details {
                                        break;
                                    }
                                    let width = if mode == ViewMode::List {
                                        r.width()
                                    } else {
                                        widths[i]
                                    };
                                    if width == 0. {
                                        continue;
                                    }
                                    let cell =
                                        Rect::from_min_size(pos2(x, r.top()), vec2(width, h));
                                    painter
                                        .with_clip_rect(
                                            painter
                                                .clip_rect()
                                                .intersect(cell.shrink2(vec2(3., 0.))),
                                        )
                                        .text(
                                            cell.left_center()
                                                + vec2(if i == 0 { 34. } else { 9. }, 0.),
                                            Align2::LEFT_CENTER,
                                            value,
                                            FontId::proportional(14.),
                                            if i == 0 { color } else { p.text_dim },
                                        );
                                    x += width;
                                }
                            }
                            if res.clicked() || res.secondary_clicked() {
                                self.selected = Some(e.path.clone())
                            }
                            if res.double_clicked() || self.settings.single_click && res.clicked() {
                                open = Some(e.path.clone())
                            }
                            if res.secondary_clicked() || res.context_menu_opened() {
                                menu = Some((res.clone(), e.clone()))
                            }
                            res.on_hover_text(&e.name);
                        }
                    });
                }
            });
        if let Some((r, e)) = menu {
            r.context_menu(|ui| self.menu(ui, &e));
        }
        if let Some(path) = open {
            self.open(path)
        }
    }
    fn dialogs(&mut self, ctx: &Context) {
        let esc = ctx.input(|i| i.key_pressed(Key::Escape));
        if let Some(path) = self.renaming.clone() {
            Window::new(self.tr("Переименовать", "Rename"))
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    let mut output = TextEdit::singleline(&mut self.rename_buf)
                        .desired_width(320.)
                        .show(ui);
                    let r = output.response;
                    if self.focus_name {
                        r.request_focus();
                        self.focus_name = false;
                        let end = if path.is_dir() {
                            self.rename_buf.chars().count()
                        } else {
                            path.file_stem()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .chars()
                                .count()
                        };
                        output
                            .state
                            .cursor
                            .set_char_range(Some(text::CCursorRange::two(
                                text::CCursor::new(0),
                                text::CCursor::new(end),
                            )));
                        output.state.store(ctx, r.id)
                    }
                    if !self.error.is_empty() {
                        ui.colored_label(Color32::LIGHT_RED, &self.error);
                    }
                    ui.horizontal(|ui| {
                        if (ui.button("OK").clicked()
                            || r.lost_focus() && ctx.input(|i| i.key_pressed(Key::Enter)))
                            && self.report(fs_ops::rename(&path, &self.rename_buf))
                        {
                            self.renaming = None;
                            self.selected = Some(path.with_file_name(&self.rename_buf));
                            self.refresh()
                        }
                        if esc || ui.button(self.tr("Отмена", "Cancel")).clicked() {
                            self.renaming = None;
                            self.error.clear()
                        }
                    });
                });
        } else if let Some(path) = self.deleting.clone() {
            let prompt = if cfg!(windows) {
                self.tr("Переместить в корзину?", "Move to Recycle Bin?")
            } else {
                self.tr("Удалить безвозвратно?", "Permanently delete?")
            };
            Window::new(prompt)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(path.display().to_string());
                    ui.horizontal(|ui| {
                        if ui.button(self.tr("Отмена", "Cancel")).clicked() || esc {
                            self.deleting = None
                        }
                        if ui.button(self.tr("Удалить", "Delete")).clicked() {
                            self.deleting = None;
                            if self.report(fs_ops::remove_path(&path)) {
                                self.refresh()
                            }
                        }
                    });
                });
        } else if self.show_settings {
            let mut open = !esc;
            Window::new(self.tr("Параметры проводника", "Folder Options"))
                .id(Id::new("settings"))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.set_min_width(300.);
                    ui.spacing_mut().item_spacing.y = 9.;
                    ui.horizontal(|ui| {
                        ui.label(self.tr("Тема", "Theme"));
                        let light = self.tr("Светлая", "Light");
                        let dark = self.tr("Тёмная", "Dark");
                        ui.selectable_value(&mut self.settings.theme, Theme::Light, light);
                        ui.selectable_value(&mut self.settings.theme, Theme::Dark, dark);
                    });
                    ui.horizontal(|ui| {
                        ui.label(self.tr("Язык", "Language"));
                        ui.selectable_value(&mut self.settings.lang, Lang::Ru, "Русский");
                        ui.selectable_value(&mut self.settings.lang, Lang::En, "English");
                    });
                    ui.separator();
                    self.options(ui);
                    let label = self.tr("Открывать одним щелчком", "Single-click to open items");
                    ui.checkbox(&mut self.settings.single_click, label);
                    if ui
                        .button(self.tr("Восстановить значения по умолчанию", "Restore defaults"))
                        .clicked()
                    {
                        self.settings = Settings::default()
                    }
                });
            self.show_settings = open;
        }
    }
}
impl eframe::App for Explorer {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let old = self.settings.clone();
        let p = Palette::from_theme(old.theme);
        theme::apply(ctx, p, old.theme);
        self.shortcuts(ctx);
        let enabled = self.deleting.is_none() && self.renaming.is_none() && !self.show_settings;
        let frame = |color, x, y| {
            Frame::none()
                .fill(color)
                .inner_margin(Margin::symmetric(x, y))
        };
        TopBottomPanel::top("tabs")
            .frame(Frame::none().fill(p.tabbar).inner_margin(Margin {
                left: 7.,
                top: 6.,
                ..Default::default()
            }))
            .show(ctx, |ui| {
                if !enabled {
                    ui.disable()
                }
                self.tabs(ui, p)
            });
        TopBottomPanel::top("nav")
            .frame(frame(p.ribbon, 9., 7.))
            .show(ctx, |ui| {
                if !enabled {
                    ui.disable()
                }
                self.navigation(ui, p)
            });
        TopBottomPanel::top("commands")
            .frame(frame(p.bg, 10., 4.))
            .show(ctx, |ui| {
                if !enabled {
                    ui.disable()
                }
                self.commands(ui)
            });
        TopBottomPanel::bottom("status")
            .frame(frame(p.status, 12., 4.))
            .show(ctx, |ui| {
                if !enabled {
                    ui.disable()
                }
                ui.horizontal(|ui| {
                    if !self.error.is_empty() {
                        if ui.small_button("×").clicked() {
                            self.error.clear()
                        }
                        ui.add(Label::new(RichText::new(&self.error).color(p.bar_full)).truncate())
                            .on_hover_text(&self.error);
                    } else {
                        let q = self.tabs[self.active].search.trim().to_lowercase();
                        let count = match self.current() {
                            Location::Pc => self
                                .drives
                                .iter()
                                .filter(|d| {
                                    format!("{} ({})", self.tr("Диск", "Disk"), d.letter)
                                        .to_lowercase()
                                        .contains(&q)
                                })
                                .count(),
                            Location::Home => {
                                self.recent
                                    .iter()
                                    .filter(|p| p.display().to_string().to_lowercase().contains(&q))
                                    .count()
                                    + FOLDERS
                                        .iter()
                                        .filter(|f| {
                                            self.folders.contains_key(f.0)
                                                && self.tr(f.1, f.0).to_lowercase().contains(&q)
                                        })
                                        .count()
                            }
                            _ => self.entries.len(),
                        };
                        ui.weak(format!("{}: {count}", self.tr("Элементов", "Items")));
                        if let Some(e) = self.entry() {
                            ui.separator();
                            ui.weak(self.tr("Выбран 1 элемент", "1 selected"));
                            if !e.is_dir {
                                ui.weak(self.size(e.size));
                            }
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if self.button(ui, '\u{e80a}', self.tr("Значки", "Icons"), true) {
                                self.settings.view = ViewMode::Icons
                            }
                            if self.button(ui, '\u{e8fd}', self.tr("Таблица", "Details"), true)
                            {
                                self.settings.view = ViewMode::Details
                            }
                        });
                    }
                });
            });
        if self.settings.sidebar && (!self.settings.info || ctx.screen_rect().width() >= 860.) {
            SidePanel::left("sidebar")
                .default_width(195.)
                .width_range(140. ..=300.)
                .frame(frame(p.sidebar, 6., 8.))
                .show(ctx, |ui| {
                    if !enabled {
                        ui.disable()
                    }
                    self.sidebar(ui, p)
                });
        }
        if self.settings.info {
            SidePanel::right("info")
                .default_width(220.)
                .width_range(165. ..=265.)
                .frame(frame(p.bg, 14., 16.))
                .show(ctx, |ui| {
                    ui.heading(self.tr("Сведения", "Details"));
                    ui.separator();
                    if let Some(e) = self.entry() {
                        ui.strong(&e.name);
                        ui.label(e.path.display().to_string());
                        ui.weak(fs_ops::fmt_date(e.modified));
                        if !e.is_dir {
                            ui.label(self.size(e.size));
                        }
                    } else {
                        ui.label(self.title(self.current()));
                        ui.weak(self.tr("Выберите файл или папку", "Select a file or folder"));
                    }
                });
        }
        CentralPanel::default()
            .frame(frame(p.bg, 10., 4.))
            .show(ctx, |ui| {
                if !enabled {
                    ui.disable()
                }
                if self.dir().is_some() {
                    self.files(ui, p)
                } else {
                    self.home(ui, p)
                }
            });
        self.dialogs(ctx);
        crate::caption::resize(ctx);
        if old != self.settings {
            if old.show_hidden != self.settings.show_hidden {
                self.refresh()
            }
            if let Err(e) = settings::save(&self.settings) {
                self.error = e.to_string()
            }
            ctx.request_repaint()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn navigating_after_back_discards_forward_history_and_search() {
        let mut tab = Tab::new(Location::Home);
        tab.go(Location::Pc);
        tab.go(Location::Folder("A".into()));
        tab.index -= 1;
        tab.search = "example".into();
        let other = tab.clone();
        tab.go(Location::Folder("B".into()));
        assert_eq!(
            tab.history,
            vec![Location::Home, Location::Pc, Location::Folder("B".into())]
        );
        assert_eq!(tab.index, 2);
        assert!(tab.search.is_empty());
        assert_eq!(other.current(), &Location::Pc);
        assert_eq!(other.search, "example");
    }
}
