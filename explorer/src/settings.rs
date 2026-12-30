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

#[derive(Clone)]
pub struct Settings {
    pub theme: Theme,
    pub lang: Lang,
    pub show_hidden: bool,
    pub show_ext: bool,
    pub view: ViewMode,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::Light,
            lang: Lang::Ru,
            show_hidden: false,
            show_ext: true,
            view: ViewMode::Details,
        }
    }
}

fn cfg_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("explorer_rs.cfg"))
}

pub fn load() -> Settings {
    let mut s = Settings::default();
    let Some(p) = cfg_path() else { return s };
    let Ok(txt) = std::fs::read_to_string(p) else { return s };
    for line in txt.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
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
            _ => {}
        }
    }
    s
}

pub fn save(s: &Settings) {
    let Some(p) = cfg_path() else { return };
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
        "theme={theme}\nlang={lang}\nhidden={}\next={}\nview={view}\n",
        if s.show_hidden { "1" } else { "0" },
        if s.show_ext { "1" } else { "0" },
    );
    let _ = std::fs::write(p, data);
}
