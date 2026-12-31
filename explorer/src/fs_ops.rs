use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::UNIX_EPOCH;

#[cfg(target_os = "windows")]
use std::os::windows::fs::MetadataExt;

#[derive(Clone)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub is_hidden: bool,
    pub size: u64,
    pub modified: u64,
    pub ext: String,
}

#[derive(Clone)]
pub struct Drive {
    pub letter: String,
    pub root: PathBuf,
    pub total: u64,
    pub free: u64,
}

#[cfg(target_os = "windows")]
extern "system" {
    fn GetLogicalDrives() -> u32;
    fn GetDiskFreeSpaceExW(
        lpDirectoryName: *const u16,
        lpFreeBytesAvailableToCaller: *mut u64,
        lpTotalNumberOfBytes: *mut u64,
        lpTotalNumberOfFreeBytes: *mut u64,
    ) -> i32;
}

pub fn list_drives() -> Vec<Drive> {
    #[cfg(not(windows))]
    return vec![Drive {
        letter: "/".into(),
        root: "/".into(),
        free: 0,
        total: 0,
    }];
    #[cfg(windows)]
    let mut out = Vec::new();
    #[cfg(target_os = "windows")]
    unsafe {
        let mask = GetLogicalDrives();
        for i in 0..26u8 {
            if mask & (1 << i) == 0 {
                continue;
            }
            let ch = (b'A' + i) as char;
            let root_str = format!("{ch}:\\");
            let wide: Vec<u16> = root_str.encode_utf16().chain(std::iter::once(0)).collect();
            let mut avail = 0u64;
            let mut total = 0u64;
            let mut free = 0u64;
            let ok = GetDiskFreeSpaceExW(wide.as_ptr(), &mut avail, &mut total, &mut free);
            if ok == 0 {
                total = 0;
                free = 0;
            }
            out.push(Drive {
                letter: format!("{ch}:"),
                root: PathBuf::from(root_str),
                total,
                free,
            });
        }
    }
    #[cfg(windows)]
    out
}

pub fn read_dir(path: &Path, show_hidden: bool, filter: &str) -> std::io::Result<Vec<Entry>> {
    let rd = fs::read_dir(path)?;
    let q = filter.trim().to_lowercase();
    let mut out = Vec::new();
    for item in rd {
        if let Some(row) = entry(item?, show_hidden, &q) {
            out.push(row)
        }
    }
    Ok(out)
}
pub fn entry(item: fs::DirEntry, show_hidden: bool, q: &str) -> Option<Entry> {
    let p = item.path();
    let name = item.file_name().to_string_lossy().to_string();
    if !q.is_empty() && !name.to_lowercase().contains(q) {
        return None;
    }
    let meta = item.metadata().ok()?;
    #[cfg(target_os = "windows")]
    let is_hidden = (meta.file_attributes() & 0x2) != 0;
    #[cfg(not(target_os = "windows"))]
    let is_hidden = name.starts_with('.');
    if !show_hidden && is_hidden {
        return None;
    }
    let is_dir = meta.is_dir();
    let size = if is_dir { 0 } else { meta.len() };
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let ext = if is_dir {
        String::new()
    } else {
        p.extension()
            .map(|e| e.to_string_lossy().to_uppercase())
            .unwrap_or_default()
    };
    Some(Entry {
        name,
        path: p,
        is_dir,
        is_hidden,
        size,
        modified,
        ext,
    })
}

pub fn fmt_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} Б")
    } else if bytes < 1024 * 1024 {
        format!("{:.0} КБ", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} МБ", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.1} ГБ", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

pub fn fmt_date(secs: u64) -> String {
    if secs == 0 {
        return String::new();
    }
    chrono::DateTime::from_timestamp(secs as i64, 0)
        .map(|t| {
            t.with_timezone(&chrono::Local)
                .format("%d.%m.%Y %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}

pub fn user_folder(sub: &str) -> Option<PathBuf> {
    match sub {
        "Desktop" => dirs::desktop_dir(),
        "Documents" => dirs::document_dir(),
        "Music" => dirs::audio_dir(),
        "Videos" => dirs::video_dir(),
        "Downloads" => dirs::download_dir(),
        "Pictures" => dirs::picture_dir(),
        _ => None,
    }
    .filter(|p| p.is_dir())
}

pub fn open_path(p: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "shell32")]
        extern "system" {
            fn ShellExecuteW(
                hwnd: isize,
                verb: *const u16,
                file: *const u16,
                args: *const u16,
                dir: *const u16,
                show: i32,
            ) -> isize;
        }
        let wide: Vec<_> = p.as_os_str().encode_wide().chain([0]).collect();
        let null = std::ptr::null();
        let code = unsafe { ShellExecuteW(0, null, wide.as_ptr(), null, null, 1) };
        if code <= 32 {
            return Err(std::io::Error::other(format!(
                "ShellExecuteW ({code}) — {}",
                p.display()
            )));
        }
    }
    #[cfg(not(windows))]
    Command::new("xdg-open").arg(p).spawn()?;
    Ok(())
}

pub fn open_terminal(dir: &Path, powershell: bool) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let bundled = std::env::current_exe()?.with_file_name(if powershell {
            "WiRusto PowerShell.exe"
        } else {
            "WiRusto CMD.exe"
        });
        if !bundled.is_file() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "WiRusto terminal",
            ));
        }
        Command::new(bundled)
            .current_dir(dir)
            .creation_flags(0x10)
            .spawn()?;
    }
    #[cfg(not(windows))]
    let _ = powershell;
    #[cfg(not(windows))]
    Command::new("x-terminal-emulator")
        .current_dir(dir)
        .spawn()?;
    Ok(())
}

pub fn rename(src: &Path, name: &str) -> std::io::Result<()> {
    if name.is_empty()
        || name.ends_with(['.', ' '])
        || name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        || name.chars().any(char::is_control)
    {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    let dst = src.with_file_name(name);
    if src == dst {
        return Ok(());
    }
    if dst.symlink_metadata().is_ok() {
        return Err(std::io::ErrorKind::AlreadyExists.into());
    }
    fs::rename(src, dst)
}

pub fn copy_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    if src.is_dir()
        && dst
            .parent()
            .ok_or(std::io::ErrorKind::InvalidInput)?
            .canonicalize()?
            .starts_with(src.canonicalize()?)
    {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    copy_item(src, dst)
}
fn copy_item(src: &Path, dst: &Path) -> std::io::Result<()> {
    let meta = src.symlink_metadata()?;
    #[cfg(windows)]
    if meta.file_attributes() & 0x400 != 0 {
        return Err(std::io::ErrorKind::Unsupported.into());
    }
    if meta.is_dir() {
        fs::create_dir(dst)?;
        for item in fs::read_dir(src)? {
            let item = item?;
            copy_item(&item.path(), &dst.join(item.file_name()))?;
        }
    } else if meta.is_file() {
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStrExt;
            extern "system" {
                fn CopyFileW(src: *const u16, dst: *const u16, fail_if_exists: i32) -> i32;
            }
            let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
            let (from, to) = (wide(src), wide(dst));
            // Copy alternate data streams and attributes without overwriting an existing path.
            if unsafe { CopyFileW(from.as_ptr(), to.as_ptr(), 1) } == 0 {
                return Err(std::io::Error::last_os_error());
            }
        }
        #[cfg(not(windows))]
        {
            let mut input = fs::File::open(src)?;
            let mut output = fs::File::create_new(dst)?;
            std::io::copy(&mut input, &mut output)?;
            output.set_permissions(meta.permissions())?;
        }
    } else {
        return Err(std::io::ErrorKind::Unsupported.into());
    }
    Ok(())
}

pub fn remove_path(p: &Path, permanent: bool) -> std::io::Result<()> {
    if p.file_name().is_none() {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    #[cfg(windows)]
    if !permanent {
        return trash::delete(p).map_err(std::io::Error::other);
    }
    #[cfg(not(windows))]
    let _ = permanent;
    if p.symlink_metadata()?.is_dir() {
        fs::remove_dir_all(p)
    } else {
        fs::remove_file(p)
    }
}

pub fn unique_name(dir: &Path, name: &str) -> PathBuf {
    let mut candidate = dir.join(name);
    if candidate.symlink_metadata().is_err() {
        return candidate;
    }
    let stem = Path::new(name)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| name.to_string());
    let ext = Path::new(name)
        .extension()
        .map(|s| format!(".{}", s.to_string_lossy()))
        .unwrap_or_default();
    for i in 2.. {
        candidate = dir.join(format!("{stem} ({i}){ext}"));
        if candidate.symlink_metadata().is_err() {
            return candidate;
        }
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn with_folder(name: &str, test: impl FnOnce(&Path)) {
        let dir = std::env::temp_dir().join(format!("wirusto-{name}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        test(&dir);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn copy_rejects_descendant_before_creating_anything() {
        with_folder("recursive", |dir| {
            let child = dir.join("child");
            fs::create_dir(&child).unwrap();
            let dst = child.join("copy");
            assert!(copy_recursive(dir, &dst).is_err());
            assert!(!dst.exists());
        });
    }
    #[test]
    fn copy_preserves_existing_data() {
        with_folder("copy", |dir| {
            let src = dir.join("notes.txt");
            let dst = dir.join("notes (2).txt");
            fs::write(&src, b"first").unwrap();
            fs::write(&dst, b"second").unwrap();
            assert!(copy_recursive(&src, &dst).is_err());
            assert_eq!(fs::read(dst).unwrap(), b"second");
            let target = unique_name(dir, "notes.txt");
            assert_eq!(target, dir.join("notes (3).txt"));
            copy_recursive(&src, &target).unwrap();
            assert_eq!(fs::read(target).unwrap(), b"first");
        });
    }
    #[test]
    fn rename_stays_in_folder_and_prevents_overwrite() {
        with_folder("rename", |dir| {
            let src = dir.join("a");
            fs::write(&src, b"hello").unwrap();
            fs::write(dir.join("b"), b"world").unwrap();
            for invalid in ["b", "..", "../x", "a/b", "C:\\x", "", "a.", "a:b"] {
                assert!(rename(&src, invalid).is_err());
            }
            rename(&src, "Файл.txt").unwrap();
            let rows = read_dir(dir, false, "ФАЙЛ").unwrap();
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].name, "Файл.txt");
        });
    }
    #[test]
    fn missing_folder_is_not_an_empty_listing() {
        with_folder("missing", |dir| {
            assert!(read_dir(dir, false, "").unwrap().is_empty());
            assert!(read_dir(&dir.join("missing"), false, "").is_err());
        });
    }
    #[test]
    fn refuse_non_item_paths() {
        assert!(remove_path(Path::new(""), true).is_err());
    }
    #[test]
    fn permanent_delete_removes_a_file() {
        with_folder("delete-file", |dir| {
            let file = dir.join("sample.txt");
            fs::write(&file, b"sample").unwrap();
            remove_path(&file, true).unwrap();
            assert!(!file.exists());
        });
    }
    #[test]
    fn permanent_delete_removes_a_directory_tree() {
        with_folder("delete-tree", |dir| {
            let target = dir.join("folder");
            fs::create_dir_all(target.join("nested")).unwrap();
            fs::write(target.join("nested/file.txt"), b"sample").unwrap();
            remove_path(&target, true).unwrap();
            assert!(!target.exists());
        });
    }
    #[cfg(unix)]
    #[test]
    fn copy_does_not_follow_links() {
        with_folder("link", |dir| {
            let link = dir.join("loop");
            std::os::unix::fs::symlink(dir, &link).unwrap();
            assert!(copy_recursive(&link, &dir.join("copy")).is_err());
        });
    }
}
