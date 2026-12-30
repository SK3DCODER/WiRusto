//! Windows Shell, Service Control Manager and read-only startup inventory.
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
        let approval = root
            .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run")
            .ok();
        for (name, _) in run.enum_values().flatten() {
            let Ok(command) = run.get_value::<String, _>(&name) else {
                continue;
            };
            let enabled = approval
                .as_ref()
                .and_then(|key| key.get_raw_value(&name).ok())
                .and_then(|v| match v.bytes.first() {
                    Some(2 | 6) => Some(true),
                    Some(3 | 7) => Some(false),
                    _ => None,
                });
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
    let file = wide(file);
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
