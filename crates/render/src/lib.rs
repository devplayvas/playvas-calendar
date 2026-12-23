//! Draws a layout with Direct2D on the CPU. No graphics device is created, which keeps memory use low.
#![cfg(windows)]
use playvas_calendar_core::layout::*;
use std::{cell::RefCell, collections::HashMap, path::Path};
use windows::Win32::Foundation::GENERIC_WRITE;
use windows::Win32::Graphics::{Direct2D::{Common::*, *}, DirectWrite::*, Dxgi::Common::*, Imaging::*};
use windows::Win32::System::Com::*;
use windows::core::*;
use windows_numerics::Vector2;

type Rgba = (u32, f32);
#[derive(Clone, Copy)]
pub struct Theme {
    pub name: &'static str,
    pub header: Rgba, pub cell: Rgba, pub other: Rgba, pub holiday: Rgba,
    pub ink: u32, pub sub: u32, pub red: u32, pub blue: u32, pub accent: u32, pub on_accent: u32, pub on_red: u32,
    pub radius: f32,
}
pub const THEMES: [Theme; 3] = [
    Theme { name: "glass", header: (0x101725, 0.88), cell: (0x101725, 0.86), other: (0x101725, 0.82), holiday: (0x2e0f1a, 0.86), ink: 0xf3f6fb, sub: 0xbcc6d6, red: 0xff8075, blue: 0x86b8ff, accent: 0x4fd1b5, on_accent: 0x06251f, on_red: 0x2b0508, radius: 4.0 },
    Theme { name: "hanji", header: (0xf8f2e5, 0.95), cell: (0xf8f2e5, 0.94), other: (0xeae0cc, 0.93), holiday: (0xf6dcd2, 0.96), ink: 0x2c2520, sub: 0x5a4d40, red: 0xad1f12, blue: 0x35618f, accent: 0x2f6b52, on_accent: 0xfff8ec, on_red: 0xfff8ec, radius: 0.0 },
    Theme { name: "ink", header: (0x0e1013, 1.0), cell: (0x0e1013, 1.0), other: (0x17191d, 1.0), holiday: (0x2a1110, 1.0), ink: 0xeceae4, sub: 0x9c9a92, red: 0xff5b47, blue: 0x6fa8dc, accent: 0xffd23f, on_accent: 0x15130a, on_red: 0x1c0503, radius: 0.0 },
];
pub const PALETTE: [u32; 7] = [0xc8412f, 0x9a5f12, 0x2f7d50, 0x127a69, 0x3270c0, 0x7d5bbf, 0x606c7a];

impl Theme {
    fn dark(&self) -> bool { luminance(self.cell.0) < 0.2 }
}
fn mix(a: u32, b: u32, t: f32) -> u32 {
    let f = |s: u32| { let (x, y) = (((a >> s) & 255) as f32, ((b >> s) & 255) as f32); ((x + (y - x) * t).round() as u32) << s };
    f(16) | f(8) | f(0)
}
fn lighten(rgb: u32, t: f32) -> u32 { mix(rgb, 0xffffff, t) }
fn luminance(rgb: u32) -> f32 {
    let f = |s: u32| { let v = ((rgb >> s) & 255) as f32 / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
    0.2126 * f(16) + 0.7152 * f(8) + 0.0722 * f(0)
}
/// Contrast of text on a panel over the desktop colour `back` (4.5 or more reads well at small sizes).
pub fn contrast(ink: u32, panel: (u32, f32), back: u32) -> f32 {
    let (a, b) = (luminance(ink), luminance(mix(back, panel.0, panel.1)));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Opacity of days outside the month.
const FADED: f32 = 0.78;
/// Every contrast of a theme: (name, value, minimum). 3.0 for days outside the month, 4.5 for the rest.
pub fn contrasts(t: &Theme, back: u32) -> Vec<(&'static str, f32, f32)> {
    let faded = |ink: u32, panel: Rgba| { let p = mix(back, panel.0, panel.1); contrast(mix(p, ink, FADED), (p, 1.0), 0) };
    let bar = PALETTE.iter().map(|b| contrast(0xffffff, (*b, 1.0), 0)).fold(f32::MAX, f32::min);
    vec![
        ("text", contrast(t.ink, t.cell, back), 4.5), ("secondary", contrast(t.sub, t.cell, back), 4.5), ("accent", contrast(t.accent, t.cell, back), 4.5),
        ("red", contrast(t.red, t.cell, back), 4.5), ("blue", contrast(t.blue, t.cell, back), 4.5), ("holiday", contrast(t.red, t.holiday, back), 4.5), ("holiday secondary", contrast(t.sub, t.holiday, back), 4.5),
        ("today", contrast(t.on_accent, (t.accent, 1.0), 0), 4.5), ("today on a red day", contrast(t.on_red, (t.red, 1.0), 0), 4.5), ("bar", bar, 4.5),
        ("outside text", faded(t.ink, t.other), 3.0), ("outside secondary", faded(t.sub, t.other), 3.0), ("outside red", faded(t.red, t.other), 3.0), ("outside holiday", faded(t.red, t.holiday), 3.0),
    ]
}

fn color(rgb: u32, a: f32) -> D2D1_COLOR_F {
    let f = |s: u32| ((rgb >> s) & 255) as f32 / 255.0;
    D2D1_COLOR_F { r: f(16), g: f(8), b: f(0), a }
}

pub const FONT_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/Pretendard-Regular.otf");
pub const FONT_SEMIBOLD: &[u8] = include_bytes!("../../../assets/fonts/Pretendard-SemiBold.otf");
pub const FONT_BOLD: &[u8] = include_bytes!("../../../assets/fonts/Pretendard-Bold.otf");

pub struct Fonts {
    dw: IDWriteFactory5,
    own: Option<IDWriteFontCollection1>,
    /// The collection reads the font data through it.
    loader: IDWriteInMemoryFontFileLoader,
    symbols: HSTRING,
    formats: RefCell<HashMap<(u32, Weight), IDWriteTextFormat>>,
    widths: RefCell<HashMap<(String, u32, Weight), f32>>,
}
impl Fonts {
    /// Loads the bundled Pretendard, or falls back to Malgun Gothic.
    pub fn new() -> Result<Fonts> { unsafe {
        let dw: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let loader = dw.CreateInMemoryFontFileLoader()?;
        dw.RegisterFontFileLoader(&loader)?;
        let load = || -> Result<IDWriteFontCollection1> {
            let set = dw.CreateFontSetBuilder()?;
            for data in [FONT_REGULAR, FONT_SEMIBOLD, FONT_BOLD] {
                // With an owner given the data is used in place instead of being copied.
                let file = loader.CreateInMemoryFontFileReference(&dw, data.as_ptr().cast(), data.len() as u32, &dw)?;
                set.AddFontFile(&file)?;
            }
            dw.CreateFontCollectionFromFontSet(&set.CreateFontSet()?)
        };
        let own = load().inspect_err(|e| eprintln!("bundled font not loaded: {e}")).ok();
        let mut system = None;
        dw.GetSystemFontCollection(false, &mut system, false)?;
        let has = |name: &str| { let (mut i, mut found) = (0, BOOL(0)); system.as_ref().is_some_and(|s| s.FindFamilyName(&HSTRING::from(name), &mut i, &mut found).is_ok()) && found.as_bool() };
        let symbols = HSTRING::from(if has("Segoe Fluent Icons") { "Segoe Fluent Icons" } else { "Segoe MDL2 Assets" });
        Ok(Fonts { dw, own, loader, symbols, formats: Default::default(), widths: Default::default() })
    } }
    /// Font family with the symbols of this Windows version.
    pub fn symbols(&self) -> String { self.symbols.to_string() }
    pub fn bundled(&self) -> bool { self.own.is_some() }
    fn format(&self, px: f32, weight: Weight) -> Result<IDWriteTextFormat> { unsafe {
        if let Some(f) = self.formats.borrow().get(&(px.to_bits(), weight)) { return Ok(f.clone()) }
        let w = match weight { Weight::Regular => DWRITE_FONT_WEIGHT_NORMAL, Weight::SemiBold => DWRITE_FONT_WEIGHT_SEMI_BOLD, Weight::Bold => DWRITE_FONT_WEIGHT_BOLD };
        let make = |family: PCWSTR, own: Option<&IDWriteFontCollection>| self.dw.CreateTextFormat(family, own, w, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, px, w!("ko-kr"));
        let f = match &self.own { Some(c) => make(w!("Pretendard"), Some(&c.cast()?))?, None => make(w!("Malgun Gothic"), None)? };
        f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        self.formats.borrow_mut().insert((px.to_bits(), weight), f.clone());
        Ok(f)
    } }
    fn shape(&self, text: &str, px: f32, weight: Weight) -> Result<IDWriteTextLayout> { unsafe {
        let wide: Vec<u16> = text.encode_utf16().collect();
        self.dw.CreateTextLayout(&wide, &self.format(px, weight)?, 100_000.0, 1000.0)
    } }
}
impl Drop for Fonts {
    fn drop(&mut self) {
        self.formats.borrow_mut().clear();
        self.own = None;
        unsafe { let _ = self.dw.UnregisterFontFileLoader(&self.loader); }
    }
}
impl Measure for Fonts {
    fn width(&self, text: &str, px: f32, weight: Weight) -> f32 {
        let key = (text.to_string(), px.to_bits(), weight);
        if let Some(w) = self.widths.borrow().get(&key) { return *w }
        let w = self.shape(text, px, weight).and_then(|l| unsafe { let mut m = DWRITE_TEXT_METRICS::default(); l.GetMetrics(&mut m)?; Ok(m.widthIncludingTrailingWhitespace) }).unwrap_or(f32::MAX);
        // Cleared now and then so that it does not grow while the window is resized.
        let mut cache = self.widths.borrow_mut();
        if cache.len() > 4000 { cache.clear() }
        cache.insert(key, w);
        w
    }
}

pub struct Canvas { d2d: ID2D1Factory, wic: IWICImagingFactory }
pub struct Picture { pub w: u32, pub h: u32, bitmap: IWICBitmap }
impl Picture {
    /// Premultiplied BGRA, top row first. `out` holds `w * h * 4` bytes.
    pub fn copy_to(&self, out: &mut [u8]) -> Result<()> { unsafe { self.bitmap.CopyPixels(std::ptr::null(), self.w * 4, out) } }
}

impl Canvas {
    pub fn new() -> Result<Canvas> { unsafe {
        Ok(Canvas { d2d: D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?, wic: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)? })
    } }

    fn target(&self, w: u32, h: u32) -> Result<(IWICBitmap, ID2D1RenderTarget)> { unsafe {
        let bitmap = self.wic.CreateBitmap(w, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0, dpiY: 96.0, ..Default::default()
        };
        let rt = self.d2d.CreateWicBitmapRenderTarget(&bitmap, &props)?;
        // ClearType does not work on a transparent window.
        rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        Ok((bitmap, rt))
    } }

    /// Calendar sheet with a day number, for the notification area.
    pub fn day_icon(&self, px: u32, day: Option<u32>, fonts: &Fonts) -> Result<Picture> { unsafe {
        let (bitmap, rt) = self.target(px, px)?;
        let s = px as f32;
        let brush = rt.CreateSolidColorBrush(&color(0xffffff, 1.0), None)?;
        let sheet = D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: 0.0, top: 0.0, right: s, bottom: s }, radiusX: s * 0.16, radiusY: s * 0.16 };
        rt.BeginDraw();
        rt.Clear(Some(&color(0, 0.0)));
        rt.FillRoundedRectangle(&sheet, &brush);
        let band = (s * 0.2).round();
        rt.PushAxisAlignedClip(&D2D_RECT_F { left: 0.0, top: 0.0, right: s, bottom: band }, D2D1_ANTIALIAS_MODE_ALIASED);
        brush.SetColor(&color(0xe0483a, 1.0));
        rt.FillRoundedRectangle(&sheet, &brush);
        rt.PopAxisAlignedClip();
        brush.SetColor(&color(0x1c2430, 1.0));
        if let Some(day) = day {
            let t = fonts.shape(&day.to_string(), (s * 0.72).round(), Weight::Bold)?;
            let mut m = DWRITE_TEXT_METRICS::default();
            t.GetMetrics(&mut m)?;
            rt.DrawTextLayout(Vector2 { X: (s - m.width) / 2.0, Y: band + (s - band - m.height) / 2.0 }, &t, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
        } else {
            // Two weeks of four days
            let (k, step) = (s * 0.12, s * 0.2);
            for i in 0..8 {
                let (x, y) = (s * 0.14 + (i % 4) as f32 * step, band + s * 0.2 + (i / 4) as f32 * step * 1.35);
                brush.SetColor(&color(if i == 5 { 0xe0483a } else { 0x1c2430 }, 1.0));
                rt.FillRectangle(&D2D_RECT_F { left: x, top: y, right: x + k, bottom: y + k }, &brush);
            }
        }
        rt.EndDraw(None, None)?;
        Ok(Picture { w: px, h: px, bitmap })
    } }

    pub fn draw(&self, l: &Layout, fonts: &Fonts, theme: &Theme, f: Frame) -> Result<Picture> {
        self.shapes(&l.shapes, fonts, theme, f.w.max((MIN_WIDTH * f.scale).round() as i32) as u32, f.h.max((MIN_HEIGHT * f.scale).round() as i32) as u32, f.scale)
    }
    pub fn shapes(&self, shapes: &[Shape], fonts: &Fonts, theme: &Theme, w: u32, h: u32, scale: f32) -> Result<Picture> { unsafe {
        let (bitmap, rt) = self.target(w, h)?;
        let brush = rt.CreateSolidColorBrush(&color(0, 1.0), None)?;
        let paint = |rgb: u32, a: f32| { brush.SetColor(&color(rgb, a)); &brush };
        let ink = |i: Ink| match i {
            Ink::Normal => theme.ink, Ink::Sub => theme.sub, Ink::Red => theme.red, Ink::Blue => theme.blue,
            Ink::Accent => theme.accent, Ink::OnAccent => theme.on_accent, Ink::OnRed => theme.on_red, Ink::White => 0xffffff, Ink::Palette(k) | Ink::Duty(k) => PALETTE[k as usize % PALETTE.len()], Ink::Rgb(c) => c,
        };
        let rect = |r: &Rect| D2D_RECT_F { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() };
        let round = |r: &Rect, radius: f32| D2D1_ROUNDED_RECT { rect: rect(r), radiusX: radius, radiusY: radius };
        let dim = |faded: bool| if faded { FADED } else { 1.0 };
        let fill = |r: &Rect, radius: f32, b: &ID2D1SolidColorBrush| {
            if radius > 0.0 { rt.FillRoundedRectangle(&round(r, radius), b) } else { rt.FillRectangle(&rect(r), b) }
        };
        rt.BeginDraw();
        rt.Clear(Some(&color(0, 0.0)));
        for shape in shapes {
            match shape {
                Shape::Panel { rect, tone } => {
                    let (rgb, a) = match tone { Tone::Header => theme.header, Tone::Cell => theme.cell, Tone::OtherMonth => theme.other, Tone::Holiday => theme.holiday };
                    fill(rect, theme.radius * scale, paint(rgb, a));
                }
                Shape::Fill { rect, ink: i, radius, faded } => {
                    // Small marks are lightened on dark themes. Bars carry white text and keep their colour.
                    let small = (matches!(i, Ink::Palette(_)) && rect.w <= rect.h * 1.5) || (matches!(i, Ink::Duty(_)) && rect.h <= 4.0 * scale);
                    let rgb = if small && theme.dark() { lighten(ink(*i), 0.38) } else { ink(*i) };
                    fill(rect, *radius, paint(rgb, dim(*faded)));
                }
                Shape::Text { rect, text, px, weight, ink: i, faded, strike } => {
                    let t = fonts.shape(text, *px, *weight)?;
                    if *strike { t.SetStrikethrough(true, DWRITE_TEXT_RANGE { startPosition: 0, length: text.encode_utf16().count() as u32 })? }
                    let mut m = DWRITE_TEXT_METRICS::default();
                    t.GetMetrics(&mut m)?;
                    let at = Vector2 { X: rect.x, Y: (rect.y + (rect.h - m.height) / 2.0).round() };
                    rt.DrawTextLayout(at, &t, paint(ink(*i), dim(*faded)), D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
                }
                Shape::Check { rect, done, faded, on_bar } => {
                    let line = (1.3 * scale).max(1.0);
                    let r = Rect { x: rect.x + line / 2.0, y: rect.y + line / 2.0, w: rect.w - line, h: rect.h - line };
                    let b = paint(if *on_bar { 0xffffff } else { theme.sub }, dim(*faded));
                    rt.DrawRoundedRectangle(&round(&r, 2.0 * scale), b, line, None);
                    if *done {
                        let p = |x: f32, y: f32| Vector2 { X: rect.x + rect.w * x, Y: rect.y + rect.h * y };
                        rt.DrawLine(p(0.25, 0.52), p(0.44, 0.70), b, line * 1.2, None);
                        rt.DrawLine(p(0.44, 0.70), p(0.76, 0.32), b, line * 1.2, None);
                    }
                }
                Shape::Outline { rect, ink: i, line, radius } => {
                    let line = *line;
                    let r = Rect { x: rect.x + line / 2.0, y: rect.y + line / 2.0, w: rect.w - line, h: rect.h - line };
                    rt.DrawRoundedRectangle(&round(&r, radius.unwrap_or(theme.radius * scale)), paint(ink(*i), 1.0), line, None);
                }
                Shape::Icon { rect: r, icon, ink: i } => {
                    let glyph = match icon { Icon::Prev => 0xE76B, Icon::Next => 0xE76C, Icon::Search => 0xE721, Icon::Sync => 0xE753, Icon::Lock => 0xE72E, Icon::Unlock => 0xE785, Icon::Settings => 0xE713, Icon::More => 0xE712, Icon::Close => 0xE8BBu16 };
                    let px = match icon { Icon::Prev | Icon::Next => r.h * 0.42, Icon::Close => r.h * 0.32, _ => r.h * 0.52 };
                    let t = fonts.dw.CreateTextFormat(&fonts.symbols, None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, px.round(), w!("ko-kr"))?;
                    t.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
                    t.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                    rt.DrawText(&[glyph], &t, &rect(r), paint(ink(*i), 0.88), D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
                }
            }
        }
        rt.EndDraw(None, None)?;
        Ok(Picture { w, h, bitmap })
    } }

    pub fn save(&self, p: &Picture, path: &Path) -> Result<()> { unsafe {
        let st = self.wic.CreateStream()?;
        st.InitializeFromFilename(&HSTRING::from(path.as_os_str()), GENERIC_WRITE.0)?;
        let e = self.wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        e.Initialize(&st, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        e.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.ok_or_else(Error::empty)?;
        frame.Initialize(None)?;
        frame.SetSize(p.w, p.h)?;
        let mut kind = GUID_WICPixelFormat32bppBGRA;
        frame.SetPixelFormat(&mut kind)?;
        frame.WriteSource(&p.bitmap, std::ptr::null())?;
        frame.Commit()?;
        e.Commit()
    } }
}

/// Called once before drawing.
pub fn init() -> Result<()> { unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok() } }
