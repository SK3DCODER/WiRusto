use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Ru,
    En,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Details,
    Icons,
    List,
}

#[derive(Clone, PartialEq)]
pub struct Settings {
    pub theme: Theme,
    pub lang: Lang,
    pub show_hidden: bool,
    pub show_ext: bool,
    pub compact: bool,
    pub sidebar: bool,
    pub info: bool,
    pub single_click: bool,
    pub view: ViewMode,
    pub start_pc: bool,
    pub show_recent: bool,
    pub search_on_enter: bool,
    pub icon_size: u8,
    pub powershell: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::Light,
            lang: Lang::Ru,
            show_hidden: false,
            show_ext: true,
            compact: true,
            sidebar: true,
            info: false,
            single_click: false,
            view: ViewMode::Details,
            start_pc: false,
            show_recent: true,
            search_on_enter: true,
            icon_size: 44,
            powershell: false,
        }
    }
}

fn cfg_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("explorer_rs.cfg"))
}

pub fn load() -> Settings {
    let mut s = Settings::default();
    let Some(p) = cfg_path() else { return s };
    let Ok(txt) = std::fs::read_to_string(p) else {
        return s;
    };
    for line in txt.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        match (k.trim(), v.trim()) {
            ("theme", "dark") => s.theme = Theme::Dark,
            ("theme", "light") => s.theme = Theme::Light,
            ("lang", "en") => s.lang = Lang::En,
            ("lang", "ru") => s.lang = Lang::Ru,
            ("hidden", "1") => s.show_hidden = true,
            ("hidden", "0") => s.show_hidden = false,
            ("ext", "1") => s.show_ext = true,
            ("ext", "0") => s.show_ext = false,
            ("view", "icons") => s.view = ViewMode::Icons,
            ("view", "list") => s.view = ViewMode::List,
            ("view", "details") => s.view = ViewMode::Details,
            ("compact", v) => s.compact = v == "true",
            ("sidebar", v) => s.sidebar = v != "false",
            ("info", v) => s.info = v == "true",
            ("single_click", v) => s.single_click = v == "true",
            ("start_pc", v) => s.start_pc = v == "true",
            ("recent", v) => s.show_recent = v != "false",
            ("search_subfolders", v) => s.search_on_enter = v != "false",
            ("icon_size", v) => s.icon_size = v.parse::<u8>().unwrap_or(44).clamp(24, 100),
            ("powershell", v) => s.powershell = v == "true",
            _ => {}
        }
    }
    s
}

pub fn save(s: &Settings) -> std::io::Result<()> {
    let p = cfg_path().ok_or(std::io::ErrorKind::NotFound)?;
    let theme = match s.theme {
        Theme::Light => "light",
        Theme::Dark => "dark",
    };
    let lang = match s.lang {
        Lang::Ru => "ru",
        Lang::En => "en",
    };
    let view = match s.view {
        ViewMode::Details => "details",
        ViewMode::Icons => "icons",
        ViewMode::List => "list",
    };
    let data = format!(
        "theme={theme}\nlang={lang}\nhidden={}\next={}\nview={view}\ncompact={}\nsidebar={}\ninfo={}\nsingle_click={}\nstart_pc={}\nrecent={}\nsearch_subfolders={}\nicon_size={}\npowershell={}\n",
        if s.show_hidden { "1" } else { "0" },
        if s.show_ext { "1" } else { "0" },s.compact,s.sidebar,s.info,s.single_click,s.start_pc,s.show_recent,s.search_on_enter,s.icon_size,s.powershell,
    );
    std::fs::write(p, data)
}
