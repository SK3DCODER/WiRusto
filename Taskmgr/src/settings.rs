#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Rate {
    Fast,
    Medium,
    Slow,
    Paused,
}
impl Rate {
    pub fn seconds(self) -> f32 {
        match self {
            Self::Fast => 1.0,
            Self::Medium => 2.0,
            Self::Slow => 4.0,
            Self::Paused => f32::INFINITY,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Ru,
    En,
}
impl Lang {
    pub fn t<'a>(self, ru: &'a str, en: &'a str) -> &'a str {
        match self {
            Self::Ru => ru,
            Self::En => en,
        }
    }
}

fn cfg_path() -> std::path::PathBuf {
    std::path::PathBuf::from(
        std::env::var("APPDATA")
            .or_else(|_| std::env::var("HOME"))
            .unwrap_or_else(|_| ".".to_owned()),
    )
    .join("taskmgr_rs.cfg")
}

pub fn load() -> (Rate, bool, Lang) {
    let (mut rate, mut dark, mut lang) = (Rate::Medium, false, Lang::Ru);
    if let Ok(text) = std::fs::read_to_string(cfg_path()) {
        for line in text.lines() {
            if let Some(v) = line.strip_prefix("rate=") {
                rate = match v.trim() {
                    "paused" => Rate::Paused,
                    "fast" => Rate::Fast,
                    "slow" => Rate::Slow,
                    _ => Rate::Medium,
                };
            } else if let Some(v) = line.strip_prefix("dark=") {
                dark = v.trim() == "1";
            } else if let Some(v) = line.strip_prefix("lang=") {
                lang = if v.trim() == "en" { Lang::En } else { Lang::Ru };
            }
        }
    }
    (rate, dark, lang)
}

pub fn save(rate: Rate, dark: bool, lang: Lang) {
    let r = match rate {
        Rate::Fast => "fast",
        Rate::Medium => "medium",
        Rate::Slow => "slow",
        Rate::Paused => "paused",
    };
    let d = if dark { "1" } else { "0" };
    let l = if lang == Lang::En { "en" } else { "ru" };
    let _ = std::fs::write(cfg_path(), format!("rate={r}\ndark={d}\nlang={l}\n"));
}
