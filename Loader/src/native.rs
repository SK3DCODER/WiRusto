use std::{
    ffi::OsString,
    io,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
};
use windows::{
    core::{Interface, HSTRING},
    Win32::{
        System::{Com::*, SystemInformation::*},
        UI::Shell::*,
    },
};
pub struct Apartment;
impl Apartment {
    pub fn init() -> io::Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED)
                .ok()
                .map_err(io::Error::other)?;
        }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
pub fn originals() -> io::Result<[PathBuf; 4]> {
    let mut b = [0; 32768];
    let mut folder = |win: bool| -> io::Result<PathBuf> {
        let n = unsafe {
            if win {
                GetWindowsDirectoryW(Some(&mut b))
            } else {
                GetSystemDirectoryW(Some(&mut b))
            }
        } as usize;
        if n == 0 || n >= b.len() {
            return Err(io::Error::last_os_error());
        }
        Ok(OsString::from_wide(&b[..n]).into())
    };
    let sys = folder(false)?;
    Ok([
        folder(true)?.join("explorer.exe"),
        sys.join("Taskmgr.exe"),
        sys.join("cmd.exe"),
        sys.join("WindowsPowerShell/v1.0/powershell.exe"),
    ])
}
pub fn link(path: &Path, target: &Path, args: &str) -> io::Result<()> {
    unsafe {
        let shell: IShellLinkW =
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(io::Error::other)?;
        shell
            .SetPath(&HSTRING::from(target.as_os_str()))
            .map_err(io::Error::other)?;
        if let Some(home) = dirs::home_dir() {
            shell
                .SetWorkingDirectory(&HSTRING::from(home.as_os_str()))
                .map_err(io::Error::other)?
        }
        shell
            .SetArguments(&HSTRING::from(args))
            .map_err(io::Error::other)?;
        let file: IPersistFile = shell.cast().map_err(io::Error::other)?;
        file.Save(&HSTRING::from(path.as_os_str()), true)
            .map_err(io::Error::other)
    }
}
pub fn points_to(path: &Path, target: &Path) -> bool {
    unsafe fn read(path: &Path) -> windows::core::Result<Option<PathBuf>> {
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let file: IPersistFile = shell.cast()?;
        file.Load(&HSTRING::from(path.as_os_str()), STGM_READ)?;
        let mut buf = [0; 32768];
        shell.GetArguments(&mut buf)?;
        if buf[0] != 0 {
            return Ok(None);
        }
        shell.GetPath(&mut buf, std::ptr::null_mut(), 0)?;
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Ok(Some(OsString::from_wide(&buf[..len]).into()))
    }
    unsafe { read(path) }
        .ok()
        .flatten()
        .is_some_and(|p| p.as_os_str().eq_ignore_ascii_case(target.as_os_str()))
}

pub fn refresh_folder(folder: &Path) {
    let path = HSTRING::from(folder.as_os_str());
    // Tell the Shell to refresh its view of newly created shortcuts without restarting it.
    unsafe {
        SHChangeNotify(
            SHCNE_UPDATEDIR,
            SHCNF_PATHW,
            Some(path.as_ptr().cast()),
            None,
        )
    }
}

pub fn refresh_link(link: &Path) {
    let path = HSTRING::from(link.as_os_str());
    unsafe {
        SHChangeNotify(
            SHCNE_UPDATEITEM,
            SHCNF_PATHW,
            Some(path.as_ptr().cast()),
            None,
        )
    }
}
