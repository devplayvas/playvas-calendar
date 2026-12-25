//! Colours and faces of the themes, and the contrast of everything that is written with them.
use crate::{art::{Art, Ground}, layout::{LOOK, Look, Today, Tone}, style::Wash, tone, typeface};

/// Colour and opacity.
pub type Rgba = (u32, f32);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Family { Pretendard, /// Digits and the syllable of the month only, bundled as well.
    Serif, Light, /// A font of Windows. Pretendard stands in where it is missing.
    Windows(&'static str), /// The one that the user chose for this part of the calendar (position in `typeface::PARTS`).
    Chosen(u8) }
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Face { pub family: Family, pub weight: u16 }
const fn face(family: Family, weight: u16) -> Face { Face { family, weight } }

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Theme {
    pub name: &'static str,
    pub sheet: Rgba,
    pub ink: u32, pub sub: u32, pub red: u32, pub blue: u32, pub accent: u32, pub on_accent: u32, pub on_red: u32,
    pub line: Rgba,
    /// Text has a dark edge, for a sheet that hardly covers the desktop.
    pub shadow: bool,
    pub look: Look,
    pub day: Face, pub month: Face, pub year: Face,
    /// Everything else.
    pub text: Family,
    pub ground: Ground,
    /// The darkest and the lightest colour of the sheet where text can be. `None` = that of the sheet.
    pub ends: Option<(u32, u32)>,
    pub art: [Art; 2],
}
const PLAIN: [Art; 2] = [Art::None; 2];
const fn shade(a: u32, b: u32, c: u32, middle: f32, slant: bool) -> (u32, Ground) { (b, Ground::Shade { colors: [a, b, c], middle, slant }) }
const fn look(today: Today, columns: bool, radius: f32) -> Look { Look { today, columns, radius, ..LOOK } }
/// The room that its drawings need goes into its look.
pub const fn room(look: Look, art: [Art; 2]) -> Look {
    const fn most(a: f32, b: f32) -> f32 { if a > b { a } else { b } }
    let (a, b) = (art[0].margin(), art[1].margin());
    Look { margin: [most(a[0], b[0]), most(a[1], b[1]), most(a[2], b[2])], corner: most(art[0].corner(), art[1].corner()), ..look }
}
/// `inks` = text, secondary text, red, blue, accent, on the accent, on red. `faces` = of the days, the month and the year.
const fn flat(c: u32) -> (u32, Ground) { (c, Ground::Plain) }
const fn made(name: &'static str, (sheet, ground): (u32, Ground), ends: (u32, u32), inks: [u32; 7], line: Rgba, base: Look, faces: [Face; 3], art: [Art; 2]) -> Theme {
    Theme { name, sheet: (sheet, 1.0), ink: inks[0], sub: inks[1], red: inks[2], blue: inks[3], accent: inks[4], on_accent: inks[5], on_red: inks[6], line, shadow: false,
        look: room(base, art), day: faces[0], month: faces[1], year: faces[2], text: Family::Pretendard, ground, ends: Some(ends), art }
}
const SANS: [Face; 3] = [face(Family::Pretendard, 600), face(Family::Pretendard, 700), face(Family::Pretendard, 400)];
const OLD: [Face; 3] = [face(Family::Windows("Georgia"), 700), face(Family::Serif, 400), face(Family::Windows("Georgia"), 400)];
const FINE: [Face; 3] = [face(Family::Windows("Georgia"), 400), face(Family::Serif, 400), face(Family::Windows("Georgia"), 400)];
const PLUMP: [Face; 3] = [face(Family::Windows("Malgun Gothic"), 700), face(Family::Windows("Malgun Gothic"), 700), face(Family::Windows("Malgun Gothic"), 400)];
const NARROW: [Face; 3] = [face(Family::Windows("Bahnschrift"), 600), face(Family::Windows("Bahnschrift"), 700), face(Family::Windows("Bahnschrift"), 400)];
const CODE: [Face; 3] = [face(Family::Windows("Consolas"), 700), face(Family::Windows("Consolas"), 700), face(Family::Windows("Consolas"), 400)];
const THIN: [Face; 3] = [face(Family::Windows("Consolas"), 400), face(Family::Windows("Consolas"), 400), face(Family::Windows("Consolas"), 400)];
pub const GLASS: usize = 0;
pub const LINE: usize = 3;
/// The position of a theme is stored in the settings, so new ones go to the end.
pub const THEMES: [Theme; 24] = [
    Theme { name: "유리", sheet: (0x101725, 0.88), ink: 0xf3f6fb, sub: 0xbcc6d6, red: 0xff8a7e, blue: 0x86b8ff, accent: 0x5fd0b4, on_accent: 0x06251f, on_red: 0x2b0508, line: (0xffffff, 0.13), shadow: false,
        look: Look { today: Today::Block, columns: false, large: false, radius: 10.0, ..LOOK }, day: face(Family::Pretendard, 600), month: face(Family::Pretendard, 700), year: face(Family::Pretendard, 400), text: Family::Pretendard, ground: Ground::Plain, ends: None, art: PLAIN },
    Theme { name: "한지", sheet: (0xf7f1e3, 0.98), ink: 0x2b241d, sub: 0x6a5b49, red: 0xad1f12, blue: 0x2f5a87, accent: 0xa5301f, on_accent: 0xfff8ec, on_red: 0xfff8ec, line: (0x2b241d, 0.15), shadow: false,
        look: Look { today: Today::Seal, columns: true, large: false, radius: 1.0, ..LOOK }, day: face(Family::Windows("Georgia"), 700), month: face(Family::Serif, 400), year: face(Family::Windows("Georgia"), 400), text: Family::Pretendard, ground: Ground::Plain, ends: None, art: PLAIN },
    Theme { name: "잉크", sheet: (0x0e1013, 1.0), ink: 0xeceae4, sub: 0xa19f97, red: 0xff6b57, blue: 0x6fa8dc, accent: 0xffd23f, on_accent: 0x15130a, on_red: 0x1c0503, line: (0xffffff, 0.14), shadow: false,
        look: Look { today: Today::Block, columns: false, large: false, radius: 0.0, ..LOOK }, day: face(Family::Windows("Bahnschrift"), 600), month: face(Family::Windows("Bahnschrift"), 700), year: face(Family::Windows("Bahnschrift"), 400), text: Family::Pretendard, ground: Ground::Plain, ends: None, art: PLAIN },
    Theme { name: "선", sheet: (0x0c121c, 0.34), ink: 0xffffff, sub: 0xe6ebf2, red: 0xffc0b8, blue: 0xb9d6ff, accent: 0xffffff, on_accent: 0x0c121c, on_red: 0x2b0508, line: (0xffffff, 0.45), shadow: true,
        look: Look { today: Today::Underline, columns: true, large: false, radius: 0.0, ..LOOK }, day: face(Family::Pretendard, 600), month: face(Family::Light, 400), year: face(Family::Pretendard, 400), text: Family::Pretendard, ground: Ground::Plain, ends: None, art: PLAIN },
    Theme { name: "벽달력", sheet: (0xfdfcf8, 1.0), ink: 0x16181b, sub: 0x5d6167, red: 0xc91b17, blue: 0x2459a6, accent: 0xc91b17, on_accent: 0xffffff, on_red: 0xffffff, line: (0x16181b, 0.25), shadow: false,
        look: Look { today: Today::Pen, columns: true, large: true, radius: 0.0, ..LOOK }, day: face(Family::Windows("Impact"), 400), month: face(Family::Windows("Impact"), 400), year: face(Family::Windows("Impact"), 400), text: Family::Pretendard, ground: Ground::Plain, ends: None, art: PLAIN },
    Theme { name: "청자", sheet: (0xd6e3d9, 0.97), ink: 0x17332c, sub: 0x3e594f, red: 0xa1251a, blue: 0x24557f, accent: 0x185f4d, on_accent: 0xffffff, on_red: 0xffffff, line: (0xffffff, 0.69), shadow: false,
        look: Look { today: Today::Ring, columns: true, large: false, radius: 14.0, ..LOOK }, day: face(Family::Windows("Georgia"), 400), month: face(Family::Serif, 400), year: face(Family::Windows("Georgia"), 400), text: Family::Pretendard, ground: Ground::Plain, ends: None, art: PLAIN },
    made("밤하늘", shade(0x0b1230, 0x1a2352, 0x33305f, 0.6, false), (0x0b1230, 0x33305f), [0xf1f3ff, 0xb9c0e2, 0xff9d94, 0x9cc4ff, 0xffe08a, 0x231c05, 0x2b0508], (0xffffff, 0.125), look(Today::Block, false, 12.0), SANS, [Art::Stars, Art::Moon]),
    made("오로라", shade(0x07141c, 0x0b2229, 0x10202f, 0.55, false), (0x07141c, 0x233e54), [0xeefaf7, 0xa9c9c6, 0xff9a90, 0x9cc4ff, 0x7df0c4, 0x04261b, 0x2b0508], (0xffffff, 0.12), look(Today::Block, false, 12.0), SANS, [Art::Aurora, Art::None]),
    made("벚꽃", shade(0xfff6f8, 0xfeeef2, 0xfde6ec, 0.5, true), (0xfbd1dd, 0xfff6f8), [0x40252d, 0x6e4b56, 0xb81436, 0x2f5ea8, 0xad1e51, 0xffffff, 0xffffff], (0xc53c69, 0.19), look(Today::Block, false, 14.0), SANS, [Art::Petals, Art::Branch]),
    made("숲", shade(0xf2f7ed, 0xe9f1e2, 0xdfead7, 0.5, false), (0xc0d4b8, 0xf2f7ed), [0x1d3323, 0x37513b, 0xa71e10, 0x2156a3, 0x215f33, 0xffffff, 0xffffff], (0x2d6b3f, 0.19), look(Today::Block, false, 10.0), SANS, [Art::Forest, Art::None]),
    made("칠판", flat(0x264438), (0x264438, 0x304c41), [0xf5f5ec, 0xc2d2c6, 0xffb3a0, 0xa9d0ff, 0xffe48a, 0x28310f, 0x2b0508], (0xf5f5ec, 0.23), look(Today::Pen, true, 4.0), PLUMP, [Art::Chalk, Art::Wood]),
    made("네온", shade(0x120a24, 0x0f0c24, 0x0b0f24, 0.5, true), (0x120a24, 0x0b0f24), [0xf5f0ff, 0xb7a9da, 0xff7f9c, 0x9cb8ff, 0x42e8ff, 0x02222a, 0x2b0508], (0xb14cff, 0.33), look(Today::Ring, true, 8.0), NARROW, [Art::Glow, Art::None]),
    made("픽셀", flat(0x1b2150), (0x1b2150, 0x1b2150), [0xffffff, 0xbcc6f5, 0xff9f8f, 0x9cc4ff, 0xffd447, 0x2a2000, 0x2b0508], (0x4d58a8, 1.0), look(Today::Block, true, 0.0), CODE, [Art::Pixels, Art::None]),
    made("청사진", flat(0x153a72), (0x153a72, 0x214479), [0xffffff, 0xcfe0f6, 0xffb5a3, 0xb9d6ff, 0xffffff, 0x153a72, 0x2b0508], (0xffffff, 0.4), look(Today::Ring, true, 0.0), THIN, [Art::Blueprint, Art::None]),
    made("모눈노트", flat(0xfdfdf9), (0xe5edf2, 0xfdfdf9), [0x22303c, 0x505f6c, 0xc02c28, 0x2459a6, 0x1769af, 0xffffff, 0xffffff], (0x7fa6c9, 0.45), look(Today::Pen, true, 3.0), PLUMP, [Art::Squares, Art::Holes]),
    made("크라프트", flat(0xd3ae7e), (0xcca677, 0xdebd8f), [0x33220f, 0x4e3416, 0x830501, 0x1c3f73, 0x623107, 0xfff3df, 0xfff3df], (0x33220f, 0.27), look(Today::Seal, true, 2.0), OLD, [Art::Fibres, Art::Tape]),
    made("노을", shade(0x211a42, 0x422042, 0x55253a, 0.58, false), (0x231637, 0x663440), [0xfff6f0, 0xf2d5d2, 0xffb3a4, 0xb4ceff, 0xffd58f, 0x3a1e12, 0x2b0508], (0xffffff, 0.165), look(Today::Block, false, 14.0), SANS, [Art::Sunset, Art::None]),
    made("첫눈", shade(0xe9f1f8, 0xdee9f3, 0xd3e1ee, 0.5, false), (0xd3e1ee, 0xffffff), [0x1c2f42, 0x42576d, 0xb5262a, 0x2459a6, 0x1d609a, 0xffffff, 0xffffff], (0x2a6ca6, 0.18), look(Today::Block, false, 14.0), SANS, [Art::Flakes, Art::Drifts]),
    made("바다", shade(0xdff3f7, 0xc4e7ef, 0xa9dbe6, 0.5, false), (0xa0d2de, 0xdff3f7), [0x0c3040, 0x274f5f, 0xa41916, 0x1f4f94, 0x015870, 0xffffff, 0xffffff], (0x0b6a86, 0.19), look(Today::Ring, false, 12.0), SANS, [Art::Waves, Art::None]),
    made("단청", flat(0xf4ecd8), (0xf4ecd8, 0xf4ecd8), [0x232018, 0x5d5440, 0xb3241b, 0x24528f, 0x1f6a55, 0xffffff, 0xffffff], (0x1f6a55, 0.25), look(Today::Seal, true, 0.0), OLD, [Art::Bands, Art::None]),
    made("파스텔", flat(0xf3f0fb), (0xdbe6fb, 0xfdfdfe), [0x2f2a45, 0x5b5473, 0xba2844, 0x2f5ea8, 0x674cbd, 0xffffff, 0xffffff], (0x67607f, 0.2), Look { cards: true, ..look(Today::Block, false, 16.0) }, SANS, [Art::Blobs, Art::None]),
    made("신문", flat(0xf1ede2), (0xf1ede2, 0xf1ede2), [0x17150f, 0x55503f, 0xa81c12, 0x24528f, 0x17150f, 0xf1ede2, 0xffffff], (0x17150f, 0.33), look(Today::Block, true, 0.0), OLD, [Art::Press, Art::None]),
    made("계기판", flat(0x0d1a14), (0x0a130f, 0x0d1a14), [0xa8ffce, 0x69b88e, 0xff9c7d, 0x9cc4ff, 0xa8ffce, 0x06140d, 0x2b0508], (0x2f6b4c, 1.0), look(Today::Block, true, 6.0), THIN, [Art::Screen, Art::None]),
    made("대리석", shade(0xfbfaf8, 0xf3f2f0, 0xecebe9, 0.5, true), (0xd9d7d4, 0xfbfaf8), [0x25231f, 0x57524b, 0xa8271d, 0x2f5a87, 0x775305, 0xffffff, 0xffffff], (0x8a6418, 0.33), look(Today::Ring, true, 4.0), FINE, [Art::Veins, Art::None]),
];
/// The order in which the settings show them.
pub const SHOWN: [usize; 24] = [0, 1, 3, 2, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23];
/// Kinds of themes, and the kind of each.
pub const KINDS: [&str; 7] = ["전체", "기본", "자연", "종이", "디지털", "전통", "내 테마"];
pub const KIND: [usize; 24] = [1, 5, 1, 1, 1, 5, 2, 2, 2, 2, 3, 4, 4, 4, 3, 3, 2, 2, 2, 5, 1, 3, 4, 1];

/// Bars and duties, which carry white text.
pub const PALETTE: [u32; 7] = [0xb93d2d, 0x94590f, 0x2f7d50, 0x17806d, 0x3169b5, 0x7450b4, 0x5e6976];
/// Marks and dots on dark and on light sheets.
const ON_DARK: [u32; 7] = [0xf08a7c, 0xe2ae63, 0x7fca97, 0x5cc9b6, 0x83b4f2, 0xb79cec, 0xa4afbd];
const ON_LIGHT: [u32; 7] = [0xc23c2b, 0xa3650f, 0x2f7d50, 0x127a69, 0x2c66b4, 0x7450b4, 0x5e6976];

/// A bright colour of the palette, the same in every theme.
pub fn vivid(color: u8) -> u32 { ON_DARK[color as usize % 7] }

/// Opacity of days outside the month and of past ones.
pub const FADED: f32 = 0.74;
/// The contrast of colours that were chosen: for text, and for marks.
pub const TEXT: f32 = 4.8;
pub const OWN: f32 = 2.0;
/// The contrast of the bars and dots of entries on a day with a colour.
pub const MARKS: f32 = 3.0;
/// The strongest colour of a day.
pub const WASH: f32 = 0.6;
/// How dark the edge around a letter is where the theme has one.
pub const SHADOW: f32 = 0.45;

impl Theme {
    /// With the typefaces that were chosen. `Pretendard` for a part takes the place of what the theme has there.
    pub fn with(mut self, chosen: [Option<Family>; 3]) -> Theme {
        if let Some(f) = chosen[typeface::MONTH] { (self.month, self.year) = (face(f, 700), face(f, 400)) }
        if let Some(f) = chosen[typeface::DAY] { self.day = face(f, 600) }
        if let Some(f) = chosen[typeface::BODY] { self.text = f }
        self
    }
    pub fn ends(&self) -> (u32, u32) { self.ends.unwrap_or((self.sheet.0, self.sheet.0)) }
    pub fn dark(&self) -> bool { luminance(self.sheet.0) < 0.2 }
    /// The lowest opacity that can be chosen, in percent. Below it the red days are hard to read on some desktops.
    pub fn least_opacity(&self) -> u32 { if self.shadow || self.sheet.1 < 0.5 { 30 } else { 80 } }
    /// Colour of a day of this kind, over the sheet.
    pub fn tint(&self, tone: Tone) -> Rgba {
        let by = |dark, light| if self.dark() { dark } else { light };
        match tone { Tone::Outside => (0, by(0.2, 0.045)), Tone::Today => (self.accent, by(0.17, 0.14)), Tone::Holiday => (self.red, by(0.15, 0.09)) }
    }
    pub fn mark(&self, color: u8) -> u32 {
        let c = (if self.dark() { ON_DARK } else { ON_LIGHT })[color as usize % 7];
        // Stronger on a sheet that is neither dark nor light
        let ends = self.ends();
        if self.dark() { mix(c, 0xffffff, ((luminance(ends.1) - 0.06) * 6.0).clamp(0.0, 0.4)) } else { mix(c, 0, ((0.62 - luminance(ends.0)) * 1.6).clamp(0.0, 0.4)) }
    }
    /// Colour behind an entry for the whole day.
    pub fn band(&self, color: u8) -> Rgba { (self.mark(color), if self.dark() { 0.26 } else { 0.17 }) }
    /// Colour behind an entry for the whole day that has a colour of its own.
    pub fn banded(&self, color: u32) -> Rgba { (color, self.band(0).1) }
    /// The sheet over a desktop on which it is hardest to read, as it lies below the text of a day.
    fn below(&self, wash: Option<Rgba>) -> u32 { let on = self.under(wash); if self.shadow { mix(on, 0, SHADOW) } else { on } }
    fn under(&self, wash: Option<Rgba>) -> u32 {
        // Of the sheet itself, too, the part that is nearest to the text
        let ends = self.ends();
        let sheet = if self.dark() { mix(0xffffff, ends.1, self.sheet.1) } else { mix(0, ends.0, self.sheet.1) };
        wash.map_or(sheet, |w| mix(sheet, w.0, w.1))
    }
    /// Colour of a day, as strong as was chosen but never so strong that its text could not be read.
    pub fn wash(&self, w: Wash) -> Rgba {
        let bare = self.below(None);
        let marks: Vec<Rgba> = (0..PALETTE.len() as u8).map(|c| self.band(c)).collect();
        let banded = |on: u32| marks.iter().map(|b| contrast(self.ink, mix(on, b.0, b.1))).fold(f32::MAX, f32::min);
        let plain = banded(bare);
        // On a day that is dimmed
        let dim = |ink: u32, w: Option<Rgba>| { let on = self.under(w); let on = if self.shadow { mix(on, 0, SHADOW * FADED) } else { on }; contrast(mix(on, ink, FADED), on) };
        let past = dim(self.red, None);
        let reads = |a: f32| {
            let on = self.below(Some((w.color, a)));
            if banded(on) < 4.0f32.min(plain) || dim(self.red, Some((w.color, a * FADED))) < 2.4f32.min(past) { return false }
            let keeps = |ink: u32, least: f32| contrast(ink, on) >= least.min(contrast(ink, bare));
            keeps(self.ink, 4.5) && keeps(self.sub, 3.0) && keeps(self.red, 3.0) && keeps(self.note(), 3.0) && keeps(self.blue, 3.0)
        };
        let mut most = WASH;
        while most > 0.02 && !reads(most) { most -= 0.01 }
        (w.color, most * w.part.min(100) as f32 / 100.0)
    }
    /// A colour that was chosen for something on the sheet. Only its lightness is changed, as far as the contrast `least` needs it.
    pub fn seen(&self, color: u32, wash: Option<Wash>, least: f32) -> u32 {
        let on = self.below(wash.map(|w| self.wash(w)));
        let least = least.min(contrast(self.ink, on));
        let Some(seen) = tone::look(&[color]) else { return color };
        let (mut c, mut light) = (color, seen.light);
        // Always on the same side of the sheet as its text
        let apart = |c: u32| if (luminance(c) > luminance(on)) == self.dark() { contrast(c, on) } else { 1.0 };
        while apart(c) < least {
            light += if self.dark() { 0.01 } else { -0.01 };
            if !(0.0..=1.0).contains(&light) { return self.ink }
            c = tone::oklch(light, seen.chroma, seen.hue);
        }
        c
    }
    /// Colour of words next to a date. Red is kept for the days off.
    pub fn note(&self) -> u32 { if reddish(self.accent) { self.sub } else { self.accent } }
    /// Stands for a title that is hidden.
    pub fn veil(&self) -> Rgba { (self.sub, if self.shadow { 0.6 } else { 0.38 }) }
    /// Colour of the card below a day.
    pub fn card(&self) -> Rgba { (0xffffff, if self.dark() { 0.06 } else { 0.85 }) }
    pub fn edge(&self) -> Rgba { if self.dark() { (0xffffff, 0.08) } else { (0, 0.07) } }
}

/// Close enough to red to be taken for a day off.
pub fn reddish(c: u32) -> bool { crate::tone::look(&[c]).is_some_and(|s| s.chroma > 0.08 && !(45.0..330.0).contains(&s.hue)) }
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let f = |s: u32| { let (x, y) = (((a >> s) & 255) as f32, ((b >> s) & 255) as f32); ((x + (y - x) * t).round() as u32) << s };
    f(16) | f(8) | f(0)
}
pub fn luminance(rgb: u32) -> f32 {
    let f = |s: u32| { let v = ((rgb >> s) & 255) as f32 / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
    0.2126 * f(16) + 0.7152 * f(8) + 0.0722 * f(0)
}
/// Contrast of two colours (4.5 or more reads well at small sizes).
pub fn contrast(a: u32, b: u32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Every contrast of a theme over the desktop colour `back`: (name, value, minimum).
/// The minimum is 4.5, and 3.0 for days that are dimmed.
pub fn contrasts(t: &Theme, back: u32) -> Vec<(&'static str, f32, f32)> {
    let ends = t.ends();
    let mut all = contrasts_on(t, mix(back, ends.0, t.sheet.1));
    if ends.0 != ends.1 { for (a, b) in all.iter_mut().zip(contrasts_on(t, mix(back, ends.1, t.sheet.1))) { a.1 = a.1.min(b.1) } }
    all
}
fn contrasts_on(t: &Theme, sheet: u32) -> Vec<(&'static str, f32, f32)> {
    let over = |tone: Tone| { let c = t.tint(tone); mix(sheet, c.0, c.1) };
    let read = |ink: u32, on: u32| contrast(ink, if t.shadow { mix(on, 0, SHADOW) } else { on });
    let dim = |ink: u32, on: u32| { let on = if t.shadow { mix(on, 0, SHADOW * FADED) } else { on }; contrast(mix(on, ink, FADED), on) };
    let least = |f: &dyn Fn(u8) -> f32| (0..7).map(f).fold(f32::MAX, f32::min);
    let band = |on: u32, c: u8| { let b = t.band(c); mix(on, b.0, b.1) };
    let (today, holiday, outside) = (over(Tone::Today), over(Tone::Holiday), over(Tone::Outside));
    let mut all = vec![
        ("text", read(t.ink, sheet), 4.5), ("secondary", read(t.sub, sheet), 4.5), ("accent", read(t.accent, sheet), 4.5), ("red", read(t.red, sheet), 4.5), ("blue", read(t.blue, sheet), 4.5),
        ("holiday", read(t.red, holiday), 4.0), ("holiday text", read(t.ink, holiday), 4.5), ("holiday secondary", read(t.sub, holiday), 4.0),
        ("whole day", least(&|c| read(t.ink, band(sheet, c))), 4.5), ("mark", least(&|c| read(t.mark(c), sheet)), 3.0), ("bar", least(&|c| contrast(0xffffff, PALETTE[c as usize])), 4.5),
        ("past", dim(t.ink, sheet), 3.0), ("past secondary", dim(t.sub, sheet), 3.0), ("past red", dim(t.red, sheet), 3.0), ("past accent", dim(t.accent, sheet), 3.0), ("past holiday", dim(t.red, holiday), 3.0),
        ("past whole day", least(&|c| dim(t.ink, mix(sheet, t.band(c).0, t.band(c).1 * FADED))), 3.0), ("past bar", least(&|c| contrast(0xffffff, mix(sheet, PALETTE[c as usize], FADED))), 3.0),
        ("outside", dim(t.ink, outside), 3.0), ("outside secondary", dim(t.sub, outside), 3.0), ("outside red", dim(t.red, outside), 3.0),
    ];
    if matches!(t.look.today, Today::Block | Today::Ring) { all.extend([("today", read(t.ink, today), 4.5), ("today secondary", read(t.sub, today), 4.0), ("today accent", read(t.accent, today), 4.0), ("today red", read(t.red, today), 3.0)]) }
    if t.look.today.solid() { all.extend([("number of today", contrast(t.on_accent, t.accent), 4.5), ("number of today on a red day", contrast(t.on_red, t.red), 4.5)]) }
    all
}
