use crate::transfer::Transfer;
use clipboard_win::{formats, options::NoClear, raw, Clipboard};
use std::{io, os::windows::ffi::OsStrExt, path::Path};

#[link(name = "shell32")]
extern "system" {
    fn SHObjectProperties(hwnd: isize, kind: u32, object: *const u16, page: *const u16) -> i32;
    fn SHGetSettings(flags: *mut u32, mask: u32);
}
pub fn properties(path: &Path) -> io::Result<()> {
    let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    // SHOP_FILEPATH. Keep the UTF-16 buffer alive for the entire call.
    if unsafe { SHObjectProperties(0, 2, wide.as_ptr(), std::ptr::null()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
pub fn flags() -> u32 {
    let mut state = 0;
    // SSF_SHOWALLOBJECTS | SSF_SHOWEXTENSIONS | SSF_DOUBLECLICKINWEBVIEW.
    unsafe { SHGetSettings(&mut state, 0x83) };
    state
}
pub fn options() -> io::Result<()> {
    std::process::Command::new("control.exe")
        .arg("folders")
        .spawn()
        .map(drop)
}
fn effect() -> io::Result<u32> {
    raw::register_format("Preferred DropEffect")
        .map(|f| f.get())
        .ok_or_else(io::Error::last_os_error)
}
pub fn has_files() -> bool {
    raw::is_format_avail(formats::CF_HDROP)
}
pub fn publish(data: &Transfer) -> io::Result<()> {
    let paths: Vec<&str> = data
        .paths
        .iter()
        .map(|p| p.to_str().ok_or(io::ErrorKind::InvalidData))
        .collect::<Result<_, _>>()?;
    let _clipboard = Clipboard::new_attempts(5).map_err(io::Error::other)?;
    raw::set_file_list(&paths).map_err(io::Error::other)?;
    let op: u32 = if data.cut { 2 } else { 1 };
    raw::set_without_clear(effect()?, &op.to_le_bytes()).map_err(io::Error::other)?;
    // egui-winit emits a paste event only if Unicode text is present.
    raw::set_string_with(&data.text(), NoClear).map_err(io::Error::other)
}
pub fn read() -> io::Result<Transfer> {
    let _clipboard = Clipboard::new_attempts(5).map_err(io::Error::other)?;
    let mut paths = Vec::new();
    raw::get_file_list_path(&mut paths).map_err(io::Error::other)?;
    let mut bytes = [0; 4];
    let cut = raw::get(effect()?, &mut bytes).is_ok() && u32::from_le_bytes(bytes) == 2;
    Ok(Transfer { paths, cut })
}
