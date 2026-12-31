use crate::{
    fs_ops::{self, Drive, Entry},
    icons::IconCache,
    settings::{self, Lang, Settings, Theme, ViewMode},
    theme::{self, Palette},
};
use crate::{preview::Preview, selection::Selection, transfer::Transfer};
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
    scan: Option<crate::search::Job>,
    drives: Vec<Drive>,
    folders: std::collections::HashMap<&'static str, PathBuf>,
    selected: Selection,
    grid_cols: usize,
    page_size: usize,
    icon_size: f32,
    preview_open: bool,
    preview: Option<Preview>,
    #[cfg(windows)]
    shell_flags: u32,

    recent: Vec<PathBuf>,
    sort_col: SortCol,
    sort_asc: bool,
    clip: Option<Transfer>,
    pending: Option<crate::transfer::Pending>,
    address: Option<String>,
    focus_address: bool,
    focus_search: bool,
    show_settings: bool,
    renaming: Option<PathBuf>,
    rename_buf: String,
    focus_name: bool,
    appearance: crate::appearance::Appearance,
    appearance_open: bool,
    deleting: Option<(Vec<PathBuf>, bool)>,
    removing: Option<std::thread::JoinHandle<Vec<String>>>,
    error: String,
}
impl Explorer {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        crate::fonts::install(&cc.egui_ctx);
        let settings = settings::load();
        let appearance_open = std::env::args_os().skip(1).any(|arg| arg == "--appearance");
        let mut args = std::env::args_os()
            .skip(1)
            .filter(|arg| arg != "--appearance");
        let mut target = args.next().map(PathBuf::from);
        let mut select = None;
        if let Some(path) = target.as_ref() {
            if let Some(suffix) = path.to_str().and_then(|s| s.strip_prefix("/select,")) {
                let file = if suffix.is_empty() {
                    args.next().map(PathBuf::from)
                } else {
                    Some(PathBuf::from(suffix))
                };
                target = file.as_deref().and_then(Path::parent).map(Path::to_owned);
                select = file;
            } else if path.is_file() {
                select = Some(path.clone());
                target = path.parent().map(Path::to_owned);
            }
        }
        let start = target
            .filter(|p| p.is_dir())
            .map(Location::Folder)
            .unwrap_or(if settings.start_pc {
                Location::Pc
            } else {
                Location::Home
            });
        let icon_size = f32::from(settings.icon_size);
        let mut s = Self {
            settings,
            icons: IconCache::new(),
            tabs: vec![Tab::new(start)],
            active: 0,
            entries: vec![],
            scan: None,
            drives: fs_ops::list_drives(),
            folders: FOLDERS
                .iter()
                .filter_map(|&(en, ..)| fs_ops::user_folder(en).map(|p| (en, p)))
                .collect(),
            selected: Selection::default(),
            grid_cols: 1,
            page_size: 10,
            icon_size,
            preview_open: false,
            preview: None,
            #[cfg(windows)]
            shell_flags: crate::shell::flags(),
            recent: vec![],
            sort_col: SortCol::Name,
            sort_asc: true,
            clip: None,
            pending: None,
            address: None,
            focus_address: false,
            focus_search: false,
            show_settings: false,
            renaming: None,
            rename_buf: String::new(),
            focus_name: false,
            appearance: crate::appearance::Appearance::load("explorer"),
            appearance_open,
            deleting: None,
            removing: None,
            error: String::new(),
        };
        s.refresh();
        if let Some(file) = select {
            if s.entries.iter().any(|e| e.path == file) {
                s.selected.replace(vec![file]);
            }
        }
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
        RichText::new(c).font(FontId::new(16., FontFamily::Name("fluent".into())))
    }
    fn button(&self, ui: &mut Ui, c: char, label: &str, enabled: bool) -> bool {
        ui.add_enabled(enabled, Button::new(self.glyph(c)).min_size(vec2(27., 24.)))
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
        self.preview = None;
        self.selected.clear();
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
            if self.pending.is_some() {
                return;
            }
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
        self.scan = None;
        self.entries = Vec::new();
        self.preview = None;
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
        self.selected.retain_visible(&self.entries);
    }
    fn entry(&self) -> Option<&Entry> {
        let p = self.selected.one()?;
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
        if col == SortCol::Name {
            if asc {
                self.entries
                    .sort_by_cached_key(|e| (!e.is_dir, e.name.to_lowercase()));
            } else {
                self.entries
                    .sort_by_cached_key(|e| (!e.is_dir, std::cmp::Reverse(e.name.to_lowercase())));
            }
            return;
        }
        self.entries.sort_by(|a, b| {
            let dir_ord = b.is_dir.cmp(&a.is_dir);
            if dir_ord != std::cmp::Ordering::Equal {
                return dir_ord;
            }
            let ord = match col {
                SortCol::Name => unreachable!(),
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
        } else if self.report(fs_ops::open_path(&p)) && self.settings.show_recent {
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
            self.selected.replace(vec![path.clone()]);
            self.rename(path)
        }
    }
    fn copy(&mut self, ctx: &Context, cut: bool) {
        if self.pending.is_some() {
            return;
        }
        let paths = self.selected.targets(&self.entries);
        if paths.is_empty() {
            return;
        }
        let transfer = Transfer { paths, cut };
        #[cfg(windows)]
        {
            let _ = ctx;
            if !self.report(crate::shell::publish(&transfer)) {
                return;
            }
        }
        #[cfg(not(windows))]
        ctx.copy_text(transfer.text());
        self.clip = Some(transfer);
    }
    fn can_paste(&self) -> bool {
        if self.pending.is_some() {
            return false;
        }
        #[cfg(windows)]
        {
            crate::shell::has_files()
        }
        #[cfg(not(windows))]
        {
            self.clip.is_some()
        }
    }
    fn paste(&mut self, ctx: &Context) {
        if self.pending.is_some() {
            return;
        }
        let Some(dir) = self.dir().map(Path::to_owned) else {
            return;
        };
        #[cfg(windows)]
        let transfer = match crate::shell::read() {
            Ok(data) => data,
            Err(e) => {
                self.error = e.to_string();
                return;
            }
        };
        #[cfg(not(windows))]
        let Some(transfer) = self.clip.clone() else {
            return;
        };
        match crate::transfer::Pending::start(dir, transfer, ctx.clone()) {
            Ok(job) => self.pending = Some(job),
            Err(e) => self.error = e.to_string(),
        }
    }
    fn check_transfer(&mut self, ctx: &Context) {
        let Some(job) = self.pending.as_ref() else {
            return;
        };
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose)
        }
        if !job.thread.is_finished() {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
            return;
        }
        let job = self.pending.take().unwrap();
        let Ok((transfer, created, errors)) = job.thread.join() else {
            self.error = self.tr("Операция прервана", "Operation interrupted").into();
            return;
        };

        self.error = errors.join("\n");
        #[cfg(windows)]
        if transfer.cut && job.sequence == clipboard_win::seq_num() {
            if transfer.paths.is_empty() {
                if let Ok(_guard) = clipboard_win::Clipboard::new() {
                    let _ = clipboard_win::empty();
                }
            } else if let Err(e) = crate::shell::publish(&transfer) {
                self.error = e.to_string()
            }
        }
        if self.clip.as_ref().is_some_and(|clip| clip.cut) && transfer.cut {
            self.clip = (!transfer.paths.is_empty()).then_some(transfer);
        }
        if self.dir() == Some(&job.dir) {
            self.selected.replace(created);
        }
        self.refresh();
    }
    fn delete(&mut self, permanent: bool) {
        if self.removing.is_some() || self.pending.is_some() {
            return;
        }
        let paths = self.selected.targets(&self.entries);
        if !paths.is_empty() {
            self.deleting = Some((paths, permanent || !cfg!(windows)))
        }
    }
    fn properties(&mut self) {
        #[cfg(windows)]
        if let Some(p) = self.selected.one().map(PathBuf::as_path).or(self.dir()) {
            self.report(crate::shell::properties(p));
            return;
        }
        self.settings.info = true;
        self.preview_open = false;
    }
    fn window(&mut self) {
        let result = std::env::current_exe().and_then(|exe| {
            let mut cmd = std::process::Command::new(exe);
            if let Some(dir) = self.dir() {
                cmd.arg(dir);
            }
            cmd.spawn().map(drop)
        });
        self.report(result);
    }
    fn edit_path(&mut self) {
        self.address = Some(
            self.dir()
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
        );
        self.focus_address = true;
    }
    fn toggle_preview(&mut self) {
        self.preview_open = !self.preview_open;
        self.settings.info = false;
    }
    fn shortcuts(&mut self, ctx: &Context) {
        if self.renaming.is_some() || self.deleting.is_some() || self.show_settings {
            return;
        }
        let search = ctx.memory(|m| m.has_focus(Id::new("search_field")));
        let editing = search || self.address.is_some();
        let events = ctx.input(|i| i.events.clone());
        for event in events {
            match event {
                Event::Copy | Event::Cut if !editing => self.copy(ctx, matches!(event, Event::Cut)),
                Event::Paste(value)
                    if !editing
                        && self.can_paste()
                        && (cfg!(windows)
                            || self
                                .clip
                                .as_ref()
                                .is_some_and(|op| op.text().replace("\r\n", "\n") == value)) =>
                {
                    self.paste(ctx)
                }
                Event::PointerButton {
                    button: PointerButton::Extra1,
                    pressed: true,
                    ..
                } => self.history(-1),
                Event::PointerButton {
                    button: PointerButton::Extra2,
                    pressed: true,
                    ..
                } => self.history(1),
                Event::Key {
                    key,
                    pressed: true,
                    modifiers: m,
                    repeat,
                    ..
                } => {
                    use Key::*;
                    if repeat
                        && !matches!(
                            key,
                            ArrowDown | ArrowUp | ArrowLeft | ArrowRight | PageUp | PageDown
                        )
                    {
                        continue;
                    }
                    match key {
                        F11 => ctx.send_viewport_cmd(ViewportCommand::Fullscreen(
                            !ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)),
                        )),
                        T if m.command => self.new_tab(Location::Home),
                        W if m.command => self.close_tab(self.active, ctx),
                        Tab if m.command => self.switch(
                            (self.active + if m.shift { self.tabs.len() - 1 } else { 1 })
                                % self.tabs.len(),
                        ),
                        L if m.command => self.edit_path(),
                        D if m.alt => self.edit_path(),
                        F4 => self.edit_path(),
                        F6 if search => {
                            ctx.memory_mut(|m| m.surrender_focus(Id::new("search_field")))
                        }
                        F6 if self.address.is_none() => self.edit_path(),
                        F3 | F6 => {
                            self.address = None;
                            self.focus_search = true;
                        }
                        F | E if m.command => {
                            self.address = None;
                            self.focus_search = true;
                        }
                        _ if editing => continue,
                        N if m.command && m.shift => self.create(true),
                        N if m.command => self.window(),
                        A if m.command => self.selected.all(&self.entries, false),
                        I if m.command => self.selected.all(&self.entries, true),
                        D if m.command => self.delete(false),
                        Delete => self.delete(m.shift),
                        Escape if self.scan.is_some() => self.refresh(),
                        Escape => self.selected.clear(),
                        F5 => {
                            self.error.clear();
                            self.refresh()
                        }
                        R if m.command => {
                            self.error.clear();
                            self.refresh()
                        }
                        ArrowLeft if m.alt => self.history(-1),
                        ArrowRight if m.alt => self.history(1),
                        ArrowUp if m.alt => self.up(),
                        Backspace => self.history(-1),
                        P if m.alt && m.shift => {
                            self.settings.info = !self.settings.info;
                            self.preview_open = false;
                        }
                        P if m.alt => self.toggle_preview(),
                        Enter if m.alt => self.properties(),
                        Enter => {
                            if let Some(p) = self.selected.one().cloned() {
                                self.open(p)
                            }
                        }
                        F2 => {
                            if let Some(p) = self.selected.one().cloned() {
                                self.rename(p)
                            }
                        }
                        Num1 | Num2 | Num3 | Num4 | Num5 | Num6 | Num7 | Num8 | Num9
                            if m.command =>
                        {
                            let n = [Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9]
                                .iter()
                                .position(|k| *k == key)
                                .unwrap();
                            if m.shift {
                                match n {
                                    0..=3 => {
                                        self.settings.view = ViewMode::Icons;
                                        self.icon_size = [88., 60., 40., 24.][n]
                                    }
                                    4 => self.settings.view = ViewMode::List,
                                    5 => self.settings.view = ViewMode::Details,
                                    _ => {}
                                }
                            } else if n == 8 {
                                self.switch(self.tabs.len() - 1)
                            } else if n < self.tabs.len() {
                                self.switch(n)
                            }
                        }
                        Home | End | ArrowDown | ArrowUp | ArrowRight | ArrowLeft | PageDown
                        | PageUp | Space
                            if !self.entries.is_empty() =>
                        {
                            let index = self
                                .entries
                                .iter()
                                .position(|e| Some(&e.path) == self.selected.focus.as_ref());
                            let last = self.entries.len() - 1;
                            let i = index.unwrap_or(0);
                            let step = self.grid_cols;
                            let next = match key {
                                Home => 0,
                                End => last,
                                Space => {
                                    self.selected.choose(&self.entries, i, true, false);
                                    continue;
                                }
                                _ if index.is_none() => 0,
                                ArrowUp => i.saturating_sub(step),
                                ArrowDown => (i + step).min(last),
                                ArrowLeft => i.saturating_sub(1),
                                ArrowRight => (i + 1).min(last),
                                PageUp => i.saturating_sub(self.page_size),
                                _ => (i + self.page_size).min(last),
                            };
                            self.selected
                                .move_to(&self.entries, next, m.command, m.shift);
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
    fn tabs(&mut self, ui: &mut Ui, p: Palette) {
        let mut activate = None;
        let mut close = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            let space = ui.available_width() - 85. - crate::caption::WIDTH;
            let width = (space / self.tabs.len() as f32).clamp(104., 179.);
            ScrollArea::horizontal()
                .max_width(space)
                .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden)
                .auto_shrink([true, true])
                .show(ui, |ui| {
                    for (i, tab) in self.tabs.iter().enumerate() {
                        let (r, res) = ui.allocate_exact_size(vec2(width, 28.), Sense::click());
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
                            FontId::new(16., FontFamily::Name("fluent".into())),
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
            crate::caption::controls(ui, p.tabbar, p.hover, p.text);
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
                ui.set_height(21.);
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
                                .layout_no_wrap(title.clone(), FontId::proportional(13.), p.text)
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
                        .allocate_response(vec2(ui.available_width().max(0.), 21.), Sense::click())
                        .on_hover_cursor(CursorIcon::Text)
                        .clicked()
                    {
                        self.edit_path()
                    }
                }
            });
            field.show(ui, |ui| {
                ui.set_width(search_width - 16.);
                ui.set_height(21.);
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
                let scan = self.settings.search_on_enter
                    && !q.trim().is_empty()
                    && res.lost_focus()
                    && ui.input(|i| i.key_pressed(Key::Enter));
                if scan && self.dir().is_some() {
                    self.error.clear();
                    match crate::search::start(
                        self.dir().unwrap().to_owned(),
                        self.settings.show_hidden,
                        self.tabs[self.active].search.clone(),
                    ) {
                        Ok(job) => {
                            self.scan = Some(job);
                            self.entries.clear();
                            self.selected.clear();
                            self.preview = None;
                        }
                        Err(e) => self.error = e.to_string(),
                    }
                } else if (clear || res.changed()) && self.dir().is_some() {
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
        if ui.button("Оформление WiRusto…").clicked() {
            self.appearance_open = true;
            ui.close_menu();
        }
        let compact = self.tr("Компактный вид", "Compact view");
        ui.checkbox(&mut self.settings.compact, compact);
        let hidden = self.tr("Скрытые элементы", "Hidden items");
        let ext = self.tr("Расширения имён файлов", "File name extensions");
        let sidebar = self.tr("Область навигации", "Navigation pane");
        let info = self.tr("Область сведений", "Details pane");
        ui.checkbox(&mut self.settings.show_hidden, hidden);
        ui.checkbox(&mut self.settings.show_ext, ext);
        ui.checkbox(&mut self.settings.sidebar, sidebar);
        if ui.checkbox(&mut self.settings.info, info).changed() {
            self.preview_open = false
        }
        if ui
            .checkbox(
                &mut self.preview_open,
                if self.settings.lang == Lang::Ru {
                    "Область предварительного просмотра"
                } else {
                    "Preview pane"
                },
            )
            .changed()
        {
            self.settings.info = false
        }
    }
    fn commands(&mut self, ui: &mut Ui) {
        let folder = self.dir().is_some();
        let selected = self.selected.len() > 0;
        ui.horizontal(|ui| {
            ui.set_height(29.);
            ui.spacing_mut().item_spacing.x = 5.;
            ui.add_enabled_ui(folder, |ui| {
                ui.menu_button(
                    crate::fonts::label(self.tr("⊕  Создать  ˅", "⊕  New  ˅")),
                    |ui| {
                        if ui
                            .button(crate::fonts::label(
                                self.tr("\u{e8b7}   Папку", "\u{e8b7}   Folder"),
                            ))
                            .clicked()
                        {
                            self.create(true);
                            ui.close_menu()
                        }
                        if ui
                            .button(crate::fonts::label(self.tr(
                                "\u{e907}   Текстовый документ",
                                "\u{e907}   Text document",
                            )))
                            .clicked()
                        {
                            self.create(false);
                            ui.close_menu()
                        }
                    },
                );
            });
            ui.separator();
            for (c, label, cut) in [
                (
                    '\u{e8c6}',
                    self.tr("Вырезать (Ctrl+X)", "Cut (Ctrl+X)"),
                    true,
                ),
                (
                    '\u{e8c8}',
                    self.tr("Копировать (Ctrl+C)", "Copy (Ctrl+C)"),
                    false,
                ),
            ] {
                if self.button(ui, c, label, selected && self.pending.is_none()) {
                    self.copy(ui.ctx(), cut)
                }
            }
            if self.button(
                ui,
                '\u{e77f}',
                self.tr("Вставить", "Paste"),
                folder && self.can_paste(),
            ) {
                self.paste(ui.ctx())
            }
            if self.button(
                ui,
                '\u{e8ac}',
                self.tr("Переименовать", "Rename"),
                self.selected.len() == 1,
            ) {
                if let Some(p) = self.selected.one().cloned() {
                    self.rename(p)
                }
            }
            if self.button(ui, '\u{e74d}', self.tr("Удалить", "Delete"), selected) {
                self.delete(false)
            }
            ui.separator();
            ui.add_enabled_ui(folder, |ui| {
                ui.menu_button(
                    crate::fonts::label(self.tr("↕  Сортировка  ˅", "↕  Sort  ˅")),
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
            ui.menu_button(
                crate::fonts::label(self.tr("☰  Вид  ˅", "☰  View  ˅")),
                |ui| {
                    for (mode, name) in [
                        (
                            ViewMode::Icons,
                            self.tr("\u{e80a}   Крупные значки", "\u{e80a}   Large icons"),
                        ),
                        (
                            ViewMode::List,
                            self.tr("\u{e913}   Список", "\u{e913}   List"),
                        ),
                        (
                            ViewMode::Details,
                            self.tr("\u{e8fd}   Таблица", "\u{e8fd}   Details"),
                        ),
                    ] {
                        if ui
                            .selectable_label(self.settings.view == mode, crate::fonts::label(name))
                            .clicked()
                        {
                            self.settings.view = mode;
                            ui.close_menu()
                        }
                    }
                    ui.separator();
                    self.options(ui);
                    ui.separator();
                    ui.menu_button(
                        crate::fonts::label(
                            self.tr("\u{e900}   Оформление", "\u{e900}   Appearance"),
                        ),
                        |ui| {
                            ui.selectable_value(
                                &mut self.settings.theme,
                                Theme::Light,
                                "Светлая / Light",
                            );
                            ui.selectable_value(
                                &mut self.settings.theme,
                                Theme::Dark,
                                "Тёмная / Dark",
                            );
                            ui.separator();
                            ui.selectable_value(&mut self.settings.lang, Lang::Ru, "Русский");
                            ui.selectable_value(&mut self.settings.lang, Lang::En, "English");
                        },
                    );
                },
            );
            ui.separator();
            ui.menu_button(self.glyph('\u{e92b}'), |ui| {
                if ui
                    .button(crate::fonts::label(self.tr(
                        "\u{e901}   Новое окно     Ctrl+N",
                        "\u{e901}   New window     Ctrl+N",
                    )))
                    .clicked()
                {
                    self.window();
                    ui.close_menu();
                }
                if folder {
                    if ui
                        .button(crate::fonts::label(self.tr(
                            "\u{e902}   Выделить всё     Ctrl+A",
                            "\u{e902}   Select all     Ctrl+A",
                        )))
                        .clicked()
                    {
                        self.selected.all(&self.entries, false);
                        ui.close_menu()
                    }
                    if ui
                        .button(crate::fonts::label(
                            self.tr("\u{e904}   Снять выделение", "\u{e904}   Select none"),
                        ))
                        .clicked()
                    {
                        self.selected.clear();
                        ui.close_menu()
                    }
                    if ui
                        .button(crate::fonts::label(self.tr(
                            "\u{e903}   Обратить выделение",
                            "\u{e903}   Invert selection",
                        )))
                        .clicked()
                    {
                        self.selected.all(&self.entries, true);
                        ui.close_menu()
                    }
                    ui.separator();
                }

                if let Some(dir) = self.dir().map(Path::to_owned) {
                    if ui
                        .button(crate::fonts::label(self.tr(
                            "\u{e908}   Открыть в терминале",
                            "\u{e908}   Open in Terminal",
                        )))
                        .clicked()
                    {
                        self.report(fs_ops::open_terminal(&dir, self.settings.powershell));
                        ui.close_menu()
                    }
                    if ui
                        .button(crate::fonts::label(
                            self.tr("\u{e909}   Копировать путь", "\u{e909}   Copy path"),
                        ))
                        .clicked()
                    {
                        ui.ctx().copy_text(if selected {
                            self.paths_text()
                        } else {
                            dir.display().to_string()
                        });
                        ui.close_menu()
                    }
                    ui.separator();
                }
                if ui
                    .button(crate::fonts::label(
                        self.tr("\u{e900}   Параметры", "\u{e900}   Options"),
                    ))
                    .clicked()
                {
                    self.show_settings = true;
                    ui.close_menu()
                }
            });
            if ui
                .add(Button::new(self.glyph('\u{e900}')).min_size(vec2(27., 24.)))
                .on_hover_text(self.tr(
                    "Оформление Проводника WiRusto",
                    "WiRusto Explorer appearance",
                ))
                .clicked()
            {
                self.appearance_open = true;
            }
            if ui.available_width() > 35. {
                let label = if ui.available_width() > 100. {
                    self.tr("◫  Сведения", "◫  Details")
                } else {
                    "◫"
                };
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .selectable_label(self.settings.info, crate::fonts::label(label))
                        .on_hover_text(self.tr("Сведения", "Details"))
                        .clicked()
                    {
                        self.preview_open = false;
                        self.settings.info = !self.settings.info
                    }
                });
            }
        });
    }
    fn nav_link(&mut self, ui: &mut Ui, loc: Location, icon: char, color: Color32, name: &str) {
        let active = self.current() == &loc;
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 26.), Sense::click());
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
        crate::fonts::colored_row(
            ui.painter(),
            rect.shrink2(vec2(10., 0.)),
            icon,
            name,
            color,
            p.text,
            13.,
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
                        ui.spacing_mut().item_spacing = vec2(5., 4.);
                        for (en, ru, c, color) in FOLDERS {
                            let name = self.tr(ru, en);
                            if !matches(name) {
                                continue;
                            }
                            if let Some(path) = self.folders.get(en).cloned() {
                                let (rect, r) =
                                    ui.allocate_exact_size(vec2(165., 48.), Sense::click());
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
                                    FontId::proportional(13.),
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
                            crate::fonts::row(
                                ui.painter(),
                                Rect::from_min_size(pos2(x, r.top() + 2.), vec2(228., 26.)),
                                '\u{eda2}',
                                &title,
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
    fn paths_text(&self) -> String {
        self.selected
            .targets(&self.entries)
            .iter()
            .map(|p| format!("\"{}\"", p.display()))
            .collect::<Vec<_>>()
            .join("\r\n")
    }
    fn menu(&mut self, ui: &mut Ui, e: &Entry) {
        if self.selected.len() == 1
            && ui
                .button(crate::fonts::label(
                    self.tr("\u{e906}   Открыть", "\u{e906}   Open"),
                ))
                .clicked()
        {
            self.open(e.path.clone());
            ui.close_menu()
        }
        if self.selected.len() == 1
            && e.is_dir
            && ui
                .button(crate::fonts::label(self.tr(
                    "\u{e901}   Открыть в новой вкладке",
                    "\u{e901}   Open in new tab",
                )))
                .clicked()
        {
            self.new_tab(Location::Folder(e.path.clone()));
            ui.close_menu()
        }
        if self.selected.len() == 1 {
            ui.separator();
        }
        for (cut, name) in [
            (true, self.tr("\u{e8c6}   Вырезать", "\u{e8c6}   Cut")),
            (false, self.tr("\u{e8c8}   Копировать", "\u{e8c8}   Copy")),
        ] {
            if ui.button(crate::fonts::label(name)).clicked() {
                self.copy(ui.ctx(), cut);
                ui.close_menu()
            }
        }
        if ui
            .button(crate::fonts::label(
                self.tr("\u{e909}   Копировать путь", "\u{e909}   Copy path"),
            ))
            .clicked()
        {
            ui.ctx().copy_text(self.paths_text());
            ui.close_menu()
        }
        if self.selected.len() == 1
            && ui
                .button(crate::fonts::label(
                    self.tr("\u{e8ac}   Переименовать", "\u{e8ac}   Rename"),
                ))
                .clicked()
        {
            self.rename(e.path.clone());
            ui.close_menu()
        }
        if ui
            .button(crate::fonts::label(
                self.tr("\u{e74d}   Удалить", "\u{e74d}   Delete"),
            ))
            .clicked()
        {
            self.delete(false);
            ui.close_menu()
        }
        if self.selected.len() == 1
            && ui
                .button(crate::fonts::label(self.tr(
                    "\u{e905}   Свойства    Alt+Enter",
                    "\u{e905}   Properties    Alt+Enter",
                )))
                .clicked()
        {
            self.properties();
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
                    let (r, res) = ui.allocate_exact_size(vec2(width, 24.), Sense::click());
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
        let background = ui.interact(
            ui.available_rect_before_wrap(),
            ui.id().with("background"),
            Sense::click(),
        );
        if background.clicked() || background.secondary_clicked() {
            self.selected.clear()
        }
        background.context_menu(|ui| {
            if ui
                .button(crate::fonts::label(
                    self.tr("\u{e72c}   Обновить     F5", "\u{e72c}   Refresh     F5"),
                ))
                .clicked()
            {
                self.refresh();
                ui.close_menu()
            }
            if ui
                .button(crate::fonts::label(
                    self.tr("\u{e920}   Создать папку", "\u{e920}   New folder"),
                ))
                .clicked()
            {
                self.create(true);
                ui.close_menu()
            }
            if ui
                .add_enabled(
                    self.can_paste(),
                    Button::new(crate::fonts::label(
                        self.tr("\u{e77f}   Вставить", "\u{e77f}   Paste"),
                    )),
                )
                .clicked()
            {
                self.paste(ui.ctx());
                ui.close_menu()
            }
            if ui
                .button(crate::fonts::label(
                    self.tr("\u{e905}   Свойства", "\u{e905}   Properties"),
                ))
                .clicked()
            {
                self.properties();
                ui.close_menu()
            }
        });
        if self.entries.is_empty() {
            ui.add_space(24.);
            ui.vertical_centered(|ui| {
                ui.weak(if self.scan.is_some() {
                    self.tr(
                        "Поиск во вложенных папках…  Esc — отмена",
                        "Searching subfolders…  Esc to cancel",
                    )
                } else if !self.error.is_empty() {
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
            ViewMode::Icons => (w / (self.icon_size + 46.).max(84.)) as usize,
            ViewMode::List => (w / 230.) as usize,
            _ => 1,
        }
        .max(1);
        let h = if icons {
            self.icon_size + 34.
        } else if self.settings.compact {
            20.
        } else {
            27.
        };
        let mut open = None;
        let mut menu = None;
        let mut new_tab = None;
        self.grid_cols = cols;
        self.page_size = ((ui.available_height() / (h + 2.)).floor() as usize).max(1) * cols;
        let reveal = std::mem::take(&mut self.selected.reveal);
        let mut scroll = ScrollArea::vertical().id_salt((
            self.active,
            self.dir(),
            &self.tabs[self.active].search,
        ));
        if reveal {
            if let Some(i) = self
                .entries
                .iter()
                .position(|e| Some(&e.path) == self.selected.focus.as_ref())
            {
                let id = ui.make_persistent_id(Id::new((
                    self.active,
                    self.dir(),
                    &self.tabs[self.active].search,
                )));
                let offset = scroll_area::State::load(ui.ctx(), id)
                    .unwrap_or_default()
                    .offset
                    .y;
                let top = (i / cols) as f32 * (h + 2.);
                let bottom = top + h + 2. - ui.available_height();
                scroll = scroll.vertical_scroll_offset(offset.min(top).max(bottom).max(0.));
            }
        }
        scroll.show_rows(ui, h, self.entries.len().div_ceil(cols), |ui, rows| {
            for row in rows {
                ui.horizontal(|ui| {
                    for (index, e) in self.entries.iter().enumerate().skip(row * cols).take(cols) {
                        let (r, res) =
                            ui.allocate_exact_size(vec2(w / cols as f32, h), Sense::click());
                        let active = self.selected.contains(&e.path);
                        if active || res.hovered() {
                            ui.painter().rect_filled(
                                r,
                                4.,
                                if active { p.select } else { p.hover },
                            );
                        }
                        let at = if icons {
                            r.center_top() + vec2(0., self.icon_size * 0.5 + 5.)
                        } else {
                            r.left_center() + vec2(17., 0.)
                        };
                        let size = if icons { self.icon_size } else { 16. };
                        let painter = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
                        if let Some(tex) = self.icons.get(ui.ctx(), &e.path, e.is_dir) {
                            painter.image(
                                tex.id(),
                                Rect::from_center_size(at, vec2(size, size)),
                                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                Color32::WHITE,
                            );
                        } else {
                            let (glyph, color) = match e.ext.as_str() {
                                _ if e.is_dir => ('\u{e8b7}', Color32::from_rgb(235, 164, 32)),
                                "JPG" | "JPEG" | "PNG" | "WEBP" | "GIF" => ('\u{eb9f}', p.accent),
                                "MP4" | "MKV" => ('\u{e714}', p.accent),
                                "MP3" | "FLAC" => ('\u{e8d6}', p.accent),
                                _ => ('\u{e907}', p.text_dim),
                            };
                            painter.text(
                                at,
                                Align2::CENTER_CENTER,
                                glyph,
                                FontId::new(size, FontFamily::Name("fluent".into())),
                                color,
                            );
                        }
                        let color = if e.is_hidden { p.text_dim } else { p.text };
                        let mut name = self.display_name(e);
                        if !self.tabs[self.active].search.is_empty() {
                            res.clone().on_hover_text(e.path.display().to_string());
                            if let Some(parent) = e
                                .path
                                .parent()
                                .and_then(|p| p.strip_prefix(self.dir()?).ok())
                                .filter(|p| !p.as_os_str().is_empty())
                            {
                                name = format!("{}  ·  {}", name, parent.display());
                            }
                        }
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
                                let cell = Rect::from_min_size(pos2(x, r.top()), vec2(width, h));
                                painter
                                    .with_clip_rect(
                                        painter.clip_rect().intersect(cell.shrink2(vec2(3., 0.))),
                                    )
                                    .text(
                                        cell.left_center()
                                            + vec2(if i == 0 { 34. } else { 9. }, 0.),
                                        Align2::LEFT_CENTER,
                                        value,
                                        FontId::proportional(13.),
                                        if i == 0 { color } else { p.text_dim },
                                    );
                                x += width;
                            }
                        }
                        let mods = ui.input(|i| i.modifiers);
                        if res.clicked() {
                            self.selected
                                .choose(&self.entries, index, mods.command, mods.shift);
                        }
                        if res.secondary_clicked() && !active {
                            self.selected.choose(&self.entries, index, false, false);
                        }
                        if self.selected.focus.as_ref() == Some(&e.path) {
                            painter.rect_stroke(r, 2., Stroke::new(1_f32, p.select_border));
                        }
                        if !mods.command
                            && !mods.shift
                            && (res.double_clicked() || self.settings.single_click && res.clicked())
                        {
                            open = Some(e.path.clone())
                        }
                        if res.middle_clicked() && e.is_dir {
                            new_tab = Some(e.path.clone())
                        }
                        if res.secondary_clicked() || res.context_menu_opened() {
                            menu = Some((res.clone(), e.clone()))
                        }
                        res.on_hover_text(&e.name);
                    }
                });
            }
        });
        if let Some(path) = new_tab {
            self.new_tab(Location::Folder(path));
            return;
        }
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
                            self.selected
                                .replace(vec![path.with_file_name(&self.rename_buf)]);
                            self.refresh()
                        }
                        if esc || ui.button(self.tr("Отмена", "Cancel")).clicked() {
                            self.renaming = None;
                            self.error.clear()
                        }
                    });
                });
        } else if let Some((paths, permanent)) = self.deleting.as_ref() {
            let prompt = if !permanent {
                self.tr("Переместить в корзину?", "Move to Recycle Bin?")
            } else {
                self.tr("Удалить безвозвратно?", "Permanently delete?")
            };
            let label = if paths.len() == 1 {
                paths[0].display().to_string()
            } else {
                format!("{}: {}", self.tr("Выбрано", "Selected"), paths.len())
            };
            let p = Palette::from_theme(self.settings.theme);
            let confirmed = Window::new(prompt)
                .id(Id::new("confirm_delete"))
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.set_width(330.);
                    ui.horizontal(|ui| {
                        ui.label(self.glyph('\u{e74d}').color(p.accent));
                        ui.label(self.tr("Выбрано для удаления", "Selected for deletion"));
                    });
                    ui.add_space(8.);
                    ui.add(Label::new(label).truncate());
                    if *permanent {
                        ui.weak(self.tr(
                            "Элементы будут удалены без восстановления из корзины.",
                            "These items cannot be restored from the Recycle Bin.",
                        ));
                    }
                    ui.add_space(12.);
                    ui.allocate_ui_with_layout(
                        vec2(ui.available_width(), 34.),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            let yes = ui
                                .add_sized([96., 30.], Button::new(self.tr("Удалить", "Delete")))
                                .clicked();
                            let no = ui
                                .add_sized([96., 30.], Button::new(self.tr("Отмена", "Cancel")))
                                .clicked();
                            (yes, no)
                        },
                    )
                    .inner
                });
            let (yes, no) = confirmed.and_then(|r| r.inner).unwrap_or_default();
            if yes {
                if let Some((paths, permanent)) = self.deleting.take() {
                    let ctx = ctx.clone();
                    match std::thread::Builder::new()
                        .name("recycle-items".into())
                        .spawn(move || {
                            let errors = paths
                                .iter()
                                .filter_map(|path| {
                                    fs_ops::remove_path(path, permanent)
                                        .err()
                                        .map(|e| format!("{} — {e}", path.display()))
                                })
                                .collect();
                            ctx.request_repaint();
                            errors
                        }) {
                        Ok(job) => self.removing = Some(job),
                        Err(e) => self.error = e.to_string(),
                    }
                }
            } else if no || esc {
                self.deleting = None;
            }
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
                    ui.checkbox(
                        &mut self.settings.start_pc,
                        "Открывать «Этот компьютер» при запуске",
                    );
                    if ui
                        .checkbox(&mut self.settings.show_recent, "Показывать недавние файлы")
                        .changed()
                        && !self.settings.show_recent
                    {
                        self.recent.clear();
                    }
                    ui.checkbox(
                        &mut self.settings.search_on_enter,
                        "Искать по подпапкам по Enter",
                    );
                    ui.checkbox(
                        &mut self.settings.powershell,
                        "Открывать PowerShell из меню терминала",
                    );
                    if ui
                        .add(
                            Slider::new(&mut self.settings.icon_size, 24..=100)
                                .text("Размер значков"),
                        )
                        .changed()
                    {
                        self.icon_size = f32::from(self.settings.icon_size);
                    }
                    #[cfg(windows)]
                    if ui.button("Системные параметры папок…").clicked() {
                        self.report(crate::shell::options());
                    }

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
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.check_transfer(ctx);
        if let Some(job) = &self.removing {
            if job.is_finished() {
                self.error = self
                    .removing
                    .take()
                    .unwrap()
                    .join()
                    .map(|r| r.join("\n"))
                    .unwrap_or_else(|_| self.tr("Удаление прервано", "Delete interrupted").into());
                self.refresh();
            } else {
                if ctx.input(|i| i.viewport().close_requested()) {
                    ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                }
                ctx.request_repaint_after(std::time::Duration::from_millis(150));
            }
        }
        if let Some(job) = &self.scan {
            match job.results.try_recv() {
                Ok((hits, partial)) => {
                    self.scan = None;
                    self.entries = hits;
                    self.sort_entries();
                    if partial {
                        self.error = self
                            .tr("Показана часть результатов", "Partial search results")
                            .into();
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100))
                }
                Err(_) => {
                    self.scan = None;
                    self.error = self.tr("Поиск прерван", "Search interrupted").into();
                }
            }
        }
        let old = self.settings.clone();
        #[cfg(windows)]
        if ctx.input(|i| {
            i.events
                .iter()
                .any(|ev| matches!(ev, Event::WindowFocused(true)))
        }) {
            let flags = crate::shell::flags();
            let changed = flags ^ self.shell_flags;
            if changed & 1 != 0 {
                self.settings.show_hidden = flags & 1 != 0
            }
            if changed & 2 != 0 {
                self.settings.show_ext = flags & 2 != 0
            }
            if changed & 32 != 0 {
                self.settings.single_click = flags & 32 == 0
            }
            self.shell_flags = flags;
        }
        if self.dir().is_some()
            && ctx.input(|i| i.modifiers.ctrl && i.raw_scroll_delta.y != 0.)
            && !self.show_settings
            && self.deleting.is_none()
            && self.renaming.is_none()
        {
            let up = ctx.input(|i| i.raw_scroll_delta.y > 0.);
            match (self.settings.view, up) {
                (ViewMode::Icons, false) if self.icon_size <= 24. => {
                    self.settings.view = ViewMode::List
                }
                (ViewMode::Icons, _) => {
                    self.icon_size = (self.icon_size + if up { 12. } else { -12. }).clamp(24., 100.)
                }
                (ViewMode::List, true) => {
                    self.settings.view = ViewMode::Icons;
                    self.icon_size = 24.
                }
                (_, true) => self.settings.view = ViewMode::List,
                (_, false) => self.settings.view = ViewMode::Details,
            }
        }
        let mut p = Palette::from_theme(old.theme);
        p.accent = self.appearance.accent();
        if ctx.style().visuals.panel_fill != p.bg
            || ctx.style().visuals.override_text_color != Some(p.text)
        {
            theme::apply(ctx, p, old.theme)
        }
        self.appearance.apply(ctx);
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::Comma)) {
            self.appearance_open = !self.appearance_open;
        }
        self.shortcuts(ctx);
        let enabled = self.deleting.is_none() && self.renaming.is_none() && !self.show_settings;
        let appearance = self.appearance;
        let frame = |color, x, y| {
            Frame::none()
                .fill(appearance.surface(color))
                .inner_margin(Margin::symmetric(x, y))
        };
        TopBottomPanel::top("tabs")
            .frame(
                Frame::none()
                    .fill(appearance.surface(p.tabbar))
                    .inner_margin(Margin {
                        left: 7.,
                        top: 4.,
                        ..Default::default()
                    }),
            )
            .show(ctx, |ui| {
                if !enabled {
                    ui.disable()
                }
                self.tabs(ui, p)
            });
        TopBottomPanel::top("nav")
            .frame(frame(p.ribbon, 8., 5.))
            .show(ctx, |ui| {
                if !enabled {
                    ui.disable()
                }
                self.navigation(ui, p)
            });
        TopBottomPanel::top("commands")
            .frame(frame(p.bg, 8., 2.))
            .show(ctx, |ui| {
                if !enabled {
                    ui.disable()
                }
                self.commands(ui)
            });
        TopBottomPanel::bottom("status")
            .frame(frame(p.status, 10., 1.))
            .show(ctx, |ui| {
                if !enabled {
                    ui.disable()
                }
                ui.horizontal(|ui| {
                    if self.removing.is_some() {
                        ui.weak(self.tr("Удаление…", "Deleting…"));
                    } else if let Some(job) = &self.pending {
                        ui.weak(format!(
                            "{}  {} / {}",
                            self.tr("Обработка", "Processing"),
                            job.completed.load(std::sync::atomic::Ordering::Relaxed),
                            job.count
                        ));
                    } else if !self.error.is_empty() {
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
                        if self.selected.len() > 0 {
                            ui.separator();
                            ui.weak(format!(
                                "{}: {}",
                                self.tr("Выбрано", "Selected"),
                                self.selected.len()
                            ));
                            let bytes = self
                                .entries
                                .iter()
                                .filter(|e| self.selected.contains(&e.path))
                                .map(|e| e.size)
                                .sum::<u64>();
                            if bytes > 0 {
                                ui.weak(self.size(bytes));
                            }
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if self.button(ui, '\u{e80a}', self.tr("Значки", "Icons"), true) {
                                self.settings.view = ViewMode::Icons
                            }
                            if self.button(
                                ui,
                                '\u{e8fd}',
                                self.tr("\u{e8fd}   Таблица", "\u{e8fd}   Details"),
                                true,
                            ) {
                                self.settings.view = ViewMode::Details
                            }
                        });
                    }
                });
            });
        if self.settings.sidebar
            && (!(self.settings.info || self.preview_open) || ctx.screen_rect().width() >= 860.)
        {
            SidePanel::left("sidebar")
                .default_width(173.)
                .width_range(140. ..=300.)
                .frame(frame(p.sidebar, 6., 8.))
                .show(ctx, |ui| {
                    if !enabled {
                        ui.disable()
                    }
                    self.sidebar(ui, p)
                });
        }
        if !self.preview_open || self.selected.len() != 1 {
            self.preview = None
        }
        if self.preview_open {
            SidePanel::right("preview")
                .default_width(248.)
                .width_range(155. ..=365.)
                .frame(frame(p.bg, 10., 10.))
                .show(ctx, |ui| {
                    let empty = self.tr(
                        "Предварительный просмотр недоступен",
                        "No preview available",
                    );
                    if let Some(e) = self.entry().cloned() {
                        Preview::show(&mut self.preview, &e, ui, empty)
                    } else {
                        ui.weak(self.tr("Выберите файл для просмотра", "Select a file to preview"));
                    }
                });
        } else if self.settings.info {
            SidePanel::right("info")
                .default_width(220.)
                .width_range(165. ..=265.)
                .frame(frame(p.bg, 14., 16.))
                .show(ctx, |ui| {
                    ui.heading(self.tr("Сведения", "Details"));
                    ui.separator();
                    if self.selected.len() > 1 {
                        ui.label(format!(
                            "{}: {}",
                            self.tr("Выбрано", "Selected"),
                            self.selected.len()
                        ));
                    } else if let Some(e) = self.entry() {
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
            .frame(frame(p.bg, 8., 2.))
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
        if self.appearance_open {
            self.appearance
                .dialog(ctx, "explorer", &mut self.appearance_open);
        }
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
