use playvas_calendar_core::{ics::{Left, Why}, date::Date, duty::{self, Duties}, find, hotkey::{HOTKEYS, Key}, layout::*, panel::{self, *}, settings::{self, *}, theme::{KIND, THEMES, contrast}, typeface::{self, Chosen, Installed, Stored, TYPEFACES}};

struct Rough;
impl Measure for Rough {
    fn width(&self, text: &str, px: f32, weight: Weight) -> f32 {
        text.chars().map(|c| match c { '가'..='힣' => 0.88, '0'..='9' => 0.62, ' ' | '.' | ':' => 0.28, '…' => 0.9, c if c.is_ascii() => 0.6, _ => 1.2 }).sum::<f32>() * px * if !matches!(weight, Weight::SemiBold | Weight::Bold) { 1.0 } else { 1.06 }
    }
}
const SCALES: [f32; 6] = [1.0, 1.25, 1.5, 1.75, 2.0, 2.5];

fn letters() -> Letters {
    let own = |name: &str, other: &str, korean| Installed { name: name.into(), other: other.into(), korean };
    Letters { installed: vec![own("맑은 고딕", "Malgun Gothic", true), own("Arial", "Arial", false), own("나눔고딕", "NanumGothic", true), own("아주 긴 이름을 가진 어느 회사의 전용 서체 네오 울트라 와이드", "Some Corporate Typeface Neo Ultra Wide Condensed", true)].into(), stored: vec![Stored::Coming, Stored::Failed, Stored::Here], ..Letters::default() }
}
fn state(order: &str) -> State {
    let today = Date::new(2026, 12, 23).unwrap();
    let mut duties = Duties::default();
    duties.set(duty::read(order), today, None);
    State {
        today, start: true, visible: true, locked: false, week_start: 0, text: 100, letters: letters(), weeks: 0, dim_past: true, lunar: 1, terms: false, week_numbers: false, ddays: true, saturday_blue: false, theme: 0, themes: Themes::default(), follow: true, accent: None, opacity: 0, dense: 86, least: 80, dark: true, desktop: 0x808080, color: 4,
        duties, duties_on: true, usable: (true, false), remind: true, again: 10, todos: true, overdue: false, sync: Together { service: Service::Folder, google: true, account: String::new(), signing: false, again: false, folder: "C:\\Users\\Playvas\\OneDrive\\문서\\달력".into(), auto: true, battery: true, last: "오늘 19:41".into(), busy: false, trouble: None, devices: vec![("집 PC".into(), "현재 기기".into()), ("노트북".into(), "오늘 08:12".into())] }, shield: false, by_weeks: true, one_click: false, peek: true, tray_date: true, tray_opens: true, keys: [(Some(HOTKEYS[0].2), false), (Some(HOTKEYS[1].2), true), (Some(HOTKEYS[2].2), false), (None, false)], listens: Some(2), several: false, backups: (0..9).map(|n| settings::Backup { day: today.add(-(n % 7)), before: (n > 6).then_some((15, 47)), file: format!("{n}") }).collect(), file: Some(Taken { name: "가족 달력.ics".into(), new: 128, known: 3, days: Some((today, today.add(400))), left: vec![Left { title: "월급날".into(), date: Some(today), why: Why::Rule }], altered: vec![Left { title: "정산".into(), date: Some(today), why: Why::LastDay }], done: false }), span: 0, trash: vec![Gone { id: "a".into(), title: "치과".into(), date: Some(today), repeats: true, left: 30 }, Gone { id: "b".into(), title: "책장 정리".into(), date: None, repeats: false, left: 1 }], ask: Some(Act::Restore("1".into())), version: "0.0.1".into(),
    }
}
fn overlap(a: &Rect, b: &Rect) -> bool { a.right().min(b.right()) - a.x.max(b.x) > 0.6 && a.bottom().min(b.bottom()) - a.y.max(b.y) > 0.6 }

/// Text lies next to other text, inside the window, and says all of what it should.
fn check<A: Clone>(p: &Panel<A>, w: f32, h: f32, top: f32, what: &str) {
    // What was scrolled behind a part that is held is covered by it
    let covers: Vec<(usize, Rect)> = p.shapes.iter().enumerate().skip(1).filter_map(|(i, s)| match s { Shape::Fill { rect, .. } if rect.x == 0.0 && rect.w >= w - 1.0 => Some((i, *rect)), _ => None }).collect();
    let seen = |i: usize, r: &Rect| covers.iter().filter(|c| c.0 > i).fold(Some(*r), |r, (_, c)| {
        let r = r?;
        if c.y <= r.y && c.bottom() > r.y { let y = c.bottom().min(r.bottom()); Some(Rect { y, h: r.bottom() - y, ..r }).filter(|r| r.h > 0.5) } else if c.y < r.bottom() && c.bottom() >= r.bottom() { Some(Rect { h: c.y - r.y, ..r }) } else { Some(r) }
    });
    let samples: Vec<Rect> = p.shapes.iter().enumerate().filter_map(|(i, s)| match s { Shape::Sample { rect, .. } => seen(i, rect), _ => None }).collect();
    let texts: Vec<_> = p.shapes.iter().enumerate().filter_map(|(i, s)| match s { Shape::Text { rect, text, px, weight, .. } => Some((seen(i, rect)?, text, *px, *weight, rect.h)), _ => None }).filter(|t| t.0.y + t.0.h / 2.0 > top || t.0.y == 0.0).collect();
    for (i, (r, t, px, weight, high)) in texts.iter().enumerate() {
        assert!(r.x >= 0.0 && r.right() <= w + 0.6, "{what}: outside {t}");
        assert!(!samples.iter().any(|b| overlap(r, b)), "{what}: {t} on the name of a typeface");
        assert!(Rough.width(t, *px, *weight) <= r.w + 0.6 && px * 1.2 <= *high, "{what}: cut {t}");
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
            assert_eq!(open.field.is_some(), matches!(page, DUTY | LETTERS));
            // Everything can be reached by scrolling
            let end = settings::compose(scale, &Rough, &s, page, open.most);
            check(&end, w, h, (TOP * scale).round(), &what);
            // Only the second name of a typeface may be too long
            assert!(page == LETTERS || !end.shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text.ends_with('…'))), "{what}: shortened");
            let last = end.hits().iter().filter(|(r, a)| r.x > w * 0.21 && *a != Act::Close).map(|(r, _)| r.bottom()).fold(0.0, f32::max);
            assert!(last <= h, "{what}: {last} below {h}");
        } }
    }
}

#[test]
fn clicks_in_the_settings_do_what_they_show() {
    let s = state("주간 야간 휴무");
    let s = State { file: None, ..s };
    let p = |page| settings::compose(1.0, &Rough, &s, page, 0.0);
    let on = |p: &Panel<Act>, name: &str| p.shapes.iter().rev().find_map(|s| match s { Shape::Text { rect, text, .. } if text == name => p.hit(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0), _ => None });
    // The first page has what is looked for first
    assert!(p(0).hits().iter().any(|h| h.1 == Act::Start(!s.start)));
    assert_eq!(on(&p(SCREEN), "2주"), Some(Act::Weeks(2)));
    assert_eq!(on(&p(SCREEN), "그대로"), Some(Act::DimPast(false)));
    for (n, t) in THEMES.iter().enumerate() { assert!([0.0, 1e9].iter().any(|at| on(&settings::compose(1.0, &Rough, &s, LOOKS, *at), t.name) == Some(Act::Theme(n))), "{}", t.name) }
    assert_eq!(on(&p(DAYS), "자료"), Some(Act::Page(FILES)));
    assert_eq!(on(&p(DAYS), "모든 날"), Some(Act::Lunar(2)));
    assert_eq!(on(&p(DAYS), "음력"), None);
    // The desktop can only be followed by themes that have colours for it
    let follow = |theme| settings::compose(1.0, &Rough, &State { theme, ..s.clone() }, SCREEN, 0.0).hits().iter().any(|h| h.1 == Act::Follow(false));
    assert!(follow(0) && follow(3) && ![1, 2, 4, 5].into_iter().any(follow));
    assert_eq!(on(&p(DUTY), "전체"), Some(Act::Order { all: true }));
    assert_eq!(on(&p(DUTY), "오늘부터"), None, "cannot be used now");
    // The first name on the page is that of today, colours come after it
    assert!(p(DUTY).hits().iter().any(|h| h.1 == Act::Align(1)) && p(DUTY).hits().iter().any(|h| h.1 == Act::DutyColor("야간".into(), 6)));
    assert!(p(FILES).hits().iter().any(|h| h.1 == Act::Restore("1".into())) && p(FILES).hits().iter().any(|h| h.1 == Act::Ask(None)));
    assert_eq!(p(SCREEN).hit(SETTINGS.0 - 2.0, 5.0), Some(Act::Close));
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
    let p = settings::compose(1.5, &Rough, &s, SCREEN, 0.0);
    let [opacity] = p.slides() else { panic!("{}", p.slides().len()) };
    let (a, b) = (opacity.track.x, opacity.track.right());
    assert_eq!([a - 300.0, a, (a + b) / 2.0, b, b + 900.0].map(|x| opacity.at(x)), [80, 80, 90, 100, 100].map(Act::Opacity));
    // Every value can be reached, and lies where it is drawn
    let p = settings::compose(1.5, &Rough, &s, LETTERS, 0.0);
    let [text, month, day, body] = p.slides() else { panic!("{}", p.slides().len()) };
    let every = |s: &Slide<Act>| { let mut all: Vec<Act> = (0..=s.track.w as i32).map(|x| s.at(s.track.x + x as f32)).collect(); all.dedup(); all };
    assert_eq!(every(text), (80..=160).step_by(5).map(Act::Text).collect::<Vec<_>>());
    for (s, does) in [(month, Act::MonthText as fn(u32) -> Act), (day, Act::DayText), (body, Act::BodyText)] { assert_eq!(every(s), (70..=180).step_by(5).map(does).collect::<Vec<_>>()) }
    let y = month.track.y;
    assert!(p.slide(month.track.x, y) == Some(1) && p.slide(month.track.right(), y) == Some(1) && p.slide(month.track.x - 60.0, y).is_none() && p.hit(month.track.x + 5.0, y).is_none());
}

#[test]
fn typefaces_are_found_and_chosen() {
    let l = letters();
    let names = |kind, search: &str| typeface::list(kind, search, &l.installed, &l.stored).into_iter().map(|l| l.name).collect::<Vec<_>>();
    // Everything is there once, also what the computer has as well
    let all = typeface::list(0, "", &l.installed, &l.stored);
    assert_eq!(all.len(), 2 + TYPEFACES.len() + 3);
    assert_eq!(all[2], typeface::Line { chosen: Chosen::Windows("나눔고딕".into()), name: "나눔고딕".into(), note: "Nanum Gothic".into(), sample: typeface::Sample::Free(0) });
    assert_eq!((&*all[3].note, &*all[4].note, all[5].note.starts_with("받기 ")), ("받기 실패", "Spoqa Han Sans Neo", true));
    assert_eq!(names(6, ""), ["나눔고딕", "맑은 고딕", "아주 긴 이름을 가진 어느 회사의 전용 서체 네오 울트라 와이드", "Arial"]);
    // By the beginnings of the syllables, by either name, with and without spaces
    assert!(names(0, "ㄴㄴㅅㄱㅆ").len() == 2 && names(0, "nanum pen") == ["나눔손글씨 펜"] && names(0, "나눔 고딕").contains(&"나눔고딕코딩".to_string()) && names(0, "malgun") == ["맑은 고딕"] && names(0, "프리텐") == ["프리텐다드"]);
    assert!(names(3, "고딕").is_empty() && names(1, "").len() + names(2, "").len() + names(3, "").len() + names(4, "").len() + names(5, "").len() == TYPEFACES.len() + 1);
    for (n, t) in TYPEFACES.iter().enumerate() {
        assert_eq!(Chosen::read(&Chosen::Free(n).code()), Chosen::Free(n), "{}", t.name);
        assert!((1..=2).contains(&t.files.len()) && t.files.iter().all(|f| f.sha256.len() == 64 && f.size > 100_000 && f.size < 16_000_000 && !f.at.contains(' ')), "{}", t.name);
        assert_eq!(TYPEFACES.iter().filter(|o| o.latin == t.latin || o.name == t.name).count(), 1);
    }
    for c in [Chosen::Theme, Chosen::Pretendard, Chosen::Windows("맑은 고딕: 굵게".into())] { assert_eq!(Chosen::read(&c.code()), c) }
    assert_eq!([Chosen::read("free:gone"), Chosen::read("windows:"), Chosen::read("x")], [Chosen::Theme, Chosen::Theme, Chosen::Theme]);
    // The list is scrolled below what is held, and every line of it can be reached
    let s = State { letters: l.clone(), ..state("") };
    let end = settings::compose(1.0, &Rough, &s, LETTERS, 1e9);
    assert!(end.hits().iter().any(|h| h.1 == Act::Face(Chosen::Windows("Arial".into()))) && end.slides().len() == 4 && end.field.is_some());
    // A search that finds nothing
    let none = State { letters: Letters { search: "없는 글꼴".into(), ..l }, ..s };
    assert_eq!(settings::compose(1.0, &Rough, &none, LETTERS, 0.0).most, 0.0);
}

#[test]
fn both_shades_can_be_read() {
    for c in [&DARK, &LIGHT] {
        for on in [c.back, c.side, c.tint] { assert!(contrast(c.ink, on) >= 7.0 && contrast(c.sub, on) >= 4.5, "{on:06x}: {} {}", contrast(c.ink, on), contrast(c.sub, on)) }
        assert!(contrast(c.ink, c.chip) >= 7.0 && contrast(c.accent, c.back) >= 4.5 && contrast(c.accent, c.tint) >= 4.0 && contrast(c.on_accent, c.accent) >= 4.5 && contrast(c.on_red, c.red) >= 4.5 && contrast(c.red, c.back) >= 4.5);
        assert!(contrast(c.ink, c.raise) >= 7.0 && contrast(c.sub, c.raise) >= 4.5 && contrast(c.red, c.side) >= 4.5 && contrast(c.off, c.back) >= 2.5 && contrast(c.near, c.back) >= 4.5);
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
        let (p, h) = panel::search(scale, &Rough, &LIGHT, &kinds, &found(n), |i| i, first, 0, true, false);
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
        if page == SCREEN { assert!(end.hits().iter().any(|(r, a)| *a == Act::Size(3) && r.bottom() <= h), "{h}") }
    } }
}

#[test]
fn keys_are_chosen_and_switched_off_in_the_settings() {
    let s = state("");
    let hits = |s: &State| settings::compose(1.0, &Rough, s, CONTROLS, 0.0).hits().iter().map(|h| h.1.clone()).collect::<Vec<_>>();
    let all = hits(&s);
    for a in [Act::Listen(Some(0)), Act::Listen(Some(1)), Act::Listen(None), Act::Key(2, None), Act::Listen(Some(3)), Act::ByWeeks(false), Act::OneClick(true), Act::Peek(false), Act::TrayDate(false), Act::TrayOpens(false)] { assert!(all.contains(&a), "{a:?}") }
    assert!(!all.contains(&Act::Key(0, None)));
    let texts = |s: &State| settings::compose(1.0, &Rough, s, CONTROLS, 0.0).shapes.into_iter().filter_map(|k| match k { Shape::Text { text, .. } => Some(text), _ => None }).collect::<Vec<_>>();
    assert_eq!(texts(&s).iter().filter(|t| *t == "사용 중").count(), 1);
    // The longest name still fits
    let long = Key { control: true, alt: true, shift: true, code: 0x7b };
    let s = State { keys: [(Some(long), true); 4], listens: None, ..s };
    assert_eq!(texts(&s).iter().filter(|t| *t == "Ctrl + Alt + Shift + F12").count(), 4);
}

fn entries(n: usize) -> Vec<panel::Entry> {
    let titles = ["송년회", "부서 전체 분기 실적 발표 및 다음 분기 계획 공유 회의 자료 정리와 배포", "", "👨 가족 모임 🇰🇷"];
    (0..n).map(|i| panel::Entry { when: ["18:30", "", "~12.31"][i % 3].into(), title: titles[i % 4].into(), color: 1, style: Default::default(), done: (i % 4 == 1).then_some(i % 8 == 1), note: if i % 5 == 0 { "30분 차이".into() } else { String::new() } }).collect()
}

#[test]
fn a_day_is_shown_as_a_whole() {
    let mut empty = panel::months(1.0, &Rough, &DARK, 2026, (2026, 12), (2026, 12));
    for scale in SCALES { for n in [0, 1, 4, 14, 15, 60] { for veil in [false, true] {
        let day = panel::Day { number: "25".into(), weekday: "오늘".into(), red: true, holiday: "부처님오신날 대체공휴일".into(), words: "입춘 야간당직근무조".into(), lunar: "음 윤12.15".into(), entries: entries(n) };
        let (shapes, (w, h)) = panel::peek(scale, &Rough, &LIGHT, &day, veil);
        let titles = shapes.iter().filter(|s| matches!(s, Shape::Text { text, .. } if text.contains("송년회") || text.contains("가족"))).count();
        assert_eq!(titles == 0, veil || n == 0);
        let shown = shapes.iter().filter(|s| matches!(s, Shape::Check { .. })).count() + shapes.iter().filter(|s| matches!(s, Shape::Fill { rect, .. } if rect.w <= 3.0 * scale + 1.0)).count();
        assert_eq!(shown, if n > PEEK { PEEK - 1 } else { n });
        assert_eq!(n > PEEK, shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if *text == format!("+{}", n.saturating_sub(PEEK - 1)))));
        assert!(shapes.iter().all(|s| !matches!(s, Shape::Text { rect, .. } if rect.right() > w + 0.6 || rect.bottom() > h + 0.6)));
        empty.shapes = shapes;
        check(&empty, w.max(MONTHS.0 * 2.5), h.max(MONTHS.1 * 2.5), 0.0, &format!("{n} at {scale}"));
    } } }
}

#[test]
fn a_month_is_chosen_with_one_click() {
    for scale in SCALES { for year in [1900, 2026, 2100] {
        let p = panel::months(scale, &Rough, &DARK, year, (2026, 12), (2026, 11));
        check(&p, (MONTHS.0 * scale).round(), (MONTHS.1 * scale).round(), 0.0, &format!("{year} at {scale}"));
        assert_eq!(p.hits().iter().filter(|h| matches!(h.1, Pick::Month(y, _) if y == year)).count(), 12);
        assert_eq!(p.hits().iter().filter(|h| matches!(h.1, Pick::Year(_))).count(), if year == 2026 { 2 } else { 1 });
        assert!(p.hits().iter().all(|(r, _)| r.bottom() <= (MONTHS.1 * scale).round()));
    } }
}

#[test]
fn the_quick_entry_shows_what_it_read() {
    let colors: Vec<_> = (0..7).map(|i| (i, i == 4)).collect();
    let read = [(Icon::Date, "2027년 12월 24일 목"), (Icon::Clock, "17:30"), (Icon::Repeat, "매월 셋째 수 공휴일 다음 평일"), (Icon::Bell, "30분 전"), (Icon::Flag, "D-day")].map(|(i, t)| (i, t.to_string()));
    for scale in SCALES { for n in 0..=QUICK_LINES { for k in 0..=read.len() { for veil in [false, true] {
        let (p, h) = panel::quick(scale, &Rough, &DARK, &read[..k], &colors, &entries(n), if n == QUICK_LINES { 12 } else { 0 }, veil);
        check(&p, (QUICK.0 * scale).round(), h, 0.0, &format!("{n} entries, {k} parts at {scale}"));
        let f = p.field.unwrap();
        assert!(f.w > 500.0 * scale && f.bottom() < QUICK.1 * scale && p.hits().len() == 7);
        if k == 2 { assert!(p.shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == "17:30"))) }
    } } } }
    // Every part stays, and the day and the time are not cut
    let long: Vec<(Icon, String)> = [(Icon::Date, "12월 28일 월"), (Icon::Clock, "09:00"), (Icon::Repeat, "매주 월수금 공휴일 다음 평일 ~ 1/31"), (Icon::Bell, "정각, 30분 전, 1시간 전, 1일 전"), (Icon::Entries, "할 일"), (Icon::Flag, "D-day")].map(|(i, t)| (i, t.to_string())).to_vec();
    for scale in SCALES {
        let (p, h) = panel::quick(scale, &Rough, &DARK, &long, &colors, &[], 0, false);
        check(&p, (QUICK.0 * scale).round(), h, 0.0, &format!("long parts at {scale}"));
        for (icon, _) in &long { assert!(p.shapes.iter().any(|s| matches!(s, Shape::Icon { icon: i, .. } if i == icon)), "{icon:?} at {scale}") }
        for whole in ["12월 28일 월", "09:00"] { assert!(p.shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == whole)), "{whole} at {scale}") }
    }
    for scale in SCALES { for day in ["12월 23일", "2027년 12월 23일"] {
        let (shapes, field) = panel::line(scale, &Rough, &LIGHT, 340.0 * scale, 500.0, day);
        assert!(field.w > 120.0 * scale && field.right() <= 340.0 * scale && shapes.iter().all(|s| !matches!(s, Shape::Text { rect, .. } if rect.right() > field.x)));
    } }
}

#[test]
fn long_lists_of_a_file_and_the_trash_fit() {
    let mut s = state("");
    let long = "아주 긴 제목을 가진 일정이라서 한 줄에 다 들어가지 않는 경우".to_string();
    let all = [Why::Rule, Why::Day, Why::Zone, Why::Long, Why::Broken, Why::LastDay, Why::Memo];
    let left: Vec<Left> = (0..70).map(|n| Left { title: long.clone(), date: (n % 3 > 0).then_some(s.today), why: all[n % 7] }).collect();
    s.file = Some(Taken { name: format!("{long} 그리고 더 긴 파일 이름.ics"), left: left.clone(), altered: left, ..Taken::default() });
    s.trash = (0..200).map(|n| Gone { id: n.to_string(), title: long.clone(), date: (n % 2 > 0).then_some(s.today), repeats: n % 4 > 1, left: 30 }).collect();
    for scale in SCALES {
        let (w, h) = ((SETTINGS.0 * scale).round(), (SETTINGS.1 * scale).round());
        for (page, at) in (0..20).flat_map(|n| [(FILES, n), (TRASH, n)]).map(|(p, n)| (p, n as f32 * 400.0 * scale)) { check(&settings::compose(scale, &Rough, &s, page, at), w, h, (TOP * scale).round(), &format!("lists at {scale} from {at}")) }
    }
    // Nothing new: there is nothing to take
    let p = settings::compose(1.0, &Rough, &s, FILES, 0.0);
    assert!(p.hits().iter().any(|h| h.1 == Act::Leave) && !p.hits().iter().any(|h| h.1 == Act::TakeIn));
}
#[test]
fn the_window_of_a_day_holds_everything() {
    use playvas_calendar_core::{day::{self, Around, WIDTH}, form::*, sample};
    let forms = sample::forms();
    let (_, form, head, _) = &forms[2];
    let dressed: Vec<_> = sample::dressings().into_iter().map(|(name, k)| (name, form.clone(), head.clone(), None, Some(k))).collect();
    let all: Vec<_> = forms.iter().cloned().map(|(name, f, h, n)| (name, f, h, n, None)).chain(dressed).collect();
    let inside = |r: &Rect, o: &Rect| r.x >= o.x - 0.6 && r.right() <= o.right() + 0.6 && r.y >= o.y - 0.6 && r.bottom() <= o.bottom() + 0.6;
    for scale in SCALES { for (name, form, head, chosen, dressing) in all.clone() { for screen in [2000.0, 576.0] {
        let what = format!("{name} at {scale} on {screen}");
        let most = (screen * scale as f32).floor();
        let v = day::compose(scale, &Rough, &DARK, &form, &Around { head: &head, chosen, first: 3, moved: Some((0, 2)), week_start: 1, dressing: dressing.as_ref() }, most);
        for n in 0..6 { if let Some(Shape::Outline { rect, .. }) = v.around(n, scale, &DARK) { assert!(v.panel.shapes.iter().any(|k| matches!(k, Shape::Fill { rect: b, .. } if (b.x - rect.x).abs() < 0.1 && (b.y - rect.y).abs() < 0.1 && (b.w - rect.w).abs() < 0.1 && (b.h - rect.h).abs() < 0.1)), "{n} at {scale}") } }
        let w = (WIDTH * scale).round();
        assert!(v.h <= most, "{what}: {} high", v.h);
        // What was drawn before the list and lies below it is not seen
        let list = v.list.unwrap_or(Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 });
        let back = v.list.map_or(0, |l| v.panel.shapes.iter().rposition(|s| matches!(s, Shape::Fill { rect, .. } if *rect == l)).unwrap());
        let texts: Vec<_> = v.panel.shapes.iter().enumerate().filter_map(|(i, s)| match s { Shape::Text { rect, text, px, weight, .. } if i > back || !overlap(rect, &list) => Some((*rect, text, *px, *weight)), _ => None }).collect();
        for (i, (r, t, px, weight)) in texts.iter().enumerate() {
            assert!(r.x >= 0.0 && r.right() <= w + 0.6 && r.y >= 0.0 && r.bottom() <= v.h + 0.6, "{what}: outside {t}");
            assert!(Rough.width(t, *px, *weight) <= r.w + 0.7 && px * 1.2 <= r.h, "{what}: cut {t}");
            for (b, u, ..) in &texts[i + 1..] { assert!(!overlap(r, b), "{what}: {t} / {u}") }
        }
        // Text controls are free of everything that is drawn as text, and of each other
        let fields: Vec<Rect> = v.fields.iter().flatten().copied().collect();
        for (i, f) in fields.iter().enumerate() {
            assert!(f.w > 20.0 * scale && f.right() <= w && f.bottom() <= v.h, "{what}: control {f:?}");
            for o in &fields[i + 1..] { assert!(!overlap(f, o), "{what}: controls") }
            assert!(inside(f, &list) || !overlap(f, &list), "{what}: control over the list");
            for (r, t, ..) in &texts { assert!(!overlap(f, r), "{what}: control over {t}") }
        }
        if let Some(k) = &dressing {
            let has = |a: Do| v.panel.hits().iter().any(|h| h.1 == a);
            assert!(v.fields[day::FIRST].is_some() == k.writes && has(Do::Close) && has(Do::Decor) && has(Do::Wash(Some(0xffffff))) && has(Do::Sticker(Some(23))) && has(Do::Save), "{what}");
            assert_eq!(v.panel.slides().len(), usize::from(k.decor.wash.is_some()));
            continue;
        }
        if form.list != Some(List::Look) { assert!(v.fields[day::TITLE].is_some() || v.fields[day::FIRST].is_some(), "{what}: nothing to write in") }
        // A click in the list never reaches what is below it
        if v.list.is_some() {
            let last = v.panel.hits().iter().position(|h| h.1 == Do::Nothing).unwrap();
            for (r, a) in &v.panel.hits()[last + 1..] { if r.y < list.bottom() { assert!(inside(r, &list), "{what}: {a:?}") } }
        }
        let has = |a: Do| v.panel.hits().iter().any(|h| h.1 == a);
        assert_eq!(has(Do::Save), !form.removing && form.result().is_some() && form.changed(), "{what}");
        assert!(has(Do::Close) && has(if form.removing { Do::RemoveScope(2) } else { Do::More }), "{what}");
    } } }
}

fn made(n: usize) -> Themes { Themes { kind: 0, own: (0..n).map(|i| (format!("id{i}"), if i == 0 { "아주 길고 또 긴 이름을 가진 나만의 테마".into() } else { format!("내 테마 {i}") })).collect(), worn: None, daily: false } }
#[test]
fn themes_can_be_listed_used_and_taken_away() {
    let s = State { themes: made(5), ..state("") };
    let hits = |s: &State| settings::compose(1.0, &Rough, s, LOOKS, 0.0).hits().iter().map(|h| h.1.clone()).collect::<Vec<_>>();
    // The first ones are seen without scrolling, and what stands below them always
    let all = hits(&s);
    for a in [Act::Theme(0), Act::Themes(6), Act::NewTheme, Act::PhotoTheme, Act::TakeTheme, Act::Daily(true)] { assert!(all.contains(&a), "{a:?}") }
    assert!(!all.contains(&Act::EditTheme));
    let kind = |kind| State { themes: Themes { kind, ..s.themes.clone() }, ..s.clone() };
    for k in 1..6 { let n = hits(&kind(k)).iter().filter(|a| matches!(a, Act::Theme(_))).count(); assert_eq!(n, KIND.iter().filter(|i| **i == k).count()); assert!(n >= 2) }
    let own = hits(&kind(6));
    assert_eq!(own.iter().filter(|a| matches!(a, Act::Own(_))).count(), 5);
    assert!(!own.iter().any(|a| matches!(a, Act::Theme(_))));
    // One that is used can be changed, and taken away after a question
    let worn = State { themes: Themes { worn: Some(2), ..kind(6).themes }, ..s.clone() };
    let drop = Act::DropTheme("id2".into());
    assert!(hits(&worn).contains(&Act::EditTheme) && hits(&worn).contains(&Act::Ask(Some(drop.clone().into()))) && !hits(&worn).contains(&drop));
    let asked = State { ask: Some(drop.clone()), ..worn.clone() };
    assert!(hits(&asked).contains(&drop) && hits(&asked).contains(&Act::Ask(None)));
    // It has its own accent and opacity
    let screen = |s: &State| settings::compose(1.0, &Rough, s, SCREEN, 0.0).hits().iter().any(|h| matches!(h.1, Act::Accent(_) | Act::Opacity(_) | Act::Follow(_)));
    assert!(screen(&s) && !screen(&worn));
    for scale in [1.0, 1.25, 1.5, 2.0] { for (n, s) in [&s, &worn, &asked, &kind(6), &State { themes: Themes { kind: 6, ..made(0) }, ..s.clone() }].into_iter().enumerate() { for h in [640.0f32, 480.0, 400.0] { for at in [0.0, 200.0, 1e9] {
        check(&settings::compose_in((h * scale).round(), scale, &Rough, s, LOOKS, at), (SETTINGS.0 * scale).round(), (h * scale).round(), (TOP * scale).round(), &format!("themes {n} {h} {at} at {scale}"));
    } } } }
}
#[test]
fn the_window_for_a_theme_fits_at_every_size() {
    use playvas_calendar_core::{maker::{self, Around, Make}, own::*, tone::Seen};
    let seen = Seen { light: 0.5, chroma: 0.1, hue: 200.0, vivid: 100.0, ends: (0, 0xffffff) };
    let photo = Own { base: Base::Photo, photo: Some(("0123456789abcdef0123456789abcdef.jpg".into(), seen)), ink: Some(0x123456), accent: 0x654321, opacity: 40, ..Own::default() };
    for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 3.0] { for o in [Own::default(), start(1, None), photo.clone()] { for editing in [false, true] { for asks in [false, true] {
        let v = maker::compose(scale, &Rough, &DARK, &o, Around { editing, start: Some(0), dense: 100, asks });
        let w = (maker::WIDTH * scale).round();
        check(&v.panel, w, v.h, 0.0, &format!("maker at {scale}"));
        for (r, a) in v.panel.hits() { assert!(r.x >= 0.0 && r.right() <= w && r.bottom() <= v.h, "{a:?}") }
        for (i, (a, x)) in v.panel.hits().iter().enumerate() { for (b, y) in &v.panel.hits()[i + 1..] { assert!(!overlap(a, b), "{x:?} {y:?}") } }
        let has = |m: Make| v.panel.hits().iter().any(|h| h.1 == m);
        assert_eq!((has(Make::Save), has(Make::Leave), has(Make::Start(3))), (!asks, asks, !editing));
        assert!(v.panel.slides().len() == 2 && has(Make::MixInk) && has(Make::MixAccent) && has(Make::MixSheet(0)) == (o.base != Base::Photo) && has(Make::MixSheet(1)) == (o.base == Base::Two));
    } } } }
}

#[test]
fn computers_are_brought_together_in_the_settings() {
    let s = state("");
    let hits = |s: &State| settings::compose(1.0, &Rough, s, SYNC, 0.0).hits().iter().map(|h| h.1.clone()).collect::<Vec<_>>();
    let texts = |s: &State| settings::compose(1.0, &Rough, s, SYNC, 0.0).shapes.into_iter().filter_map(|k| match k { Shape::Text { text, .. } => Some(text), _ => None }).collect::<Vec<_>>();
    let on = hits(&s);
    assert!(!on.contains(&Act::SignOut));
    for a in [Act::Sync(Service::Off), Act::Sync(Service::Google), Act::SyncFolder, Act::SyncNow, Act::SyncAuto(false), Act::SyncBattery(false)] { assert!(on.contains(&a), "{a:?}") }
    for t in ["현재 기기", "노트북", "오늘 08:12"] { assert!(texts(&s).iter().any(|x| x == t), "{t}") }
    assert!(!texts(&s).iter().any(|t| t == "상태"));
    let wrong = State { sync: Together { trouble: Some("폴더 연결 안 됨"), busy: true, ..s.sync.clone() }, ..s.clone() };
    assert!(texts(&wrong).iter().any(|t| t == "폴더 연결 안 됨") && !hits(&wrong).contains(&Act::SyncNow));
    // Google Drive, and what there is to do when the user has to sign in again
    let google = State { sync: Together { service: Service::Google, account: "sample@gmail.com".into(), ..s.sync.clone() }, ..s.clone() };
    assert!(texts(&google).iter().any(|t| t == "sample@gmail.com") && hits(&google).contains(&Act::SignOut) && !hits(&google).contains(&Act::SyncFolder) && !hits(&google).contains(&Act::SignIn));
    let again = State { sync: Together { trouble: Some("로그인 필요"), again: true, ..google.sync.clone() }, ..google.clone() };
    assert!(hits(&again).contains(&Act::SignIn));
    let signing = State { sync: Together { signing: true, ..s.sync.clone() }, ..s.clone() };
    assert!(hits(&signing).contains(&Act::SignStop) && !hits(&signing).contains(&Act::SyncNow) && texts(&signing).iter().any(|t| t == "로그인 중"));
    // An account that is kept can be forgotten, whatever is used
    for service in [Service::Off, Service::Folder] { assert!(hits(&State { sync: Together { service, ..google.sync.clone() }, ..google.clone() }).contains(&Act::SignOut)) }
    // Built without what Google knows it by
    let none = State { sync: Together { google: false, ..s.sync.clone() }, ..s.clone() };
    assert!(!hits(&none).contains(&Act::Sync(Service::Google)) && !texts(&none).iter().any(|t| t == "Google Drive"));
    let off = State { sync: Together { folder: String::new(), ..Default::default() }, ..s };
    assert!(hits(&off).contains(&Act::Sync(Service::Folder)) && !hits(&off).contains(&Act::SyncNow));
}
