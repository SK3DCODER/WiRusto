use eframe::egui::{self, TextureHandle};
#[cfg(windows)]
use eframe::egui::{ColorImage, TextureOptions};
use std::collections::HashMap;
use std::path::Path;

#[cfg(target_os = "windows")]
#[repr(C)]
struct ShFileInfoW {
    h_icon: isize,
    i_icon: i32,
    dw_attributes: u32,
    sz_display_name: [u16; 260],
    sz_type_name: [u16; 80],
}

#[cfg(target_os = "windows")]
#[repr(C)]
struct IconInfo {
    f_icon: i32,
    x_hotspot: u32,
    y_hotspot: u32,
    hbm_mask: isize,
    hbm_color: isize,
}

#[cfg(target_os = "windows")]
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

#[cfg(target_os = "windows")]
#[link(name = "shell32")]
#[link(name = "user32")]
#[link(name = "gdi32")]
extern "system" {
    fn SHGetFileInfoW(
        psz_path: *const u16,
        dw_file_attributes: u32,
        psfi: *mut ShFileInfoW,
        cb_file_info: u32,
        u_flags: u32,
    ) -> usize;
    fn DestroyIcon(h_icon: isize) -> i32;
    fn GetIconInfo(h_icon: isize, piconinfo: *mut IconInfo) -> i32;
    fn GetDC(hwnd: isize) -> isize;
    fn ReleaseDC(hwnd: isize, hdc: isize) -> i32;
    fn GetDIBits(
        hdc: isize,
        hbmp: isize,
        u_start_scan: u32,
        c_scan_lines: u32,
        lpv_bits: *mut u8,
        lpbi: *mut BitmapInfoHeader,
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

    pub fn get(&mut self, ctx: &egui::Context, path: &Path, is_dir: bool) -> Option<TextureHandle> {
        let key = if is_dir {
            "__dir__".to_string()
        } else {
            let ext = path
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if ext == "exe" || ext == "lnk" || ext == "ico" {
                path.to_string_lossy().to_string()
            } else {
                format!("__ext__{ext}")
            }
        };
        if let Some(v) = self.map.get(&key) {
            return v.clone();
        }
        if self.map.len() >= 256 {
            self.map.clear();
        }
        let tex = extract(ctx, path, is_dir);
        self.map.insert(key, tex.clone());
        tex
    }
}

#[cfg(target_os = "windows")]
fn extract(ctx: &egui::Context, path: &Path, is_dir: bool) -> Option<TextureHandle> {
    const SHGFI_ICON: u32 = 0x100;
    const SHGFI_LARGEICON: u32 = 0;
    const SHGFI_USEFILEATTRIBUTES: u32 = 0x10;
    const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
    const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;

    let mut flags = SHGFI_ICON | SHGFI_LARGEICON;
    let attr = if is_dir {
        flags |= SHGFI_USEFILEATTRIBUTES;
        FILE_ATTRIBUTE_DIRECTORY
    } else {
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if ext != "exe" && ext != "lnk" && ext != "ico" {
            flags |= SHGFI_USEFILEATTRIBUTES;
        }
        FILE_ATTRIBUTE_NORMAL
    };
    let wide: Vec<u16> = path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let mut sfi = std::mem::zeroed::<ShFileInfoW>();
        let res = SHGetFileInfoW(
            wide.as_ptr(),
            attr,
            &mut sfi,
            std::mem::size_of::<ShFileInfoW>() as u32,
            flags,
        );
        if res == 0 || sfi.h_icon == 0 {
            return None;
        }
        let mut ii = std::mem::zeroed::<IconInfo>();
        if GetIconInfo(sfi.h_icon, &mut ii) == 0 {
            DestroyIcon(sfi.h_icon);
            return None;
        }
        let w = 32usize;
        let h = 32usize;
        let mut buf = vec![0u8; w * h * 4];
        let mut bmi = BitmapInfoHeader {
            bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
            bi_width: w as i32,
            bi_height: -(h as i32),
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: 0,
            bi_size_image: 0,
            bi_x_pels_per_meter: 0,
            bi_y_pels_per_meter: 0,
            bi_clr_used: 0,
            bi_clr_important: 0,
        };
        let hdc = GetDC(0);
        let ok = if ii.hbm_color != 0 {
            GetDIBits(
                hdc,
                ii.hbm_color,
                0,
                h as u32,
                buf.as_mut_ptr(),
                &mut bmi,
                0,
            ) != 0
        } else {
            false
        };
        ReleaseDC(0, hdc);
        if ii.hbm_color != 0 {
            DeleteObject(ii.hbm_color);
        }
        if ii.hbm_mask != 0 {
            DeleteObject(ii.hbm_mask);
        }
        DestroyIcon(sfi.h_icon);
        if !ok {
            return None;
        }
        for px in buf.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        let img = ColorImage::from_rgba_unmultiplied([w, h], &buf);
        Some(ctx.load_texture(
            format!("ic_{}", path.to_string_lossy()),
            img,
            TextureOptions::LINEAR,
        ))
    }
}

#[cfg(not(target_os = "windows"))]
fn extract(_ctx: &egui::Context, _path: &Path, _is_dir: bool) -> Option<TextureHandle> {
    None
}
