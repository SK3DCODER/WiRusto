use std::{io, path::PathBuf};

pub fn path(ps: bool) -> Option<PathBuf> {
    Some(
        PathBuf::from(std::env::var_os("APPDATA")?)
            .join("WiRusto")
            .join(if ps {
                "powershell-console.txt"
            } else {
                "cmd-console.txt"
            }),
    )
}

pub fn load(ps: bool) -> Option<(u8, u8)> {
    let text = std::fs::read_to_string(path(ps)?).ok()?;
    let (fg, bg) = text.trim().split_once(' ')?;
    let fg = fg.parse().ok()?;
    let bg = bg.parse().ok()?;
    (fg < 16 && bg < 16 && fg != bg).then_some((fg, bg))
}
#[allow(dead_code)]
pub fn save(ps: bool, colors: Option<(u8, u8)>) -> io::Result<()> {
    let file = path(ps).ok_or(io::ErrorKind::NotFound)?;
    if let Some((fg, bg)) = colors {
        if fg >= 16 || bg >= 16 || fg == bg {
            return Err(io::Error::other("Для текста и фона нужны разные цвета"));
        }
        std::fs::create_dir_all(file.parent().unwrap())?;
        std::fs::write(file, format!("{fg} {bg}"))
    } else if file.exists() {
        std::fs::remove_file(file)
    } else {
        Ok(())
    }
}
