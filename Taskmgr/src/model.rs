use std::{
    collections::{BTreeMap, VecDeque},
    path::PathBuf,
};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind, Users};
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Group {
    App,
    Background,
    System,
}
pub struct Proc {
    pub pid: Pid,
    pub start: u64,
    pub name: String,
    pub lower: String,
    pub exe: Option<PathBuf>,
    pub cpu: f32,
    pub mem: u64,
    pub disk: u64,
    pub user: String,
    pub status: String,
    pub group: Group,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    Name,
    Status,
    Cpu,
    Mem,
    Disk,
    Pid,
    User,
}
pub fn sort(rows: &mut [Proc], col: Sort, desc: bool) {
    rows.sort_unstable_by(|a, b| {
        let order = match col {
            Sort::Name => a.lower.cmp(&b.lower),
            Sort::Status => a.status.cmp(&b.status),
            Sort::Cpu => a.cpu.total_cmp(&b.cpu),
            Sort::Mem => a.mem.cmp(&b.mem),
            Sort::Disk => a.disk.cmp(&b.disk),
            Sort::Pid => a.pid.cmp(&b.pid),
            Sort::User => a.user.cmp(&b.user),
        };
        let primary = if desc { order.reverse() } else { order };
        primary.then(a.pid.cmp(&b.pid))
    })
}
pub fn read(sys: &mut System, users: &Users, dt: f32) -> Vec<Proc> {
    let refresh = ProcessRefreshKind::new()
        .with_cpu()
        .with_memory()
        .with_disk_usage()
        .with_exe(UpdateKind::OnlyIfNotSet)
        .with_user(UpdateKind::OnlyIfNotSet);
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, refresh);
    let cores = sys.cpus().len().max(1) as f32;
    #[cfg(windows)]
    let apps = crate::windows::applications();
    sys.processes()
        .values()
        .filter(|p| p.thread_kind().is_none() && p.pid().as_u32() != 0)
        .map(|p| {
            let name = p.name().to_string_lossy().into_owned();
            let lower = name.to_lowercase();
            let du = p.disk_usage();
            let disk = if dt > 0. {
                (du.read_bytes.saturating_add(du.written_bytes) as f64 / dt as f64) as u64
            } else {
                0
            };
            let user = p
                .user_id()
                .and_then(|id| users.get_user_by_id(id))
                .map(|u| u.name().to_owned())
                .unwrap_or_else(|| "—".into());
            #[cfg(windows)]
            let app = apps.contains(&p.pid().as_u32());
            #[cfg(not(windows))]
            let app = matches!(
                lower.as_str(),
                "explorer" | "taskmgr" | "chrome" | "firefox"
            );
            let group = if app {
                Group::App
            } else if is_system_proc(&lower) || p.pid().as_u32() <= 4 {
                Group::System
            } else {
                Group::Background
            };
            Proc {
                pid: p.pid(),
                start: p.start_time(),
                name,
                lower,
                exe: p.exe().map(|e| e.to_owned()),
                cpu: (p.cpu_usage() / cores).clamp(0., 100.),
                mem: p.memory(),
                disk,
                user,
                status: p.status().to_string(),
                group,
            }
        })
        .collect()
}
#[derive(Default)]
pub struct History {
    pub samples: [VecDeque<f32>; 4],
    pub usage: BTreeMap<String, (f64, u64)>,
}
impl History {
    pub fn push(&mut self, rows: &[Proc], dt: f32, cpu: f32, mem: f32, net: f32) {
        let mut disk = 0.;
        for row in rows {
            disk += row.disk as f32;
            if dt > 0. && (self.usage.len() < 2048 || self.usage.contains_key(&row.name)) {
                let record = self.usage.entry(row.name.clone()).or_default();
                record.0 += f64::from(row.cpu * dt / 100.);
                record.1 = record
                    .1
                    .saturating_add((row.disk as f64 * dt as f64) as u64);
            }
        }
        for (series, value) in self.samples.iter_mut().zip([cpu, mem, disk, net]) {
            if series.len() >= 60 {
                series.pop_front();
            }
            series.push_back(value);
        }
    }
}
pub struct Service {
    pub name: String,
    pub display: String,
    pub state: u32,
    pub pid: u32,
}
pub struct Startup {
    pub name: String,
    pub command: String,
    pub enabled: Option<bool>,
    pub machine: bool,
}
pub fn mem(n: u64) -> String {
    format!("{:.1}", n as f64 / 1048576.)
}
pub fn speed(n: f32) -> String {
    if n >= 1048576. {
        format!("{:.1} MB/s", n / 1048576.)
    } else {
        format!("{:.1} KB/s", n / 1024.)
    }
}
pub fn fmt_uptime(secs: u64) -> String {
    format!(
        "{}:{:02}:{:02}:{:02}",
        secs / 86400,
        (secs % 86400) / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

fn is_system_proc(name: &str) -> bool {
    let l = name;
    const SYS: &[&str] = &[
        "system",
        "system idle process",
        "registry",
        "memory compression",
        "smss.exe",
        "csrss.exe",
        "wininit.exe",
        "winlogon.exe",
        "services.exe",
        "lsass.exe",
        "svchost.exe",
        "dwm.exe",
        "fontdrvhost.exe",
        "audiodg.exe",
        "spoolsv.exe",
        "conhost.exe",
        "sihost.exe",
        "taskhostw.exe",
        "searchindexer.exe",
        "securityhealthservice.exe",
        "msmpeng.exe",
    ];
    SYS.contains(&l)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_samples() {
        let mut h = History::default();
        for i in 0..100 {
            h.push(&[], 1., i as f32, 20., 300.)
        }
        assert_eq!(h.samples[0].len(), 60);
        assert_eq!(h.samples[0][0], 40.);
        assert_eq!(h.samples[3][59], 300.);
    }
}

#[cfg(test)]
mod metrics_tests {
    use super::*;
    fn sample(pid: u32) -> Proc {
        Proc {
            pid: Pid::from_u32(pid),
            start: 1,
            name: "test".into(),
            lower: "test".into(),
            exe: None,
            cpu: 25.,
            mem: 2048,
            disk: 256 * 1024 * 1024,
            user: "user".into(),
            status: "Run".into(),
            group: Group::App,
        }
    }
    #[test]
    fn large_io_and_duplicate_names_are_counted() {
        let mut history = History::default();
        history.push(&[sample(4), sample(8)], 2., 50., 10., 400.);
        assert_eq!(history.samples[2].back(), Some(&536870912.));
        assert_eq!(history.usage["test"], (1., 1073741824));
    }
    #[test]
    fn equal_metrics_keep_pid_order() {
        let mut rows = [sample(99), sample(11), sample(37)];
        sort(&mut rows, Sort::Cpu, true);
        assert_eq!(rows.map(|p| p.pid.as_u32()), [11, 37, 99]);
    }
}

#[cfg(any(windows, test))]
pub fn busy_percent(previous: [u64; 3], current: [u64; 3]) -> Option<f32> {
    // Windows kernel time includes idle time. All three counters are cumulative.
    let [idle, kernel, user] = current;
    let total = kernel
        .checked_sub(previous[1])?
        .checked_add(user.checked_sub(previous[2])?)?;
    let busy = total.checked_sub(idle.checked_sub(previous[0])?)?;
    (total != 0).then_some(100. * busy as f32 / total as f32)
}
#[cfg(any(windows, test))]
pub fn approval(data: &[u8]) -> Option<bool> {
    if data.len() != 12 || data[1..4] != [0, 0, 0] {
        return None;
    }
    match data[0] {
        2 | 6 => Some(true),
        3 | 7 => Some(false),
        _ => None,
    }
}
#[cfg(any(windows, test))]
pub fn changed_approval(mut data: Vec<u8>, enable: bool, now: u64) -> Option<Vec<u8>> {
    approval(&data)?;
    data[0] = (data[0] & !1) | u8::from(!enable);
    data[4..].copy_from_slice(&if enable { 0 } else { now }.to_le_bytes());
    Some(data)
}
#[cfg(test)]
mod counters {
    use super::*;
    #[test]
    fn load_excludes_idle() {
        assert_eq!(busy_percent([1, 2, 3], [61, 82, 23]), Some(40.));
        assert_eq!(busy_percent([0; 3], [100, 100, 0]), Some(0.));
        assert_eq!(busy_percent([0; 3], [0, 80, 20]), Some(100.));
        assert_eq!(busy_percent([0; 3], [0; 3]), None);
        assert_eq!(busy_percent([5; 3], [0; 3]), None);
    }
    #[test]
    fn toggle_preserves_approval_family() {
        for code in [2, 6] {
            let mut original = vec![0; 12];
            original[0] = code;
            let off = changed_approval(original.clone(), false, 123).unwrap();
            assert_eq!(approval(&off), Some(false));
            assert_eq!(off[4], 123);
            assert_eq!(changed_approval(off, true, 456).unwrap(), original);
        }
        assert!(changed_approval(vec![99; 12], false, 1).is_none());
        assert_eq!(approval(&[2]), None);
    }
}
