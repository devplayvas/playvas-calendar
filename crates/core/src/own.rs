//! A theme that the user makes: what is chosen for it, how that is stored, and the colours that become of it.
use crate::{art::{self, Art, Ground}, layout::{LOOK, Look, Today}, theme::*, tone::{self, Choice, Seen, look, oklch}};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Base { #[default] Plain, Two, Photo }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Cells { #[default] Lines, Grid, Cards }

pub const BASES: [(Base, &str, &str); 3] = [(Base::Plain, "plain", "단색"), (Base::Two, "two", "두 색"), (Base::Photo, "photo", "사진")];
pub const CELLS: [(Cells, &str, &str); 3] = [(Cells::Lines, "lines", "가로줄"), (Cells::Grid, "grid", "격자"), (Cells::Cards, "cards", "카드")];
pub const PATTERNS: [(Art, &str, &str); 8] = [(Art::None, "none", "없음"), (Art::Dots, "dots", "점"), (Art::Squares, "squares", "모눈"), (Art::Lines, "rules", "줄"), (Art::Stars, "stars", "별"), (Art::Flakes, "snow", "눈"), (Art::Petals, "petals", "꽃잎"), (Art::Waves, "waves", "물결")];
pub const DECORS: [(Art, &str, &str); 5] = [(Art::None, "none", "없음"), (Art::Ribbon, "ribbon", "리본"), (Art::Branch, "branch", "꽃가지"), (Art::Wood, "wood", "나무 틀"), (Art::Glow, "neon", "네온")];
pub const MARKED: [(Today, &str, &str); 5] = [(Today::Block, "block", "채움"), (Today::Ring, "ring", "동그라미"), (Today::Seal, "seal", "도장"), (Today::Underline, "underline", "밑줄"), (Today::Pen, "pen", "손그림")];
/// Round corners at most, and how dense the sheet can be: that over a picture, and any other.
pub const ROUND: u32 = 24;
pub const DENSE: [u32; 2] = [30, 80];
/// How dense the sheet over a picture should be.
const THROUGH: f32 = 0.7;
/// Colours that are offered for the text and the accent. Others can be mixed.
pub const INKS: [u32; 4] = [0x3a2430, 0x1f2f3f, 0x22331f, 0xffffff];
pub const ACCENTS: [u32; 6] = [0xc53c69, 0xb8541a, 0x2d6b3f, 0x1f6fb5, 0x6a4fc0, 0x17150f];
/// Letters of a name at most.
pub const NAME: usize = 30;

#[derive(Clone, PartialEq, Debug)]
pub struct Own {
    pub base: Base, pub colors: [u32; 2], /// Name of the file, and what the picture looks like.
    pub photo: Option<(String, Seen)>,
    pub pattern: Art, pub cells: Cells, pub radius: u32,
    /// In percent, 0 = as readable text needs it.
    pub opacity: u32,
    pub ink: Option<u32>, pub accent: u32, pub today: Today, pub decor: Art,
}
impl Default for Own { fn default() -> Self { Own { base: Base::Plain, colors: [0xfdfcfa, 0xf1ebe2], photo: None, pattern: Art::None, cells: Cells::Lines, radius: 12, opacity: 0, ink: None, accent: ACCENTS[3], today: Today::Block, decor: Art::None } } }

/// What it can begin with. The last one takes the colours of the desktop.
pub const STARTS: [&str; 4] = ["빈 테마", "벚꽃", "파스텔", "현재 배경"];
pub fn start(n: usize, desktop: Option<&Seen>) -> Own {
    match n {
        1 => Own { base: Base::Two, colors: [0xfff6f8, 0xfde6ec], pattern: Art::Petals, radius: 14, accent: ACCENTS[0], decor: Art::Branch, ..Own::default() },
        2 => Own { base: Base::Two, colors: [0xfff1e2, 0xffdcea], pattern: Art::Dots, cells: Cells::Cards, radius: 16, accent: ACCENTS[0], ..Own::default() },
        3 => {
            let Some(s) = desktop else { return Own::default() };
            let (dark, chroma) = (s.light < 0.7, if s.chroma < 0.006 { 0.0 } else { (0.02 + s.chroma * 0.4).min(0.05) });
            let [a, b] = if dark { [0.3, 0.22] } else { [0.97, 0.92] };
            // Red stays with the days off
            let vivid = if s.vivid >= 325.0 || s.vivid < 62.0 { 78.0 } else { s.vivid };
            Own { base: Base::Two, colors: [oklch(a, chroma, s.hue), oklch(b, chroma, s.hue)], accent: if dark { oklch(0.84, 0.115, vivid) } else { oklch(0.47, 0.1, vivid) }, ..Own::default() }
        }
        _ => Own::default(),
    }
}

/// The nearest colour that is as dark, or as light, as the sheet of a dark or light theme.
fn side(color: u32, dark: bool) -> u32 {
    let fits = |c: u32| if dark { luminance(c) < 0.17 } else { luminance(c) > 0.3 };
    let Some(s) = look(&[color]).filter(|_| !fits(color)) else { return color };
    let mut light = s.light;
    loop {
        light += if dark { -0.01 } else { 0.01 };
        let c = oklch(light, s.chroma, s.hue);
        if fits(c) || !(0.0..=1.0).contains(&light) { return c }
    }
}
/// Position in a table by what is stored for it.
fn named<T: Copy>(all: &[(T, &str, &str)], code: &str) -> Option<T> { all.iter().find(|a| a.1 == code).map(|a| a.0) }
fn code<T: PartialEq>(all: &[(T, &'static str, &str)], v: T) -> &'static str { all.iter().find(|a| a.0 == v).map_or("", |a| a.1) }

impl Own {
    /// The picture, while it is used.
    pub fn picture(&self) -> Option<&(String, Seen)> { self.photo.as_ref().filter(|_| self.base == Base::Photo) }
    /// The lowest opacity that can be chosen.
    pub fn least(&self) -> u32 { DENSE[(self.picture().is_none()) as usize] }
    /// Its colours. Those that were chosen are kept, except where text could not be read.
    pub fn theme(&self) -> Theme {
        let photo = self.picture().map(|p| p.1);
        let [a, b] = match (self.base, photo) { (Base::Two, _) => self.colors, _ => [self.colors[0]; 2] };
        let middle = match photo { Some(s) => oklch(s.light, s.chroma.min(0.04), s.hue), None => mix(a, b, 0.5) };
        let bright = luminance(middle);
        // Where both would do, the text decides whether the sheet is dark
        let dark = match self.ink.map(|i| luminance(i) > 0.35) { Some(light) if (0.1..0.4).contains(&bright) => light, _ if photo.is_some() => bright < 0.3, _ => bright < 0.2 };
        let (sheet, ground) = match photo {
            Some(s) => { let c = s.chroma.min(0.03); (if dark { oklch(0.2, c, s.hue) } else { oklch(0.975, c * 0.4, s.hue) }, Ground::Photo) }
            None => { let (a, b) = (side(a, dark), side(b, dark)); let m = side(mix(a, b, 0.5), dark); (m, if a == b { Ground::Plain } else { Ground::Shade { colors: [a, m, b], middle: 0.5, slant: true } }) }
        };
        let tone = look(&[sheet]);
        let (hue, chroma) = tone.map_or((0.0, 0.0), |s| (s.hue, s.chroma.min(0.03)));
        let ink = self.ink.filter(|i| (luminance(*i) > luminance(sheet)) == dark).unwrap_or(if dark { oklch(0.965, chroma.min(0.008), hue) } else { oklch(0.27, chroma, hue) });
        let art = [self.pattern, self.decor];
        let base = Look { today: self.today, columns: self.cells == Cells::Grid, cards: self.cells == Cells::Cards, radius: self.radius.min(ROUND) as f32, ..LOOK };
        let sans = |weight| Face { family: Family::Pretendard, weight };
        let t = Theme {
            name: "", sheet: (sheet, 1.0), ink, sub: mix(ink, sheet, 0.28), red: if dark { 0xff9286 } else { 0xb3261a }, blue: if dark { 0x9cc4ff } else { 0x2459a6 },
            accent: self.accent, on_accent: 0xffffff, on_red: if dark { 0x2b0508 } else { 0xffffff }, line: (ink, if dark { 0.16 } else { 0.18 }), shadow: false,
            look: room(base, art), day: sans(600), month: sans(700), year: sans(400), text: Family::Pretendard, ground, ends: None, art,
        };
        // The text over a picture is made for a sheet through which it can be seen, and then as much of it is seen as the text allows
        let t = match photo { Some(s) => { let t = tone::readable(Theme { sheet: (sheet, THROUGH), ..t }, Some(s.ends)); Theme { sheet: (t.sheet.0, 1.0), ..t } } None => t };
        let t = tone::readable(t, None);
        if photo.is_some() { Theme { sheet: (t.sheet.0, 0.3), ends: Some(art::ends(&t)), ..t } } else { t }
    }
    /// As it is drawn over the desktop. `solid` = nothing shines through.
    pub fn dressed(&self, desktop: Option<&Seen>, solid: bool) -> Theme {
        let photo = self.picture().map(|p| p.1);
        let opacity = if solid { 100 } else if self.opacity > 0 { self.opacity.max(self.least()) } else { 0 };
        tone::dress_as(self.theme(), Choice { theme: usize::MAX, follow: false, accent: None, opacity }, photo.as_ref().or(desktop))
    }

    /// As it is stored, and written into a file.
    pub fn write(&self) -> String {
        let hex = |c: Option<u32>| c.map_or(String::new(), |c| format!("{c:06x}"));
        let mut out = format!("base={};first={:06x};second={:06x};pattern={};cells={};radius={};opacity={};ink={};accent={:06x};today={};decor={}", code(&BASES, self.base), self.colors[0], self.colors[1], code(&PATTERNS, self.pattern), code(&CELLS, self.cells), self.radius, self.opacity, hex(self.ink), self.accent, code(&MARKED, self.today), code(&DECORS, self.decor));
        if let Some((file, s)) = &self.photo { out += &format!(";photo={file};seen={},{},{},{},{:06x},{:06x}", s.light, s.chroma, s.hue, s.vivid, s.ends.0, s.ends.1) }
        out
    }
    /// What cannot be read is as in a new one.
    pub fn read(text: &str) -> Own {
        let mut o = Own::default();
        let hex = |v: &str| u32::from_str_radix(v, 16).ok().filter(|c| *c <= 0xffffff);
        let (mut file, mut seen) = (None, None);
        for (k, v) in text.split(';').filter_map(|p| p.split_once('=')) {
            match k {
                "base" => o.base = named(&BASES, v).unwrap_or_default(),
                "first" => o.colors[0] = hex(v).unwrap_or(o.colors[0]),
                "second" => o.colors[1] = hex(v).unwrap_or(o.colors[1]),
                "pattern" => o.pattern = named(&PATTERNS, v).unwrap_or(Art::None),
                "cells" => o.cells = named(&CELLS, v).unwrap_or_default(),
                "radius" => o.radius = v.parse().map_or(o.radius, |n: u32| n.min(ROUND)),
                "opacity" => o.opacity = v.parse().ok().filter(|n| (DENSE[0]..=100).contains(n)).unwrap_or(0),
                "ink" => o.ink = hex(v),
                "accent" => o.accent = hex(v).unwrap_or(o.accent),
                "today" => o.today = named(&MARKED, v).unwrap_or(Today::Block),
                "decor" => o.decor = named(&DECORS, v).unwrap_or(Art::None),
                "photo" => file = Some(v).filter(|f| is_photo(f)),
                "seen" => seen = (|| {
                    let p: Vec<&str> = v.split(',').collect();
                    let n = |i: usize, most: f32| p.get(i)?.parse::<f32>().ok().filter(|v| (0.0..=most).contains(v));
                    Some(Seen { light: n(0, 1.0)?, chroma: n(1, 0.5)?, hue: n(2, 360.0)?, vivid: n(3, 360.0)?, ends: (hex(p.get(4)?)?, hex(p.get(5)?)?) })
                })(),
                _ => {}
            }
        }
        o.photo = file.map(String::from).zip(seen);
        o
    }
}
/// A name that this program gives to a picture, and never a path.
pub fn is_photo(name: &str) -> bool { name.strip_suffix(".jpg").is_some_and(|n| n.len() == 32 && n.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))) }
/// A name on one line, not longer than can be shown.
pub fn name(text: &str) -> String { text.chars().filter(|c| !c.is_control()).take(NAME).collect::<String>().trim().into() }

/// The first line of a file with a theme.
const HEAD: &str = "playvas-calendar-theme 1";
/// A theme with its picture, for another computer.
pub fn pack(name: &str, own: &Own, picture: Option<&[u8]>) -> Vec<u8> {
    let own = if picture.is_some() { own.clone() } else { Own { photo: None, base: if own.base == Base::Photo { Base::Plain } else { own.base }, ..own.clone() } };
    let mut out = format!("{HEAD}\nname={name}\nvalue={}\n\n", own.write()).into_bytes();
    out.extend(picture.unwrap_or_default());
    out
}
/// Its name, what was chosen, and the bytes of its picture. Whoever reads it has to look at the picture anew.
pub fn unpack(bytes: &[u8]) -> Option<(String, Own, &[u8])> {
    let end = bytes.windows(2).take(4000).position(|w| w == b"\n\n")?;
    let mut lines = std::str::from_utf8(&bytes[..end]).ok()?.lines();
    if lines.next()? != HEAD { return None }
    let (mut called, mut own) = (String::new(), None);
    for l in lines { match l.split_once('=')? { ("name", v) => called = name(v), ("value", v) => own = Some(Own::read(v)), _ => {} } }
    Some((called, own?, &bytes[end + 2..]))
}
