use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::collections::HashMap;
#[cfg(windows)]
use std::ffi::OsStr;
#[cfg(windows)]
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

#[cfg(windows)]
#[repr(C)]
struct IconInfo {
    f_icon: i32,
    x_hotspot: u32,
    y_hotspot: u32,
    hbm_mask: isize,
    hbm_color: isize,
}

#[cfg(windows)]
#[repr(C)]
struct BitmapInfoHeader {
    bi_size: u32,
    bi_width: i32,
    bi_height: i32,
    bi_planes: u16,
    bi_bit_count: u16,
    bi_compression: u32,
    bi_size_image: u32,
    bi_x_pels_per_meter: i32,
    bi_y_pels_per_meter: i32,
    bi_clr_used: u32,
    bi_clr_important: u32,
}

#[cfg(windows)]
#[repr(C)]
struct BitmapInfo {
    header: BitmapInfoHeader,
    colors: [u32; 1],
}

#[cfg(windows)]
#[link(name = "shell32")]
extern "system" {
    fn ExtractIconExW(
        lpsz_file: *const u16,
        n_icon_index: i32,
        phicon_large: *mut isize,
        phicon_small: *mut isize,
        n_icons: u32,
    ) -> u32;
}

#[cfg(windows)]
#[link(name = "user32")]
extern "system" {
    fn GetIconInfo(hicon: isize, piconinfo: *mut IconInfo) -> i32;
    fn DestroyIcon(hicon: isize) -> i32;
    fn GetDC(hwnd: isize) -> isize;
    fn ReleaseDC(hwnd: isize, hdc: isize) -> i32;
}

#[cfg(windows)]
#[link(name = "gdi32")]
extern "system" {
    fn GetDIBits(
        hdc: isize,
        hbmp: isize,
        u_start_scan: u32,
        c_scan_lines: u32,
        lpv_bits: *mut u8,
        lpbi: *mut BitmapInfo,
        u_usage: u32,
    ) -> i32;
    fn DeleteObject(ho: isize) -> i32;
}

pub struct IconCache {
    map: HashMap<String, Option<TextureHandle>>,
}

impl IconCache {
    pub fn new() -> Self {
        Self {
            map: HashMap::new(),
        }
    }

    pub fn get(&mut self, ctx: &Context, exe_path: Option<&Path>) -> Option<&TextureHandle> {
        let path = exe_path?;
        let key = path.to_string_lossy().to_lowercase();
        if !self.map.contains_key(&key) {
            if self.map.len() >= 192 {
                self.map.clear();
            }
            let tex = extract_icon_rgba(path, 16).map(|rgba| {
                let img = ColorImage::from_rgba_unmultiplied([16, 16], &rgba);
                ctx.load_texture(format!("ico:{key}"), img, TextureOptions::NEAREST)
            });
            self.map.insert(key.clone(), tex);
        }
        self.map.get(&key).and_then(|o| o.as_ref())
    }
}

#[cfg(windows)]
fn extract_icon_rgba(path: &Path, size: usize) -> Option<Vec<u8>> {
    let wide: Vec<u16> = OsStr::new(path).encode_wide().chain(Some(0)).collect();
    let mut small: isize = 0;
    let count = unsafe { ExtractIconExW(wide.as_ptr(), 0, std::ptr::null_mut(), &mut small, 1) };
    if count == 0 || small == 0 {
        return None;
    }

    let mut info = IconInfo {
        f_icon: 0,
        x_hotspot: 0,
        y_hotspot: 0,
        hbm_mask: 0,
        hbm_color: 0,
    };
    let ok = unsafe { GetIconInfo(small, &mut info) };
    if ok == 0 || info.hbm_color == 0 {
        unsafe {
            if info.hbm_mask != 0 {
                DeleteObject(info.hbm_mask);
            }
            if info.hbm_color != 0 {
                DeleteObject(info.hbm_color);
            }
            DestroyIcon(small);
        }
        return None;
    }

    let mut bi = BitmapInfo {
        header: BitmapInfoHeader {
            bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
            bi_width: size as i32,
            bi_height: -(size as i32),
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: 0,
            bi_size_image: 0,
            bi_x_pels_per_meter: 0,
            bi_y_pels_per_meter: 0,
            bi_clr_used: 0,
            bi_clr_important: 0,
        },
        colors: [0],
    };

    let mut buf = vec![0u8; size * size * 4];
    let hdc = unsafe { GetDC(0) };
    let lines = unsafe {
        GetDIBits(
            hdc,
            info.hbm_color,
            0,
            size as u32,
            buf.as_mut_ptr(),
            &mut bi,
            0,
        )
    };
    unsafe {
        ReleaseDC(0, hdc);
        if info.hbm_mask != 0 {
            DeleteObject(info.hbm_mask);
        }
        DeleteObject(info.hbm_color);
        DestroyIcon(small);
    }

    if lines == 0 {
        return None;
    }

    let mut has_alpha = false;
    for px in buf.chunks_exact_mut(4) {
        px.swap(0, 2); // BGRA -> RGBA
        if px[3] != 0 {
            has_alpha = true;
        }
    }
    if !has_alpha {
        for px in buf.chunks_exact_mut(4) {
            if px[0] != 0 || px[1] != 0 || px[2] != 0 {
                px[3] = 255;
            }
        }
    }
    Some(buf)
}
#[cfg(not(windows))]
fn extract_icon_rgba(_: &Path, _: usize) -> Option<Vec<u8>> {
    None
}
