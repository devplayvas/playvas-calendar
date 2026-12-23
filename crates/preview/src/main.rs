//! Renders the calendar at any size without a window, and checks layouts with the real font.
//!   preview shot <output folder> <name:WxH[:scale[:text[:theme[:order of duties]]]]>...
//!   preview icon <output folder>
//!   preview panel <output folder> [scale]
//!   preview check
//!   preview contrast
#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use playvas_calendar_core::{audit::audit, date::Date, layout::*, sample};
    use playvas_calendar_render::*;
    use std::{path::PathBuf, time::Instant};
    init()?;
    let args: Vec<String> = std::env::args().collect();
    let fonts = Fonts::new()?;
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
                let theme = &THEMES[p.get(4).and_then(|v| v.parse::<usize>().ok()).unwrap_or(0)];
                let c = p.get(5).map_or_else(sample::december, |o| sample::on_duty(sample::december(), o));
                let t = Instant::now();
                let l = compose(f, &c, &o, &fonts);
                let made = t.elapsed();
                let pic = canvas.draw(&l, &fonts, theme, f)?;
                println!("{:<12} {:>4}x{:<4} {:?} weeks:{} list:{} text:{:.1}px layout:{:.1}ms draw:{:.1}ms problems:{}", p[0], f.w, f.h, l.detail, l.weeks, l.list, l.body_px, made.as_secs_f64() * 1e3, (t.elapsed() - made).as_secs_f64() * 1e3, audit(&l, f, &c, &o, &fonts).len());
                canvas.save(&pic, &PathBuf::from(&args[2]).join(format!("{}.png", p[0])))?;
            }
        }
        "icon" => {
            let canvas = Canvas::new()?;
            for px in [16, 20, 24, 32, 48, 128] { for day in [Some(1), Some(23), None] {
                canvas.save(&canvas.day_icon(px, day, &fonts)?, &PathBuf::from(&args[2]).join(format!("icon-{px}-{}.png", day.unwrap_or(0))))?;
            } }
        }
        "panel" => {
            use playvas_calendar_core::{duty::{self, Duties}, find::find, panel::{self, Found}, settings::{self, Act, PAGES, State}};
            let canvas = Canvas::new()?;
            let scale = args.get(3).map_or(Ok(1.0), |s| s.parse::<f32>())?;
            let save = |name: String, shapes: &[Shape], w: f32, h: f32| canvas.save(&canvas.shapes(shapes, &fonts, &THEMES[0], w as u32, h as u32, scale)?, &PathBuf::from(&args[2]).join(name + ".png"));
            let today = Date::new(2026, 12, 23).unwrap();
            let mut duties = Duties::default();
            duties.set(duty::read("주간 주간 야간 야간 비번 휴무"), today, None);
            let s = State {
                today, start: true, visible: true, locked: false, week_start: 0, text: 100, weeks: 0, lunar: true, terms: true, ddays: true, saturday_blue: false, theme: 0, opacity: 0, color: 4,
                duties, duties_on: true, usable: (true, false), remind: true, again: 10, several: false, backups: (0..9).map(|n| settings::Backup { day: today.add(-(n % 7)), before: (n > 6).then_some((15, 47)), file: format!("{n}") }).collect(), ask: Some(Act::Restore("1".into())), version: env!("CARGO_PKG_VERSION").into(),
            };
            for (i, _) in PAGES.iter().enumerate() {
                let p = settings::compose(scale, &fonts, &s, i, PALETTE, 0.0);
                save(format!("settings-{i}"), &p.shapes, (panel::SETTINGS.0 * scale).round(), (panel::SETTINGS.1 * scale).round())?;
            }
            let lines: Vec<Found> = [("2026-12-24 목", "헬스", "19:30"), ("2026-12-17 목", "헬스", "19:30"), ("2026-11-19 목", "헬스 등록 연장", ""), ("2026-10-02 금", "회사 근처 새로 생긴 헬스장 위치와 가격 알아보고 비교하기", "18:00")].into_iter().cycle().take(20).enumerate()
                .map(|(i, (d, t, r))| Found { date: d.into(), title: t.into(), at: find(t, "헬스").unwrap(), right: r.into(), color: PALETTE[i % 7] }).collect();
            for (name, n) in [("search", 20), ("search-few", 3), ("search-none", 0)] {
                let (p, h) = panel::search(scale, &fonts, &[("전체", true, 100), ("일정", false, 101), ("할 일", false, 102), ("D-day", false, 103)], &lines[..n], |i| i, 0, 0, true);
                save(name.into(), &p.shapes, (panel::SEARCH * scale).round(), h)?;
            }
        }
        "contrast" => {
            let mut low = false;
            for t in &THEMES {
                for (name, back) in [("white", 0xffffff), ("grey", 0x808080), ("black", 0x000000)] {
                    let all = contrasts(t, back);
                    println!("{} on {name}: {}", t.name, all.iter().map(|(n, v, min)| format!("{n} {v:.1}{}", if v < min { " (low)" } else { "" })).collect::<Vec<_>>().join(", "));
                    low |= all.iter().any(|(_, v, min)| v < min);
                }
            }
            // The lowest opacity that can be chosen
            let least = playvas_calendar_core::settings::OPACITIES.into_iter().filter(|o| *o > 0).min().unwrap_or(100) as f32 / 100.0;
            for t in &THEMES { for back in [0xffffff, 0x808080, 0x000000] { for (ink, panel) in [(t.ink, t.cell), (t.sub, t.cell), (t.red, t.cell), (t.red, t.holiday)] {
                let v = contrast(ink, (panel.0, least), back);
                if v < 3.0 { println!("{} at the lowest opacity on {back:06x}: {v:.1} (low)", t.name); low = true }
            } } }
            if low { println!("contrast below the minimum"); std::process::exit(1) }
        }
        "check" => {
            let day = |y, m, d| Date::new(y, m, d).unwrap();
            let list = [sample::december(), sample::crowded(2026, 5, day(2026, 5, 24)), sample::crowded(2027, 2, day(2027, 2, 9)), sample::on_duty(sample::crowded(2026, 5, day(2026, 5, 24)), "주간 주간 야간 야간 비번 휴무")];
            let (mut n, mut wrong) = (0, 0);
            for c in &list { for scale in [1.0, 1.25, 1.5, 2.0] { for text in [0.85, 1.0, 1.4] { for w in (170..2600).step_by(61) { for h in (130..1500).step_by(53) {
                let f = Frame { w: (w as f32 * scale) as i32, h: (h as f32 * scale) as i32, scale, text };
                let bad = audit(&compose(f, c, &o, &fonts), f, c, &o, &fonts);
                n += 1;
                if !bad.is_empty() { wrong += 1; if wrong <= 5 { println!("{f:?} {:?}", &bad[..bad.len().min(3)]) } }
            } } } } }
            println!("sizes checked with the real font: {n}, problems: {wrong}");
            if wrong > 0 { std::process::exit(1) }
        }
        other => return Err(format!("unknown command {other}").into()),
    }
    Ok(())
}
#[cfg(not(windows))]
fn main() { eprintln!("runs on Windows only"); }
