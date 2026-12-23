//! Renders the calendar at any size without a window, and checks layouts with the real font.
//!   preview shot <output folder> <name:WxH[:scale[:text[:theme]]]>...
//!   preview icon <output folder>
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
            let c = sample::december();
            for spec in &args[3..] {
                let p: Vec<&str> = spec.split(':').collect();
                let (w, h) = p[1].split_once('x').ok_or("size is WxH")?;
                let num = |i: usize| p.get(i).and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
                let f = Frame { w: w.parse()?, h: h.parse()?, scale: num(2), text: num(3) };
                let theme = &THEMES[p.get(4).and_then(|v| v.parse::<usize>().ok()).unwrap_or(0)];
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
        "contrast" => {
            let mut low = false;
            for t in &THEMES {
                for (name, back) in [("white", 0xffffff), ("grey", 0x808080), ("black", 0x000000)] {
                    let all = contrasts(t, back);
                    println!("{} on {name}: {}", t.name, all.iter().map(|(n, v, min)| format!("{n} {v:.1}{}", if v < min { " (low)" } else { "" })).collect::<Vec<_>>().join(", "));
                    low |= all.iter().any(|(_, v, min)| v < min);
                }
            }
            if low { println!("contrast below the minimum"); std::process::exit(1) }
        }
        "check" => {
            let day = |y, m, d| Date::new(y, m, d).unwrap();
            let list = [sample::december(), sample::crowded(2026, 5, day(2026, 5, 24)), sample::crowded(2027, 2, day(2027, 2, 9))];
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
