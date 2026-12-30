use std::collections::VecDeque;
use std::path::PathBuf;
use sysinfo::{Pid, System};

pub const HISTORY_LEN: usize = 60;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ProcGroup {
    App,
    Background,
    System,
}

#[derive(Clone)]
pub struct Proc {
    pub pid: Pid,
    pub name: String,
    pub exe: Option<PathBuf>,
    pub cpu: f32,
    pub mem: u64,
    pub disk_bps: u64,
    pub is_app: bool,
    pub group: ProcGroup,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SortCol {
    Name,
    Status,
    Cpu,
    Mem,
    Disk,
    Pid,
}

pub struct History {
    pub cpu: VecDeque<f32>,
    pub mem: VecDeque<f32>,
    pub disk: VecDeque<f32>,
}

impl History {
    pub fn new() -> Self {
        Self {
            cpu: VecDeque::from(vec![0.0; HISTORY_LEN]),
            mem: VecDeque::from(vec![0.0; HISTORY_LEN]),
            disk: VecDeque::from(vec![0.0; HISTORY_LEN]),
        }
    }

    pub fn push(&mut self, cpu: f32, mem: f32, disk: f32) {
        if self.cpu.len() >= HISTORY_LEN { self.cpu.pop_front(); }
        if self.mem.len() >= HISTORY_LEN { self.mem.pop_front(); }
        if self.disk.len() >= HISTORY_LEN { self.disk.pop_front(); }
        self.cpu.push_back(cpu.clamp(0.0, 100.0));
        self.mem.push_back(mem.clamp(0.0, 100.0));
        self.disk.push_back(disk.clamp(0.0, 100.0));
    }
}

fn proc_refresh_kind() -> sysinfo::ProcessRefreshKind {
    sysinfo::ProcessRefreshKind::new()
        .with_cpu()
        .with_memory()
        .with_disk_usage()
        .with_exe(sysinfo::UpdateKind::OnlyIfNotSet)
}

pub fn init_system() -> System {
    let mut sys = System::new_with_specifics(
        sysinfo::RefreshKind::new()
            .with_cpu(sysinfo::CpuRefreshKind::everything())
            .with_memory(sysinfo::MemoryRefreshKind::everything())
            .with_processes(proc_refresh_kind()),
    );
    sys.refresh_cpu_all();
    sys.refresh_processes_specifics(sysinfo::ProcessesToUpdate::All, true, proc_refresh_kind());
    std::thread::sleep(std::time::Duration::from_millis(220));
    sys.refresh_cpu_all();
    sys.refresh_memory();
    sys
}

pub fn read_processes(sys: &mut System, dt_secs: f32) -> Vec<Proc> {
    sys.refresh_processes_specifics(sysinfo::ProcessesToUpdate::All, true, proc_refresh_kind());
    let cores = sys.cpus().len().max(1) as f32;
    let dt = dt_secs.max(0.5);
    sys.processes()
        .values()
        .map(|p| {
            let name = p.name().to_string_lossy().to_string();
            let du = p.disk_usage();
            let raw_disk = du.read_bytes.saturating_add(du.written_bytes);
            let disk_bps = if raw_disk > 200 * 1024 * 1024 {
                0
            } else {
                (raw_disk as f32 / dt) as u64
            };
            let is_app = is_likely_app(&name);
            let group = if is_app {
                ProcGroup::App
            } else if is_system_proc(&name) {
                ProcGroup::System
            } else {
                ProcGroup::Background
            };
            Proc {
                pid: p.pid(),
                name,
                exe: p.exe().map(|e| e.to_path_buf()),
                cpu: (p.cpu_usage() / cores).clamp(0.0, 100.0),
                mem: p.memory(),
                disk_bps,
                is_app,
                group,
            }
        })
        .collect()
}

pub fn sort_processes(rows: &mut [Proc], col: SortCol, desc: bool) {
    rows.sort_by(|a, b| {
        let ord = match col {
            SortCol::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            SortCol::Status => std::cmp::Ordering::Equal,
            SortCol::Cpu => a.cpu.partial_cmp(&b.cpu).unwrap_or(std::cmp::Ordering::Equal),
            SortCol::Mem => a.mem.cmp(&b.mem),
            SortCol::Disk => a.disk_bps.cmp(&b.disk_bps),
            SortCol::Pid => a.pid.as_u32().cmp(&b.pid.as_u32()),
        };
        if desc { ord.reverse() } else { ord }
    });
}

#[derive(Clone)]
pub struct ServiceRow {
    pub name: String,
    pub display: String,
    pub state: String,
}

#[derive(Clone)]
pub struct StartupRow {
    pub name: String,
    pub command: String,
    pub scope: String,
    pub enabled: bool,
}

pub fn read_bios_time_secs() -> Option<f32> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("reg")
        .args(["query", r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Power", "/v", "FwPOSTTime"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        if line.contains("FwPOSTTime") {
            let hex = line.split_whitespace().last()?;
            let ms = u64::from_str_radix(hex.trim_start_matches("0x"), 16).ok()?;
            return Some(ms as f32 / 1000.0);
        }
    }
    None
}

pub fn read_cpu_pct(sys: &System, rows: &[Proc]) -> f32 {
    let g = sys.global_cpu_usage();
    if g > 0.01 { return g.clamp(0.0, 100.0); }
    let avg = if !sys.cpus().is_empty() {
        sys.cpus().iter().map(|c| c.cpu_usage()).sum::<f32>() / sys.cpus().len() as f32
    } else {
        0.0
    };
    if avg > 0.01 { return avg.clamp(0.0, 100.0); }
    rows.iter().map(|r| r.cpu).sum::<f32>().clamp(0.0, 100.0)
}

pub fn read_services() -> Vec<ServiceRow> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let Ok(out) = std::process::Command::new("sc")
        .args(["query", "type=", "service", "state=", "all"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else { return Vec::new() };
    let text = decode_cp866(&out.stdout);
    let mut rows = Vec::new();
    let mut name = String::new();
    let mut display = String::new();
    for line in text.lines() {
        let l = line.trim();
        if let Some(rest) = l.strip_prefix("SERVICE_NAME:") {
            name = rest.trim().to_owned();
            display.clear();
        } else if let Some(rest) = l.strip_prefix("DISPLAY_NAME:") {
            display = rest.trim().to_owned();
        } else if l.starts_with("STATE") && !name.is_empty() {
            let state = if l.contains("RUNNING") { "Выполняется" } else { "Остановлено" };
            rows.push(ServiceRow {
                name: name.clone(),
                display: if display.is_empty() { name.clone() } else { display.clone() },
                state: state.to_owned(),
            });
        }
    }
    rows.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    rows
}

pub fn read_startup() -> Vec<StartupRow> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut rows = Vec::new();
    for (scope, key) in [
        ("Текущий пользователь", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run"),
        ("Все пользователи", r"HKLM\Software\Microsoft\Windows\CurrentVersion\Run"),
    ] {
        let Ok(out) = std::process::Command::new("reg")
            .args(["query", key])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        else { continue };
        let text = decode_cp866(&out.stdout);
        for line in text.lines() {
            let l = line.trim();
            if l.is_empty() || l.starts_with("HKEY_") { continue; }
            if let Some(pos) = l.find("REG_") {
                let name = l[..pos].trim().to_owned();
                let rest = l[pos..].split_whitespace().skip(1).collect::<Vec<_>>().join(" ");
                if !name.is_empty() {
                    rows.push(StartupRow { name, command: rest, scope: scope.to_owned(), enabled: true });
                }
            }
        }
    }
    rows.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    rows
}

fn decode_cp866(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len());
    for &b in bytes {
        let ch = match b {
            0x00..=0x7F => b as char,
            0x80..=0xAF => char::from_u32(0x0410 + (b - 0x80) as u32).unwrap_or('?'),
            0xE0..=0xEF => char::from_u32(0x0440 + (b - 0xE0) as u32).unwrap_or('?'),
            0xF0 => 'Ё',
            0xF1 => 'ё',
            _ => ' ',
        };
        s.push(ch);
    }
    s
}

pub fn end_process(sys: &mut System, pid: Pid) -> bool {
    sys.process(pid).is_some_and(|p| p.kill())
}

pub fn fmt_mb(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb >= 1000.0 {
        let whole = mb as u64;
        let dec = ((mb - whole as f64) * 10.0).round() as u64 % 10;
        format!("{} {:03},{dec} МБ", whole / 1000, whole % 1000)
    } else {
        format!("{:.1} МБ", mb).replace('.', ",")
    }
}

pub fn fmt_kb(bytes: u64) -> String {
    let kb = bytes / 1024;
    if kb >= 1_000_000 {
        format!("{} {:03} {:03} К", kb / 1_000_000, (kb / 1_000) % 1_000, kb % 1_000)
    } else if kb >= 1_000 {
        format!("{} {:03} К", kb / 1_000, kb % 1_000)
    } else {
        format!("{kb} К")
    }
}

pub fn fmt_gb(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / (1024.0 * 1024.0 * 1024.0)).replace('.', ",")
}

pub fn fmt_disk(bps: u64) -> String {
    let mb = bps as f64 / (1024.0 * 1024.0);
    if mb < 0.05 { "0 МБ/с".to_owned() } else { format!("{:.1} МБ/с", mb).replace('.', ",") }
}

pub fn fmt_uptime(secs: u64) -> String {
    format!("{}:{:02}:{:02}:{:02}", secs / 86400, (secs % 86400) / 3600, (secs % 3600) / 60, secs % 60)
}

fn is_likely_app(name: &str) -> bool {
    let l = name.to_lowercase();
    const APPS: &[&str] = &[
        "explorer.exe", "chrome.exe", "msedge.exe", "firefox.exe", "telegram.exe",
        "discord.exe", "code.exe", "notepad.exe", "taskmgr.exe", "cmd.exe",
        "powershell.exe", "windowsterminal.exe", "steam.exe", "miro.exe",
        "spotify.exe", "vlc.exe", "obs64.exe", "paint", "calc",
    ];
    APPS.iter().any(|a| l == *a)
}

fn is_system_proc(name: &str) -> bool {
    let l = name.to_lowercase();
    const SYS: &[&str] = &[
        "system", "system idle process", "registry", "memory compression",
        "smss.exe", "csrss.exe", "wininit.exe", "winlogon.exe", "services.exe",
        "lsass.exe", "svchost.exe", "dwm.exe", "fontdrvhost.exe", "audiodg.exe",
        "spoolsv.exe", "conhost.exe", "sihost.exe", "taskhostw.exe",
        "searchindexer.exe", "securityhealthservice.exe", "msmpeng.exe",
    ];
    SYS.iter().any(|a| l == *a)
}
