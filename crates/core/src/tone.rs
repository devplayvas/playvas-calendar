//! Colours that follow the desktop: what lies behind the calendar becomes a few numbers, and these become the colours of a theme.
use crate::{art::{Ground, ends}, layout::Look, place::Area, theme::*};

/// What the desktop looks like where the calendar is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Seen {
    /// Average in OKLab: lightness 0–1, chroma, hue in degrees.
    pub light: f32, pub chroma: f32, pub hue: f32,
    /// The most vivid hue.
    pub vivid: f32,
    /// A dark and a bright colour of it, for the contrast.
    pub ends: (u32, u32),
}

fn linear(v: f32) -> f32 { if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }
fn oklab(rgb: u32) -> [f32; 3] {
    let f = |s: u32| linear(((rgb >> s) & 255) as f32 / 255.0);
    let (r, g, b) = (f(16), f(8), f(0));
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s]
}
fn hue(a: f32, b: f32) -> f32 { b.atan2(a).to_degrees().rem_euclid(360.0) }
/// Colour from lightness, chroma and hue. A chroma that the screen cannot show is lowered.
pub fn oklch(light: f32, chroma: f32, hue: f32) -> u32 {
    let (sin, cos) = hue.to_radians().sin_cos();
    let at = |c: f32| {
        let (a, b) = (c * cos, c * sin);
        let l = (light + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
        let m = (light - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
        let s = (light - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
        [4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s, -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s, -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s]
    };
    let shown = |c: f32| at(c).iter().all(|v| (-0.0005..=1.0005).contains(v));
    let mut c = chroma;
    while c > 0.001 && !shown(c) { c *= 0.95 }
    at(c).iter().fold(0, |rgb, v| {
        let v = v.clamp(0.0, 1.0);
        let v = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        rgb << 8 | (v * 255.0).round() as u32
    })
}

/// `None` without any colours.
pub fn look(colors: &[u32]) -> Option<Seen> {
    if colors.is_empty() { return None }
    let labs: Vec<[f32; 3]> = colors.iter().map(|c| oklab(*c)).collect();
    let mean = |i: usize| labs.iter().map(|l| l[i]).sum::<f32>() / labs.len() as f32;
    let (light, a, b) = (mean(0), mean(1), mean(2));
    // Weighted by the square of the chroma, so that a few vivid places count more than a grey sky
    let mut hues = [0.0f32; 36];
    for l in &labs { hues[(hue(l[1], l[2]) / 10.0) as usize % 36] += l[1] * l[1] + l[2] * l[2] }
    let wide = |i: usize| hues[i] + 0.5 * (hues[(i + 1) % 36] + hues[(i + 35) % 36]);
    let most = (0..36).fold(0, |m, i| if wide(i) > wide(m) { i } else { m });
    let mut by_light: Vec<usize> = (0..labs.len()).collect();
    by_light.sort_by(|x, y| labs[*x][0].total_cmp(&labs[*y][0]));
    let end = |part: f32| colors[by_light[((labs.len() - 1) as f32 * part).round() as usize]];
    Some(Seen { light, chroma: a.hypot(b), hue: hue(a, b), vivid: most as f32 * 10.0 + 5.0, ends: (end(0.03), end(0.97)) })
}

/// Hues that can be chosen for the accent. None of them is near the red of holidays.
pub const ACCENTS: [f32; 5] = [155.0, 190.0, 245.0, 300.0, 78.0];
/// Shown in the settings for them.
pub fn swatch(hue: f32, dark: bool) -> u32 { accent(hue, dark, 0.115) }
fn accent(hue: f32, dark: bool, chroma: f32) -> u32 { if dark { oklch(0.84, chroma, hue) } else { oklch(0.47, chroma.min(0.1), hue) } }

/// What the user has chosen about the colours.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Choice { pub theme: usize, /// Glass takes the colours of the desktop, and Line turns light on a light one.
    pub follow: bool, /// Position in `ACCENTS`
    pub accent: Option<usize>, /// In percent, 0 = that of the theme
    pub opacity: u32 }

/// The theme as it is drawn. Without a chosen opacity the sheet gets as dense as readable text needs.
pub fn dress(c: Choice, seen: Option<&Seen>) -> Theme {
    dress_as(THEMES[c.theme % THEMES.len()], c, seen)
}
/// The same for a theme of the user.
pub fn dress_as(mut t: Theme, c: Choice, seen: Option<&Seen>) -> Theme {
    if let Some(s) = seen.filter(|_| c.follow) {
        // Almost without colour
        let grey = s.chroma < 0.006;
        let bright = s.light > 0.86;
        match c.theme {
            GLASS => {
                let tint = if grey { 0.0 } else { (0.014 + s.chroma * 0.35).min(0.034) };
                // Pinks, reds and oranges would look like holidays
                let vivid = if s.vivid >= 325.0 || s.vivid < 62.0 { 78.0 } else { s.vivid };
                let own = Theme { on_red: 0x2b0508, ..t };
                t = if bright {
                    Theme { sheet: (oklch(0.975, tint * 0.35, s.hue), 0.93), ink: oklch(0.26, tint * 0.7, s.hue), sub: oklch(0.47, tint * 0.7, s.hue), red: 0xb3261a, blue: 0x2459a6, accent: if grey { 0x1d6b58 } else { accent(vivid, false, 0.1) }, on_accent: 0xffffff, on_red: 0xffffff, line: (0, 0.12), ..own }
                } else {
                    Theme { sheet: (oklch(0.25, tint, s.hue), 0.86), ink: oklch(0.965, 0.006, s.hue), sub: oklch(0.81, tint.min(0.03), s.hue), red: 0xff9286, blue: 0x9cc4ff, accent: accent(vivid, true, if grey { 0.03 } else { 0.115 }), on_accent: oklch(0.24, 0.04, vivid), ..own }
                };
            }
            LINE if bright => t = Theme { sheet: (0xffffff, 0.3), ink: 0x1c2126, sub: 0x4b545e, red: 0xb3261a, blue: 0x1f4f94, accent: 0x1c2126, on_accent: 0xffffff, on_red: 0xffffff, line: (0, 0.33), shadow: false, ..t },
            _ => {}
        }
    }
    if let Some(h) = c.accent.and_then(|n| ACCENTS.get(n)) {
        let dark = t.dark();
        (t.accent, t.on_accent) = (accent(*h, dark, 0.115), if dark { oklch(0.24, 0.04, *h) } else { 0xffffff });
        // Deeper where the sheet is not as light as paper
        let (mut light, sheet) = (0.47, mix(t.ends().0, t.accent, t.tint(crate::layout::Tone::Today).1));
        let (mut bright, over) = (0.84, mix(t.ends().1, t.accent, t.tint(crate::layout::Tone::Today).1));
        while dark && bright < 0.96 && contrast(t.accent, over) < 4.2 { bright += 0.02; t.accent = oklch(bright, 0.115, *h) }
        while !dark && light > 0.2 && contrast(t.accent, sheet) < 4.6 { light -= 0.02; t.accent = oklch(light, 0.1, *h) }
    }
    if c.opacity > 0 {
        t.sheet.1 = (c.opacity.max(t.least_opacity()).min(100)) as f32 / 100.0;
    } else {
        let backs = seen.map_or([0, 0xffffff], |s| [s.ends.0, s.ends.1]);
        while t.sheet.1 < 1.0 && backs.iter().any(|b| contrasts(&t, *b).iter().any(|(_, v, least)| v < least)) { t.sheet.1 = (t.sheet.1 + 0.02).min(1.0) }
    }
    t
}

/// The same theme with as little change to the lightness of its colours as readable text needs. Red stays red.
/// `over` = the darkest and the lightest colour behind a sheet that lets something shine through.
pub fn readable(mut t: Theme, over: Option<(u32, u32)>) -> Theme {
    let backs = over.map_or([0, 0], |o| [o.0, o.1]);
    let step = |c: u32, by: f32| look(&[c]).map_or(c, |s| oklch((s.light + by).clamp(0.0, 1.0), s.chroma, s.hue));
    let by = if t.dark() { 0.01 } else { -0.01 };
    t.ends = Some(ends(&t));
    // What cannot be better must not keep the rest from it
    let mut lost: Vec<String> = Vec::new();
    for _ in 0..800 {
        let low = backs.iter().flat_map(|b| contrasts(&t, *b)).filter(|(name, v, least)| v < least && !lost.iter().any(|l| *l == **name)).min_by(|a, b| (a.1 / a.2).total_cmp(&(b.1 / b.2)));
        let Some((name, ..)) = low else { break };
        let (before, ground) = ((t.sheet.0, t.ink, t.accent, t.red), t.ground);
        if name.starts_with("number of today") {
            let (on, mark) = if name.ends_with("red day") { (&mut t.on_red, t.red) } else { (&mut t.on_accent, t.accent) };
            *on = if contrast(0xffffff, mark) > contrast(0x101010, mark) { 0xffffff } else { 0x101010 };
            if contrast(*on, mark) >= 4.5 { continue }
        }
        let color = match name.rsplit(' ').next() { _ if name == "number of today" => Some(&mut t.accent), _ if name.ends_with("red day") => Some(&mut t.red), Some("secondary") => Some(&mut t.sub), Some("accent") => Some(&mut t.accent), Some("red" | "holiday") => Some(&mut t.red), Some("blue") => Some(&mut t.blue), Some("mark" | "bar") => None, _ => Some(&mut t.ink) };
        let red = name.ends_with("red day") || matches!(name.rsplit(' ').next(), Some("red" | "holiday"));
        let moved = color.is_some_and(|c| { let new = step(*c, by); let ok = new != *c && (!red || reddish(new)); if ok { *c = new } ok });
        // As far as it goes: now the sheet makes way
        if !moved {
            t.sheet.0 = step(t.sheet.0, -by);
            if let Ground::Shade { colors, .. } = &mut t.ground { for c in colors { *c = step(*c, -by) } }
        }
        // The drawings are made of these
        let same = before == (t.sheet.0, t.ink, t.accent, t.red) && ground == t.ground;
        if same && !moved { lost.push(name.to_string()) }
        if !same { t.ends = Some(ends(&t)) }
    }
    t
}

/// The colours that Windows uses for high contrast.
pub struct Plain { pub back: u32, pub ink: u32, pub sub: u32, pub mark: u32, pub on_mark: u32 }
/// A theme of those colours, with a red for the days off that can be read on them.
pub fn plain(p: &Plain) -> Theme {
    // The mark is made to lie behind text and can be hard to read as text itself
    let (accent, on_accent) = if contrast(p.mark, p.back) >= 4.6 { (p.mark, p.on_mark) } else { (p.ink, p.back) };
    let with = |red| Theme { sheet: (p.back, 1.0), ink: p.ink, sub: p.sub, red, blue: p.ink, accent, on_accent, on_red: p.back, line: (p.ink, 1.0), shadow: false, look: Look { columns: true, radius: 0.0, ..THEMES[GLASS].look }, ..THEMES[GLASS] };
    let worst = |t: &Theme| contrasts(t, p.back).iter().filter(|c| c.0.contains("red") || c.0.contains("holiday")).map(|(_, v, least)| v / least).fold(f32::MAX, f32::min);
    let all = [0xff6b57, 0xff9d92, 0xffc0b8, 0xb3261a, 0x8a1008].map(with);
    all.iter().copied().find(|t| worst(t) >= 1.0).unwrap_or_else(|| all.into_iter().max_by(|a, b| worst(a).total_cmp(&worst(b))).expect("there are some"))
}

/// How Windows puts a picture on the desktop.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fit { Center, Tile, Stretch, Fit, Fill, /// One picture over all monitors
    Span }
/// Where in a picture of `size` pixels a point of the monitor lies, both from 0 to 1. `None` = beside the picture.
pub fn source(fit: Fit, size: (f32, f32), monitor: Area, x: f32, y: f32) -> Option<(f32, f32)> {
    let (w, h) = (monitor.w as f32, monitor.h as f32);
    let (x, y) = (x - monitor.x as f32, y - monitor.y as f32);
    let at = |scale: (f32, f32)| ((x - w / 2.0) / (size.0 * scale.0) + 0.5, (y - h / 2.0) / (size.1 * scale.1) + 0.5);
    let (sx, sy) = (w / size.0, h / size.1);
    let p = match fit {
        Fit::Tile => ((x / size.0).rem_euclid(1.0), (y / size.1).rem_euclid(1.0)),
        Fit::Center => at((1.0, 1.0)),
        Fit::Stretch => at((sx, sy)),
        Fit::Fit => at((sx.min(sy), sx.min(sy))),
        Fit::Fill | Fit::Span => at((sx.max(sy), sx.max(sy))),
    };
    ((0.0..1.0).contains(&p.0) && (0.0..1.0).contains(&p.1)).then_some(p)
}
