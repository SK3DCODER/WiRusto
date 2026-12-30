use crate::fs_ops::Entry;
use eframe::egui::*;
use std::{io::Read, path::PathBuf};

enum Content {
    Picture(TextureHandle),
    Text(String),
    Unavailable,
}
pub struct Preview {
    key: (PathBuf, u64, u64),
    data: Content,
}
impl Preview {
    pub fn show(cache: &mut Option<Self>, e: &Entry, ui: &mut Ui, empty: &str) {
        if !cache
            .as_ref()
            .is_some_and(|p| p.key.0 == e.path && p.key.1 == e.modified && p.key.2 == e.size)
        {
            *cache = Some(Self {
                key: (e.path.clone(), e.modified, e.size),
                data: Self::load(e, ui.ctx()).unwrap_or(Content::Unavailable),
            });
        }
        match &cache.as_ref().unwrap().data {
            Content::Picture(t) => {
                ui.add(
                    Image::new(t)
                        .max_width(ui.available_width())
                        .max_height(ui.available_height())
                        .shrink_to_fit(),
                );
            }
            Content::Text(s) => {
                ScrollArea::vertical().id_salt(&e.path).show(ui, |ui| {
                    ui.add(Label::new(s).wrap());
                });
            }
            Content::Unavailable => {
                ui.weak(empty);
            }
        }
    }
    fn load(e: &Entry, ctx: &Context) -> Option<Content> {
        if e.is_dir || !e.path.symlink_metadata().ok()?.is_file() {
            return None;
        }
        if matches!(
            e.ext.as_str(),
            "JPG" | "JPEG" | "PNG" | "BMP" | "GIF" | "WEBP"
        ) {
            if e.size > 16 * 1024 * 1024 {
                return None;
            }
            let mut reader = image::ImageReader::open(&e.path).ok()?;
            let mut limits = image::Limits::default();
            limits.max_alloc = Some(48 * 1024 * 1024);
            limits.max_image_width = Some(6000);
            limits.max_image_height = Some(6000);
            reader.limits(limits);
            let img = reader.decode().ok()?.thumbnail(500, 720).to_rgba8();
            let pixels = ColorImage::from_rgba_unmultiplied(
                [img.width() as usize, img.height() as usize],
                &img,
            );
            return Some(Content::Picture(ctx.load_texture(
                "preview",
                pixels,
                TextureOptions::LINEAR,
            )));
        }
        let mut buf = Vec::new();
        std::fs::File::open(&e.path)
            .ok()?
            .take(16384)
            .read_to_end(&mut buf)
            .ok()?;
        if buf.contains(&0) {
            return None;
        }
        Some(Content::Text(String::from_utf8_lossy(&buf).into_owned()))
    }
}
