use playvas_calendar_core::{art::corner, audit::audit, date::Date, layout::*, sample, theme::THEMES};

/// Approximate widths without a font. The real font is covered by `preview check`.
struct Rough;
impl Measure for Rough {
    fn width(&self, text: &str, px: f32, weight: Weight) -> f32 {
        // a joined emoji is as wide as one character
        let mut joined = false;
        let em: f32 = text.chars().map(|c| match c { '\u{200d}' => { joined = true; 0.0 } _ if std::mem::take(&mut joined) => 0.0, '\u{1f1e6}'..='\u{1f1ff}' => 0.65, '가'..='힣' => 0.88, '0'..='9' => 0.62, ' ' | '.' | ':' => 0.28, '…' => 0.9, c if c.is_ascii() => 0.56, _ => 1.2 }).sum();
        em * px * match weight { Weight::Regular => 1.0, Weight::Day | Weight::Month => 1.08, _ => 1.05 }
    }
}
fn d(y: i32, m: u32, k: u32) -> Date { Date::new(y, m, k).unwrap() }

/// The layouts of the themes, the last one with everything that can be switched on.
fn looks() -> [Options; 5] {
    let o = Options::default();
    [o, Options { look: Look { today: Today::Pen, columns: true, large: true, radius: 0.0, ..LOOK }, ..o }, Options { look: Look { today: Today::Ring, columns: true, large: false, radius: 14.0, ..LOOK }, lunar: Moon::All, dim_past: false, ..o },
        Options { look: Look { today: Today::Seal, columns: true, large: false, radius: 1.0, ..LOOK }, lunar: Moon::All, week_numbers: true, week_start: 1, ..o },
        Options { look: Look { cards: true, margin: [8.0, 5.0, 6.0], corner: 206.0, ..LOOK }, lunar: Moon::All, ..o }]
}

/// Sizes that were chosen for the month, the days and the entries.
const SIZES: [(f32, f32, f32); 6] = [(1.0, 1.0, 1.0), (1.8, 1.0, 1.0), (1.0, 1.8, 1.0), (1.0, 1.0, 1.8), (0.7, 1.6, 0.7), (1.4, 0.7, 1.3)];
fn sized(n: usize, o: Options) -> Options { let (month, day, body) = SIZES[n]; Options { sizes: Sizes { month, day, body }, ..o } }

fn sweep(contents: &[Content], scales: &[f32], texts: &[f32], step: usize) { sweep_all(contents, scales, texts, step, &looks()) }
fn sweep_all(contents: &[Content], scales: &[f32], texts: &[f32], step: usize, looks: &[Options]) {
    let mut jobs = Vec::new();
    for c in contents { for &scale in scales { for &text in texts { for o in looks { jobs.push((c, scale, text, o)) } } } }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let count = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
        s.spawn(|| loop {
            let Some(&(c, scale, text, o)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) else { break };
            for w in (170..2600).step_by(step) { for h in (130..1500).step_by(step + 6) {
                let f = Frame { w: (w as f32 * scale) as i32, h: (h as f32 * scale) as i32, scale, text };
                let l = compose(f, c, o, &Rough);
                let bad = audit(&l, f, c, o, &Rough);
                assert!(bad.is_empty(), "{f:?} {:?} {:?} {}-{} {:?} {} weeks\n{}", o.sizes, o.look, c.year, c.month, l.detail, l.weeks, bad[..bad.len().min(6)].join("\n"));
                count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            } }
        });
    });
    println!("sizes checked: {}", count.into_inner());
}

#[test]
fn no_overlap_or_cut_text_at_any_size() {
    let contents = [sample::december(), sample::crowded(2026, 5, d(2026, 5, 24)), sample::crowded(2026, 2, d(2026, 2, 28)), sample::crowded(2027, 10, d(2027, 1, 1)), sample::empty(2027, 5, d(2027, 5, 1)),
        sample::on_duty(sample::december(), "주간 주간 야간 야간 비번 휴무"), sample::on_duty(sample::crowded(2026, 5, d(2026, 5, 24)), "D E N O"), sample::on_duty(sample::crowded(2026, 2, d(2026, 2, 28)), "야간당직근무조 오전 오후 휴"),
        sample::dressed(sample::december()), sample::dressed(sample::on_duty(sample::crowded(2026, 5, d(2026, 5, 24)), "주간 야간 휴무")), sample::dressed(sample::empty(2027, 5, d(2027, 5, 1)))];
    sweep(&contents, &[1.0, 1.25, 1.5, 1.75, 2.0, 2.5], &[0.85, 1.0, 1.2, 1.4], 29);
}

#[test]
fn chosen_sizes_fit_at_any_size() {
    let contents = [sample::december(), sample::crowded(2026, 5, d(2026, 5, 24)), sample::on_duty(sample::crowded(2026, 2, d(2026, 2, 28)), "야간당직근무조 오전 오후 휴"), sample::dressed(sample::december())];
    let all: Vec<Options> = (1..SIZES.len()).flat_map(|n| looks().map(|o| sized(n, o))).collect();
    sweep_all(&contents, &[1.0, 1.5, 2.0], &[0.8, 1.0, 1.4], 47, &all);
}
/// Each of the three sizes changes only what it is for.
#[test]
fn every_size_has_its_own_text() {
    let texts = |sizes: (f32, f32, f32)| {
        let (month, day, body) = sizes;
        let l = compose(Frame { w: 1040, h: 740, scale: 1.0, text: 1.0 }, &sample::december(), &Options { sizes: Sizes { month, day, body }, ..Default::default() }, &Rough);
        let of = |k: Weight| l.shapes.iter().find_map(|s| match s { Shape::Text { px, weight, .. } if *weight == k => Some(*px), _ => None }).unwrap();
        (of(Weight::Month), of(Weight::Year), of(Weight::Day), l.body_px)
    };
    let usual = texts((1.0, 1.0, 1.0));
    let (a, b, c) = (texts((1.5, 1.0, 1.0)), texts((1.0, 1.5, 1.0)), texts((1.0, 1.0, 1.5)));
    assert!(a.0 > usual.0 * 1.3 && a.1 > usual.1 * 1.3 && a.2 == usual.2, "{usual:?} {a:?}");
    assert!(b.2 > usual.2 * 1.3 && b.0 == usual.0 && b.1 == usual.1, "{usual:?} {b:?}");
    assert!(c.3 > usual.3 * 1.2 && c.2 == usual.2 && c.0 <= usual.0 && c.0 > usual.0 * 0.75, "{usual:?} {c:?}");
}
/// The year stands before the month, as it is written in Korean.
#[test]
fn the_year_comes_first() {
    let l = at(1040, 740);
    let x = |t: &str| l.shapes.iter().find_map(|s| match s { Shape::Text { rect, text, .. } if text == t => Some(*rect), _ => None }).unwrap();
    assert!(x("2026").right() < x("12월").x && x("2026").w < x("12월").w);
}

fn at(w: i32, h: i32) -> Layout { compose(Frame { w, h, scale: 1.0, text: 1.0 }, &sample::december(), &Options::default(), &Rough) }

#[test]
fn detail_follows_the_size() {
    assert_eq!(at(180, 300).detail, Detail::Dots);
    assert_eq!(at(320, 300).detail, Detail::Dots);
    assert_eq!(at(620, 520).detail, Detail::Titles);
    assert_eq!(at(1100, 760).detail, Detail::Full);
    assert_eq!(at(1100, 760).weeks, 5);
    assert!(at(320, 640).list && !at(1100, 760).list && at(1052, 1840).list);
}

#[test]
fn a_low_window_starts_with_this_week() {
    let l = at(420, 150);
    assert!(l.weeks < 5);
    assert!(l.days.iter().any(|p| p.date == d(2026, 12, 22)), "today has to be visible");
}

#[test]
fn text_never_shrinks_in_a_larger_window() {
    let mut last = 0.0;
    for w in 180..2560 { let b = at(w, w * 7 / 10).body_px; assert!(b >= last, "{w}: {b} < {last}"); last = b; }
}
#[test]
fn text_never_shrinks_next_to_names_and_lunar_dates() {
    // Not in May 2025, where two holidays on one day have a name so long that it needs smaller text
    for (y, m) in [(2025, 10), (2026, 2), (2027, 5)] { let c = &sample::empty(y, m, d(y, m, 15)); std::thread::scope(|s| for o in looks() { for text in [1.0, 1.15] { for h in [520, 860] { s.spawn(move || {
        let mut last = 0.0;
        for w in 300..1500 { let b = compose(Frame { w, h, scale: 1.0, text }, c, &o, &Rough).body_px; assert!(b >= last, "{y}-{m} {:?} text {text} {w}x{h}: {b} < {last}", o.look); last = b; }
    }); } } }) }
}
/// A month with this many entries on every day.
fn filled(y: i32, m: u32, n: u8) -> Content {
    let mut c = sample::empty(y, m, d(y, m, 15));
    for i in -7..45 { c.items.insert(d(y, m, 1).add(i), (0..n).map(|k| Item { title: "팀 회의".into(), time: Some((9 + k, 0)), color: 4, ..Item::default() }).collect()); }
    c
}

#[test]
fn saturday_colour_is_optional() {
    let c = sample::december();
    let f = Frame { w: 900, h: 700, scale: 1.0, text: 1.0 };
    let blue = Options { saturday_blue: true, ..Default::default() };
    let l = compose(f, &c, &blue, &Rough);
    assert!(audit(&l, f, &c, &blue, &Rough).is_empty());
    assert!(!audit(&l, f, &c, &Options::default(), &Rough).is_empty(), "the audit has to notice a wrong colour");
}

#[test]
fn any_first_weekday_and_number_of_weeks() {
    let c = sample::crowded(2026, 8, d(2026, 8, 17));
    for week_start in [0, 1, 6] { for weeks in [Some(1), Some(2), Some(3), Some(6), Some(8), None] { for (w, h) in [(300, 200), (500, 900), (1300, 800)] {
        let (f, o) = (Frame { w, h, scale: 1.0, text: 1.0 }, Options { week_start, weeks, ..Default::default() });
        let l = compose(f, &c, &o, &Rough);
        assert_eq!(l.days.first().map(|p| p.date.weekday()), Some(week_start));
        let bad = audit(&l, f, &c, &o, &Rough);
        assert!(bad.is_empty(), "{o:?} {f:?} {bad:?}");
    } } }
}

fn rank(d: Detail) -> u8 { match d { Detail::Dots => 0, Detail::Titles => 1, Detail::Full => 2 } }

/// Growing the window by one pixel never removes detail.
#[test]
fn a_larger_window_never_shows_less() {
    std::thread::scope(|s| for text in [0.85, 1.0, 1.1, 1.2, 1.3, 1.4] { for scale in [1.0, 1.5] {
        s.spawn(move || for c in [sample::december(), sample::empty(2026, 5, d(2026, 5, 3)), sample::on_duty(sample::december(), "주간 야간 휴무")] {
            for (n, o) in [0, 2, 3, 4].map(|n| (n, sized(n, Options::default()))) { if n > 0 && text != 1.0 { continue }
            let at = |w: i32, h: i32| { let l = compose(Frame { w, h, scale, text }, &c, &o, &Rough); (rank(l.detail), l.weeks, l.lunar) };
            let px = |v: i32| (v as f32 * scale) as i32;
            for h in (140..1100).step_by(23) {
                let mut last = (0, 0, false);
                for w in px(180)..px(2000) { let n = at(w, px(h)); assert!(n.0 >= last.0 && n.1 >= last.1 && n.2 >= last.2, "width {w} height {} scale {scale} text {text}: {last:?} → {n:?}", px(h)); last = n; }
            }
            for w in (180..2000).step_by(61) {
                let mut last = (0, 0, false);
                for h in px(140)..px(1500) { let n = at(px(w), h); assert!(n.0 >= last.0 && n.1 >= last.1 && n.2 >= last.2, "width {} height {h} scale {scale} text {text}: {last:?} → {n:?}", px(w)); last = n; }
            }
            }
        });
    } });
}

#[test]
fn every_week_shows_the_same_number_of_lines() {
    let mut c = sample::empty(2026, 9, d(2026, 9, 10));
    c.info.clear();
    for i in -7..45 { c.items.insert(d(2026, 9, 1).add(i), vec![Item { title: "회의".into(), ..Item::default() }; 9]); }
    for h in 200..1200 {
        let l = compose(Frame { w: 700, h, scale: 1.0, text: 1.0 }, &c, &Options::default(), &Rough);
        assert!(l.days.iter().all(|p| p.shown == l.days[0].shown), "height {h}");
    }
}

/// Breaks a good layout on purpose to see that the audit notices.
#[test]
fn the_audit_notices_broken_layouts() {
    let c = sample::colourful();
    let o = Options::default();
    type Break = fn(&mut Layout);
    let cases: [(&str, Break); 27] = [
        ("colour of a title moved", |l| for s in &mut l.shapes { if let Shape::Paper { rect, .. } = s { rect.y += 9.0 } }),
        ("colours of titles removed", |l| l.shapes.retain(|s| !matches!(s, Shape::Paper { .. }))),
        ("sticker removed", |l| l.shapes.retain(|s| !matches!(s, Shape::Sticker { .. }))),
        ("sticker on a number", |l| { let r = l.days[23].rect; for s in &mut l.shapes { if let Shape::Sticker { rect, text, .. } = s && text == "🎂" { (rect.x, rect.y) = (r.x + 2.0, r.y + 2.0) } } }),
        ("chosen colour removed", |l| l.shapes.retain(|s| !matches!(s, Shape::Wash { .. }))),
        ("places removed", |l| l.shapes.retain(|s| !matches!(s, Shape::Text { text, .. } if text.starts_with("성수동")))),
        ("pictures removed", |l| l.shapes.retain(|s| !matches!(s, Shape::Sign { .. }))),
        ("wrong picture", |l| for s in &mut l.shapes { if let Shape::Sign { sign, .. } = s { *sign = playvas_calendar_core::more::Sign::Heart } }),
        ("titles removed", |l| l.shapes.retain(|s| !matches!(s, Shape::Text { text, .. } if text == "팀 회의"))),
        ("marks removed", |l| l.shapes.retain(|s| !matches!(s, Shape::Fill { ink: Ink::Mark(_), .. }))),
        ("bars removed", |l| l.shapes.retain(|s| !matches!(s, Shape::Bar { .. }))),
        ("bands removed", |l| l.shapes.retain(|s| !matches!(s, Shape::Band { .. }))),
        ("colours of days removed", |l| l.shapes.retain(|s| !matches!(s, Shape::Tint { .. }))),
        ("today not marked", |l| l.shapes.retain(|s| !matches!(s, Shape::Today { .. }))),
        ("a past day not dimmed", |l| for s in &mut l.shapes { if let Shape::Text { faded, .. } = s { *faded = false } }),
        ("no sheet", |l| { l.shapes.remove(0); }),
        ("bar titles removed", |l| l.shapes.retain(|s| !matches!(s, Shape::Text { ink: Ink::Rgb(_), .. }))),
        ("check boxes removed", |l| l.shapes.retain(|s| !matches!(s, Shape::Check { .. }))),
        ("month removed", |l| l.shapes.retain(|s| !matches!(s, Shape::Text { text, .. } if text == "12월"))),
        ("weekday colour", |l| for s in &mut l.shapes { if let Shape::Text { text, ink, .. } = s && text == "토" { *ink = Ink::Sub } }),
        ("holiday name", |l| for s in &mut l.shapes { if let Shape::Text { text, .. } = s && text == "성탄절" { *text = "…".into() } }),
        ("solar term", |l| l.shapes.retain(|s| !matches!(s, Shape::Text { text, .. } if text == "동지"))),
        ("lunar date", |l| l.shapes.retain(|s| !matches!(s, Shape::Text { text, .. } if text == "음 11.15"))),
        ("last week missing", |l| l.days.truncate(28)),
        ("everything removed", |l| { l.shapes.clear(); l.days.clear(); }),
        ("text outside its cell", |l| for s in &mut l.shapes { if let Shape::Text { text, rect, .. } = s && text == "치과" { rect.x += 90.0 } }),
        ("negative bar", |l| l.shapes.push(Shape::Bar { rect: Rect { x: 200.0, y: 200.0, w: -50.0, h: 10.0 }, color: 0, faded: false, open: (false, false) })),
    ];
    let f = Frame { w: 900, h: 700, scale: 1.0, text: 1.0 };
    let good = compose(f, &c, &o, &Rough);
    assert_eq!(audit(&good, f, &c, &o, &Rough), Vec::<String>::new());
    for (name, harm) in cases {
        let mut l = good.clone();
        harm(&mut l);
        assert!(!audit(&l, f, &c, &o, &Rough).is_empty(), "missed: {name}");
    }
}

#[test]
fn unusual_entries_are_placed() {
    let s = Span::new("reversed", d(2026, 12, 16), d(2026, 12, 9), 1);
    assert!(s.covers(d(2026, 12, 9)) && s.covers(d(2026, 12, 16)) && !s.covers(d(2026, 12, 17)));
    let mut c = sample::december();
    c.spans = vec![s];
    c.items.insert(d(2026, 12, 25), vec![Item { title: "회의\n장소: 3층\n준비물".into(), time: Some((9, 5)), ..Item::default() }; 150]);
    for (w, h) in [(180, 140), (320, 640), (672, 300), (900, 700), (1400, 900)] {
        let f = Frame { w, h, scale: 1.0, text: 1.0 };
        let l = compose(f, &c, &Options::default(), &Rough);
        assert_eq!(audit(&l, f, &c, &Options::default(), &Rough), Vec::<String>::new(), "{w}x{h}");
    }
}

#[test]
fn clicks_find_what_is_drawn() {
    let mut c = sample::december();
    c.spans[1].kind = Kind::Todo { done: false };
    for (w, h) in [(960, 680), (620, 500), (320, 560), (180, 140), (420, 150)] {
        let o = Options { icons: &[Icon::Lock, Icon::More], ..Default::default() };
        let l = compose(Frame { w, h, scale: 1.0, text: 1.0 }, &c, &o, &Rough);
        let mid = |r: &Rect| (r.x + r.w / 2.0, r.y + r.h / 2.0);
        for s in &l.shapes {
            match s {
                Shape::Icon { rect, icon, .. } => { let (x, y) = mid(rect); assert_eq!(l.hit(x, y), Some(Hit::Icon(*icon))) }
                Shape::Check { rect, done, .. } => {
                    let (x, y) = mid(rect);
                    let kind = match l.hit(x, y) { Some(Hit::Check(d, n)) => c.items[&d][n].kind, Some(Hit::SpanCheck(d, n)) => { assert!(c.spans[n].covers(d)); c.spans[n].kind } h => panic!("no check box at {x} {y}: {h:?}") };
                    assert_eq!(kind, Kind::Todo { done: *done });
                }
                Shape::Bar { rect, color: k, .. } => {
                    // Every day of a bar, and its ends
                    for p in l.days.iter().filter(|p| p.rect.y < rect.y && p.rect.bottom() > rect.y && p.rect.x >= rect.x - 9.0 && p.rect.right() <= rect.right() + 9.0) {
                        let Some(Hit::Span(d, n) | Hit::SpanCheck(d, n)) = l.hit(p.rect.x + p.rect.w / 2.0, rect.y + 2.0) else { panic!("no bar on {:?}", p.date) };
                        assert!(d == p.date && c.spans[n].covers(d) && c.spans[n].style.solid(c.spans[n].color).0 == *k);
                    }
                    let end = |x: f32| matches!(l.hit(x, rect.y + 2.0), Some(Hit::End(..)));
                    let here = l.days.iter().any(|p| (p.rect.x - rect.x).abs() < 9.0 && p.rect.y < rect.y && p.rect.bottom() > rect.y && c.spans.iter().any(|s| s.style.solid(s.color).0 == *k && s.covers(p.date) && !s.covers(p.date.add(-1))));
                    assert_eq!(end(rect.x + 1.0), here);
                }
                Shape::Text { rect, text, .. } if text == "오늘" && rect.bottom() <= l.head => { let (x, y) = mid(rect); assert_eq!(l.hit(x, y), Some(Hit::Today)) }
                Shape::Text { rect, text, .. } => {
                    let (x, y) = mid(rect);
                    if let Some(Hit::Item(d, n)) = l.hit(x, y) && !text.contains(':') { let (t, e) = (text.trim_end_matches('…'), &c.items[&d][n]); assert!(e.title.starts_with(t) || e.note.starts_with(t), "{t} {e:?}") }
                }
                _ => {}
            }
        }
        for d in &l.days { assert_eq!(l.hit(d.rect.x + 1.0, d.rect.y + 1.0), Some(Hit::Day(d.date))) }
        assert!(l.shapes.iter().any(|s| matches!(s, Shape::Icon { icon: Icon::More, .. })));
        assert_eq!(l.hit(-1.0, 5.0), None);
    }
}

#[test]
fn a_low_window_can_show_every_week() {
    let c = sample::december();
    let f = Frame { w: 420, h: 150, scale: 1.0, text: 1.0 };
    let at = |skip| { let o = Options { skip, ..Default::default() }; let l = compose(f, &c, &o, &Rough); assert_eq!(audit(&l, f, &c, &o, &Rough), Vec::<String>::new()); l };
    let auto = at(None);
    assert!(auto.last_skip > 0 && auto.skip <= auto.last_skip);
    assert_eq!(at(Some(0)).days[0].date, d(2026, 11, 29));
    assert_eq!(at(Some(99)).days.last().unwrap().date, d(2027, 1, 2));
}

#[test]
fn lunar_dates_and_solar_terms_follow_the_size() {
    let texts = |l: &Layout| l.shapes.iter().filter_map(|s| match s { Shape::Text { text, .. } => Some(text.clone()), _ => None }).collect::<Vec<_>>();
    for (w, h, shown) in [(1040, 740, true), (700, 520, true), (580, 480, false), (430, 420, false), (300, 280, false)] {
        let l = at(w, h);
        assert_eq!((l.lunar, texts(&l).contains(&"음 11.15".into())), (shown, shown), "{w}x{h}");
        assert_eq!(texts(&l).contains(&"대설".into()), l.detail != Detail::Dots, "{w}x{h}");
    }
    let (f, o) = (Frame { w: 1040, h: 740, scale: 1.0, text: 1.0 }, Options { lunar: Moon::Off, ..Default::default() });
    let l = compose(f, &sample::december(), &o, &Rough);
    assert!(!l.lunar && !texts(&l).contains(&"음 11.15".into()) && audit(&l, f, &sample::december(), &o, &Rough).is_empty());
    let of = |lunar| { let l = compose(f, &sample::december(), &Options { lunar, ..Default::default() }, &Rough); texts(&l).iter().filter(|t| t.split_once('.').is_some_and(|(a, b)| a.trim_start_matches("음 ").parse::<u32>().is_ok() && b.parse::<u32>().is_ok())).count() };
    // The first and the fifteenth of the lunar month, and today
    assert_eq!((of(Moon::Main), of(Moon::All)), (3, 35));
}

#[test]
fn a_dragged_entry_stays_inside_the_window() {
    let c = sample::december();
    for (w, h) in [(180, 140), (320, 560), (620, 500), (1400, 900)] { for scale in [1.0, 1.5, 2.0] { for text in [0.85, 1.6] {
        let f = Frame { w: (w as f32 * scale) as i32, h: (h as f32 * scale) as i32, scale, text };
        let l = compose(f, &c, &Options::default(), &Rough);
        let day = l.days[5].rect;
        for (x, y) in [(0, 0), (f.w / 2, f.h / 2), (f.w - 1, f.h - 1), (f.w - 1, 0), (-50, f.h + 80)] { for title in ["회의", "부서 전체 분기 실적 발표 및 다음 분기 계획 공유 회의", ""] {
            let mut l = l.clone();
            let n = l.shapes.len();
            l.agenda.clear();
            l.carry(f, &Rough, title, (0x2f7d50, 0xffffff), (x as f32, y as f32), Some((l.days[5].date, l.days[5].date)));
            let [Shape::Outline { rect, .. }, Shape::Fill { rect: label, .. }, Shape::Text { rect: words, text, px, weight, .. }] = &l.shapes[n..] else { panic!("{:?}", &l.shapes[n..]) };
            assert_eq!(*rect, day);
            assert!(label.x >= 0.0 && label.y >= 0.0 && label.right() <= f.w as f32 && label.bottom() <= f.h as f32, "{f:?} {label:?}");
            assert!(words.x > label.x && words.right() < label.right() && Rough.width(text, *px, *weight) <= words.w + 0.1 && !text.is_empty());
        } }
    } } }
}

#[test]
fn every_point_below_the_weekdays_is_a_day() {
    let l = at(620, 500);
    for x in 0..620 { for y in (l.days[0].rect.y as i32..500).step_by(7) { assert!(l.day_at(x as f32 + 0.5, y as f32 + 0.5).is_some(), "{x} {y}") } }
    assert!(l.day_at(300.0, 5.0).is_none() && l.day_at(-9.0, 200.0).is_none() && l.day_at(620.5, 200.0).is_none());
}

#[test]
fn done_things_go_behind_the_others() {
    let c = sample::december();
    let l = at(1040, 740);
    let day = l.days.iter().find(|p| p.date == c.today).unwrap();
    let mut words: Vec<_> = l.shapes.iter().filter_map(|s| match s { Shape::Text { text, rect, weight: Weight::Regular, .. } if day.rect.x <= rect.x && rect.x < day.rect.right() && rect.y > day.rect.y + 5.0 && rect.y < day.rect.bottom() && !text.contains(':') => Some((rect.y, text.clone())), _ => None }).collect();
    words.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(words.iter().map(|w| &*w.1).collect::<Vec<_>>(), ["팀 회의", "장보기", "영화", "택배 반품"]);
    // A click still means the entry as it is stored
    let y = words[3].0 + 3.0;
    assert_eq!(l.hit(day.rect.right() - 20.0, y), Some(Hit::Item(c.today, 1)));
    assert_eq!(l.hit(day.rect.x + 12.0, y), Some(Hit::Check(c.today, 1)));
}

#[test]
fn past_days_are_dimmed_if_asked_for() {
    let c = sample::december();
    let f = Frame { w: 900, h: 700, scale: 1.0, text: 1.0 };
    for dim_past in [true, false] {
        let l = compose(f, &c, &Options { dim_past, ..Default::default() }, &Rough);
        let faded = |t: &str| l.shapes.iter().find_map(|s| match s { Shape::Text { text, faded, .. } if text == t => Some(*faded), _ => None }).unwrap();
        assert_eq!((faded("치과"), faded("건강검진"), faded("장보기"), faded("가족 식사")), (dim_past, dim_past, false, false));
        let bar = |n: usize| l.shapes.iter().filter_map(|s| match s { Shape::Bar { faded, .. } => Some(*faded), _ => None }).nth(n).unwrap();
        assert_eq!((bar(0), bar(2)), (dim_past, false));
    }
}

#[test]
fn numbers_of_weeks_are_those_of_iso_8601() {
    for (y, m, k, n) in [(2026, 12, 21, 52), (2026, 12, 28, 53), (2027, 1, 4, 1), (2024, 12, 30, 1), (2026, 12, 20, 52), (2026, 1, 1, 1)] { assert_eq!(d(y, m, k).week_number(), n, "{y}-{m}-{k}") }
    let l = compose(Frame { w: 1040, h: 740, scale: 1.0, text: 1.0 }, &sample::december(), &Options { week_numbers: true, ..Default::default() }, &Rough);
    assert_eq!(l.shapes.iter().filter(|s| matches!(s, Shape::Text { text, .. } if text.ends_with('주'))).count(), 5);
}

#[test]
fn duties_are_written_as_far_as_there_is_room() {
    let c = sample::on_duty(sample::december(), "주간 야간 휴무");
    // Name, first letter, or only the colour of tomorrow
    for (w, h, name) in [(1040, 740, true), (620, 500, true), (460, 420, false)] {
        let l = compose(Frame { w, h, scale: 1.0, text: 1.0 }, &c, &Options::default(), &Rough);
        let grid = l.days.last().unwrap().rect.bottom();
        let has = |t: &str| l.shapes.iter().any(|s| matches!(s, Shape::Text { text, rect, ink: Ink::White, .. } if text == t && rect.bottom() <= grid));
        assert!(has("야간") == name && (name || has("야")), "{w}x{h}");
    }
    let marks = |l: &Layout| l.shapes.iter().filter(|s| matches!(s, Shape::Fill { ink: Ink::Duty(_), .. })).count();
    let l = compose(Frame { w: 180, h: 200, scale: 1.0, text: 1.0 }, &c, &Options::default(), &Rough);
    assert_eq!((l.detail, marks(&l)), (Detail::Dots, l.days.len()));
    // The list below a small calendar names those of today and tomorrow
    let l = compose(Frame { w: 320, h: 640, scale: 1.0, text: 1.0 }, &c, &Options::default(), &Rough);
    assert!(l.agenda.iter().take(2).map(|p| p.date).eq([d(2026, 12, 22), d(2026, 12, 23)]));
}

#[test]
fn days_left_can_be_clicked() {
    let c = sample::december();
    let l = compose(Frame { w: 1040, h: 740, scale: 1.0, text: 1.0 }, &c, &Options::default(), &Rough);
    for (n, text) in ["D-10", "D-45"].iter().enumerate() {
        let r = l.shapes.iter().find_map(|s| match s { Shape::Text { text: t, rect, .. } if t == text => Some(rect), _ => None }).expect(text);
        assert_eq!(l.hit(r.x + 2.0, r.y + 2.0), Some(Hit::Dday(n)));
    }
}

/// Growing the window by one pixel takes nothing away from any single day.
#[test]
fn a_wider_window_keeps_every_day_as_it_was() {
    let months = [sample::december(), sample::empty(2026, 5, d(2026, 5, 3)), sample::empty(2026, 6, d(2026, 6, 3)), sample::empty(2025, 10, d(2025, 10, 3)), sample::on_duty(sample::december(), "주간 야간 비번 휴무"), sample::on_duty(sample::empty(2026, 6, d(2026, 6, 3)), "D N O"), filled(2025, 5, 4), filled(2025, 10, 5), sample::dressed(sample::december())];
    let lost = std::sync::Mutex::new(Vec::new());
    let sizes = [(0, 1.0, 1.0), (0, 1.0, 1.3), (1, 1.0, 1.0), (2, 1.25, 1.2), (0, 1.25, 1.2), (0, 1.25, 1.3), (0, 1.5, 1.0), (0, 1.75, 1.1), (0, 2.0, 1.25), (1, 1.25, 1.3), (1, 1.5, 1.0), (2, 1.0, 1.0), (3, 1.0, 1.3), (12, 1.0, 1.0), (13, 1.0, 1.0), (14, 1.25, 1.0), (22, 1.0, 1.2)];
    std::thread::scope(|s| for (k, c) in months.iter().enumerate() { for &(n, scale, text) in &sizes[..if k < 6 { sizes.len() } else { 4 }] {
        // The tens stand for other looks, the ones above ten for sizes
        let (lost, o) = (&lost, if n < 10 { looks()[n] } else { sized(n % 10, looks()[n / 10 - 1]) });
        s.spawn(move || for h in [300, 420, 500, 740] {
            let mut last: Vec<(bool, bool, usize, usize, usize)> = Vec::new();
            let mut px = 0.0;
            for w in (300.0 * scale) as i32..(1300.0 * scale) as i32 {
                let l = compose(Frame { w, h: (h as f32 * scale) as i32, scale, text }, c, &o, &Rough);
                let has = |p: &Placed, t: &Option<String>| t.as_ref().is_some_and(|t| l.shapes.iter().any(|s| matches!(s, Shape::Text { text, rect, .. } if text == t && rect.x >= p.rect.x && rect.x < p.rect.right() && rect.y >= p.rect.y && rect.y < p.rect.y + 12.0 * scale)));
                let now: Vec<_> = l.days.iter().map(|p| { let i = &c.info[&p.date]; let moon = i.lunar.as_ref().map(|t| if o.lunar == Moon::All { t.clone() } else { format!("음 {t}") }); (has(p, &moon), has(p, &i.term), if l.detail == Detail::Dots { 0 } else { p.shown }, i.duty.as_ref().map_or(0, |k| if has(p, &Some(k.name.clone())) { 2 } else if has(p, &Some(k.short.clone())) { 1 } else { 0 }), p.hidden) }).collect();
                for (k, (a, b)) in last.iter().zip(&now).enumerate() {
                    if a.4 == b.4 && a.3 > b.3 { lost.lock().unwrap().push(format!("look {n} duty {:?} width {w} height {h} scale {scale} text {text}: {a:?} → {b:?}", l.days[k].date.ymd())) }
                    // A title that comes into view may take the place of the lunar date. From five lines on, larger text may cost one, and one more may cost a solar term.
                    // Text that grows by a step may push the lunar date aside next to a solar term.
                    let pushed = l.body_px > px && a.1 && b.1;
                    if (a.2 == b.2 && ((a.0 > b.0 && !pushed) || a.1 > b.1)) || a.2.min(4) > b.2.min(4) { lost.lock().unwrap().push(format!("look {n} {:?} width {w} height {h} scale {scale} text {text} body {}: {a:?} → {b:?}", l.days[k].date.ymd(), l.body_px)) }
                }
                (last, px) = (now, l.body_px);
            }
        });
    } });
    let lost = lost.into_inner().unwrap();
    assert!(lost.is_empty(), "{}\n{}", lost.len(), lost[..lost.len().min(25)].join("\n"));
}

#[test]
fn chosen_weeks_fill_the_window_with_their_days() {
    let c = sample::december();
    for n in [1, 2, 3, 4, 6] { for (w, h) in [(980, 700), (620, 500), (2560, 1400), (1040, 740)] {
        let f = Frame { w, h, scale: 1.0, text: 1.0 };
        let o = Options { weeks: Some(n), ..Default::default() };
        let l = compose(f, &c, &o, &Rough);
        assert_eq!(audit(&l, f, &c, &o, &Rough), Vec::<String>::new(), "{n} weeks at {w}x{h}");
        assert!(l.weeks == n && !l.list, "{n} weeks at {w}x{h}");
    } }
}

#[test]
fn a_higher_window_keeps_every_day_as_it_was() {
    let months = [sample::december(), sample::crowded(2026, 5, d(2026, 5, 24)), sample::on_duty(sample::december(), "주간 야간 비번 휴무"), sample::dressed(sample::crowded(2026, 5, d(2026, 5, 24)))];
    let lost = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| for c in &months { for (n, scale, text) in [(0, 1.0, 1.0), (0, 1.0, 1.3), (0, 1.25, 1.2), (0, 1.5, 1.0), (0, 2.0, 1.25), (1, 1.0, 1.0), (1, 1.0, 1.3), (1, 1.25, 1.2), (1, 1.5, 1.0), (1, 2.0, 1.25), (2, 1.25, 1.0), (3, 1.0, 1.1), (12, 1.0, 1.0), (13, 1.0, 1.0), (14, 1.25, 1.0), (22, 1.0, 1.2), (24, 1.0, 1.0)] {
        let (lost, o) = (&lost, if n < 10 { looks()[n] } else { sized(n % 10, looks()[n / 10 - 1]) });
        s.spawn(move || for w in [320, 470, 520, 740, 980, 1300] {
            let mut last: Vec<(Date, usize)> = Vec::new();
            for h in (200.0 * scale) as i32..(1100.0 * scale) as i32 {
                let l = compose(Frame { w: (w as f32 * scale) as i32, h, scale, text }, c, &o, &Rough);
                let now: Vec<_> = l.days.iter().map(|p| (p.date, if l.detail == Detail::Dots { 0 } else { p.shown })).collect();
                for (day, a) in &last {
                    let Some((_, b)) = now.iter().find(|n| n.0 == *day) else { continue };
                    if a.min(&4) > b.min(&4) { lost.lock().unwrap().push(format!("look {n} {:?} width {w} height {h} scale {scale} text {text} body {} list {}: {a} → {b}", day.ymd(), l.body_px, l.list)) }
                }
                last = now;
            }
        });
    } });
    let lost = lost.into_inner().unwrap();
    assert!(lost.is_empty(), "{}\n{}", lost.len(), lost[..lost.len().min(40)].join("\n"));
}

#[test]
fn hidden_titles_and_weeks_that_begin_anywhere_fit_as_well() {
    let day = |y, m, k| Some((d(y, m, k), 5));
    let mut busy = sample::on_duty(sample::crowded(2026, 5, d(2026, 5, 24)), "주간 주간 야간 야간 비번 휴무");
    busy.month = 6;
    let contents = [sample::december(), sample::dressed(busy)];
    std::thread::scope(|s| for (c, start) in contents.iter().zip([day(2026, 12, 13), day(2026, 5, 17)]) { for o in looks() { for scale in [1.0, 1.5] { s.spawn(move || {
        let o = Options { start, veil: true, list_from: start.map(|s| s.0.add(2)), ..o };
        for w in (170..2000).step_by(41) { for h in (130..1300).step_by(47) {
            let f = Frame { w: (w as f32 * scale) as i32, h: (h as f32 * scale) as i32, scale, text: 1.0 };
            let l = compose(f, c, &o, &Rough);
            let bad = audit(&l, f, c, &o, &Rough);
            assert!(bad.is_empty(), "{f:?} {:?}\n{}", l.detail, bad[..bad.len().min(6)].join("\n"));
            assert_eq!(l.days[0].date, start.unwrap().0.week_start(o.week_start));
            assert!(l.agenda.first().is_none_or(|a| Some(a.date) == o.list_from));
            // Everything else is where it is with titles
            let open = compose(f, c, &Options { veil: false, ..o }, &Rough);
            assert_eq!((l.detail, l.body_px, l.weeks, l.days.iter().map(|d| (d.shown, d.hidden)).collect::<Vec<_>>()), (open.detail, open.body_px, open.weeks, open.days.iter().map(|d| (d.shown, d.hidden)).collect::<Vec<_>>()));
        } }
    }); } } });
}

#[test]
fn the_mouse_changes_nothing_but_the_day_it_is_on() {
    let near = |a: &Rect, b: &Rect| a.right().min(b.right()) - a.x.max(b.x) > 0.6 && a.bottom().min(b.bottom()) - a.y.max(b.y) > 0.6;
    let mut buttons = 0;
    for c in [sample::december(), sample::on_duty(sample::crowded(2026, 5, d(2026, 5, 24)), "야간당직 주간 휴")] { for o in looks() { for scale in [1.0, 1.5] { for (w, h) in [(180, 150), (320, 300), (320, 640), (480, 420), (620, 500), (800, 600), (1040, 740), (1920, 1040)] {
        let f = Frame { w: (w as f32 * scale) as i32, h: (h as f32 * scale) as i32, scale, text: 1.0 };
        let plain = compose(f, &c, &o, &Rough);
        for p in plain.days.iter().chain(&plain.agenda) {
            let mut l = plain.clone();
            l.point_at(p.date, scale);
            let at = l.shapes.iter().find_map(|k| match k { Shape::Icon { rect, icon: Icon::Add, .. } => Some(*rect), _ => None });
            let gone: Vec<_> = plain.shapes.iter().filter(|k| !l.shapes.contains(k)).collect();
            assert!(gone.iter().all(|k| matches!(k, Shape::Text { rect, ink: Ink::Sub, .. } if near(rect, &p.rect))), "{gone:?}");
            let Some(at) = at else { assert!(gone.is_empty()); continue };
            buttons += 1;
            assert!(l.detail != Detail::Dots && at.x >= p.rect.x && at.right() <= p.rect.right() && at.y >= p.rect.y && at.w >= 14.0 * scale, "{at:?} {:?}", p.rect);
            assert_eq!(l.hit(at.x + at.w / 2.0, at.y + at.h / 2.0), Some(Hit::Add(p.date)));
            for k in &l.shapes { if let Shape::Text { rect, text, .. } = k { assert!(!near(rect, &at), "{text} under the button of {:?} in {w}x{h}", p.date) } }
        }
    } } } }
    assert!(buttons > 1000, "{buttons}");
}

#[test]
fn buttons_leave_with_the_mouse() {
    let icons = |l: &Layout| l.shapes.iter().filter_map(|k| match k { Shape::Icon { icon, .. } => Some(*icon), _ => None }).collect::<Vec<_>>();
    let lit = Options { lit: true, ..Options::default() };
    let mut l = compose(Frame { w: 1040, h: 740, scale: 1.0, text: 1.0 }, &sample::december(), &lit, &Rough);
    assert_eq!(icons(&l).len(), 6 + usize::from(lit.icons.len() > 4));
    assert_eq!(l.shapes.iter().any(|k| matches!(k, Shape::Lit { .. })), lit.icons.contains(&Icon::Sticker));
    l.rest(&lit.look, 1.0);
    assert!(!l.shapes.iter().any(|k| matches!(k, Shape::Lit { .. })));
    assert_eq!(icons(&l), [Icon::Prev, Icon::Next, Icon::Lock]);
    // The cloud says that something is wrong, which nobody would notice under the mouse
    let wrong = Options { icons: &[Icon::Sticker, Icon::Sync, Icon::Unlock, Icon::Settings, Icon::More], ..Options::default() };
    let mut l = compose(Frame { w: 1040, h: 740, scale: 1.0, text: 1.0 }, &sample::december(), &wrong, &Rough);
    l.rest(&wrong.look, 1.0);
    assert_eq!(icons(&l), [Icon::Prev, Icon::Next, Icon::Sync]);
    let near = |a: &Rect, b: &Rect| a.right().min(b.right()) - a.x.max(b.x) > 0.6 && a.bottom().min(b.bottom()) - a.y.max(b.y) > 0.6;
    // A drawing in the corner is not covered, nor does the lock cover a word instead
    for look in THEMES.iter().map(|t| t.look).filter(|l| l.corner > 0.0) { for (w, h, s) in [(180, 150, 1.0), (260, 220, 1.0), (330, 300, 1.0), (620, 490, 1.25), (1040, 740, 1.5), (2400, 1400, 2.0)] {
        let o = Options { look, ..Options::default() };
        let mut l = compose(Frame { w, h, scale: s, text: 1.0 }, &sample::december(), &o, &Rough);
        l.rest(&look, s);
        assert!(!l.shapes.iter().any(|k| matches!(k, Shape::Plate { .. })));
        let Some(lock) = l.shapes.iter().find_map(|k| match k { Shape::Icon { rect, icon: Icon::Lock, .. } => Some(*rect), _ => None }) else { assert!(w < 620, "{w}"); continue };
        assert!(lock.right() <= w as f32 - corner(&look, w as f32, s) + 1.0, "{w} {lock:?}");
        for k in &l.shapes { if let Shape::Text { rect, text, .. } = k { assert!(!near(rect, &lock), "{text} under the lock in {w}x{h}") } }
    } }
    // The month can be clicked at every size
    for (w, h) in [(180, 150), (320, 300), (1040, 740)] { let l = at(w, h); assert_eq!(l.hit(14.0, l.head / 2.0), Some(Hit::Month)) }
}

#[test]
fn only_days_that_hide_something_are_shown_as_a_whole() {
    let c = sample::december();
    let hides = |w, h, k| at(w, h).hides(d(2026, 12, k), &c);
    // Dots, the name of a holiday, an empty day
    assert!(hides(320, 300, 18) && hides(320, 300, 25) && !hides(320, 300, 3));
    // The list below shows what comes
    assert!(!hides(340, 640, 24) && hides(340, 640, 18));
    assert!(!hides(1040, 740, 22) && !hides(1040, 740, 25));
    let l = at(620, 420);
    let more = l.days.iter().find(|p| p.hidden > 0).expect("a day with more than fits");
    assert!(l.hides(more.date, &c));
}

/// Places and memos on days with few entries, next to holidays and entries over several days.
fn noted() -> Content {
    let mut c = sample::empty(2026, 12, d(2026, 12, 22));
    for i in -7..45 { c.items.insert(d(2026, 12, 1).add(i), (0..i.rem_euclid(6)).map(|k| Item { title: "치과".into(), time: Some((9 + k as u8, 0)), note: if k % 3 < 2 { "미소치과 3층".into() } else { String::new() }, ..Item::default() }).collect()); }
    c.items.insert(d(2026, 12, 25), vec![Item { title: "가족 식사".into(), note: "부모님 댁".into(), ..Item::default() }; 2]);
    c.spans = vec![Span::new("여행", d(2026, 12, 8), d(2026, 12, 10), 2)];
    c
}

#[test]
fn places_come_after_every_title() {
    let c = noted();
    let notes = |w, h| { let f = Frame { w, h, scale: 1.0, text: 1.0 }; let l = compose(f, &c, &Options::default(), &Rough); assert_eq!(audit(&l, f, &c, &Options::default(), &Rough), Vec::<String>::new()); l.days.iter().map(|p| (p.date.day(), p.shown, p.notes)).filter(|p| (13..=18).contains(&p.0)).collect::<Vec<_>>() };
    // Six lines, and days with 0 to 5 entries. One of three has nothing to say.
    let all = notes(1100, 1100);
    assert_eq!(all.iter().map(|p| (p.1, p.2)).collect::<Vec<_>>(), [(0, 0), (1, 1), (2, 2), (3, 2), (4, 2), (5, 1)]);
    // Four lines
    assert_eq!(notes(1100, 700).iter().map(|p| (p.1, p.2)).collect::<Vec<_>>(), [(0, 0), (1, 1), (2, 2), (3, 1), (4, 0), (4, 0)]);
    assert!(notes(620, 520).iter().all(|p| p.2 == 0), "not without the times");
}

#[test]
fn a_larger_window_keeps_places() {
    let c = &noted();
    let lost = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| for (n, scale, text) in [(0, 1.0, 1.0), (0, 1.0, 1.3), (1, 1.0, 1.0), (0, 1.5, 1.0), (2, 1.25, 1.2), (3, 1.0, 1.3)] { for wider in [true, false] {
        let (lost, o) = (&lost, looks()[n]);
        s.spawn(move || for other in [420, 560, 740, 900, 1200] {
            let mut last: Vec<(Date, usize)> = Vec::new();
            for k in (300.0 * scale) as i32..(1500.0 * scale) as i32 {
                let other = (other as f32 * scale) as i32;
                let (w, h) = if wider { (k, other) } else { (other, k) };
                let l = compose(Frame { w, h, scale, text }, c, &o, &Rough);
                let now: Vec<_> = l.days.iter().map(|p| (p.date, if l.detail == Detail::Dots { 0 } else { p.shown + p.notes })).collect();
                for (day, a) in &last { if let Some((_, b)) = now.iter().find(|n| n.0 == *day) && a.min(&4) > b.min(&4) { lost.lock().unwrap().push(format!("look {n} {:?} {w}x{h} scale {scale} text {text} body {}: {a} → {b}", day.ymd(), l.body_px)) } }
                last = now;
            }
        });
    } });
    let lost = lost.into_inner().unwrap();
    assert!(lost.is_empty(), "{}\n{}", lost.len(), lost[..lost.len().min(25)].join("\n"));
}

#[test]
fn long_text_is_broken_between_words() {
    use playvas_calendar_core::sticker::wrap;
    let all = |t: &str, max| wrap(&Rough, t, 10.0, max);
    assert_eq!(all("가나다 라마바 사아", 45.0), ["가나다", "라마바", "사아"]);
    assert_eq!(all("가나다라마바사", 27.0), ["가나다", "라마바", "사"]);
    assert_eq!(all("a\n\nb\n\n", 100.0), ["a", "", "b"]);
    assert_eq!((all("", 50.0).len(), all("가나", 1.0).len(), all("   가", 5.0).len()), (0, 2, 2));
}

/// The name of a holiday moves up when the window grows, and the free lines are then no longer next to each other.
/// Not with entries over several days that overlap: the lines they leave free may be apart whatever is done.
#[test]
fn a_wider_window_keeps_the_notes() {
    let item = || vec![Item { title: "치과".into(), note: "미소치과 3층".into(), ..Item::default() }];
    for (a, la) in (20..26).flat_map(|a| (1..6).map(move |l| (a, l))) { for (b, lb) in (20..27).flat_map(|b| (1..5).map(move |l| (b, l))).filter(|b| b.0 > a + la) {
        let mut c = sample::empty(2026, 5, d(2026, 5, 15));
        let day = |k: i32| d(2026, 5, 1).add(k - 1);
        c.spans = vec![Span::new("여행", day(a), day(a + la), 2), Span::new("출장", day(b), day(b + lb), 3)];
        for k in [24, 25, 26] { c.items.insert(day(k), item()); }
        for h in [600, 760] {
            let mut last: Vec<(u32, usize, f32)> = Vec::new();
            for w in (700..1000).step_by(3) {
                let f = Frame { w, h, scale: 1.0, text: 1.0 };
                let l = compose(f, &c, &Options::default(), &Rough);
                let now: Vec<_> = l.days.iter().filter(|p| (24..=26).contains(&p.date.day()) && p.date.month() == 5).map(|p| (p.date.day(), p.shown + p.notes, l.body_px)).collect();
                for (x, y) in last.iter().zip(&now) { assert!(x.1 <= y.1 || x.2 < y.2, "{a}+{la} {b}+{lb} {w}x{h}: {x:?} → {y:?}") }
                if w % 60 == 40 { assert_eq!(audit(&l, f, &c, &Options::default(), &Rough), Vec::<String>::new()) }
                last = now;
            }
        }
    } }
}

#[test]
fn an_empty_calendar_shows_where_to_begin() {
    let (mut shown, mut all) = (0, 0);
    for o in looks() { for scale in [1.0, 1.25, 1.5, 2.0] { for w in (180..1500).step_by(47) { for h in (150..1000).step_by(61) {
        let f = Frame { w: (w as f32 * scale) as i32, h: (h as f32 * scale) as i32, scale, text: 1.0 };
        for today in [d(2027, 5, 5), d(2027, 5, 12)] {
            let c = sample::empty(2027, 5, today);
            let mut l = compose(f, &c, &o, &Rough);
            let n = l.shapes.len();
            l.invite(today, scale, &Rough);
            all += 1;
            if l.shapes.len() == n { continue }
            shown += 1;
            let day = l.days.iter().find(|p| p.date == today).unwrap().rect;
            let Some(Shape::Outline { rect: r, .. }) = l.shapes.get(n) else { panic!("{:?}", l.shapes[n]) };
            assert!(r.x >= day.x && r.right() <= day.right() && r.y >= day.y && r.bottom() <= day.bottom(), "{w}x{h}");
            assert_eq!(l.hit(r.x + r.w / 2.0, r.y + r.h / 2.0), Some(Hit::Add(today)));
            for k in &l.shapes[..n] { if let Shape::Text { rect, text, .. } = k { assert!(rect.x >= r.right() || r.x >= rect.right() || rect.y >= r.bottom() || r.y >= rect.bottom(), "over {text}, {w}x{h}") } }
        }
    } } } }
    assert!(shown * 3 > all, "{shown} of {all}");
}
