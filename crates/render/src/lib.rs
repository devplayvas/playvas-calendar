//! Draws a layout with Direct2D on the CPU. No graphics device is created, which keeps memory use low.
#![cfg(windows)]
use playvas_calendar_core::{art::{self, Art, Ground, Piece, Scene, Seg}, layout::*, more::Sign, panel::PICTURE, style::Wash, typeface::{BODY, DAY, Installed, MONTH, Sample}, theme::{FADED, MARKS, OWN, TEXT, Face, Family, PALETTE, SHADOW, THEMES, Theme}};
use std::{cell::RefCell, collections::{HashMap, HashSet}, path::{Path, PathBuf}};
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

/// The names of the typefaces that can be chosen, each with its own letters. `scripts/typefaces.py` makes it.
const FONT_NAMES: &[u8] = include_bytes!("../../../assets/fonts/Names.ttc");

/// Where a typeface is that was chosen.
pub enum Source<'a> { Files(&'a [PathBuf]), Windows(&'a str) }
/// One that was chosen, made to look as large as Pretendard and to stand on the same line.
struct Custom { collection: IDWriteFontCollection, family: HSTRING, by: f32, /// Height of a line and of its letters above the baseline, for a text size of 1.
    line: f32, rise: f32, /// Middle of the line through a text, from the top, and how thick it is.
    strike: (f32, f32), fallback: Option<IDWriteFontFallback> }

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
    /// For each of `typeface::PARTS`
    custom: RefCell<[Option<Custom>; 3]>,
    names: RefCell<Option<IDWriteFontCollection>>,
}
/// A collection of fonts that are part of the program.
fn held(dw: &IDWriteFactory5, loader: &IDWriteInMemoryFontFileLoader, all: &[&'static [u8]]) -> Result<IDWriteFontCollection> { unsafe {
    let set = dw.CreateFontSetBuilder()?;
    for data in all {
        // With an owner given the data is used in place instead of being copied.
        set.AddFontFile(&loader.CreateInMemoryFontFileReference(dw, data.as_ptr().cast(), data.len() as u32, dw)?)?;
    }
    dw.CreateFontCollectionFromFontSet(&set.CreateFontSet()?)?.cast()
} }
/// A name in Korean if there is one, and in English.
fn both(names: &IDWriteLocalizedStrings) -> Option<(String, String)> { unsafe {
    let of = |place: PCWSTR| -> Option<String> {
        let (mut i, mut found) = (0, BOOL(0));
        names.FindLocaleName(place, &mut i, &mut found).ok()?;
        if !found.as_bool() { return None }
        let mut text = vec![0u16; names.GetStringLength(i).ok()? as usize + 1];
        names.GetString(i, &mut text).ok()?;
        text.pop();
        Some(String::from_utf16_lossy(&text)).filter(|t| !t.is_empty())
    };
    let (ko, en) = (of(w!("ko-kr")), of(w!("en-us")));
    let any = ko.clone().or(en.clone())?;
    Some((any.clone(), en.unwrap_or(any)))
} }
impl Fonts {
    /// Uses a typeface for a part of the calendar, or none of its own.
    pub fn choose(&self, part: usize, from: Option<Source>) -> Result<()> {
        let custom = from.map(|f| self.custom(part, f)).transpose();
        self.widths.borrow_mut().clear();
        let (custom, done) = match custom { Ok(c) => (c, Ok(())), Err(e) => (None, Err(e)) };
        self.custom.borrow_mut()[part] = custom;
        done
    }
    /// Whether a part has a typeface that can be used.
    pub fn chose(&self, part: usize) -> bool { self.custom.borrow()[part].is_some() }
    fn strike(&self, theme: &Theme, weight: Weight) -> Option<(f32, f32)> { if let Some(Face { family: Family::Chosen(n), .. }) = face(theme, weight) { self.custom.borrow()[n as usize].as_ref().map(|c| c.strike) } else { None } }
    pub fn family(&self, part: usize) -> Option<String> { self.custom.borrow()[part].as_ref().map(|c| c.family.to_string()) }
    /// How much larger the letters of a text control have to be.
    pub fn by(&self, part: usize) -> f32 { self.custom.borrow()[part].as_ref().map_or(1.0, |c| c.by) }
    fn custom(&self, part: usize, from: Source) -> Result<Custom> { unsafe {
        let (collection, family): (IDWriteFontCollection, HSTRING) = match from {
            Source::Windows(name) => (self.system.clone().ok_or_else(Error::empty)?, HSTRING::from(name)),
            Source::Files(files) => {
                let set = self.dw.CreateFontSetBuilder()?;
                for f in files { set.AddFontFile(&self.dw.CreateFontFileReference(&HSTRING::from(f.as_os_str()), None)?)? }
                let c: IDWriteFontCollection = self.dw.CreateFontCollectionFromFontSet(&set.CreateFontSet()?)?.cast()?;
                let name = both(&c.GetFontFamily(0)?.GetFamilyNames()?).ok_or_else(Error::empty)?.1;
                (c, HSTRING::from(name))
            }
        };
        let face = |c: &IDWriteFontCollection, name: &HSTRING| -> Result<IDWriteFontFace> {
            let (mut i, mut found) = (0, BOOL(0));
            c.FindFamilyName(name, &mut i, &mut found)?;
            if !found.as_bool() { return Err(Error::empty()) }
            c.GetFontFamily(i)?.GetFirstMatchingFont(DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL)?.CreateFontFace()
        };
        // Top and bottom of a letter above the baseline, and its width, for a text size of 1
        let ink = |f: &IDWriteFontFace, letter: char| -> Option<(f32, f32, f32)> {
            let (mut glyph, mut m, mut all) = (0u16, DWRITE_GLYPH_METRICS::default(), DWRITE_FONT_METRICS::default());
            f.GetGlyphIndices(&(letter as u32), 1, &mut glyph).ok()?;
            f.GetDesignGlyphMetrics(&glyph, 1, &mut m, false).ok()?;
            f.GetMetrics(&mut all);
            let (em, top) = (all.designUnitsPerEm.max(1) as f32, m.verticalOriginY - m.topSideBearing);
            let low = m.verticalOriginY - m.advanceHeight as i32 + m.bottomSideBearing;
            Some((top as f32 / em, low as f32 / em, m.advanceWidth as f32 / em)).filter(|i| glyph != 0 && i.0 - i.1 > 0.1)
        };
        let new = face(&collection, &family)?;
        let pretendard = match &self.own { Some(c) => face(c, &HSTRING::from("Pretendard"))?, None => face(self.system.as_ref().ok_or_else(Error::empty)?, &HSTRING::from("Malgun Gothic"))? };
        // Dates are made of digits, everything else mostly of Korean letters
        let letters = if part == BODY { ['가', '0', 'H'] } else { ['0', '가', 'H'] };
        let (old, now) = letters.iter().find_map(|c| Some((ink(&pretendard, *c)?, ink(&new, *c)?))).ok_or_else(Error::empty)?;
        // In some the last consonant hangs far below the others. It must not leave the line either
        let whole = |f: &IDWriteFontFace| -> Option<(f32, f32)> {
            let all: &[char] = if part == DAY { &['0'] } else if part == MONTH { &['0', '월'] } else { &['가', '글', '물', '옷', '한', '힘'] };
            all.iter().map(|c| ink(f, *c)).try_fold((f32::MIN, f32::MAX), |a, i| i.map(|i| (a.0.max(i.0), a.1.min(i.1))))
        };
        let (old_all, all) = whole(&pretendard).zip(whole(&new)).unwrap_or(((old.0, old.1), (now.0, now.1)));
        // As high, but not much wider
        let by = ((old.0 - old.1) / (now.0 - now.1)).min(old.2 * 1.35 / now.2.max(0.1)).min((old_all.0 - old_all.1) * 1.22 / (all.0 - all.1)).clamp(0.4, 1.8);
        let mut m = DWRITE_FONT_METRICS::default();
        pretendard.GetMetrics(&mut m);
        let em = m.designUnitsPerEm.max(1) as f32;
        let (line, rise) = ((m.ascent + m.descent) as f32 / em, m.ascent as f32 / em + ((all.0 + all.1 + now.0 + now.1) * by - (old_all.0 + old_all.1 + old.0 + old.1)) / 4.0);
        let strike = ((m.ascent as i32 - m.strikethroughPosition as i32) as f32 / em, m.strikethroughThickness as f32 / em);
        // Korean letters that it does not have come from Pretendard
        let fallback = || -> Result<IDWriteFontFallback> {
            let own = self.own.as_ref().ok_or_else(Error::empty)?;
            let build = self.dw.CreateFontFallbackBuilder()?;
            let range = |a: char, b: char| DWRITE_UNICODE_RANGE { first: a as u32, last: b as u32 };
            let name = HSTRING::from("Pretendard");
            build.AddMapping(&[range('0', '9'), range('ㄱ', 'ㆎ'), range('가', '힣')], &[name.as_ptr()], own, None, None, 1.0 / by)?;
            build.AddMappings(&self.dw.GetSystemFontFallback()?)?;
            build.CreateFontFallback()
        };
        Ok(Custom { collection, family, by, line, rise, strike, fallback: fallback().inspect_err(|e| eprintln!("fallback: {e}")).ok() })
    } }
    /// The typefaces of the computer that have digits.
    pub fn installed(&self) -> Vec<Installed> { unsafe {
        let Some(all) = &self.system else { return Vec::new() };
        (0..all.GetFontFamilyCount()).filter_map(|i| {
            let family = all.GetFontFamily(i).ok()?;
            let font = family.GetFirstMatchingFont(DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL).ok()?;
            let has = |c: char| font.HasCharacter(c as u32).is_ok_and(|b| b.as_bool());
            if font.IsSymbolFont().as_bool() || !has('0') || !has('A') { return None }
            let (name, other) = both(&family.GetFamilyNames().ok()?)?;
            // Not made for text, although they say nothing about it
            if ["Symbol", "Emoji", "Icons", "MDL2"].iter().any(|w| other.contains(w)) { return None }
            Some(Installed { name, other, korean: has('가') })
        }).collect()
    } }
    /// The names of the free typefaces are needed only while the list is seen.
    pub fn show_names(&self, on: bool) {
        let mut names = self.names.borrow_mut();
        if !on { *names = None } else if names.is_none() { *names = held(&self.dw, &self.loader, &[FONT_NAMES]).inspect_err(|e| eprintln!("names of the typefaces: {e}")).ok() }
    }
    /// A name in its own typeface, and how far its letters are from the middle of a line.
    fn sample(&self, text: &str, px: f32, face: &Sample, room: f32) -> Result<(IDWriteTextLayout, f32)> { unsafe {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let names = self.names.borrow();
        let make = |px: f32| -> Result<IDWriteTextLayout> {
            let l = self.dw.CreateTextLayout(&wide, &self.format(px, Weight::Regular)?, room, 1000.0)?;
            let all = DWRITE_TEXT_RANGE { startPosition: 0, length: wide.len() as u32 };
            let (collection, name) = match face { Sample::Pretendard => (None, String::new()), Sample::Free(n) => (names.as_ref(), format!("Playvas Name {n}")), Sample::Windows(n) => (self.system.as_ref(), n.clone()) };
            if let Some(c) = collection { l.SetFontCollection(c, all)?; l.SetFontFamilyName(&HSTRING::from(name), all)? }
            l.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &self.dw.CreateEllipsisTrimmingSign(&l)?)?;
            Ok(l)
        };
        let ink = |l: &IDWriteTextLayout| -> Result<(f32, f32)> { let o = l.GetOverhangMetrics()?; Ok((-o.top, 1000.0 + o.bottom)) };
        let first = make(px)?;
        let (top, bottom) = ink(&first)?;
        let by = (px * 0.92 / (bottom - top).max(1.0)).clamp(0.7, 1.6);
        let l = make((px * by).round())?;
        let (top, bottom) = ink(&l)?;
        Ok((l, (top + bottom) / 2.0))
    } }
    /// Loads the bundled Pretendard, or falls back to Malgun Gothic.
    pub fn new() -> Result<Fonts> { unsafe {
        let dw: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let loader = dw.CreateInMemoryFontFileLoader()?;
        dw.RegisterFontFileLoader(&loader)?;
        let own = held(&dw, &loader, &[FONT_REGULAR, FONT_SEMIBOLD, FONT_BOLD, FONT_SERIF, FONT_LIGHT]).inspect_err(|e| eprintln!("bundled font not loaded: {e}")).ok();
        let mut system = None;
        dw.GetSystemFontCollection(false, &mut system, false)?;
        let system = system.map(|s| s.cast()).transpose()?;
        let even = dw.CreateTypography()?;
        even.AddFontFeature(DWRITE_FONT_FEATURE { nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, parameter: 1 })?;
        let mut fonts = Fonts { dw, own, system, loader, even, symbols: HSTRING::new(), formats: Default::default(), widths: Default::default(), present: Default::default(), custom: Default::default(), names: Default::default() };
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
            if let Family::Chosen(part) = face.family {
                if let Some(c) = &self.custom.borrow()[part as usize] {
                    layout.SetFontCollection(&c.collection, all)?;
                    layout.SetFontFamilyName(&c.family, all)?;
                    layout.SetFontSize(px * c.by, all)?;
                    layout.SetFontWeight(DWRITE_FONT_WEIGHT(face.weight as i32), all)?;
                    layout.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, px * c.line, px * c.rise)?;
                    // The dots of a shortened title take more room in some than the title itself
                    if let (true, Some(own)) = (text.ends_with('…'), &self.own) {
                        let dots = DWRITE_TEXT_RANGE { startPosition: wide.len() as u32 - 1, length: 1 };
                        layout.SetFontCollection(own, dots)?; layout.SetFontFamilyName(w!("Pretendard"), dots)?; layout.SetFontSize(px, dots)?;
                    }
                    if let Some(f) = &c.fallback { layout.cast::<IDWriteTextLayout2>()?.SetFontFallback(f)? }
                }
                return Ok(layout);
            }
            let (collection, name, range) = match face.family {
                Family::Pretendard => (None, "", all),
                Family::Serif => (self.own.as_ref(), "Playvas Month Serif", all),
                Family::Light => (self.own.as_ref(), "Playvas Month Light", all),
                Family::Windows(n) if self.has(n) => (self.system.as_ref(), n, digits),
                Family::Windows(_) | Family::Chosen(_) => return Ok(layout),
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
    let text = |weight| (theme.text != Family::Pretendard).then_some(Face { family: theme.text, weight });
    match weight { Weight::Day => Some(theme.day), Weight::Month => Some(theme.month), Weight::Year => Some(theme.year), Weight::Regular => text(400), Weight::SemiBold => text(600), Weight::Bold => text(700) }
}
impl Drop for Fonts {
    fn drop(&mut self) {
        self.formats.borrow_mut().clear();
        (self.own, self.custom, self.names) = Default::default();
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
    stickers: RefCell<HashMap<(String, u32), Picture>>, /// Behind the sheet of a theme with a picture.
    photo: RefCell<Option<Picture>> }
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
/// Makes the corners of a picture round.
fn cut(bitmap: &IWICBitmap, w: u32, h: u32, radius: f32) -> Result<()> { unsafe {
    let k = (radius.ceil() as u32).min(w / 2).min(h / 2);
    if k == 0 { return Ok(()) }
    let lock = bitmap.Lock(&WICRect { X: 0, Y: 0, Width: w as i32, Height: h as i32 }, WICBitmapLockWrite.0 as u32)?;
    let stride = lock.GetStride()? as usize;
    let (mut size, mut data) = (0u32, std::ptr::null_mut());
    lock.GetDataPointer(&mut size, &mut data)?;
    let bytes = std::slice::from_raw_parts_mut(data, size as usize);
    for y in 0..k { for x in 0..k {
        // Of 16 points in the pixel those within the circle
        let n = (0..16).filter(|i| { let (a, b) = (radius - x as f32 - (i % 4) as f32 / 4.0 - 0.125, radius - y as f32 - (i / 4) as f32 / 4.0 - 0.125); a <= 0.0 || b <= 0.0 || a * a + b * b <= radius * radius }).count() as u32;
        if n == 16 { continue }
        for (x, y) in [(x, y), (w - 1 - x, y), (x, h - 1 - y), (w - 1 - x, h - 1 - y)] { let at = y as usize * stride + x as usize * 4; for b in &mut bytes[at..at + 4] { *b = (*b as u32 * n / 16) as u8 } }
    } }
    Ok(())
} }
impl Picture {
    /// Changes every pixel, as blue, green, red and opacity.
    fn each(&self, f: impl Fn(&mut [u8; 4])) -> Result<()> { unsafe {
        let lock = self.bitmap.Lock(&WICRect { X: 0, Y: 0, Width: self.w as i32, Height: self.h as i32 }, WICBitmapLockWrite.0 as u32)?;
        let stride = lock.GetStride()? as usize;
        let (mut size, mut data) = (0u32, std::ptr::null_mut());
        lock.GetDataPointer(&mut size, &mut data)?;
        for row in std::slice::from_raw_parts_mut(data, size as usize).chunks_mut(stride) { let wide = row.len().min(self.w as usize * 4); for p in row[..wide].as_chunks_mut::<4>().0 { f(p) } }
        Ok(())
    } }
    /// Colours of `n` times `n` places spread over it.
    pub fn sample(&self, n: u32) -> Result<Vec<u32>> {
        let mut bytes = vec![0u8; (self.w * self.h * 4) as usize];
        self.copy_to(&mut bytes)?;
        Ok((0..n * n).map(|i| { let at = ((i / n * self.h / n) * self.w + i % n * self.w / n) as usize * 4; u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], 0]) }).collect())
    }
    /// Premultiplied BGRA, top row first. `out` holds `w * h * 4` bytes.
    pub fn copy_to(&self, out: &mut [u8]) -> Result<()> { unsafe { self.bitmap.CopyPixels(std::ptr::null(), self.w * 4, out) } }
}

/// So many pictures of stickers are kept to be drawn again.
const STICKERS_KEPT: usize = 96;
impl Canvas {
    pub fn new() -> Result<Canvas> { unsafe {
        Ok(Canvas { d2d: D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?, wic: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?, stickers: Default::default(), photo: Default::default() })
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
        let card = |r: &Rect| { let k = (2.0 * scale).round().min(r.w * 0.06); Rect { x: r.x + k, y: r.y + k, w: r.w - k * 2.0, h: r.h - k * 2.0 } };
        let mut sheet: Option<Rect> = None;
        // Such a sheet is drawn with square corners, which are cut afterwards
        let scene = (theme.ground != Ground::Plain || theme.art != [Art::None; 2]) && shapes.iter().any(|s| matches!(s, Shape::Scene { .. }));
        rt.BeginDraw();
        rt.Clear(Some(&color(0, 0.0)));
        for shape in shapes {
            match shape {
                Shape::Sheet { rect } => { sheet = Some(*rect); if !scene { fill(rect, theme.look.radius * scale, paint(theme.sheet.0, theme.sheet.1)) } }
                Shape::Scene { rect, head, grid } => if scene {
                    self.ground(&rt, theme, rect, paint(theme.sheet.0, theme.sheet.1))?;
                    let all = art::drawing(theme, &Scene { w: rect.w, h: rect.h, s: scale, head: *head, grid: *grid });
                    for p in all.behind.iter().chain(&all.beside) { self.piece(&rt, &brush, rect, p)? }
                }
                Shape::Card { rect } => { let (rgb, a) = theme.card(); fill(&card(rect), 6.0 * scale, paint(rgb, a)) }
                Shape::Plate { rect, .. } => fill(rect, 0.0, paint(if let Ground::Shade { colors, .. } = theme.ground { colors[0] } else { theme.sheet.0 }, 0.8)),
                Shape::Tint { rect, tone } => {
                    let (rgb, a) = theme.tint(*tone);
                    if theme.look.cards { fill(&card(rect), 6.0 * scale, paint(rgb, a)); continue }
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
                    if theme.look.cards { fill(&Rect { x: rect.x + scale, y: rect.y + scale, w: rect.w - 2.0 * scale, h: rect.h - 2.0 * scale }, 6.0 * scale, paint(rgb, a * dim(*faded))); continue }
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
                    // Where it would be in Pretendard, whose middle the others have
                    let through = if *strike { fonts.strike(theme, *weight) } else { None };
                    if *strike && through.is_none() { t.SetStrikethrough(true, DWRITE_TEXT_RANGE { startPosition: 0, length: text.encode_utf16().count() as u32 })? }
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
                    if let Some((at, thick)) = through { let k = (thick * px).round().max(1.0); fill(&Rect { x, y: (y + at * px - k / 2.0).round(), w: m.width, h: k }, 0.0, paint(ink(*i, None), dim(*faded))) }
                }
                Shape::Sample { rect: r, text, px, face, ink: i } => {
                    let (t, middle) = fonts.sample(text, *px, face, r.w)?;
                    rt.PushAxisAlignedClip(&rect(r), D2D1_ANTIALIAS_MODE_ALIASED);
                    rt.DrawTextLayout(Vector2 { X: r.x, Y: (r.y + r.h / 2.0 - middle).round() }, &t, paint(ink(*i, None), 1.0), D2D1_DRAW_TEXT_OPTIONS_NONE);
                    rt.PopAxisAlignedClip();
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
                        Icon::Screen => 0xE7F4, Icon::Letters => 0xE8D2, Icon::Date => 0xE787, Icon::Entries => 0xE73A, Icon::Duties => 0xE8AB, Icon::Data => 0xE8B7, Icon::About => 0xE946u16, Icon::Controls => 0xE765, Icon::Add => 0xE710, Icon::Clock => 0xE823, Icon::Bell => 0xEA8F, Icon::Repeat => 0xE8EE, Icon::Flag => 0xE7C1,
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
        if scene { cut(&bitmap, w, h, theme.look.radius * scale)? }
        Ok(Picture { w, h, bitmap })
    } }
    /// The picture that a theme with one has, as large as it is read. Returns the one before.
    pub fn set_photo(&self, photo: Option<Picture>) -> Option<Picture> { self.photo.replace(photo) }
    pub fn has_photo(&self) -> bool { self.photo.borrow().is_some() }
    /// Reads a picture, at most so large, and turned as the camera was held.
    pub fn load(&self, path: &Path, most: u32) -> Result<Picture> { unsafe {
        let decoder = self.wic.CreateDecoderFromFilename(&HSTRING::from(path.as_os_str()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let frame = decoder.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h)?;
        // More than that takes long to read, however small the file is
        if w == 0 || h == 0 || w as u64 * h as u64 > 200_000_000 { return Err(Error::new(HRESULT(0x80070057u32 as i32), "사진이 너무 큼")) }
        let by = (most as f32 / w.max(h) as f32).min(1.0);
        let (w, h) = ((w as f32 * by).round().max(1.0) as u32, (h as f32 * by).round().max(1.0) as u32);
        let scaler = self.wic.CreateBitmapScaler()?;
        scaler.Initialize(&frame, w, h, WICBitmapInterpolationModeFant)?;
        let plain = self.wic.CreateFormatConverter()?;
        plain.Initialize(&scaler, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let turned = frame.GetMetadataQueryReader().ok().and_then(|m| { let mut v = Default::default(); m.GetMetadataByName(w!("System.Photo.Orientation"), &mut v).ok()?; u16::try_from(&v).ok() });
        let bitmap = match turned {
            // Turned from memory: from the file every row would be read again and again
            Some(k @ (3 | 6 | 8)) => { let r = self.wic.CreateBitmapFlipRotator()?; r.Initialize(&self.wic.CreateBitmapFromSource(&plain, WICBitmapCacheOnLoad)?, match k { 3 => WICBitmapTransformRotate180, 6 => WICBitmapTransformRotate90, _ => WICBitmapTransformRotate270 })?; self.wic.CreateBitmapFromSource(&r, WICBitmapCacheOnLoad)? }
            _ => self.wic.CreateBitmapFromSource(&plain, WICBitmapCacheOnLoad)?,
        };
        let (mut w, mut h) = (0, 0);
        bitmap.GetSize(&mut w, &mut h)?;
        let p = Picture { w, h, bitmap };
        // What is transparent becomes white
        p.each(|b| { let a = 255 - b[3]; for c in b { *c = c.saturating_add(a) } })?;
        Ok(p)
    } }
    /// Writes a picture as a photograph.
    pub fn save_photo(&self, p: &Picture, path: &Path) -> Result<()> { unsafe {
        let st = self.wic.CreateStream()?;
        st.InitializeFromFilename(&HSTRING::from(path.as_os_str()), GENERIC_WRITE.0)?;
        let e = self.wic.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())?;
        e.Initialize(&st, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        e.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.ok_or_else(Error::empty)?;
        frame.Initialize(None)?;
        frame.SetSize(p.w, p.h)?;
        let mut kind = GUID_WICPixelFormat24bppBGR;
        frame.SetPixelFormat(&mut kind)?;
        let plain = self.wic.CreateFormatConverter()?;
        plain.Initialize(&p.bitmap, &kind, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        frame.WriteSource(&plain, std::ptr::null())?;
        frame.Commit()?;
        e.Commit()
    } }
    fn ground(&self, rt: &ID2D1RenderTarget, theme: &Theme, r: &Rect, sheet: &ID2D1SolidColorBrush) -> Result<()> { unsafe {
        let whole = D2D_RECT_F { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() };
        match theme.ground {
            Ground::Shade { colors, middle, slant } => {
                let stop = |position: f32, c: u32| D2D1_GRADIENT_STOP { position, color: color(c, 1.0) };
                let stops = rt.CreateGradientStopCollection(&[stop(0.0, colors[0]), stop(middle, colors[1]), stop(1.0, colors[2])], D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
                let to = Vector2 { X: if slant { r.right() } else { r.x }, Y: r.bottom() };
                let b = rt.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { X: r.x, Y: r.y }, endPoint: to }, Some(&D2D1_BRUSH_PROPERTIES { opacity: theme.sheet.1, transform: windows_numerics::Matrix3x2::identity() }), &stops)?;
                rt.FillRectangle(&whole, &b);
                return Ok(());
            }
            Ground::Photo => if let Some(p) = &*self.photo.borrow() {
                let b = rt.CreateBitmapFromWicBitmap(&p.bitmap, None)?;
                // The middle of it covers the sheet
                let by = (r.w / p.w as f32).max(r.h / p.h as f32);
                let (w, h) = (r.w / by, r.h / by);
                let (x, y) = ((p.w as f32 - w) / 2.0, (p.h as f32 - h) / 2.0);
                rt.DrawBitmap(&b, Some(&whole), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }));
            }
            Ground::Plain => {}
        }
        rt.FillRectangle(&whole, sheet);
        Ok(())
    } }
    fn piece(&self, rt: &ID2D1RenderTarget, brush: &ID2D1SolidColorBrush, sheet: &Rect, p: &Piece) -> Result<()> { unsafe {
        let rect = |r: &Rect| D2D_RECT_F { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() };
        let paint = |c: &(u32, f32)| { brush.SetColor(&color(c.0, c.1)); brush };
        match p {
            Piece::Path { d, paint: c, line } => {
                let path = self.d2d.CreatePathGeometry()?;
                let sink = path.Open()?;
                sink.SetFillMode(D2D1_FILL_MODE_WINDING);
                let mut open = false;
                for s in d { match *s {
                    Seg::Move(x, y) => { if open { sink.EndFigure(D2D1_FIGURE_END_OPEN) } sink.BeginFigure(Vector2 { X: x, Y: y }, if *line > 0.0 { D2D1_FIGURE_BEGIN_HOLLOW } else { D2D1_FIGURE_BEGIN_FILLED }); open = true }
                    Seg::Line(x, y) => sink.AddLine(Vector2 { X: x, Y: y }),
                    Seg::Curve([a, b, c, d, x, y]) => sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: Vector2 { X: a, Y: b }, point2: Vector2 { X: c, Y: d }, point3: Vector2 { X: x, Y: y } }),
                    Seg::Arc(x, y, r, long, clockwise) => sink.AddArc(&D2D1_ARC_SEGMENT { point: Vector2 { X: x, Y: y }, size: D2D_SIZE_F { width: r, height: r }, rotationAngle: 0.0, sweepDirection: if clockwise { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE }, arcSize: if long { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL } }),
                    Seg::Close => { sink.EndFigure(D2D1_FIGURE_END_CLOSED); open = false }
                } }
                if open { sink.EndFigure(D2D1_FIGURE_END_OPEN) }
                sink.Close()?;
                if *line > 0.0 { rt.DrawGeometry(&path, paint(c), *line, None) } else { rt.FillGeometry(&path, paint(c), None) }
            }
            Piece::Oval { x, y, rx, ry, paint: c, line } => {
                let e = D2D1_ELLIPSE { point: Vector2 { X: *x, Y: *y }, radiusX: *rx, radiusY: *ry };
                if *line > 0.0 { rt.DrawEllipse(&e, paint(c), *line, None) } else { rt.FillEllipse(&e, paint(c)) }
            }
            Piece::Box { rect: r, paint: c } => rt.FillRectangle(&rect(r), paint(c)),
            Piece::Ring { rect: r, radius, paint: c, line } => rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: rect(r), radiusX: *radius, radiusY: *radius }, paint(c), *line, None),
            Piece::Haze { w, h, colors } => {
                let bytes: Vec<u8> = colors.iter().flat_map(|(c, a)| { let f = |s: u32| (((c >> s) & 255) as f32 * a).round() as u8; [f(0), f(8), f(16), (a * 255.0).round() as u8] }).collect();
                let props = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0 };
                let b = rt.CreateBitmap(D2D_SIZE_U { width: *w as u32, height: *h as u32 }, Some(bytes.as_ptr().cast()), *w as u32 * 4, &props)?;
                rt.DrawBitmap(&b, Some(&rect(sheet)), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
            }
        }
        Ok(())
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

    /// The calendar in a theme, for the settings.
    pub fn small_calendar(&self, fonts: &Fonts, c: &Content, scale: f32, theme: &Theme, o: &Options) -> Result<Picture> {
        let size = |v: f32| (v * scale).round() - (PICTURE.2 * scale).round() * 2.0;
        let (w, h) = (size(PICTURE.0), size(PICTURE.1));
        // Drawn twice as large, so that it is a calendar with dots and not a tiny window
        let frame = Frame { w: (w * 2.0) as i32, h: (h * 2.0) as i32, scale, text: 1.0 };
        let l = compose(frame, c, &Options { icons: &[], weeks: None, skip: None, sizes: Sizes::default(), ..*o }, &fonts.of(theme));
        self.resized(&self.draw(&l, fonts, theme, frame)?, w as u32, h as u32)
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
