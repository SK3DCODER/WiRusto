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
    out
}

pub fn read_dir(path: &Path, show_hidden: bool, filter: &str) -> Vec<Entry> {
    let Ok(rd) = fs::read_dir(path) else {
        return Vec::new();
    };
    let q = filter.trim().to_lowercase();
    let mut out = Vec::new();
    for item in rd.flatten() {
        let p = item.path();
        let name = item.file_name().to_string_lossy().to_string();
        if !q.is_empty() && !name.to_lowercase().contains(&q) {
            continue;
        }
        let Ok(meta) = item.metadata() else { continue };
        #[cfg(target_os = "windows")]
        let is_hidden = (meta.file_attributes() & 0x2) != 0;
        #[cfg(not(target_os = "windows"))]
        let is_hidden = name.starts_with('.');
        if !show_hidden && is_hidden {
            continue;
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
        out.push(Entry {
            name,
            path: p,
            is_dir,
            is_hidden,
            size,
            modified,
            ext,
        });
    }
    out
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
    let days = (secs / 86400) as i64;
    let tod = secs % 86400;
    let h = tod / 3600;
    let m = (tod % 3600) / 60;
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if mo <= 2 { y + 1 } else { y };
    format!("{d:02}.{mo:02}.{y:04} {h:02}:{m:02}")
}

pub fn user_folder(sub: &str) -> Option<PathBuf> {
    let base = std::env::var_os("USERPROFILE")?;
    let p = PathBuf::from(base).join(sub);
    if p.exists() { Some(p) } else { None }
}

pub fn open_path(p: &Path) {
    let _ = Command::new("cmd")
        .args(["/C", "start", "", &p.to_string_lossy()])
        .spawn();
}

pub fn open_terminal(dir: &Path) {
    let _ = Command::new("powershell")
        .args(["-NoExit", "-Command", &format!("Set-Location '{}'", dir.display())])
        .spawn();
}

pub fn copy_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    if src.is_dir() {
        fs::create_dir_all(dst)?;
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            copy_recursive(&entry.path(), &dst.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        fs::copy(src, dst)?;
        Ok(())
    }
}

pub fn remove_path(p: &Path) -> std::io::Result<()> {
    if p.is_dir() {
        fs::remove_dir_all(p)
    } else {
        fs::remove_file(p)
    }
}

pub fn unique_name(dir: &Path, name: &str) -> PathBuf {
    let mut candidate = dir.join(name);
    if !candidate.exists() {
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
    for i in 2..1000 {
        candidate = dir.join(format!("{stem} ({i}){ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    candidate
}
