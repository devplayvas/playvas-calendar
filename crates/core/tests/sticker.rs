use playvas_calendar_core::{date::Date, layout::{Measure, Rect, Shape, Weight}, panel::Shade, sample, sticker::*, theme::contrast};

struct Rough;
impl Measure for Rough {
    fn width(&self, text: &str, px: f32, weight: Weight) -> f32 {
        let wide: f32 = text.chars().map(|c| if c.is_ascii() { 0.56 } else { 0.92 }).sum();
        wide * px * if weight == Weight::Regular { 1.0 } else { 1.05 }
    }
}
fn boxes(shapes: &[Shape]) -> Vec<(Rect, String)> {
    shapes.iter().filter_map(|s| Some(match s {
        Shape::Text { rect, text, .. } => (*rect, text.clone()),
        Shape::Check { rect, .. } => (*rect, "box".into()),
        Shape::Icon { rect, icon, .. } => (*rect, format!("{icon:?}")),
        Shape::Veil { rect, .. } => (*rect, "hidden".into()),
        _ => return None,
    })).collect()
}
fn apart(a: &Rect, b: &Rect) -> bool { a.x >= b.right() - 0.6 || b.x >= a.right() - 0.6 || a.y >= b.bottom() - 0.6 || b.y >= a.bottom() - 0.6 }

#[test]
fn nothing_overlaps_and_everything_can_be_reached_at_any_size() {
    for k in [Sheet::default(), sample::sheet(), sample::sheet_much()] { for s in [0.8, 1.0, 1.25, 1.5, 2.4] { for w in (170..=420).step_by(25) { for h in (120..=700).step_by(29) { for veil in [false, true] {
        let size = ((w as f32 * s).round(), (h as f32 * s).round());
        let (_, last) = compose(s, &Rough, &PAPERS[0].1, &k, size, veil);
        let mut seen = std::collections::HashSet::new();
        for skip in (0..=last).step_by(if last > 60 { 1 + last / 40 } else { 1 }).chain([last]) {
            let (p, again) = compose(s, &Rough, &PAPERS[0].1, &Sheet { skip, ..k.clone() }, size, veil);
            assert_eq!(again, last);
            let all = boxes(&p.shapes);
            for (i, (r, name)) in all.iter().enumerate() {
                assert!(r.x >= 0.0 && r.y >= 0.0 && r.right() <= size.0 + 0.6 && r.bottom() <= size.1 + 0.6, "{name} outside {w}x{h} at {s}");
                for (q, other) in &all[i + 1..] { assert!(apart(r, q), "{name} over {other}, {w}x{h} at {s}, {skip}") }
            }
            if veil { assert!(!all.iter().any(|(_, t)| k.tasks.iter().any(|x| x.title == *t) || k.dated.iter().any(|x| x.title == *t) || k.memo.lines().any(|x| !x.trim().is_empty() && x == t))) }
            // What is clicked is what is drawn there
            for (r, spot) in p.hits() { if p.hit(r.right() - 1.0, r.y + r.h / 2.0) == Some(*spot) || matches!(spot, Spot::Memo) { seen.insert(format!("{spot:?}")); } }
            for (r, spot) in p.hits() { if let Spot::TaskCheck(_) | Spot::DatedCheck(_) = spot { assert_eq!(p.hit(r.x + 3.0, r.y + 3.0), Some(*spot)); seen.insert(format!("{spot:?}")); } }
            if skip == last && !k.memo.is_empty() && w >= 300 && !veil { let end = k.memo.lines().last().unwrap().trim(); assert!(all.iter().any(|(_, t)| end.ends_with(t.trim())), "end of the memo, {w}x{h}") }
            // There is always room to begin a memo
            if skip == last { assert!(p.field.is_some_and(|r| r.h >= 1.0) && seen.contains("Memo"), "no memo at {w}x{h}") }
        }
        if last <= 60 {
            for n in 0..k.tasks.len() { assert!(seen.contains(&format!("{:?}", Spot::Task(n))) && seen.contains(&format!("{:?}", Spot::TaskCheck(n)))) }
            for n in 0..k.dated.len() { assert!(seen.contains(&format!("{:?}", Spot::Dated(n))) && seen.contains(&format!("{:?}", Spot::DatedCheck(n)))) }
        }
        for s in [Spot::Add, Spot::More, Spot::Close] { assert!(last > 60 || seen.contains(&format!("{s:?}")), "{s:?} {w}x{h}") }
    } } } } }
}

#[test]
fn a_larger_sheet_never_shows_less() {
    let shown = |w: i32, h: i32| { let (p, last) = compose(1.0, &Rough, &PAPERS[0].1, &sample::sheet(), (w as f32, h as f32), false); (last, boxes(&p.shapes).iter().filter(|b| b.1 == "box").count(), p.shapes.iter().filter(|s| matches!(s, Shape::Text { .. })).count()) };
    for w in 170..420 { let (a, b) = (shown(w, 460), shown(w + 1, 460)); assert!(b.1 >= a.1 && b.2 + 1 >= a.2, "{w}: {a:?} {b:?}") }
    for h in 120..700 { let (a, b) = (shown(300, h), shown(300, h + 1)); assert!(b.0 <= a.0 && b.1 >= a.1 && b.2 >= a.2, "{h}: {a:?} {b:?}") }
    assert_eq!(shown(300, 500).0, 0);
}

#[test]
fn every_paper_can_be_read() {
    for (name, c) in &PAPERS {
        let Shade { back, side, ink, sub, red, chip, accent, .. } = *c;
        for on in [back, side, chip] { assert!(contrast(ink, on) >= 7.0, "{name}: {}", contrast(ink, on)) }
        for on in [back, side] { assert!(contrast(sub, on) >= 4.5, "{name}: {}", contrast(sub, on)) }
        assert!(contrast(red, back) >= 4.5 && contrast(accent, chip) >= 4.5, "{name}: {} {}", contrast(red, back), contrast(accent, chip));
        let t = c.theme();
        for n in 0..7 { assert!(contrast(t.mark(n), back) >= 2.5, "{name} {n}: {}", contrast(t.mark(n), back)) }
    }
}

#[test]
fn what_is_to_be_done_soon_is_grouped_by_week() {
    let d = |m, k| Date::new(2026, m, k).unwrap();
    let today = d(12, 24); // Thursday
    let of = |start, day| group(today, start, day);
    assert_eq!([d(12, 20), d(12, 24), d(12, 25), d(12, 26), d(12, 27)].map(|x| of(0, x)), [Some(Group::Today), Some(Group::Today), Some(Group::Week), Some(Group::Week), Some(Group::Next)]);
    // From Monday the Sunday is still in this week
    assert_eq!([d(12, 27), d(12, 28)].map(|x| of(1, x)), [Some(Group::Week), Some(Group::Next)]);
    assert_eq!([Date::new(2027, 1, 2).unwrap(), Date::new(2027, 1, 3).unwrap()].map(|x| of(0, x)), [Some(Group::Next), None]);
}

#[test]
fn a_long_memo_without_line_ends_is_measured_in_pieces() {
    struct Counts(std::cell::Cell<usize>);
    impl Measure for Counts { fn width(&self, t: &str, px: f32, w: Weight) -> f32 { self.0.set(self.0.get() + t.chars().count()); Rough.width(t, px, w) } }
    let long: String = "가나다라 마바사 abc ".chars().cycle().take(10_000).collect();
    let m = Counts(Default::default());
    let lines = wrap(&m, &long, 13.0, 250.0);
    assert!(m.0.get() < 1_000_000, "{} letters", m.0.get());
    assert!(lines.iter().all(|l| Rough.width(l, 13.0, Weight::Regular) <= 250.0));
    let letters = |t: &str| t.chars().filter(|c| *c != ' ').collect::<String>();
    assert_eq!(letters(&lines.concat()), letters(&long));
}

/// The heading of the memo stays above it while it is written, and there is room for some lines.
#[test]
fn the_memo_is_written_below_its_heading() {
    for k in [Sheet::default(), sample::sheet(), sample::sheet_much()] { for s in [1.0, 1.5] { for w in [170, 300] { for h in (120..=700).step_by(29) { for skip in [0, 3, 9, 200] {
        let size = ((w as f32 * s).round(), (h as f32 * s).round());
        let (_, last) = compose(s, &Rough, &PAPERS[0].1, &k, size, false);
        let (p, _) = compose(s, &Rough, &PAPERS[0].1, &Sheet { skip: skip.min(last), writes: true, ..k.clone() }, size, false);
        let head = boxes(&p.shapes).into_iter().find(|b| b.1 == "메모").expect("the heading is visible").0;
        let field = p.field.expect("room for the memo");
        assert!(field.y >= head.bottom() - 0.6 && field.bottom() <= size.1, "{w}x{h} at {s}: {head:?} {field:?}");
        assert!(field.h >= 96.0 * s - 1.0 || head.y < 50.0 * s, "{w}x{h} at {s}: only {field:?}");
    } } } } }
}
