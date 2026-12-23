//! Renders the calendar at any size without a window, and checks layouts with the real font.
//!   preview shot <output folder> <name:WxH[:scale[:text[:theme[:order of duties[:desktop picture]]]]]>...
//!   preview icon <output folder>
//!   preview panel <output folder> [scale]
//!   preview check
//!   preview contrast
#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use playvas_calendar_core::{audit::audit, date::Date, layout::*, place::Area, sample, theme::*, tone::{self, Choice, Fit}};
    use playvas_calendar_render::*;
    use std::{path::PathBuf, time::Instant};
    init()?;
    let args: Vec<String> = std::env::args().collect();
    let all = Fonts::new()?;
    let fonts = &all;
    println!("bundled font: {}", if fonts.bundled() { "yes" } else { "no (Malgun Gothic)" });
    let o = Options::default();
    match args[1].as_str() {
        "shot" => {
            let canvas = Canvas::new()?;
            for spec in &args[3..] {
                let p: Vec<&str> = spec.split(':').collect();
                let (w, h) = p[1].split_once('x').ok_or("size is WxH")?;
                let num = |i: usize| p.get(i).and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
                let f = Frame { w: w.parse()?, h: h.parse()?, scale: num(2), text: num(3) };
                let theme = p.get(4).and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
                let c = p.get(5).filter(|o| !o.is_empty()).map_or_else(sample::december, |o| sample::on_duty(sample::december(), o));
                // The picture as wide and high as the calendar
                let back = p.get(6).map(|file| canvas.small(&PathBuf::from(&args[2]).join(file), 1920)).transpose()?;
                let at = |back: &Small, x: i32, y: i32| back.at(tone::source(Fit::Fill, back.real, Area { x: 0, y: 0, w: f.w, h: f.h }, x as f32 + 0.5, y as f32 + 0.5).unwrap_or_default());
                let seen = back.as_ref().and_then(|b| tone::look(&(0..48 * 48).map(|i| at(b, f.w * (i % 48) / 48, f.h * (i / 48) / 48)).collect::<Vec<_>>()));
                let theme = &tone::dress(Choice { theme, follow: true, accent: None, opacity: 0 }, seen.as_ref());
                let (o, fonts) = (Options { look: theme.look, ..o }, fonts.of(theme));
                let t = Instant::now();
                let l = compose(f, &c, &o, &fonts);
                let made = t.elapsed();
                let pic = canvas.draw(&l, &all, theme, f)?;
                println!("{:<12} {:>4}x{:<4} {:?} weeks:{} list:{} text:{:.1}px layout:{:.1}ms draw:{:.1}ms problems:{}", p[0], f.w, f.h, l.detail, l.weeks, l.list, l.body_px, made.as_secs_f64() * 1e3, (t.elapsed() - made).as_secs_f64() * 1e3, audit(&l, f, &c, &o, &fonts).len());
                let mut pixels = vec![0u8; (pic.w * pic.h * 4) as usize];
                pic.copy_to(&mut pixels)?;
                if let Some(b) = &back { for (i, p) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    let under = at(b, i as i32 % f.w, i as i32 / f.w).to_le_bytes();
                    for k in 0..3 { p[k] = (p[k] as u32 + under[k] as u32 * (255 - p[3] as u32) / 255) as u8 }
                    p[3] = 255;
                } }
                canvas.save(&canvas.picture(pic.w, pic.h, &pixels)?, &PathBuf::from(&args[2]).join(format!("{}.png", p[0])))?;
            }
        }
        "icon" => {
            let canvas = Canvas::new()?;
            for px in [16, 20, 24, 32, 48, 128] { for day in [Some(1), Some(23), None] {
                canvas.save(&canvas.day_icon(px, day, fonts)?, &PathBuf::from(&args[2]).join(format!("icon-{px}-{}.png", day.unwrap_or(0))))?;
            } }
        }
        "panel" => {
            use playvas_calendar_core::{duty::{self, Duties}, find::find, panel::{self, Found}, settings::{self, Act, PAGES, State}};
            let canvas = Canvas::new()?;
            let scale = args.get(3).map_or(Ok(1.0), |s| s.parse::<f32>())?;
            let seen = |c: u32| tone::look(&[c]);
            let save = |name: String, shapes: &[Shape], pictures: &[Picture], w: f32, h: f32| canvas.save(&canvas.shapes(shapes, pictures, fonts, &THEMES[0], w as u32, h as u32, scale)?, &PathBuf::from(&args[2]).join(name + ".png"));
            let today = Date::new(2026, 12, 23).unwrap();
            let mut duties = Duties::default();
            duties.set(duty::read("주간 주간 야간 야간 비번 휴무"), today, None);
            for (name, dark, desktop) in [("dark", true, 0x4f7a56), ("light", false, 0xe6ebe4)] {
                let s = State {
                    today, start: true, visible: true, locked: false, week_start: 0, text: 100, weeks: 0, dim_past: true, lunar: 1, terms: true, week_numbers: false, ddays: true, saturday_blue: false, theme: 0, follow: true, accent: None, opacity: 0, dense: 86, least: 80, dark, desktop, color: 4,
                    duties: duties.clone(), duties_on: true, usable: (true, false), remind: true, again: 10, several: false, backups: (0..9).map(|n| settings::Backup { day: today.add(-(n % 7)), before: (n > 6).then_some((15, 47)), file: format!("{n}") }).collect(), ask: Some(Act::Restore("1".into())), version: env!("CARGO_PKG_VERSION").into(),
                };
                let pictures = canvas.small_calendars(fonts, &sample::december(), scale, |theme| { let t = tone::dress(Choice { theme, follow: true, accent: None, opacity: 0 }, seen(desktop).as_ref()); (t, Options { look: t.look, ..o }) });
                for (i, _) in PAGES.iter().enumerate() {
                    let p = settings::compose(scale, fonts, &s, i, 0.0);
                    save(format!("settings-{name}-{i}"), &p.shapes, &pictures, (panel::SETTINGS.0 * scale).round(), (panel::SETTINGS.1 * scale).round())?;
                }
            }
            let lines: Vec<Found> = [("2026-12-24 목", "헬스", "19:30"), ("2026-12-17 목", "헬스", "19:30"), ("2026-11-19 목", "헬스 등록 연장", ""), ("2026-10-02 금", "회사 근처 새로 생긴 헬스장 위치와 가격 알아보고 비교하기", "18:00")].into_iter().cycle().take(20).enumerate()
                .map(|(i, (d, t, r))| Found { date: d.into(), title: t.into(), at: find(t, "헬스").unwrap(), right: r.into(), color: PALETTE[i % 7] }).collect();
            for (name, n) in [("search", 20), ("search-few", 3), ("search-none", 0)] {
                let (p, h) = panel::search(scale, fonts, panel::shade(n != 3), &[("전체", true, 100), ("일정", false, 101), ("할 일", false, 102), ("D-day", false, 103)], &lines[..n], |i| i, 0, 0, true);
                save(name.into(), &p.shapes, &[], (panel::SEARCH * scale).round(), h)?;
            }
        }
        "contrast" => {
            // The rules are tested in `core`. This shows the numbers.
            for n in SHOWN {
                let t = tone::dress(Choice { theme: n, follow: false, accent: None, opacity: 0 }, None);
                let worst: Vec<_> = contrasts(&t, 0).into_iter().zip(contrasts(&t, 0xffffff)).map(|(a, b)| (a.0, a.1.min(b.1), a.2)).collect();
                println!("{} at {:.0}%: {}", t.name, t.sheet.1 * 100.0, worst.iter().map(|(n, v, min)| format!("{n} {v:.1}{}", if v < min { " (low)" } else { "" })).collect::<Vec<_>>().join(", "));
                if worst.iter().any(|(_, v, min)| v < min) { std::process::exit(1) }
            }
        }
        "check" => {
            let day = |y, m, d| Date::new(y, m, d).unwrap();
            let list = [sample::december(), sample::crowded(2026, 5, day(2026, 5, 24)), sample::crowded(2027, 2, day(2027, 2, 9)), sample::on_duty(sample::crowded(2026, 5, day(2026, 5, 24)), "주간 주간 야간 야간 비번 휴무")];
            let (mut n, mut wrong) = (0, 0);
            for theme in &THEMES { let (fonts, o) = (fonts.of(theme), Options { look: theme.look, ..o }); for c in &list { for scale in [1.0, 1.25, 1.5, 2.0] { for text in [0.85, 1.0, 1.4] { for w in (170..2600).step_by(97) { for h in (130..1500).step_by(71) {
                let f = Frame { w: (w as f32 * scale) as i32, h: (h as f32 * scale) as i32, scale, text };
                let bad = audit(&compose(f, c, &o, &fonts), f, c, &o, &fonts);
                n += 1;
                if !bad.is_empty() { wrong += 1; if wrong <= 5 { println!("{} {f:?} {:?}", theme.name, &bad[..bad.len().min(3)]) } }
            } } } } } }
            println!("sizes checked with the real font: {n}, problems: {wrong}");
            if wrong > 0 { std::process::exit(1) }
        }
        other => return Err(format!("unknown command {other}").into()),
    }
    Ok(())
}
#[cfg(not(windows))]
fn main() { eprintln!("runs on Windows only"); }
