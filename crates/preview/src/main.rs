//! Renders the calendar at any size without a window, and checks layouts with the real font.
//!   preview shot <output folder> <name:WxH[:scale[:text[:theme[:order of duties[:desktop picture[:rest]]]]]]>...
//!   preview icon <output folder>
//!   preview panel <output folder> [scale]
//!   preview check [number of a theme]
//!   preview contrast
//!   preview faces <folder with the typefaces> <output folder> <n> <of>: checks every typeface, the n-th of so many parts of the list
#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use playvas_calendar_core::{audit::audit, date::Date, layout::*, maker, own, place::Area, sample, theme::*, tone::{self, Choice, Fit}};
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
                let c = match p.get(5) { None | Some(&"") => sample::december(), Some(&"colours") => sample::colourful(), Some(&"dressed") => sample::dressed(sample::december()), Some(o) => sample::on_duty(sample::december(), o) };
                // The picture as wide and high as the calendar
                let back = p.get(6).filter(|f| !f.is_empty()).map(|file| canvas.small(&PathBuf::from(&args[2]).join(file), 1920)).transpose()?;
                let at = |back: &Small, x: i32, y: i32| back.at(tone::source(Fit::Fill, back.real, Area { x: 0, y: 0, w: f.w, h: f.h }, x as f32 + 0.5, y as f32 + 0.5).unwrap_or_default());
                let seen = back.as_ref().and_then(|b| tone::look(&(0..48 * 48).map(|i| at(b, f.w * (i % 48) / 48, f.h * (i / 48) / 48)).collect::<Vec<_>>()));
                let theme = &tone::dress(Choice { theme, follow: true, accent: None, opacity: 0 }, seen.as_ref());
                let (o, fonts) = (Options { look: theme.look, ..o }, fonts.of(theme));
                let t = Instant::now();
                let mut l = compose(f, &c, &o, &fonts);
                let made = t.elapsed();
                if p.get(7) == Some(&"rest") { l.rest(&o.look, f.scale) }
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
            use playvas_calendar_core::{day, sticker, duty::{self, Duties}, find::find, hotkey::HOTKEYS, panel::{self, Found}, ics::{Left, Why}, settings::{self, Act, Service, Together, Gone, Letters, PAGES, State, Taken}, typeface::Stored};
            fonts.show_names(true);
            let canvas = Canvas::new()?;
            let scale = args.get(3).map_or(Ok(1.0), |s| s.parse::<f32>())?;
            let seen = |c: u32| tone::look(&[c]);
            let save = |name: String, shapes: &[Shape], pictures: &[Picture], w: f32, h: f32| canvas.save(&canvas.shapes(shapes, pictures, fonts, &panel::shade(!name.contains("light")).theme(), w as u32, h as u32, scale)?, &PathBuf::from(&args[2]).join(name + ".png"));
            let today = Date::new(2026, 12, 23).unwrap();
            let mut duties = Duties::default();
            duties.set(duty::read("주간 주간 야간 야간 비번 휴무"), today, None);
            for (name, dark, desktop) in [("dark", true, 0x4f7a56), ("light", false, 0xe6ebe4)] {
                let s = State {
                    today, start: true, visible: true, locked: false, week_start: 0, text: 100, letters: Letters { installed: fonts.installed().into(), stored: vec![Stored::Coming, Stored::Failed, Stored::Here], ..Letters::default() }, weeks: 0, dim_past: true, lunar: 1, terms: true, week_numbers: false, ddays: true, saturday_blue: false, theme: 0, follow: true, accent: None, opacity: 0, dense: 86, least: 80, dark, desktop, color: 4,
                    duties: duties.clone(), duties_on: true, usable: (true, false), remind: true, again: 10, todos: true, overdue: false, sync: Together { service: Service::Google, google: true, account: "sample@gmail.com".into(), signing: false, again: false, folder: "C:\\Users\\Playvas\\OneDrive\\문서\\달력".into(), auto: true, battery: true, last: "오늘 19:41".into(), busy: false, trouble: None, devices: vec![("집 PC".into(), "현재 기기".into()), ("노트북".into(), "오늘 08:12".into())] }, shield: false, themes: settings::Themes { kind: 0, own: vec![("a".into(), "살구 솜사탕".into()), ("b".into(), "제주 바다".into())], worn: None, daily: false }, by_weeks: true, one_click: false, peek: true, tray_date: true, tray_opens: true, keys: [(Some(HOTKEYS[0].2), false), (Some(HOTKEYS[1].2), true), (Some(HOTKEYS[2].2), false), (None, false)], listens: Some(2), several: false, backups: (0..9).map(|n| settings::Backup { day: today.add(-(n % 7)), before: (n > 6).then_some((15, 47)), file: format!("{n}") }).collect(), file: Some(Taken { name: "가족 달력.ics".into(), new: 128, known: 3, days: Some((today, today.add(400))), left: vec![Left { title: "월급날".into(), date: Some(today), why: Why::Rule }], altered: vec![Left { title: "정산".into(), date: Some(today), why: Why::LastDay }], done: false }), span: 0, trash: vec![Gone { id: "a".into(), title: "치과".into(), date: Some(today), repeats: true, left: 30 }, Gone { id: "b".into(), title: "책장 정리".into(), date: None, repeats: false, left: 1 }], ask: Some(Act::Restore("1".into())), version: env!("CARGO_PKG_VERSION").into(),
                };
                let pictures: Vec<Picture> = SHOWN.iter().map(|n| { let t = tone::dress(Choice { theme: *n, follow: true, accent: None, opacity: 0 }, seen(desktop).as_ref()); canvas.small_calendar(fonts, &sample::december(), scale, &t, &Options { look: t.look, ..o }) })
                    .chain([2, 3].map(|n| { let t = own::start(n, seen(desktop).as_ref()).dressed(None, false); canvas.small_calendar(fonts, &sample::december(), scale, &t, &Options { look: t.look, ..o }) })).collect::<Result<_, _>>()?;
                for (i, _) in PAGES.iter().enumerate() {
                    let p = settings::compose(scale, fonts, &s, i, 0.0);
                    save(format!("settings-{name}-{i}"), &p.shapes, &pictures, (panel::SETTINGS.0 * scale).round(), (panel::SETTINGS.1 * scale).round())?;
                }
            }
            // The small windows next to the calendar
            let entry = |when: &str, title: &str, color: usize, done, note: &str| panel::Entry { when: when.into(), title: title.into(), color: color as u8, style: Default::default(), done, note: note.into() };
            let list = [entry("~31일", "연말 휴가", 4, None, ""), entry("10:00", "팀 회의", 4, None, ""), entry("18:00", "저녁 약속", 5, None, "30분 차이"), panel::Entry { style: playvas_calendar_core::style::Style::from_code("marker back=ffe27a bold"), ..entry("", "장보기", 6, Some(false), "") }, entry("", "택배 반품", 6, Some(true), "")];
            for (name, dark, veil) in [("dark", true, false), ("light", false, false), ("dark-veil", true, true)] {
                let c = panel::shade(dark);
                let peek = |number: &str, weekday: &str, holiday: &str, words: &str| panel::Day { number: number.into(), weekday: weekday.into(), red: !holiday.is_empty(), holiday: holiday.into(), words: words.into(), lunar: "음 11.14".into(), entries: list.to_vec() };
                for (i, d) in [peek("22", "오늘", "", "동지 야간"), peek("25", "금", "성탄절", ""), panel::Day { entries: Vec::new(), ..peek("25", "금", "성탄절", "") }].iter().enumerate() {
                    let (shapes, (w, h)) = panel::peek(scale, fonts, c, d, veil);
                    save(format!("day-{name}-{i}"), &shapes, &[], w, h)?;
                }
                if dark { for (n, (_, c)) in sticker::PAPERS.iter().enumerate() {
                    for (kind, sheet, w, h) in [("", sample::sheet(), 300.0, 500.0), ("-small", sample::sheet(), 170.0, 160.0), ("-much", sample::sheet_much(), 260.0, 420.0)] {
                        let (w, h) = ((w * scale as f64).round() as f32, (h * scale as f64).round() as f32);
                        canvas.save(&canvas.shapes(&sticker::compose(scale, fonts, c, &sheet, (w, h), veil).0.shapes, &[], fonts, &c.theme(), w as u32, h as u32, scale)?, &PathBuf::from(&args[2]).join(format!("sticker-{n}{kind}{}.png", if veil { "-hidden" } else { "" })))?;
                    }
                } }
                if !veil { for (kind, f, head, chosen) in sample::forms() {
                    let v = day::compose(scale, fonts, c, &f, &day::Around { head: &head, chosen, first: 0, moved: (kind == "empty").then_some((0, 0)), week_start: 0, dressing: None }, 2000.0 * scale);
                    let (ink, _) = day::title_colors(&f, c);
                    let mut shapes = v.panel.shapes.clone();
                    shapes.extend(v.around(day::TITLE, scale, c).filter(|_| f.list.is_none()));
                    // What the text controls would show
                    let m = f.more_text();
                    let [first, second] = f.small();
                    for (r, (text, px, weight)) in v.fields.iter().zip([(f.title(), 15.0, Weight::Bold), (&*m.place, 13.0, Weight::Regular), (&*m.link, 13.0, Weight::Regular), (&*m.memo, 13.0, Weight::Regular), (&*first, 13.0, Weight::Regular), (&*second, 13.0, Weight::Regular)]) {
                        if let Some(r) = r { for (i, l) in text.lines().enumerate() { let h = if text.contains('\n') { 18.0 * scale } else { r.h }; shapes.push(Shape::Text { rect: Rect { y: r.y + h * i as f32, h, ..*r }, text: l.into(), px: px * scale, weight, ink: Ink::Rgb(if px > 14.0 { ink } else { c.ink }), faded: false, strike: false }) } }
                    }
                    save(format!("form-{name}-{kind}"), &shapes, &[], (day::WIDTH * scale).round(), v.h)?;
                } }
                if !veil {
                    let (_, f, head, _) = &sample::forms()[2];
                    for (kind, k) in sample::dressings() {
                        let v = day::compose(scale, fonts, c, f, &day::Around { head, chosen: None, first: 0, moved: None, week_start: 0, dressing: Some(&k) }, 2000.0 * scale);
                        save(format!("form-{name}-{kind}"), &v.panel.shapes, &[], (day::WIDTH * scale).round(), v.h)?;
                    }
                    let recent: Vec<_> = ["full", "marker back=ffe27a", "bar back=2f6fe0 bold", "plain ink=b3221a"].map(playvas_calendar_core::style::Style::from_code).into();
                    let (p, h) = day::looks(scale, fonts, c, &day::Looks { style: recent[1], color: 4, event: true, several: false, recent: &recent });
                    save(format!("looks-{name}"), &p.shapes, &[], (day::LOOK_WIDTH * scale).round(), h)?;
                }
                if !veil { for (n, asks) in [(0, false), (1, false), (2, true)] {
                    let mut o = own::start(n, seen(0).as_ref());
                    if n == 2 { (o.ink, o.opacity, o.base) = (Some(0x44546a), 0, own::Base::Two) }
                    let dense = (o.dressed(None, false).sheet.1 * 100.0).round() as u32;
                    let v = maker::compose(scale, fonts, c, &o, maker::Around { editing: n == 2, start: Some(n), dense, asks });
                    let mut shapes = v.panel.shapes.clone();
                    shapes.push(Shape::Text { rect: v.name, text: "살구 솜사탕".into(), px: 14.0 * scale, weight: Weight::Regular, ink: Ink::Rgb(c.ink), faded: false, strike: false });
                    save(format!("maker-{name}-{n}"), &shapes, &[], (maker::WIDTH * scale).round(), v.h)?;
                } }
                let months = panel::months(scale, fonts, c, 2026, (2026, 11), (2026, 12));
                save(format!("months-{name}"), &months.shapes, &[], (panel::MONTHS.0 * scale).round(), (panel::MONTHS.1 * scale).round())?;
                let colors: Vec<(u32, bool)> = PALETTE.iter().enumerate().map(|(i, c)| (*c, i == 4)).collect();
                let read = [(Icon::Date, "12월 24일 목"), (Icon::Clock, "17:30"), (Icon::Repeat, "매주 목"), (Icon::Bell, "30분 전"), (Icon::Entries, "할 일"), (Icon::Flag, "D-day")].map(|(i, t)| (i, t.to_string()));
                let (q, h) = panel::quick(scale, fonts, c, &read, &colors, &list, 3, veil);
                save(format!("quick-{name}"), &q.shapes, &[], (panel::QUICK.0 * scale).round(), h)?;
                // With a line as it is written
                let (mut q, h) = panel::quick(scale, fonts, c, &read[..2], &colors, &[entry("19:30", "헬스", 2, None, "")], 0, veil);
                q.shapes.push(Shape::Text { rect: Rect { x: 42.0 * scale, y: 14.0 * scale, w: 440.0 * scale, h: 23.0 * scale }, text: "목요일 오후 5시 30분 케이크 찾기".into(), px: 17.0 * scale, weight: Weight::Regular, ink: Ink::Rgb(c.ink), faded: false, strike: false });
                save(format!("quick-{name}-written"), &q.shapes, &[], (panel::QUICK.0 * scale).round(), h)?;
                for n in [0, 1, 3] {
                    let t = THEMES[n];
                    let t = Theme { sheet: (t.sheet.0, 1.0), look: Look { radius: 0.0, ..t.look }, ..t };
                    let f = Frame { w: (340.0 * scale) as i32, h: (564.0 * scale) as i32, scale, text: 1.0 };
                    let content = sample::december();
                    let mut l = compose(f, &content, &Options { look: t.look, icons: &[], veil, list_from: Date::new(2026, 12, 24), ..o }, &fonts.of(&t));
                    l.mark(Date::new(2026, 12, 24).unwrap(), scale);
                    let (line, _) = panel::line(scale, fonts, panel::shade(t.dark()), f.w as f32, f.h as f32, "12월 24일");
                    l.shapes.extend(line);
                    canvas.save(&canvas.shapes(&l.shapes, &[], fonts, &t, f.w as u32, (604.0 * scale) as u32, scale)?, &PathBuf::from(&args[2]).join(format!("corner-{name}-{n}.png")))?;
                }
                // The mouse on a day, and titles that are hidden
                for (w, h, d) in [(300, 280, 18), (620, 500, 24), (1040, 740, 23)] {
                    let f = Frame { w: (w as f32 * scale) as i32, h: (h as f32 * scale) as i32, scale, text: 1.0 };
                    let t = THEMES[usize::from(!dark)];
                    let mut l = compose(f, &sample::december(), &Options { look: t.look, veil, ..o }, &fonts.of(&t));
                    l.point_at(Date::new(2026, 12, d).unwrap(), scale);
                    canvas.save(&canvas.draw(&l, fonts, &t, f)?, &PathBuf::from(&args[2]).join(format!("mouse-{name}-{w}.png")))?;
                }
            }
            let lines: Vec<Found> = [("2026-12-24 목", "헬스", "19:30"), ("2026-12-17 목", "헬스", "19:30"), ("2026-11-19 목", "헬스 등록 연장", ""), ("2026-10-02 금", "회사 근처 새로 생긴 헬스장 위치와 가격 알아보고 비교하기", "18:00")].into_iter().cycle().take(20).enumerate()
                .map(|(i, (d, t, r))| Found { date: d.into(), title: t.into(), at: find(t, "헬스").unwrap(), right: r.into(), color: PALETTE[i % 7] }).collect();
            for (name, n) in [("search", 20), ("search-few", 3), ("search-none", 0)] {
                let (p, h) = panel::search(scale, fonts, panel::shade(n != 3), &[("전체", true, 100), ("일정", false, 101), ("할 일", false, 102), ("D-day", false, 103)], &lines[..n], |i| i, 0, 0, true, n == 3);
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
        "faces" => {
            use playvas_calendar_core::typeface::{Installed, TYPEFACES};
            let canvas = Canvas::new()?;
            let (folder, out) = (PathBuf::from(&args[2]), PathBuf::from(&args[3]));
            let (part, of): (usize, usize) = (args[4].parse()?, args[5].parse()?);
            let own: Vec<Installed> = fonts.installed();
            let every = TYPEFACES.len() + own.len();
            let crowded = sample::crowded(2026, 5, Date::new(2026, 5, 24).unwrap());
            let (mut n, mut wrong) = (0, 0);
            for i in (part..every).step_by(of) {
                let t = Instant::now();
                let (name, done) = match TYPEFACES.get(i) {
                    Some(f) => { let files: Vec<_> = f.files.iter().map(|f| folder.join(f.name())).collect(); (f.latin, (0..3).try_for_each(|p| fonts.choose(p, Some(Source::Files(&files))))) }
                    None => { let name = &own[i - TYPEFACES.len()].name; (&**name, (0..3).try_for_each(|p| fonts.choose(p, Some(Source::Windows(name))))) }
                };
                if let Err(e) = done { println!("{name}: {e}"); wrong += 1; continue }
                let took = t.elapsed();
                let theme = THEMES[i % THEMES.len()].with(std::array::from_fn(|i| Some(Family::Chosen(i as u8))));
                let (m, o) = (fonts.of(&theme), Options { look: theme.look, ..o });
                let mut bad = Vec::new();
                for c in [&sample::december(), &crowded] { for scale in [1.0, 1.5] { for text in [0.8, 1.0, 1.4] { for w in (170..2400).step_by(223) { for h in (130..1400).step_by(179) {
                    let f = Frame { w: (w as f32 * scale) as i32, h: (h as f32 * scale) as i32, scale, text };
                    n += 1;
                    bad.extend(audit(&compose(f, c, &o, &m), f, c, &o, &m).into_iter().take(1).map(|b| (f, b)));
                } } } } }
                if !bad.is_empty() { wrong += 1; println!("{name}: {} problems, {:?}", bad.len(), bad[0]) }
                if i < TYPEFACES.len() {
                    let f = Frame { w: 700, h: 300, scale: 1.0, text: 1.0 };
                    let l = compose(f, &sample::december(), &Options { weeks: Some(2), ..o }, &m);
                    canvas.save(&canvas.draw(&l, fonts, &theme, f)?, &out.join(format!("face-{i:02}.png")))?;
                }
                if took.as_millis() > 200 { println!("{name}: loaded in {} ms", took.as_millis()) }
            }
            println!("{n} sizes with {} typefaces, {wrong} with problems", (part..every).step_by(of).count());
            if wrong > 0 { std::process::exit(1) }
        }
        "check" => {
            let day = |y, m, d| Date::new(y, m, d).unwrap();
            let list = [sample::december(), sample::crowded(2026, 5, day(2026, 5, 24)), sample::crowded(2027, 2, day(2027, 2, 9)), sample::on_duty(sample::crowded(2026, 5, day(2026, 5, 24)), "주간 주간 야간 야간 비번 휴무"), sample::dressed(sample::crowded(2026, 5, day(2026, 5, 24)))];
            let (mut n, mut wrong) = (0, 0);
            let only = args.get(2).and_then(|n| n.parse::<usize>().ok());
            for theme in THEMES.iter().enumerate().filter(|t| only.is_none_or(|n| n == t.0)).map(|t| t.1) { let (fonts, o) = (fonts.of(theme), Options { look: theme.look, ..o }); for c in &list { for scale in [1.0, 1.25, 1.5, 2.0] { for text in [0.85, 1.0, 1.4] { for w in (170..2600).step_by(97) { for h in (130..1500).step_by(71) {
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
