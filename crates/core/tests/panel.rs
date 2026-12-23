use playvas_calendar_core::{date::Date, duty::{self, Duties}, find, layout::*, panel::{self, *}, settings::{self, *}, theme::{THEMES, contrast}};

struct Rough;
impl Measure for Rough {
    fn width(&self, text: &str, px: f32, weight: Weight) -> f32 {
        text.chars().map(|c| match c { '가'..='힣' => 0.88, '0'..='9' => 0.62, ' ' | '.' | ':' => 0.28, '…' => 0.9, c if c.is_ascii() => 0.6, _ => 1.2 }).sum::<f32>() * px * if !matches!(weight, Weight::SemiBold | Weight::Bold) { 1.0 } else { 1.06 }
    }
}
const SCALES: [f32; 6] = [1.0, 1.25, 1.5, 1.75, 2.0, 2.5];

fn state(order: &str) -> State {
    let today = Date::new(2026, 12, 23).unwrap();
    let mut duties = Duties::default();
    duties.set(duty::read(order), today, None);
    State {
        today, start: true, visible: true, locked: false, week_start: 0, text: 100, weeks: 0, dim_past: true, lunar: 1, terms: false, week_numbers: false, ddays: true, saturday_blue: false, theme: 0, follow: true, accent: None, opacity: 0, dense: 86, least: 80, dark: true, desktop: 0x808080, color: 4,
        duties, duties_on: true, usable: (true, false), remind: true, again: 10, several: false, backups: (0..9).map(|n| settings::Backup { day: today.add(-(n % 7)), before: (n > 6).then_some((15, 47)), file: format!("{n}") }).collect(), ask: Some(Act::Restore("1".into())), version: "0.0.1".into(),
    }
}
fn overlap(a: &Rect, b: &Rect) -> bool { a.right().min(b.right()) - a.x.max(b.x) > 0.6 && a.bottom().min(b.bottom()) - a.y.max(b.y) > 0.6 }

/// Text lies next to other text, inside the window, and says all of what it should.
fn check<A: Clone>(p: &Panel<A>, w: f32, h: f32, top: f32, what: &str) {
    let texts: Vec<_> = p.shapes.iter().filter_map(|s| match s { Shape::Text { rect, text, px, weight, .. } => Some((*rect, text, *px, *weight)), _ => None }).filter(|t| t.0.y + t.0.h / 2.0 > top || t.0.y == 0.0).collect();
    for (i, (r, t, px, weight)) in texts.iter().enumerate() {
        assert!(r.x >= 0.0 && r.right() <= w + 0.6, "{what}: outside {t}");
        assert!(Rough.width(t, *px, *weight) <= r.w + 0.6 && px * 1.2 <= r.h, "{what}: cut {t}");
        for (b, u, ..) in &texts[i + 1..] { assert!(!overlap(r, b), "{what}: {t} / {u}") }
    }
    for (i, (r, _)) in p.hits().iter().enumerate() {
        assert!(r.w > 0.0 && r.x >= 0.0 && r.right() <= w + 0.6 && r.y < h, "{what}: button {r:?}");
        for (b, _) in &p.hits()[i + 1..] { assert!(!overlap(r, b) || r.y < top || b.y < top || b.x < w * 0.2, "{what}: buttons {r:?} {b:?}") }
    }
}

#[test]
fn every_page_of_the_settings_fits() {
    for order in ["", "주간 주간 야간 야간 비번 휴무", "DDEENNOO", &"야간당직근무조 오전당직 오후당직 비번 휴무 교육훈련 연차 당직 ".repeat(6)] {
        let s = state(order);
        for scale in SCALES { for page in 0..PAGES.len() {
            let what = format!("{} at {scale} with {order}", PAGES[page].0);
            let (w, h) = ((SETTINGS.0 * scale).round(), (SETTINGS.1 * scale).round());
            let open = settings::compose(scale, &Rough, &s, page, 0.0);
            check(&open, w, h, (TOP * scale).round(), &what);
            assert_eq!(open.field.is_some(), page == DUTY);
            // Everything can be reached by scrolling
            let end = settings::compose(scale, &Rough, &s, page, open.most);
            check(&end, w, h, (TOP * scale).round(), &what);
            assert!(!end.shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text.ends_with('…'))), "{what}: shortened");
            let last = end.hits().iter().filter(|(r, a)| r.x > w * 0.21 && *a != Act::Close).map(|(r, _)| r.bottom()).fold(0.0, f32::max);
            assert!(last <= h, "{what}: {last} below {h}");
        } }
    }
}

#[test]
fn clicks_in_the_settings_do_what_they_show() {
    let s = state("주간 야간 휴무");
    let p = |page| settings::compose(1.0, &Rough, &s, page, 0.0);
    let on = |p: &Panel<Act>, name: &str| p.shapes.iter().rev().find_map(|s| match s { Shape::Text { rect, text, .. } if text == name => p.hit(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0), _ => None });
    assert_eq!(on(&p(0), "2주"), Some(Act::Weeks(2)));
    assert_eq!(on(&p(0), "그대로"), Some(Act::DimPast(false)));
    for (n, t) in THEMES.iter().enumerate() { assert_eq!(on(&p(0), t.name), Some(Act::Theme(n))) }
    assert_eq!(on(&p(1), "자료"), Some(Act::Page(4)));
    assert_eq!(on(&p(1), "모든 날"), Some(Act::Lunar(2)));
    assert_eq!(on(&p(1), "음력"), None);
    // The desktop can only be followed by themes that have colours for it
    let follow = |theme| settings::compose(1.0, &Rough, &State { theme, ..s.clone() }, 0, 0.0).hits().iter().any(|h| h.1 == Act::Follow(false));
    assert!(follow(0) && follow(3) && ![1, 2, 4, 5].into_iter().any(follow));
    assert_eq!(on(&p(DUTY), "전체"), Some(Act::Order { all: true }));
    assert_eq!(on(&p(DUTY), "오늘부터"), None, "cannot be used now");
    // The first name on the page is that of today, colours come after it
    assert!(p(DUTY).hits().iter().any(|h| h.1 == Act::Align(1)) && p(DUTY).hits().iter().any(|h| h.1 == Act::DutyColor("야간".into(), 6)));
    assert!(p(4).hits().iter().any(|h| h.1 == Act::Restore("1".into())) && p(4).hits().iter().any(|h| h.1 == Act::Ask(None)));
    assert_eq!(p(0).hit(730.0, 5.0), Some(Act::Close));
    // Older orders are only removed after a question
    let all = Act::Order { all: true };
    let mut s = State { several: true, ..s.clone() };
    let hits = |s: &State| settings::compose(1.0, &Rough, s, DUTY, 0.0).hits().iter().map(|h| h.1.clone()).collect::<Vec<_>>();
    assert!(!hits(&s).contains(&all) && hits(&s).contains(&Act::Ask(Some(all.clone().into()))));
    s.ask = Some(all.clone());
    assert!(hits(&s).contains(&all) && hits(&s).contains(&Act::Ask(None)));
}

#[test]
fn sliders_follow_the_mouse() {
    let s = state("");
    let p = settings::compose(1.5, &Rough, &s, 0, 0.0);
    let [opacity, text] = p.slides() else { panic!("{}", p.slides().len()) };
    let (a, b) = (opacity.track.x, opacity.track.right());
    assert_eq!([a - 300.0, a, (a + b) / 2.0, b, b + 900.0].map(|x| opacity.at(x)), [80, 80, 90, 100, 100].map(Act::Opacity));
    // Every value can be reached, and lies where it is drawn
    let mut all: Vec<Act> = (0..=text.track.w as i32).map(|x| text.at(text.track.x + x as f32)).collect();
    all.dedup();
    assert_eq!(all, (80..=160).step_by(5).map(Act::Text).collect::<Vec<_>>());
    let y = text.track.y;
    assert!(p.slide(text.track.x, y) == Some(1) && p.slide(text.track.right(), y) == Some(1) && p.slide(text.track.x - 60.0, y).is_none() && p.hit(text.track.x + 5.0, y).is_none());
}

#[test]
fn both_shades_can_be_read() {
    for c in [&DARK, &LIGHT] {
        for on in [c.back, c.side, c.tint] { assert!(contrast(c.ink, on) >= 7.0 && contrast(c.sub, on) >= 4.5, "{on:06x}: {} {}", contrast(c.ink, on), contrast(c.sub, on)) }
        assert!(contrast(c.ink, c.chip) >= 7.0 && contrast(c.accent, c.back) >= 4.5 && contrast(c.accent, c.tint) >= 4.0 && contrast(c.on_accent, c.accent) >= 4.5 && contrast(c.on_red, c.red) >= 4.5 && contrast(c.red, c.back) >= 4.5);
        assert!(contrast(c.off, c.back) >= 2.5);
    }
}

fn found(n: usize) -> Vec<Found> {
    let titles = ["헬스", "헬스 등록 연장", "부서 전체 분기 실적 발표 및 다음 분기 계획 공유 회의 자료 헬스 정리", "👨 헬스 🇰🇷"];
    (0..n).map(|i| { let t = titles[i % 4]; Found { date: "2026-12-24 목".into(), title: t.into(), at: find::find(t, "헬스").unwrap(), right: ["19:30", "", "D-1234"][i % 3].into(), color: 1 } }).collect()
}

#[test]
fn the_search_shows_its_lines() {
    let kinds = [("전체", true, 100), ("일정", false, 101), ("할 일", false, 102), ("D-day", false, 103)];
    for scale in SCALES { for n in [0, 1, 5, 12, 13, 400] { for first in [0, 1, 388, 9999] {
        let (p, h) = panel::search(scale, &Rough, &LIGHT, &kinds, &found(n), |i| i, first, 0, true);
        check(&p, (SEARCH * scale).round(), h, 0.0, &format!("{n} at {scale} from {first}"));
        let lines: Vec<usize> = p.hits().iter().map(|h| h.1).filter(|i| *i < 100 || n > 100 && !(100..104).contains(i)).collect();
        let from = first.min(n.saturating_sub(LINES));
        assert!(n > 100 || lines.iter().copied().eq(from..n.min(from + LINES)), "{lines:?}");
        assert!(p.hits().iter().all(|(r, _)| r.bottom() <= h));
        let f = p.field.unwrap();
        assert!(f.w > 200.0 * scale && f.bottom() < 82.0 * scale);
    } } }
}

#[test]
fn found_words_are_marked_with_their_spaces_kept() {
    let title = "헬스 등록 연장";
    assert_eq!(find::parts(title, &find::find(title, "등록").unwrap()), [("헬스 ".into(), false), ("등록".into(), true), (" 연장".into(), false)]);
    assert_eq!(find::parts("헬…", &[0..2]), [("헬".into(), true), ("…".into(), false)]);
    assert_eq!(find::parts("병원", &[]), [("병원".into(), false)]);
}

#[test]
fn a_low_screen_can_be_scrolled() {
    let s = state("주간 야간 휴무");
    for (scale, h) in [(1.5, 720.0), (2.0, 1032.0), (1.0, 400.0)] { for page in 0..PAGES.len() {
        let open = settings::compose_in(h, scale, &Rough, &s, page, 0.0);
        let end = settings::compose_in(h, scale, &Rough, &s, page, open.most);
        check(&end, (SETTINGS.0 * scale).round(), h, (TOP * scale).round(), PAGES[page].0);
        if page == 0 { assert!(open.most > 0.0 && end.hits().iter().any(|(r, a)| *a == Act::Size(3) && r.bottom() <= h), "{h}") }
    } }
}
