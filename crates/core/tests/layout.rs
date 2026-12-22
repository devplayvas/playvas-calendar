use playvas_calendar_core::{audit::audit, date::Date, layout::*, sample};

/// Approximate widths without a font. The real font is covered by `preview check`.
struct Rough;
impl Measure for Rough {
    fn width(&self, text: &str, px: f32, weight: Weight) -> f32 {
        // a joined emoji is as wide as one character
        let mut joined = false;
        let em: f32 = text.chars().map(|c| match c { '\u{200d}' => { joined = true; 0.0 } _ if std::mem::take(&mut joined) => 0.0, '\u{1f1e6}'..='\u{1f1ff}' => 0.65, '가'..='힣' => 0.88, '0'..='9' => 0.62, ' ' | '.' | ':' => 0.28, '…' => 0.9, c if c.is_ascii() => 0.56, _ => 1.2 }).sum();
        em * px * if weight == Weight::Regular { 1.0 } else { 1.05 }
    }
}
fn d(y: i32, m: u32, k: u32) -> Date { Date::new(y, m, k).unwrap() }

fn sweep(contents: &[Content], scales: &[f32], texts: &[f32], step: usize) {
    let o = Options::default();
    let mut jobs = Vec::new();
    for c in contents { for &scale in scales { for &text in texts { jobs.push((c, scale, text)) } } }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let count = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get().min(12)) {
        s.spawn(|| loop {
            let Some(&(c, scale, text)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) else { break };
            for w in (170..2600).step_by(step) { for h in (130..1500).step_by(step + 6) {
                let f = Frame { w: (w as f32 * scale) as i32, h: (h as f32 * scale) as i32, scale, text };
                let l = compose(f, c, &o, &Rough);
                let bad = audit(&l, f, c, &o, &Rough);
                assert!(bad.is_empty(), "{f:?} {}-{} {:?} {} weeks\n{}", c.year, c.month, l.detail, l.weeks, bad[..bad.len().min(6)].join("\n"));
                count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            } }
        });
    });
    println!("sizes checked: {}", count.into_inner());
}

#[test]
fn no_overlap_or_cut_text_at_any_size() {
    let contents = [sample::december(), sample::crowded(2026, 5, d(2026, 5, 24)), sample::crowded(2026, 2, d(2026, 2, 28)), sample::crowded(2027, 10, d(2027, 1, 1)), sample::empty(2027, 5, d(2027, 5, 1))];
    sweep(&contents, &[1.0, 1.25, 1.5, 1.75, 2.0, 2.5], &[0.85, 1.0, 1.2, 1.4], 29);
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
        s.spawn(move || for c in [sample::december(), sample::empty(2026, 5, d(2026, 5, 3))] {
            let o = Options::default();
            let at = |w: i32, h: i32| { let l = compose(Frame { w, h, scale, text }, &c, &o, &Rough); (rank(l.detail), l.weeks) };
            let px = |v: i32| (v as f32 * scale) as i32;
            for h in (140..1100).step_by(23) {
                let mut last = (0, 0);
                for w in px(180)..px(2000) { let n = at(w, px(h)); assert!(n.0 >= last.0 && n.1 >= last.1, "width {w} height {} scale {scale} text {text}: {last:?} → {n:?}", px(h)); last = n; }
            }
            for w in (180..2000).step_by(61) {
                let mut last = (0, 0);
                for h in px(140)..px(1500) { let n = at(px(w), h); assert!(n.0 >= last.0 && n.1 >= last.1, "width {} height {h} scale {scale} text {text}: {last:?} → {n:?}", px(w)); last = n; }
            }
        });
    } });
}

#[test]
fn every_week_shows_the_same_number_of_lines() {
    let mut c = sample::empty(2026, 9, d(2026, 9, 10));
    c.info.clear();
    for i in -7..45 { c.items.insert(d(2026, 9, 1).add(i), vec![Item { title: "회의".into(), time: None, kind: Kind::Event, color: 0 }; 9]); }
    for h in 200..1200 {
        let l = compose(Frame { w: 700, h, scale: 1.0, text: 1.0 }, &c, &Options::default(), &Rough);
        assert!(l.days.iter().all(|p| p.shown == l.days[0].shown), "height {h}");
    }
}

/// Breaks a good layout on purpose to see that the audit notices.
#[test]
fn the_audit_notices_broken_layouts() {
    let c = sample::december();
    let o = Options::default();
    type Break = fn(&mut Layout);
    let cases: [(&str, Break); 12] = [
        ("titles removed", |l| l.shapes.retain(|s| !matches!(s, Shape::Text { text, .. } if text == "팀 회의"))),
        ("marks removed", |l| l.shapes.retain(|s| !matches!(s, Shape::Fill { ink: Ink::Palette(_), rect, .. } if rect.w < rect.h))),
        ("bars removed", |l| l.shapes.retain(|s| !matches!(s, Shape::Fill { ink: Ink::Palette(_), rect, .. } if rect.w > rect.h * 3.0))),
        ("bar titles removed", |l| l.shapes.retain(|s| !matches!(s, Shape::Text { ink: Ink::White, .. }))),
        ("check boxes removed", |l| l.shapes.retain(|s| !matches!(s, Shape::Check { .. }))),
        ("month removed", |l| l.shapes.retain(|s| !matches!(s, Shape::Text { text, .. } if text == "12월"))),
        ("weekday colour", |l| for s in &mut l.shapes { if let Shape::Text { text, ink, .. } = s && text == "토" { *ink = Ink::Sub } }),
        ("holiday name", |l| for s in &mut l.shapes { if let Shape::Text { text, .. } = s && text == "성탄절" { *text = "…".into() } }),
        ("last week missing", |l| l.days.truncate(28)),
        ("everything removed", |l| { l.shapes.clear(); l.days.clear(); }),
        ("text outside its cell", |l| for s in &mut l.shapes { if let Shape::Text { text, rect, .. } = s && text == "치과" { rect.x += 90.0 } }),
        ("negative bar", |l| l.shapes.push(Shape::Fill { rect: Rect { x: 200.0, y: 200.0, w: -50.0, h: 10.0 }, ink: Ink::Palette(0), radius: 0.0, faded: false })),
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
    c.items.insert(d(2026, 12, 25), vec![Item { title: "회의\n장소: 3층\n준비물".into(), time: Some((9, 5)), kind: Kind::Event, color: 0 }; 150]);
    for (w, h) in [(180, 140), (320, 640), (672, 300), (900, 700), (1400, 900)] {
        let f = Frame { w, h, scale: 1.0, text: 1.0 };
        let l = compose(f, &c, &Options::default(), &Rough);
        assert_eq!(audit(&l, f, &c, &Options::default(), &Rough), Vec::<String>::new(), "{w}x{h}");
    }
}
