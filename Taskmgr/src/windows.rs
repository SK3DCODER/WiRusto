//! Windows Shell, Service Control Manager and startup controls.
#[path = "../../shared/launch.rs"]
mod launch;
use crate::model::{Service, Startup};
use std::{
    collections::HashSet,
    io,
    os::windows::ffi::OsStrExt,
    path::Path,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    System::Services::*,
    UI::{Shell::*, WindowsAndMessaging::*},
};
use winreg::{enums::*, RegKey};

pub fn applications() -> HashSet<u32> {
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> i32 {
        if IsWindowVisible(hwnd) != 0
            && GetWindow(hwnd, GW_OWNER).is_null()
            && GetWindowTextLengthW(hwnd) > 0
        {
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            (*(data as *mut HashSet<u32>)).insert(pid);
        }
        1
    }
    let mut ids = HashSet::new();
    // EnumWindows invokes the callback synchronously on this thread.
    unsafe {
        EnumWindows(Some(visit), &mut ids as *mut _ as isize);
    }
    ids
}
struct Handle(SC_HANDLE);
impl Handle {
    fn new(raw: SC_HANDLE) -> io::Result<Self> {
        if raw.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(raw))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseServiceHandle(self.0);
        }
    }
}
unsafe fn string(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut n = 0;
    while *p.add(n) != 0 {
        n += 1;
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
}
pub fn services() -> io::Result<Vec<Service>> {
    unsafe {
        let scm = Handle::new(OpenSCManagerW(null(), null(), SC_MANAGER_ENUMERATE_SERVICE))?;
        // DWORD-aligned service records and strings share the buffer. Copy strings
        // before the next page invalidates the pointers returned by the SCM.
        let mut buf = vec![0usize; 262144 / size_of::<usize>()];
        let mut resume = 0;
        let mut rows = vec![];
        loop {
            let (mut needed, mut count) = (0, 0);
            let ok = EnumServicesStatusExW(
                scm.0,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_STATE_ALL,
                buf.as_mut_ptr().cast(),
                262144,
                &mut needed,
                &mut count,
                &mut resume,
                null(),
            );
            if ok == 0 {
                let err = io::Error::last_os_error();
                if err.raw_os_error() != Some(ERROR_MORE_DATA as i32) || count == 0 {
                    return Err(err);
                }
            }
            for item in std::slice::from_raw_parts(
                buf.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>(),
                count as usize,
            ) {
                rows.push(Service {
                    name: string(item.lpServiceName),
                    display: string(item.lpDisplayName),
                    state: item.ServiceStatusProcess.dwCurrentState,
                    pid: item.ServiceStatusProcess.dwProcessId,
                });
            }
            if ok != 0 {
                break;
            }
        }
        rows.sort_by_cached_key(|s| s.name.to_lowercase());
        Ok(rows)
    }
}
pub fn service_action(name: &str, start: bool) -> io::Result<()> {
    let name: Vec<_> = name.encode_utf16().chain([0]).collect();
    unsafe {
        let manager = Handle::new(OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT))?;
        let h = Handle::new(OpenServiceW(
            manager.0,
            name.as_ptr(),
            if start { SERVICE_START } else { SERVICE_STOP },
        ))?;
        let result = if start {
            StartServiceW(h.0, 0, null())
        } else {
            ControlService(h.0, SERVICE_CONTROL_STOP, &mut std::mem::zeroed())
        };
        if result == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}
pub fn startup() -> Vec<Startup> {
    let mut rows = vec![];
    for (machine, hive) in [(false, HKEY_CURRENT_USER), (true, HKEY_LOCAL_MACHINE)] {
        let root = RegKey::predef(hive);
        let Ok(run) = root.open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run") else {
            continue;
        };
        let approval = root.open_subkey(APPROVED);
        for (name, _) in run.enum_values().flatten() {
            let Ok(command) = run.get_value::<String, _>(&name) else {
                continue;
            };
            let enabled = match &approval {
                Ok(key) => approval_bytes(key, &name)
                    .ok()
                    .and_then(|b| crate::model::approval(&b)),
                Err(e) if e.kind() == io::ErrorKind::NotFound => Some(true),
                Err(_) => None,
            };
            rows.push(Startup {
                name,
                command,
                enabled,
                machine,
            });
        }
    }
    rows.sort_by_cached_key(|r| r.name.to_lowercase());
    rows
}
pub fn properties(path: &Path) -> io::Result<()> {
    let w: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    if unsafe { SHObjectProperties(null_mut(), 2, w.as_ptr(), null()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
pub fn run(value: &str) -> io::Result<()> {
    let value = value.trim();
    let (file, args) = if Path::new(value).exists() {
        (value, "")
    } else if let Some(quoted) = value.strip_prefix('"') {
        quoted.split_once('"').ok_or(io::ErrorKind::InvalidInput)?
    } else {
        value.split_once(' ').unwrap_or((value, ""))
    };
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let resolved = launch::resolve(file.as_ref());
    let file: Vec<u16> = resolved.as_os_str().encode_wide().chain([0]).collect();
    let args = wide(args.trim());
    let status = unsafe {
        ShellExecuteW(
            null_mut(),
            null(),
            file.as_ptr(),
            args.as_ptr(),
            null(),
            SW_SHOWNORMAL,
        )
    } as isize;
    if status <= 32 {
        return Err(io::Error::other(format!("ShellExecuteW ({status})")));
    }
    Ok(())
}

pub fn times() -> Option<[u64; 3]> {
    let mut values: [FILETIME; 3] = unsafe { std::mem::zeroed() };
    let [idle, kernel, user] = &mut values;
    if unsafe { windows_sys::Win32::System::Threading::GetSystemTimes(idle, kernel, user) } == 0 {
        return None;
    }
    Some(values.map(|v| (u64::from(v.dwHighDateTime) << 32) | u64::from(v.dwLowDateTime)))
}

pub fn reveal(path: &Path) -> io::Result<()> {
    use std::{
        ffi::OsString,
        os::windows::{ffi::OsStringExt, process::CommandExt},
        path::PathBuf,
        process::Command,
    };
    let mut buf = [0u16; 32768];
    let n = unsafe {
        windows_sys::Win32::System::SystemInformation::GetWindowsDirectoryW(
            buf.as_mut_ptr(),
            buf.len() as u32,
        )
    } as usize;
    if n == 0 || n >= buf.len() {
        return Err(io::Error::last_os_error());
    }
    let exe = PathBuf::from(OsString::from_wide(&buf[..n])).join("explorer.exe");
    let mut arg = OsString::from("/select,\"");
    arg.push(path);
    arg.push("\"");
    Command::new(exe).raw_arg(arg).spawn().map(drop)
}

const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
fn approval_bytes(key: &RegKey, name: &str) -> io::Result<Vec<u8>> {
    match key.get_raw_value(name) {
        Ok(value) if value.vtype == REG_BINARY => Ok(value.bytes),
        Ok(_) => Err(io::ErrorKind::InvalidData.into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            Ok(vec![2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
        }
        Err(e) => Err(e),
    }
}
pub fn set_startup(row: &Startup) -> io::Result<()> {
    let root = RegKey::predef(if row.machine {
        HKEY_LOCAL_MACHINE
    } else {
        HKEY_CURRENT_USER
    });
    let current: String = root.open_subkey(RUN)?.get_value(&row.name)?;
    if current != row.command || row.name.is_empty() {
        return Err(io::Error::other("Запись изменена. Нажмите F5."));
    }
    let (key, _) = root.create_subkey_with_flags(APPROVED, KEY_QUERY_VALUE | KEY_SET_VALUE)?;
    let bytes = approval_bytes(&key, &row.name)?;
    let enabled = crate::model::approval(&bytes).ok_or(io::ErrorKind::InvalidData)?;
    if Some(enabled) != row.enabled {
        return Err(io::Error::other("Состояние изменено. Нажмите F5."));
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos()
        / 100
        + 116444736000000000;
    let bytes = crate::model::changed_approval(bytes, !enabled, now as u64)
        .ok_or(io::ErrorKind::InvalidData)?;
    key.set_raw_value(
        &row.name,
        &winreg::RegValue {
            bytes,
            vtype: REG_BINARY,
        },
    )?;
    if crate::model::approval(&approval_bytes(&key, &row.name)?) != Some(!enabled) {
        return Err(io::Error::other("Не удалось изменить автозагрузку"));
    }
    Ok(())
}
