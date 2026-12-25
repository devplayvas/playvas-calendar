use playvas_calendar_core::{style::{COLORS, Wash, on}, place::Area, theme::*, tone::*};

/// Repeatable numbers from 0 to 1.
struct Dice(u64);
impl Dice { fn roll(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 % 100_000) as f32 / 100_000.0 } }

/// Made-up desktops: one colour, dark, light, and several colours next to each other.
fn desktops() -> Vec<Vec<u32>> {
    let mut d = Dice(20_261_223);
    let mut all: Vec<Vec<u32>> = [0x000000, 0xffffff, 0x808080, 0xf2f3f4, 0xff0000, 0x00ff00, 0x0000ff, 0xffff00, 0xc0c0c0, 0x0078d7].iter().map(|c| vec![*c]).collect();
    for n in 0..320 {
        let (from, wide) = match n % 4 { 0 => (0.0, 0.35), 1 => (0.75, 0.25), 2 => (0.3, 0.4), _ => (0.0, 1.0) };
        let colors: Vec<(f32, f32, f32)> = (0..1 + n % 5).map(|_| (from + d.roll() * wide, d.roll() * 0.25, d.roll() * 360.0)).collect();
        all.push((0..500).map(|_| { let c = colors[(d.roll() * colors.len() as f32) as usize % colors.len()]; oklch((c.0 + (d.roll() - 0.5) * 0.1).clamp(0.0, 1.0), c.1, c.2) }).collect());
    }
    all
}
fn low(t: &Theme, back: u32) -> Vec<String> { contrasts(t, back).into_iter().filter(|(_, v, least)| v < least).map(|(n, v, least)| format!("{} on {back:06x}: {n} {v:.2} < {least}", t.name)).collect() }

#[test]
fn every_theme_can_be_read_on_every_desktop() {
    let mut bad = Vec::new();
    for (n, pixels) in desktops().iter().enumerate() {
        let seen = look(pixels).unwrap();
        for theme in 0..THEMES.len() { for follow in [true, false] { for accent in [None, Some(0), Some(1), Some(2), Some(3), Some(4)] {
            let t = dress(Choice { theme, follow, accent, opacity: 0 }, Some(&seen));
            for back in [seen.ends.0, seen.ends.1] { bad.extend(low(&t, back).into_iter().map(|b| format!("desktop {n} follow {follow} accent {accent:?} opacity {:.2} {b}", t.sheet.1))) }
        } } }
    }
    assert!(bad.is_empty(), "{}\n{}", bad.len(), bad.iter().step_by((bad.len() / 30).max(1)).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn an_unknown_desktop_may_be_black_or_white() {
    let bad: Vec<_> = (0..THEMES.len()).flat_map(|theme| { let t = dress(Choice { theme, follow: true, accent: None, opacity: 0 }, None); [low(&t, 0), low(&t, 0xffffff)].concat() }).collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    // Themes with a sheet of their own keep it as it is
    for theme in [0, 1, 2, 4, 5] { assert_eq!(dress(Choice { theme, follow: true, accent: None, opacity: 0 }, None), THEMES[theme]) }
}

#[test]
fn red_days_stay_readable_at_every_opacity_that_can_be_chosen() {
    for theme in [0, 1, 2, 4, 5] { let t = dress(Choice { theme, follow: false, accent: None, opacity: 1 }, None); for back in [0, 0x808080, 0xffffff] {
        assert_eq!(t.sheet.1, 0.8);
        for (name, v, _) in contrasts(&t, back) { if ["red", "text", "holiday"].contains(&name) { assert!(v >= 3.0, "{} {name} on {back:06x}: {v:.2}", t.name) } }
    } }
}

#[test]
fn colours_follow_the_desktop() {
    let hues = |c: u32| { let s = look(&[c]).unwrap(); (s.hue, s.chroma) };
    let glass = |pixels: &[u32]| dress(Choice { theme: GLASS, follow: true, accent: None, opacity: 0 }, look(pixels).as_ref());
    // A green desktop
    let t = glass(&[oklch(0.5, 0.1, 150.0); 9]);
    assert!(t.dark() && (hues(t.accent).0 - 155.0).abs() < 8.0 && (hues(t.sheet.0).0 - 150.0).abs() < 8.0, "{:?} {:?}", hues(t.accent), hues(t.sheet.0));
    // Pinks, reds and oranges give way to yellow
    for h in [328.0, 352.0, 5.0, 28.0, 55.0] { let t = glass(&[oklch(0.6, 0.15, h); 9]); assert!((hues(t.accent).0 - 78.0).abs() < 8.0, "{h} → {:?}", hues(t.accent)) }
    // Light desktops get a light sheet, grey ones no colour
    assert!(!glass(&[0xf2f3f4]).dark() && glass(&[0x808080]).dark() && hues(glass(&[0x808080]).sheet.0).1 < 0.006);
    // Few vivid places count more than much grey
    let mut mixed = vec![0x707478; 90];
    mixed.extend([oklch(0.7, 0.2, 245.0); 10]);
    assert!((hues(glass(&mixed).accent).0 - 245.0).abs() < 10.0);
    assert!(look(&[]).is_none());
    // Line turns, the others do not
    let line = |c| dress(Choice { theme: LINE, follow: true, accent: None, opacity: 0 }, look(&[c]).as_ref());
    assert!(line(0x202830).dark() && !line(0xf4f4f4).dark() && line(0x202830).sheet.1 < 0.4 && line(0xf4f4f4).sheet.1 < 0.4);
}

#[test]
fn colours_survive_the_way_there_and_back() {
    for c in [0x000000, 0xffffff, 0x8fd6a0, 0x123456, 0xff0000, 0x00ff00, 0x0000ff, 0xc0a080] {
        let s = look(&[c]).unwrap();
        let back = oklch(s.light, s.chroma, s.hue);
        for shift in [0, 8, 16] { assert!(((c >> shift & 255) as i32 - (back >> shift & 255) as i32).abs() <= 2, "{c:06x} → {back:06x}") }
    }
}

#[test]
fn places_in_the_picture() {
    let m = Area { x: 1920, y: 0, w: 1920, h: 1080 };
    let near = |a: Option<(f32, f32)>, b: (f32, f32)| a.is_some_and(|a| (a.0 - b.0).abs() < 0.001 && (a.1 - b.1).abs() < 0.001);
    let (cx, cy) = (1920.0 + 960.0, 540.0);
    for fit in [Fit::Center, Fit::Stretch, Fit::Fit, Fit::Fill, Fit::Span] { assert!(near(source(fit, (4000.0, 3000.0), m, cx, cy), (0.5, 0.5)), "{fit:?}") }
    // A picture that is taller than the monitor loses its upper and lower part
    assert!(near(source(Fit::Fill, (4000.0, 3000.0), m, 1920.0, 0.0), (0.0, 0.125)));
    // It leaves room at the sides when all of it is shown
    assert!(source(Fit::Fit, (4000.0, 3000.0), m, 1921.0, 540.0).is_none());
    assert!(near(source(Fit::Stretch, (4000.0, 3000.0), m, 1920.0 + 480.0, 270.0), (0.25, 0.25)));
    assert!(source(Fit::Center, (100.0, 100.0), m, 1930.0, 10.0).is_none() && near(source(Fit::Center, (100.0, 100.0), m, cx + 25.0, cy), (0.75, 0.5)));
    assert!(near(source(Fit::Tile, (100.0, 50.0), m, 1920.0 + 250.0, 60.0), (0.5, 0.2)));
}

#[test]
fn the_sheet_is_only_as_dense_as_it_has_to_be() {
    let mut by_theme = [[0.0f32; 4]; 2];
    let mut n = [0.0f32; 4];
    for (i, pixels) in desktops().iter().enumerate().skip(10) {
        let seen = look(pixels).unwrap();
        n[(i - 10) % 4] += 1.0;
        for (k, theme) in [GLASS, LINE].into_iter().enumerate() { by_theme[k][(i - 10) % 4] += dress(Choice { theme, follow: true, accent: None, opacity: 0 }, Some(&seen)).sheet.1 }
    }
    let mean = by_theme.map(|t| std::array::from_fn::<f32, 4, _>(|i| t[i] / n[i]));
    println!("dark, light, medium, mixed desktops: glass {:.2?}, line {:.2?}", mean[0], mean[1]);
    assert!(mean[0].iter().all(|a| *a < 0.94) && mean[1][0] < 0.4 && mean[1][2] < 0.75, "{mean:?}");
}

#[test]
fn only_days_off_are_red() {
    for pixels in desktops() { let seen = look(&pixels); for theme in 0..THEMES.len() { for accent in [None, Some(0), Some(1), Some(2), Some(3), Some(4)] {
        let t = dress(Choice { theme, follow: true, accent, opacity: 0 }, seen.as_ref());
        assert!(!reddish(t.note()) && (reddish(THEMES[theme].accent) && accent.is_none() || !reddish(t.accent)) && !reddish(t.ink) && !reddish(t.sub) && !reddish(t.blue), "{} {accent:?} {:06x}", t.name, t.note());
        assert!(t.name == "선" || reddish(t.red), "{} {:06x}", t.name, t.red);
    } } }
}

#[test]
fn high_contrast_can_be_read() {
    // Back, text, mark and the text on it, close to the colours that Windows has for it
    for (back, ink, mark, on_mark) in [(0x000000, 0xffff00, 0x008000, 0xffffff), (0x000000, 0x00ff00, 0x0000ff, 0xffffff), (0x000000, 0xffffff, 0x1aebff, 0x000000), (0xffffff, 0x000000, 0x37006e, 0xffffff),
        (0x202020, 0xffffff, 0x8ee3f0, 0x263b50), (0xfffaef, 0x3d3d3d, 0x903909, 0xfff5e3), (0x2d3236, 0xffffff, 0xa1bfde, 0x212d3b), (0x000000, 0xffffff, 0xd6b4fd, 0x2b2b2b)] {
        let t = plain(&Plain { back, ink, sub: ink, mark, on_mark });
        assert!(low(&t, back).is_empty() && look(&[t.red]).is_some_and(|s| s.chroma > 0.05), "{:06x} {:?}", t.red, low(&t, back));
    }
}

/// Colours of the user: on a day, for text, and behind a title.
#[test]
fn everything_can_be_read_on_and_in_every_colour() {
    let colours: Vec<u32> = COLORS.into_iter().chain((0..64u32).map(|n| (n >> 4) * 0x55_0000 + (n >> 2 & 3) * 0x5500 + (n & 3) * 0x55)).collect();
    let mut bad = Vec::new();
    for t in &THEMES { for back in [0, 0xffffff, 0x808080] {
        let sheet = mix(back, t.sheet.0, t.sheet.1);
        let read = |ink: u32, on: u32| contrast(ink, if t.shadow { mix(on, 0, SHADOW) } else { on });
        let dim = |ink: u32, on: u32| { let on = if t.shadow { mix(on, 0, SHADOW * FADED) } else { on }; contrast(mix(on, ink, FADED), on) };
        let mut least = |what: &str, v: f32, least: f32| if v < least - 0.02 { bad.push(format!("{} on {back:06x} {what}: {v:.2} < {least:.2}", t.name)) };
        for &c in &colours {
            for part in [100, 60, 10] {
                let wash = Wash { color: c, part };
                let (rgb, a) = t.wash(wash);
                assert!((0.0..=WASH + 0.001).contains(&a) && rgb == c);
                let on = mix(sheet, rgb, a);
                // As good as without a colour, where that is not good enough either
                let bare = |f: &dyn Fn(u32) -> f32, min: f32| min.min(f(sheet)).min(f(mix(if t.dark() { 0xffffff } else { 0 }, t.sheet.0, t.sheet.1)));
                for (what, ink, min) in [("text", t.ink, 4.5), ("secondary", t.sub, 3.0), ("red", t.red, 3.0)] {
                    least(&format!("{what} on {c:06x} {part}"), read(ink, on), bare(&|on| read(ink, on), min));
                    least(&format!("past {what} on {c:06x} {part}"), dim(ink, mix(sheet, rgb, a * FADED)), bare(&|on| dim(ink, on), if ink == t.ink { 3.0 } else { 2.3 }));
                }
                for m in 0..7 { least(&format!("mark {m} on {c:06x} {part}"), read(t.seen(t.mark(m), Some(wash), MARKS), on), MARKS.min(read(t.ink, on))); }
                least(&format!("text {c:06x} on {c:06x} {part}"), read(t.seen(c, Some(wash), TEXT), on), bare(&|on| read(t.ink, on), 4.5));
            }
            least(&format!("text {c:06x}"), read(t.seen(c, None, TEXT), sheet), 4.5f32.min(read(t.ink, sheet)));
            least(&format!("mark {c:06x}"), read(t.seen(c, None, OWN), sheet), 1.9);
            // Behind a title, and on a past day as well
            least(&format!("on {c:06x}"), contrast(on(c), c), 4.5);
            least(&format!("on past {c:06x}"), contrast(on(c), mix(sheet, c, FADED)), if COLORS.contains(&c) { 2.9 } else { 2.7 });
            least(&format!("whole day {c:06x}"), read(t.ink, mix(sheet, c, t.banded(c).1)), 4.5f32.min(read(t.ink, sheet)));
        }
    } }
    assert!(bad.is_empty(), "{}\n{}", bad.len(), bad.iter().step_by((bad.len() / 40).max(1)).cloned().collect::<Vec<_>>().join("\n"));
}
