use windows::core::{w, Interface};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_U};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, ID2D1HwndRenderTarget, ID2D1RenderTarget,
    ID2D1SolidColorBrush, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_PROPERTIES,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING,
};

pub struct D2d {
    pub rt: ID2D1HwndRenderTarget,
    pub brush: ID2D1SolidColorBrush,
    pub fmt_12: IDWriteTextFormat,
    pub fmt_12_r: IDWriteTextFormat,
    pub fmt_12_c: IDWriteTextFormat,
    pub fmt_14: IDWriteTextFormat,
    pub fmt_16_r: IDWriteTextFormat,
    pub fmt_24: IDWriteTextFormat,
}

impl D2d {
    pub fn new(hwnd: HWND, w: u32, h: u32) -> windows::core::Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let rt_props = D2D1_RENDER_TARGET_PROPERTIES::default();
            let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd,
                pixelSize: D2D_SIZE_U { width: w.max(1), height: h.max(1) },
                ..Default::default()
            };
            let rt = factory.CreateHwndRenderTarget(&rt_props, &hwnd_props)?;
            let rt_base: ID2D1RenderTarget = rt.cast()?;
            let brush = rt_base.CreateSolidColorBrush(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 1.0 }, None)?;

            let make_fmt = |size: f32, align| -> windows::core::Result<IDWriteTextFormat> {
                let f = dwrite.CreateTextFormat(
                    w!("Segoe UI"),
                    None,
                    DWRITE_FONT_WEIGHT_NORMAL,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!("ru-ru"),
                )?;
                f.SetTextAlignment(align)?;
                f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                Ok(f)
            };

            Ok(Self {
                rt,
                brush,
                fmt_12: make_fmt(12.0, DWRITE_TEXT_ALIGNMENT_LEADING)?,
                fmt_12_r: make_fmt(12.0, DWRITE_TEXT_ALIGNMENT_TRAILING)?,
                fmt_12_c: make_fmt(12.0, DWRITE_TEXT_ALIGNMENT_CENTER)?,
                fmt_14: make_fmt(14.0, DWRITE_TEXT_ALIGNMENT_LEADING)?,
                fmt_16_r: make_fmt(16.0, DWRITE_TEXT_ALIGNMENT_TRAILING)?,
                fmt_24: make_fmt(24.0, DWRITE_TEXT_ALIGNMENT_LEADING)?,
            })
        }
    }

    pub fn resize(&self, w: u32, h: u32) {
        unsafe {
            let _ = self.rt.Resize(&D2D_SIZE_U { width: w.max(1), height: h.max(1) });
        }
    }

    pub fn begin(&self, bg: D2D1_COLOR_F) {
        unsafe {
            self.rt.BeginDraw();
            self.rt.Clear(Some(&bg));
        }
    }

    pub fn end(&self) {
        unsafe {
            let _ = self.rt.EndDraw(None, None);
        }
    }

    pub fn fill(&self, r: D2D_RECT_F, col: D2D1_COLOR_F) {
        unsafe {
            self.brush.SetColor(&col);
            self.rt.FillRectangle(&r, &self.brush);
        }
    }

    pub fn stroke(&self, r: D2D_RECT_F, col: D2D1_COLOR_F, w: f32) {
        unsafe {
            self.brush.SetColor(&col);
            self.rt.DrawRectangle(&r, &self.brush, w, None);
        }
    }

    pub fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, col: D2D1_COLOR_F, w: f32) {
        unsafe {
            self.brush.SetColor(&col);
            self.rt.DrawLine(D2D_POINT_2F { x: x1, y: y1 }, D2D_POINT_2F { x: x2, y: y2 }, &self.brush, w, None);
        }
    }

    pub fn text(&self, s: &str, r: D2D_RECT_F, fmt: &IDWriteTextFormat, col: D2D1_COLOR_F) {
        let u16s: Vec<u16> = s.encode_utf16().collect();
        unsafe {
            self.brush.SetColor(&col);
            self.rt.DrawText(&u16s, fmt, &r, &self.brush, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
        }
    }
}

pub const fn rect(l: f32, t: f32, r: f32, b: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: l, top: t, right: r, bottom: b }
}
