//! Draws a layout with Direct2D on the CPU. No graphics device is created, which keeps memory use low.
#![cfg(windows)]
use playvas_calendar_core::{layout::*, more::Sign, panel::PICTURE, style::Wash, theme::{FADED, MARKS, OWN, TEXT, Face, Family, PALETTE, SHADOW, SHOWN, THEMES, Theme}};
use std::{cell::RefCell, collections::{HashMap, HashSet}, path::Path};
use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
use windows::Win32::Graphics::{Direct2D::{Common::*, *}, DirectWrite::*, Dxgi::Common::*, Imaging::*};
use windows::Win32::System::Com::*;
use windows::core::*;
use windows_numerics::Vector2;

fn color(rgb: u32, a: f32) -> D2D1_COLOR_F {
    let f = |s: u32| ((rgb >> s) & 255) as f32 / 255.0;
    D2D1_COLOR_F { r: f(16), g: f(8), b: f(0), a }
}

pub const FONT_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/Pretendard-Regular.otf");
pub const FONT_SEMIBOLD: &[u8] = include_bytes!("../../../assets/fonts/Pretendard-SemiBold.otf");
pub const FONT_BOLD: &[u8] = include_bytes!("../../../assets/fonts/Pretendard-Bold.otf");

/// Digits and one syllable only, for the name of the month. `scripts/fonts.py` makes them.
const FONT_SERIF: &[u8] = include_bytes!("../../../assets/fonts/MonthSerif.otf");
const FONT_LIGHT: &[u8] = include_bytes!("../../../assets/fonts/MonthLight.otf");

#[derive(PartialEq, Eq, Hash)]
struct Measured { text: String, px: u32, weight: Weight, face: Option<Face> }
pub struct Fonts {
    dw: IDWriteFactory5,
    own: Option<IDWriteFontCollection>,
    system: Option<IDWriteFontCollection>,
    /// The collection reads the font data through it.
    loader: IDWriteInMemoryFontFileLoader,
    /// Digits of the same width, for times.
    even: IDWriteTypography,
    symbols: HSTRING,
    formats: RefCell<HashMap<(u32, Weight), IDWriteTextFormat>>,
    widths: RefCell<HashMap<Measured, f32>>,
    present: RefCell<HashMap<&'static str, bool>>,
}
impl Fonts {
    /// Loads the bundled Pretendard, or falls back to Malgun Gothic.
    pub fn new() -> Result<Fonts> { unsafe {
        let dw: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let loader = dw.CreateInMemoryFontFileLoader()?;
        dw.RegisterFontFileLoader(&loader)?;
        let load = || -> Result<IDWriteFontCollection> {
            let set = dw.CreateFontSetBuilder()?;
            for data in [FONT_REGULAR, FONT_SEMIBOLD, FONT_BOLD, FONT_SERIF, FONT_LIGHT] {
                // With an owner given the data is used in place instead of being copied.
                let file = loader.CreateInMemoryFontFileReference(&dw, data.as_ptr().cast(), data.len() as u32, &dw)?;
                set.AddFontFile(&file)?;
            }
            dw.CreateFontCollectionFromFontSet(&set.CreateFontSet()?)?.cast()
        };
        let own = load().inspect_err(|e| eprintln!("bundled font not loaded: {e}")).ok();
        let mut system = None;
        dw.GetSystemFontCollection(false, &mut system, false)?;
        let system = system.map(|s| s.cast()).transpose()?;
        let even = dw.CreateTypography()?;
        even.AddFontFeature(DWRITE_FONT_FEATURE { nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, parameter: 1 })?;
        let mut fonts = Fonts { dw, own, system, loader, even, symbols: HSTRING::new(), formats: Default::default(), widths: Default::default(), present: Default::default() };
        fonts.symbols = HSTRING::from(if fonts.has("Segoe Fluent Icons") { "Segoe Fluent Icons" } else { "Segoe MDL2 Assets" });
        Ok(fonts)
    } }
    /// Whether Windows has a font.
    fn has(&self, name: &'static str) -> bool {
        *self.present.borrow_mut().entry(name).or_insert_with(|| {
            let (mut i, mut found) = (0, BOOL(0));
            self.system.as_ref().is_some_and(|s| unsafe { s.FindFamilyName(&HSTRING::from(name), &mut i, &mut found).is_ok() }) && found.as_bool()
        })
    }
    pub fn bundled(&self) -> bool { self.own.is_some() }
    /// Measures with the faces of a theme.
    pub fn of<'a>(&'a self, theme: &'a Theme) -> Dressed<'a> { Dressed { fonts: self, theme } }
    fn format(&self, px: f32, weight: Weight) -> Result<IDWriteTextFormat> { unsafe {
        if let Some(f) = self.formats.borrow().get(&(px.to_bits(), weight)) { return Ok(f.clone()) }
        let w = match weight { Weight::Regular | Weight::Year => DWRITE_FONT_WEIGHT_NORMAL, Weight::SemiBold | Weight::Day => DWRITE_FONT_WEIGHT_SEMI_BOLD, Weight::Bold | Weight::Month => DWRITE_FONT_WEIGHT_BOLD };
        let make = |family: PCWSTR, own: Option<&IDWriteFontCollection>| self.dw.CreateTextFormat(family, own, w, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, px, w!("ko-kr"));
        let f = match &self.own { Some(c) => make(w!("Pretendard"), Some(c))?, None => make(w!("Malgun Gothic"), None)? };
        f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        self.formats.borrow_mut().insert((px.to_bits(), weight), f.clone());
        Ok(f)
    } }
    fn shape(&self, text: &str, px: f32, weight: Weight, theme: &Theme) -> Result<IDWriteTextLayout> { unsafe {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let layout = self.dw.CreateTextLayout(&wide, &self.format(px, weight)?, 100_000.0, 1000.0)?;
        let all = DWRITE_TEXT_RANGE { startPosition: 0, length: wide.len() as u32 };
        if text.as_bytes().first().is_some_and(u8::is_ascii_digit) && text.contains(':') { layout.SetTypography(&self.even, all)? }
        if let Some(face) = face(theme, weight) {
            // The fonts of Windows are only used for digits, and the syllable next to them stays in Pretendard
            let digits = DWRITE_TEXT_RANGE { startPosition: 0, length: text.bytes().take_while(u8::is_ascii_digit).count() as u32 };
            let (collection, name, range) = match face.family {
                Family::Pretendard => (None, "", all),
                Family::Serif => (self.own.as_ref(), "Playvas Month Serif", all),
                Family::Light => (self.own.as_ref(), "Playvas Month Light", all),
                Family::Windows(n) if self.has(n) => (self.system.as_ref(), n, digits),
                Family::Windows(_) => return Ok(layout),
            };
            if let Some(c) = collection { layout.SetFontCollection(c, range)?; layout.SetFontFamilyName(&HSTRING::from(name), range)? }
            layout.SetFontWeight(DWRITE_FONT_WEIGHT(face.weight as i32), range)?;
        }
        Ok(layout)
    } }
    fn measure(&self, text: &str, px: f32, weight: Weight, theme: &Theme) -> f32 {
        let key = Measured { text: text.to_string(), px: px.to_bits(), weight, face: face(theme, weight) };
        if let Some(w) = self.widths.borrow().get(&key) { return *w }
        let w = self.shape(text, px, weight, theme).and_then(|l| unsafe { let mut m = DWRITE_TEXT_METRICS::default(); l.GetMetrics(&mut m)?; Ok(m.widthIncludingTrailingWhitespace) }).unwrap_or(f32::MAX);
        // Cleared now and then so that they do not grow while the window is resized.
        let mut cache = self.widths.borrow_mut();
        if cache.len() > 4000 { cache.clear(); self.formats.borrow_mut().clear() }
        cache.insert(key, w);
        w
    }
}
/// The face of a theme for a text that has one.
fn face(theme: &Theme, weight: Weight) -> Option<Face> {
    match weight { Weight::Day => Some(theme.day), Weight::Month => Some(theme.month), Weight::Year => Some(theme.year), _ => None }
}
impl Drop for Fonts {
    fn drop(&mut self) {
        self.formats.borrow_mut().clear();
        self.own = None;
        unsafe { let _ = self.dw.UnregisterFontFileLoader(&self.loader); }
    }
}
impl Measure for Fonts {
    fn width(&self, text: &str, px: f32, weight: Weight) -> f32 { self.measure(text, px, weight, &THEMES[0]) }
}
pub struct Dressed<'a> { fonts: &'a Fonts, theme: &'a Theme }
impl Measure for Dressed<'_> {
    fn width(&self, text: &str, px: f32, weight: Weight) -> f32 { self.fonts.measure(text, px, weight, self.theme) }
}

/// Colours of the user as they can be seen in a theme.
#[derive(Default)]
struct Colors(HashMap<(u32, Option<Wash>, u32), u32>);
impl Colors {
    fn of(&mut self, theme: &Theme, color: u32, wash: Option<Wash>, least: f32) -> u32 { *self.0.entry((color, wash, least.to_bits())).or_insert_with(|| theme.seen(color, wash, least)) }
}

/// How much of the sticker of a past day is seen.
const FAINT: f32 = 0.45;
pub struct Canvas { d2d: ID2D1Factory, wic: IWICImagingFactory, /// Stickers by their text and height. Letters in colour take a long time to draw.
    stickers: RefCell<HashMap<(String, u32), Picture>> }
/// A picture made small.
pub struct Small { pub real: (f32, f32), w: u32, h: u32, colors: Vec<u32> }
impl Small {
    /// The colour at a place from 0 to 1.
    pub fn at(&self, (x, y): (f32, f32)) -> u32 {
        let to = |v: f32, n: u32| ((v * n as f32) as u32).min(n - 1);
        self.colors[(to(y, self.h) * self.w + to(x, self.w)) as usize]
    }
}
pub struct Picture { pub w: u32, pub h: u32, bitmap: IWICBitmap }
impl Picture {
    /// Premultiplied BGRA, top row first. `out` holds `w * h * 4` bytes.
    pub fn copy_to(&self, out: &mut [u8]) -> Result<()> { unsafe { self.bitmap.CopyPixels(std::ptr::null(), self.w * 4, out) } }
}

/// So many pictures of stickers are kept to be drawn again.
const STICKERS_KEPT: usize = 96;
impl Canvas {
    pub fn new() -> Result<Canvas> { unsafe {
        Ok(Canvas { d2d: D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?, wic: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?, stickers: Default::default() })
    } }

    fn target(&self, w: u32, h: u32) -> Result<(IWICBitmap, ID2D1RenderTarget)> { self.target_of(&self.d2d, w, h) }
    fn target_of(&self, d2d: &ID2D1Factory, w: u32, h: u32) -> Result<(IWICBitmap, ID2D1RenderTarget)> { unsafe {
        let bitmap = self.wic.CreateBitmap(w, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0, dpiY: 96.0, ..Default::default()
        };
        let rt = d2d.CreateWicBitmapRenderTarget(&bitmap, &props)?;
        // ClearType does not work on a transparent window.
        rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        Ok((bitmap, rt))
    } }

    /// Draws the stickers among the shapes that are not kept yet. All at once, with factories of their own: coloured glyphs leave several megabytes in the factories that drew them.
    fn keep_stickers(&self, shapes: &[Shape]) -> Result<()> { unsafe {
        let mut all = self.stickers.borrow_mut();
        let used: HashSet<(String, u32)> = shapes.iter().filter_map(|s| if let Shape::Sticker { rect, text, .. } = s { Some((text.clone(), rect.h.round() as u32)) } else { None }).filter(|k| k.1 > 0).collect();
        let new: Vec<_> = used.iter().filter(|k| !all.contains_key(*k)).cloned().collect();
        if new.is_empty() { return Ok(()) }
        if all.len() + new.len() > STICKERS_KEPT { all.retain(|k, _| used.contains(k)) }
        let (d2d, dw): (ID2D1Factory, IDWriteFactory) = (D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?, DWriteCreateFactory(DWRITE_FACTORY_TYPE_ISOLATED)?);
        for (text, h) in new {
            let t = dw.CreateTextFormat(w!("Segoe UI Emoji"), None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, h as f32 * 0.78, w!("ko-kr"))?;
            let wide: Vec<u16> = text.encode_utf16().collect();
            let l = dw.CreateTextLayout(&wide, &t, 1000.0, 1000.0)?;
            let mut m = DWRITE_TEXT_METRICS::default();
            l.GetMetrics(&mut m)?;
            // Some are wider than high
            let w = (m.width.ceil() as u32).clamp(h, h * 2);
            let (bitmap, rt) = self.target_of(&d2d, w, h)?;
            rt.BeginDraw();
            rt.Clear(Some(&color(0, 0.0)));
            let brush = rt.CreateSolidColorBrush(&color(0x808890, 1.0), None)?;
            rt.DrawTextLayout(Vector2 { X: (w as f32 - m.width) / 2.0, Y: (h as f32 - m.height) / 2.0 }, &l, &brush, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
            rt.EndDraw(None, None)?;
            all.insert((text, h), Picture { w, h, bitmap });
        }
        Ok(())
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
            let t = fonts.shape(&day.to_string(), (s * 0.72).round(), Weight::Bold, &THEMES[0])?;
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
        self.shapes(&l.shapes, &[], fonts, theme, f.w.max((MIN_WIDTH * f.scale).round() as i32) as u32, f.h.max((MIN_HEIGHT * f.scale).round() as i32) as u32, f.scale)
    }
    /// `pictures` = those that `Shape::Picture` stands for.
    #[allow(clippy::too_many_arguments)]
    pub fn shapes(&self, shapes: &[Shape], pictures: &[Picture], fonts: &Fonts, theme: &Theme, w: u32, h: u32, scale: f32) -> Result<Picture> { unsafe {
        self.keep_stickers(shapes)?;
        let (bitmap, rt) = self.target(w, h)?;
        let brush = rt.CreateSolidColorBrush(&color(0, 1.0), None)?;
        // Looked for once for every colour, as it takes some time
        let mut colors = Colors::default();
        // The days with a colour, which come before what is on them
        let mut washes: Vec<(Rect, Wash)> = Vec::new();
        let paint = |rgb: u32, a: f32| { brush.SetColor(&color(rgb, a)); &brush };
        let mut ink = |i: Ink, on: Option<Wash>| match i {
            Ink::Own(c) => colors.of(theme, c, on, OWN), Ink::Mark(k) if on.is_some() => colors.of(theme, theme.mark(k), on, MARKS), Ink::Free(c, wash) => colors.of(theme, c, wash, TEXT),
            Ink::Normal => theme.ink, Ink::Sub => theme.sub, Ink::Red => theme.red, Ink::Blue => theme.blue,
            Ink::Accent => theme.accent, Ink::Note => theme.note(), Ink::OnAccent => theme.on_accent, Ink::OnRed => theme.on_red, Ink::White => 0xffffff, Ink::Palette(k) | Ink::Duty(k) => PALETTE[k as usize % 7], Ink::Mark(k) => theme.mark(k), Ink::Rgb(c) => c,
        };
        let rect = |r: &Rect| D2D_RECT_F { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() };
        let round = |r: &Rect, radius: f32| D2D1_ROUNDED_RECT { rect: rect(r), radiusX: radius, radiusY: radius };
        let dim = |faded: bool| if faded { FADED } else { 1.0 };
        let fill = |r: &Rect, radius: f32, b: &ID2D1SolidColorBrush| {
            if radius > 0.0 { rt.FillRoundedRectangle(&round(r, radius), b) } else { rt.FillRectangle(&rect(r), b) }
        };
        let symbol = |glyph: u16, r: &Rect, px: f32, b: &ID2D1SolidColorBrush| -> Result<()> {
            let t = fonts.dw.CreateTextFormat(&fonts.symbols, None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, px.round(), w!("ko-kr"))?;
            t.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            t.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            rt.DrawText(&[glyph], &t, &rect(r), b, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
            Ok(())
        };
        let mut sheet: Option<Rect> = None;
        rt.BeginDraw();
        rt.Clear(Some(&color(0, 0.0)));
        for shape in shapes {
            match shape {
                Shape::Sheet { rect } => { sheet = Some(*rect); fill(rect, theme.look.radius * scale, paint(theme.sheet.0, theme.sheet.1)) }
                Shape::Tint { rect, tone } => {
                    let (rgb, a) = theme.tint(*tone);
                    // The days at the lower corners of the sheet have its corners
                    let r = theme.look.radius * scale;
                    let low = sheet.is_some_and(|s| rect.bottom() > s.bottom() - 0.5);
                    let corner = |on: bool| if on && low { r } else { 0.0 };
                    let sides = (rect.x < 0.5, sheet.is_some_and(|s| rect.right() > s.right() - 0.5));
                    self.corners(&rt, rect, [0.0, 0.0, corner(sides.1), corner(sides.0)], paint(rgb, a))?;
                }
                Shape::Wash { rect, wash, faded } => {
                    washes.push((*rect, *wash));
                    let (rgb, a) = theme.wash(*wash);
                    let near = 1.5 * scale.max(1.0);
                    let (low, left, right) = sheet.map_or((false, false, false), |s| (rect.bottom() > s.bottom() - near, rect.x < near, rect.right() > s.right() - near));
                    let corner = |on: bool| if on && low { theme.look.radius.max(3.0) * scale } else { 3.0 * scale };
                    self.corners(&rt, rect, [3.0 * scale, 3.0 * scale, corner(right), corner(left)], paint(rgb, a * dim(*faded)))?;
                }
                Shape::Sticker { rect: r, text, faint } => {
                    let all = self.stickers.borrow();
                    if let Some(p) = all.get(&(text.clone(), r.h.round() as u32)) {
                        let b = rt.CreateBitmapFromWicBitmap(&p.bitmap, None)?;
                        let (x, y) = ((r.x + (r.w - p.w as f32) / 2.0).round(), (r.y + (r.h - p.h as f32) / 2.0).round());
                        rt.DrawBitmap(&b, Some(&D2D_RECT_F { left: x, top: y, right: x + p.w as f32, bottom: y + p.h as f32 }), if *faint { FAINT } else { 1.0 }, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None);
                    }
                }
                Shape::Paper { rect, color, faded, whole } => fill(rect, if *whole { 3.0 } else { 2.0 } * scale, paint(*color, dim(*faded))),
                Shape::Rule { rect } => fill(rect, 0.0, paint(theme.line.0, theme.line.1)),
                Shape::Today { rect, ink: i } => self.today(&rt, theme, rect, paint(ink(*i, None), 1.0), scale)?,
                Shape::Fill { rect, ink: i, radius, faded } => {
                    if theme.shadow && matches!(i, Ink::Mark(_) | Ink::Own(_)) {
                        let far = scale.round().max(1.0);
                        fill(&Rect { x: rect.x - far, y: rect.y - far, w: rect.w + far * 2.0, h: rect.h + far * 2.0 }, *radius + far, paint(0, SHADOW * dim(*faded)));
                    }
                    let (x, y) = (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
                    let on = washes.iter().find(|(r, _)| x >= r.x && x < r.right() && y >= r.y && y < r.bottom()).map(|w| w.1);
                    let rgb = ink(match i { Ink::Duty(k) if rect.h <= 4.0 * scale => Ink::Mark(*k), i => *i }, on);
                    fill(rect, *radius, paint(rgb, dim(*faded)));
                }
                Shape::Band { rect, ink, faded } => { let (rgb, a) = match ink { Ink::Mark(k) => theme.band(*k), i => theme.banded(if let Ink::Own(c) | Ink::Rgb(c) = i { *c } else { theme.sub }) }; fill(rect, 3.0 * scale, paint(rgb, a * dim(*faded))) }
                Shape::Bar { rect, color, faded, open } => {
                    let r = |open: bool| if open { 0.0 } else { 3.0 * scale };
                    self.corners(&rt, rect, [r(open.0), r(open.1), r(open.1), r(open.0)], paint(*color, dim(*faded)))?;
                }
                Shape::Text { rect, text, px, weight, ink: i, faded, strike } => {
                    let t = fonts.shape(text, *px, *weight, theme)?;
                    if *strike { t.SetStrikethrough(true, DWRITE_TEXT_RANGE { startPosition: 0, length: text.encode_utf16().count() as u32 })? }
                    let mut m = DWRITE_TEXT_METRICS::default();
                    t.GetMetrics(&mut m)?;
                    let (x, y) = (rect.x, (rect.y + (rect.h - m.height) / 2.0).round());
                    if theme.shadow && !matches!(i, Ink::White | Ink::Rgb(_)) {
                        // Eight times next to the letter. Three of them meet at a straight edge.
                        let b = paint(0, (1.0 - (1.0 - SHADOW).cbrt()) * dim(*faded));
                        let far = scale.round().max(1.0);
                        for (dx, dy) in [(-1.0, -1.0), (0.0, -1.0), (1.0, -1.0), (-1.0, 0.0), (1.0, 0.0), (-1.0, 1.0), (0.0, 1.0), (1.0, 1.0)] {
                            rt.DrawTextLayout(Vector2 { X: x + dx * far, Y: y + dy * far }, &t, b, D2D1_DRAW_TEXT_OPTIONS_NONE);
                        }
                    }
                    rt.DrawTextLayout(Vector2 { X: x, Y: y }, &t, paint(ink(*i, None), dim(*faded)), D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
                }
                Shape::Veil { rect, faded } => { let (rgb, a) = theme.veil(); fill(rect, 2.0 * scale, paint(rgb, a * dim(*faded))) }
                Shape::Check { rect, done, faded, on } => {
                    let line = (1.3 * scale).max(1.0);
                    let r = Rect { x: rect.x + line / 2.0, y: rect.y + line / 2.0, w: rect.w - line, h: rect.h - line };
                    let b = paint(on.unwrap_or(theme.sub), if on.is_some() { 1.0 } else { dim(*faded) });
                    if *done && on.is_none() { fill(rect, 2.0 * scale, b) } else { rt.DrawRoundedRectangle(&round(&r, 2.0 * scale), b, line, None) }
                    if *done {
                        let b = if on.is_some() { b } else { paint(theme.sheet.0, 1.0) };
                        let p = |x: f32, y: f32| Vector2 { X: rect.x + rect.w * x, Y: rect.y + rect.h * y };
                        rt.DrawLine(p(0.25, 0.52), p(0.44, 0.70), b, line * 1.2, None);
                        rt.DrawLine(p(0.44, 0.70), p(0.76, 0.32), b, line * 1.2, None);
                    }
                }
                Shape::Outline { rect, ink: i, line, radius } => {
                    let r = Rect { x: rect.x + line / 2.0, y: rect.y + line / 2.0, w: rect.w - line, h: rect.h - line };
                    rt.DrawRoundedRectangle(&round(&r, *radius), paint(ink(*i, None), 1.0), *line, None);
                }
                Shape::Lit { rect } => fill(rect, 4.0 * scale, paint(theme.accent, 0.2)),
                Shape::Fold { rect: r, ink: i } => {
                    let path = self.d2d.CreatePathGeometry()?;
                    let sink = path.Open()?;
                    sink.BeginFigure(Vector2 { X: r.right(), Y: r.y }, D2D1_FIGURE_BEGIN_FILLED);
                    for (x, y) in [(r.right(), r.bottom()), (r.x, r.bottom())] { sink.AddLine(Vector2 { X: x, Y: y }) }
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    sink.Close()?;
                    rt.FillGeometry(&path, paint(ink(*i, None), 1.0), None);
                }
                Shape::Picture { rect: r, n } => if let Some(p) = pictures.get(*n) {
                    let b = rt.CreateBitmapFromWicBitmap(&p.bitmap, None)?;
                    rt.DrawBitmap(&b, Some(&rect(r)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                }
                Shape::Icon { rect: r, icon, ink: i } => {
                    let glyph = match icon { Icon::Prev => 0xE76B, Icon::Next => 0xE76C, Icon::Search => 0xE721, Icon::Sync => 0xE753, Icon::Lock => 0xE72E, Icon::Unlock => 0xE785, Icon::Settings => 0xE713, Icon::More => 0xE712, Icon::Close => 0xE8BB,
                        Icon::Screen => 0xE790, Icon::Date => 0xE787, Icon::Entries => 0xE73A, Icon::Duties => 0xE8AB, Icon::Data => 0xE8B7, Icon::About => 0xE946u16, Icon::Controls => 0xE765, Icon::Add => 0xE710, Icon::Clock => 0xE823, Icon::Bell => 0xEA8F, Icon::Repeat => 0xE8EE, Icon::Flag => 0xE7C1,
                        Icon::Link => 0xE71B, Icon::Memo => 0xE8E4, Icon::Trash => 0xE74D, Icon::Restore => 0xE7A7, Icon::Sticker => 0xE70B, Icon::Palette => 0xE790, Icon::Smile => 0xE76E };
                    let px = match icon { Icon::Prev | Icon::Next => r.h * 0.42, Icon::Close => r.h * 0.32, _ => r.h * 0.52 };
                    symbol(glyph, r, px, paint(ink(*i, None), 0.88))?;
                }
                Shape::Sign { rect: r, sign, ink: i, faded } => {
                    if theme.shadow && !matches!(i, Ink::White | Ink::Rgb(_)) { self.sign(&rt, *sign, r, paint(0, SHADOW * dim(*faded)), 3.0 * scale.round().max(1.0))? }
                    self.sign(&rt, *sign, r, paint(ink(*i, None), dim(*faded)), 0.0)?;
                }
            }
        }
        if let Some(s) = sheet {
            let (rgb, a) = theme.edge();
            let line = scale.floor().max(1.0);
            let r = Rect { x: s.x + line / 2.0, y: s.y + line / 2.0, w: s.w - line, h: s.h - line };
            rt.DrawRoundedRectangle(&round(&r, (theme.look.radius * scale - line / 2.0).max(0.0)), paint(rgb, a), line, None);
        }
        rt.EndDraw(None, None)?;
        Ok(Picture { w, h, bitmap })
    } }
    /// Draws the picture of an entry with lines, `more` pixels thicker than usual.
    fn sign(&self, rt: &ID2D1RenderTarget, sign: Sign, r: &Rect, brush: &ID2D1SolidColorBrush, more: f32) -> Result<()> { unsafe {
        // On a square of 16: M = move, L = line, C = curve, Z = back to the beginning
        let lines = match sign {
            Sign::Gift => "M 2.5 6 L 13.5 6 L 13.5 13.5 L 2.5 13.5 Z M 8 6 L 8 13.5 M 2.5 9 L 13.5 9 M 8 6 C 8 6 4.5 6 4.5 4 C 4.5 2 7.5 3 8 6 C 8.5 3 11.5 2 11.5 4 C 11.5 6 8 6 8 6",
            Sign::Plane => "M 8 2 C 9 2 9.3 3 9.3 4 L 9.3 6.3 L 13.5 9 L 13.5 10.3 L 9.3 9 L 9.3 11.7 L 10.8 13 L 10.8 14 L 8 13.3 L 5.2 14 L 5.2 13 L 6.7 11.7 L 6.7 9 L 2.5 10.3 L 2.5 9 L 6.7 6.3 L 6.7 4 C 6.7 3 7 2 8 2 Z",
            Sign::Heart => "M 8 13.5 C 8 13.5 2.5 10 2.5 6.3 C 2.5 3 6.6 2.4 8 5.3 C 9.4 2.4 13.5 3 13.5 6.3 C 13.5 10 8 13.5 8 13.5 Z",
            Sign::Place => "M 8 14 C 8 14 12.5 9.7 12.5 6.6 C 12.5 4.1 10.5 2.1 8 2.1 C 5.5 2.1 3.5 4.1 3.5 6.6 C 3.5 9.7 8 14 8 14 Z M 9.5 6.6 C 9.5 7.43 8.83 8.1 8 8.1 C 7.17 8.1 6.5 7.43 6.5 6.6 C 6.5 5.77 7.17 5.1 8 5.1 C 8.83 5.1 9.5 5.77 9.5 6.6 Z",
            Sign::Flag => "M 4 14 L 4 2.5 L 11.5 2.5 L 10 5.5 L 11.5 8.5 L 4 8.5",
        };
        let k = r.h / 16.0;
        let path = self.d2d.CreatePathGeometry()?;
        let sink = path.Open()?;
        let mut words = lines.split(' ');
        let mut open = false;
        while let Some(w) = words.next() {
            let mut at = || { let mut n = || words.next().and_then(|n| n.parse::<f32>().ok()).unwrap_or(0.0) * k; let (x, y) = (n(), n()); Vector2 { X: r.x + x, Y: r.y + y } };
            match w {
                "M" => { if open { sink.EndFigure(D2D1_FIGURE_END_OPEN) } sink.BeginFigure(at(), D2D1_FIGURE_BEGIN_HOLLOW); open = true }
                "L" => sink.AddLine(at()),
                "C" => sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: at(), point2: at(), point3: at() }),
                _ => { sink.EndFigure(D2D1_FIGURE_END_CLOSED); open = false }
            }
        }
        if open { sink.EndFigure(D2D1_FIGURE_END_OPEN) }
        sink.Close()?;
        rt.DrawGeometry(&path, brush, (1.3 * k).max(1.0) + more, None);
        Ok(())
    } }
    /// Fills a rectangle with its own radius at every corner, from the upper left one clockwise.
    fn corners(&self, rt: &ID2D1RenderTarget, r: &Rect, k: [f32; 4], brush: &ID2D1SolidColorBrush) -> Result<()> { unsafe {
        if k.iter().all(|k| *k <= 0.0) { rt.FillRectangle(&D2D_RECT_F { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() }, brush); return Ok(()) }
        let k = k.map(|k| k.min(r.w / 2.0).min(r.h / 2.0));
        let p = |x: f32, y: f32| Vector2 { X: x, Y: y };
        let path = self.d2d.CreatePathGeometry()?;
        let sink = path.Open()?;
        let arc = |to: Vector2, k: f32| if k > 0.0 { sink.AddArc(&D2D1_ARC_SEGMENT { point: to, size: D2D_SIZE_F { width: k, height: k }, rotationAngle: 0.0, sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE, arcSize: D2D1_ARC_SIZE_SMALL }) };
        let (x, y, right, bottom) = (r.x, r.y, r.right(), r.bottom());
        sink.BeginFigure(p(x + k[0], y), D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLine(p(right - k[1], y)); arc(p(right, y + k[1]), k[1]);
        sink.AddLine(p(right, bottom - k[2])); arc(p(right - k[2], bottom), k[2]);
        sink.AddLine(p(x + k[3], bottom)); arc(p(x, bottom - k[3]), k[3]);
        sink.AddLine(p(x, y + k[0])); arc(p(x + k[0], y), k[0]);
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        rt.FillGeometry(&path, brush, None);
        Ok(())
    } }
    /// The mark of today, around or below its number.
    fn today(&self, rt: &ID2D1RenderTarget, theme: &Theme, r: &Rect, brush: &ID2D1SolidColorBrush, s: f32) -> Result<()> { unsafe {
        let rect = |r: &Rect| D2D_RECT_F { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() };
        let inner = |by: f32| Rect { x: r.x + by, y: r.y + by, w: r.w - by * 2.0, h: r.h - by * 2.0 };
        let round = |r: &Rect, k: f32| D2D1_ROUNDED_RECT { rect: rect(r), radiusX: k, radiusY: k };
        match theme.look.today {
            Today::Block => rt.FillRoundedRectangle(&round(r, (theme.look.radius / 2.0).min(5.0) * s), brush),
            Today::Seal => {
                rt.FillRoundedRectangle(&round(r, 2.0 * s), brush);
                let line = rt.CreateSolidColorBrush(&color(0xffffff, 0.5), None)?;
                rt.DrawRectangle(&rect(&inner(2.0 * s)), &line, (0.8 * s).max(0.8), None);
            }
            Today::Ring => {
                let k = 0.8 * s;
                rt.DrawEllipse(&D2D1_ELLIPSE { point: Vector2 { X: r.x + r.w / 2.0, Y: r.y + r.h / 2.0 }, radiusX: r.w / 2.0 - k + 1.0 * s, radiusY: r.h / 2.0 - k }, brush, k * 2.0, None);
            }
            Today::Underline => { let h = (2.5 * s).round(); rt.FillRectangle(&rect(&Rect { x: r.x + 3.0 * s, y: r.bottom() - h, w: r.w - 6.0 * s, h }), brush) }
            Today::Pen => {
                // One stroke that passes its beginning
                let around = Rect { x: (r.x - 2.0 * s).max(1.5 * s), y: r.y - 1.0 * s, w: r.w + 5.0 * s, h: r.h + 1.0 * s };
                let p = |x: f32, y: f32| Vector2 { X: around.x + around.w * x / 100.0, Y: around.y + around.h * y / 100.0 };
                let path = self.d2d.CreatePathGeometry()?;
                let sink = path.Open()?;
                sink.BeginFigure(p(62.0, 5.0), D2D1_FIGURE_BEGIN_HOLLOW);
                for (a, b, c) in [((30.0, -2.0), (3.0, 20.0), (4.0, 52.0)), ((5.0, 82.0), (30.0, 98.0), (59.0, 94.0)), ((87.0, 90.0), (101.0, 68.0), (97.0, 42.0)), ((93.0, 16.0), (70.0, 2.0), (38.0, 9.0))] {
                    sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: p(a.0, a.1), point2: p(b.0, b.1), point3: p(c.0, c.1) });
                }
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
                sink.Close()?;
                let ends = self.d2d.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, miterLimit: 10.0, ..Default::default() }, None)?;
                rt.DrawGeometry(&path, brush, 2.0 * s, &ends);
            }
        }
        Ok(())
    } }

    /// Reads a picture made small, for its colours: its real size, the small width and height, and the colours.
    pub fn small(&self, path: &Path, most: u32) -> Result<Small> { unsafe {
        let decoder = self.wic.CreateDecoderFromFilename(&HSTRING::from(path.as_os_str()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let frame = decoder.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h)?;
        let by = (most as f32 / w.max(h).max(1) as f32).min(1.0);
        let small = ((w as f32 * by).round().max(1.0) as u32, (h as f32 * by).round().max(1.0) as u32);
        let scaler = self.wic.CreateBitmapScaler()?;
        scaler.Initialize(&frame, small.0, small.1, WICBitmapInterpolationModeFant)?;
        let plain = self.wic.CreateFormatConverter()?;
        plain.Initialize(&scaler, &GUID_WICPixelFormat32bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut bytes = vec![0u8; (small.0 * small.1 * 4) as usize];
        plain.CopyPixels(std::ptr::null(), small.0 * 4, &mut bytes)?;
        Ok(Small { real: (w as f32, h as f32), w: small.0, h: small.1, colors: bytes.as_chunks::<4>().0.iter().map(|p| u32::from_le_bytes(*p) & 0xffffff).collect() })
    } }

    /// The calendar in every theme, for the settings.
    pub fn small_calendars(&self, fonts: &Fonts, c: &Content, scale: f32, look: impl Fn(usize) -> (Theme, Options)) -> Vec<Picture> {
        let size = |v: f32| (v * scale).round() - (PICTURE.2 * scale).round() * 2.0;
        let (w, h) = (size(PICTURE.0), size(PICTURE.1));
        // Drawn twice as large, so that it is a calendar with dots and not a tiny window
        let frame = Frame { w: (w * 2.0) as i32, h: (h * 2.0) as i32, scale, text: 1.0 };
        SHOWN.iter().map_while(|n| {
            let (theme, o) = look(*n);
            let l = compose(frame, c, &Options { icons: &[], weeks: None, skip: None, ..o }, &fonts.of(&theme));
            self.draw(&l, fonts, &theme, frame).and_then(|p| self.resized(&p, w as u32, h as u32)).inspect_err(|e| eprintln!("small calendar: {e}")).ok()
        }).collect()
    }
    /// The same picture in another size.
    pub fn resized(&self, p: &Picture, w: u32, h: u32) -> Result<Picture> { unsafe {
        let scaler = self.wic.CreateBitmapScaler()?;
        scaler.Initialize(&p.bitmap, w, h, WICBitmapInterpolationModeFant)?;
        Ok(Picture { w, h, bitmap: self.wic.CreateBitmapFromSource(&scaler, WICBitmapCacheOnLoad)? })
    } }
    /// A picture from premultiplied BGRA.
    pub fn picture(&self, w: u32, h: u32, pixels: &[u8]) -> Result<Picture> { Ok(Picture { w, h, bitmap: unsafe { self.wic.CreateBitmapFromMemory(w, h, &GUID_WICPixelFormat32bppPBGRA, w * 4, pixels)? } }) }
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
