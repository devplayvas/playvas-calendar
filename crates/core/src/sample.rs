//! Made-up entries for tests and previews.
use crate::{date::Date, duty::{self, Duties}, form::{Do, Draft, Ends, Form, List, Sort}, holiday, layout::*, lunar, more::{More, Sign}, note::Line, panel, repeat::{Holidays, On, Repeat}, sticker::{Dated, Group, Sheet, Task}, theme::THEMES};
use std::collections::HashMap;

pub fn empty(year: i32, month: u32, today: Date) -> Content {
    let first = Date::new(year, month, 1).expect("valid month").week_start(0);
    let mut info = HashMap::new();
    for i in -7..70 {
        let d = first.add(i);
        info.insert(d, DayInfo { holiday: holiday::name_of(d), term: lunar::term(d).map(Into::into), lunar: lunar::of(d).map(|l| l.to_string()), duty: None });
    }
    Content { year, month, today, info, items: HashMap::new(), spans: Vec::new(), ddays: Vec::new() }
}

/// An ordinary December 2026.
pub fn december() -> Content {
    let day = |d: i32| Date::new(2026, 12, 1).unwrap().add(d - 1);
    let mut c = empty(2026, 12, day(22));
    c.ddays = vec![("신정".into(), 10), ("제주 여행".into(), 45)];
    let ev = |time: &str, title: &str, color| Item { title: title.into(), time: time.split_once(':').map(|(h, m)| (h.parse().unwrap(), m.parse().unwrap())), color, ..Item::default() };
    let todo = |title: &str, done| Item { title: title.into(), kind: Kind::Todo { done }, color: 6, ..Item::default() };
    for (d, list) in [
        (1, vec![ev("10:00", "팀 회의", 4)]), (2, vec![ev("15:00", "치과", 1)]), (4, vec![todo("KTX 예매 확인", true)]), (5, vec![ev("18:00", "광안리", 3)]),
        (6, vec![todo("짐 정리", true)]), (8, vec![ev("10:00", "팀 회의", 4), todo("관리비", true)]), (10, vec![ev("19:30", "헬스", 2), ev("", "카드 결제일", 1)]),
        (11, vec![ev("19:00", "저녁 약속", 5)]), (13, vec![ev("", "어머니 생신", 0)]), (14, vec![ev("", "자동차 보험 갱신", 1)]), (15, vec![ev("10:00", "팀 회의", 4), todo("세탁소", true)]),
        (17, vec![ev("19:30", "헬스", 2)]), (18, vec![ev("18:30", "송년회", 5), todo("선물 교환", true)]), (21, vec![ev("08:30", "건강검진", 0)]),
        (22, vec![ev("10:00", "팀 회의", 4), todo("택배 반품", true), todo("장보기", false), ev("20:00", "영화", 5)]),
        (24, vec![ev("17:00", "케이크 찾기", 1), ev("19:30", "헬스", 2)]), (25, vec![ev("12:00", "가족 식사", 0)]),
        (29, vec![ev("10:00", "팀 회의", 4)]), (30, vec![todo("여권 갱신", false)]), (31, vec![ev("23:00", "해돋이 출발", 1)]),
    ] { c.items.insert(day(d), list); }
    for (d, n, sign, note) in [(2, 0, None, "미소치과 3층"), (11, 0, None, "을지로입구역 5번 출구"), (13, 0, Some(Sign::Gift), ""), (21, 0, None, "전날 밤 9시부터 금식"), (24, 0, Some(Sign::Gift), "성수동 제과점"), (25, 0, None, "부모님 댁"), (31, 0, None, "정동진")] {
        let e = &mut c.items.get_mut(&day(d)).unwrap()[n];
        (e.sign, e.note) = (sign, note.into());
    }
    c.spans = vec![Span::new("부산 여행", day(4), day(6), 3), Span::new("연말 휴가", day(28), day(31), 4)];
    c.spans[0].sign = Some(Sign::Plane);
    c
}

/// What stands on the sticker: a usual one, and one with more than anybody has.
pub fn sheet() -> Sheet {
    let dated = |group, title: &str, done, when: &str| Dated { group, title: title.into(), done, when: when.into() };
    Sheet {
        tasks: vec![Task { title: "겨울옷 정리".into(), ..Task::default() }, Task { title: "프린터 잉크 주문".into(), color: Some(3), ..Task::default() }],
        dated: vec![dated(Group::Late, "세탁소 옷 찾기", false, "3일 지남"), dated(Group::Late, "보험 서류 보내기", false, "1일 지남"), dated(Group::Today, "장보기", false, ""), dated(Group::Today, "부장님 회신", false, "18:00"), dated(Group::Today, "택배 반품", true, ""), dated(Group::Week, "관리비 이체", false, "목"), dated(Group::Week, "선물 포장", false, "금")],
        memo: "주차 등록 12가 3456\n공유기 비밀번호 바꿈".into(), skip: 0,
    }
}
pub fn sheet_much() -> Sheet {
    let long = "부서 전체 분기 실적 발표 및 다음 분기 계획 공유 회의 준비";
    Sheet {
        tasks: (0..40).map(|i| Task { title: if i % 3 == 0 { long.into() } else { format!("할 일 {i}\n둘째 줄") }, done: i > 35, color: (i % 2 == 0).then_some((i % 7) as u8) }).collect(),
        dated: (0..24).map(|i| Dated { group: [Group::Late, Group::Today, Group::Week, Group::Next][i / 6], title: long.into(), done: i % 6 == 5, when: ["3일 지남", "18:00", "12:30", "금"][i / 6].into() }).collect(),
        memo: format!("{long} {long}\n\n띄어쓰기없이아주길게이어서쓴제목하나띄어쓰기없이아주길게이어서쓴제목하나\n\t👨‍👩‍👧‍👦 a\n"), skip: 0,
    }
}

/// The same content with duties.
pub fn on_duty(mut c: Content, order: &str) -> Content {
    let mut duties = Duties::default();
    duties.set(duty::read(order), Date::new(2026, 12, 21).unwrap(), None);
    for (d, i) in &mut c.info { i.duty = duties.shown(*d) }
    c
}

/// Data that is hard to lay out: busy days, very long titles, overlapping multi-day entries.
pub fn crowded(year: i32, month: u32, today: Date) -> Content {
    let mut c = empty(year, month, today);
    let first = Date::new(year, month, 1).unwrap();
    let titles = ["회의", "부서 전체 분기 실적 발표 및 다음 분기 계획 공유 회의", "Quarterly business review with partners", "a", "띄어쓰기없이아주길게이어서쓴제목하나", "병원 🏥 예약", "점심", "", "회의\n장소: 3층\n준비물", "👨‍👩‍👧‍👦👨‍👩‍👧‍👦👨‍👩‍👧‍👦 가족 모임 🇰🇷🇰🇷"];
    for i in -7..45 {
        let n = if i == 24 { 150 } else { (i * 5 + 40) as usize % 13 };
        let list = (0..n).map(|k| Item {
            title: titles[(k + n) % titles.len()].into(),
            time: (k % 3 != 0).then_some((8 + k as u8 % 15, (k * 5 % 60) as u8)),
            kind: match k % 4 { 1 => Kind::Todo { done: k % 8 == 1 }, _ => Kind::Event },
            color: (k % 7) as u8,
            sign: Sign::from_number(k as u8 % 8),
            note: if k % 3 == 1 { String::new() } else { titles[(k + n + 3) % titles.len()].into() },
        }).collect();
        c.items.insert(first.add(i), list);
        c.info.get_mut(&first.add(i)).unwrap().lunar = Some(format!("윤{}.{}", 1 + i.rem_euclid(12), 10 + i.rem_euclid(20)));
        if i % 15 == 0 { c.info.get_mut(&first.add(i)).unwrap().term = Some("입춘".into()) }
    }
    for (i, (a, len)) in [(-4, 9), (2, 1), (3, 14), (3, 3), (9, 2), (12, 20), (20, 4)].into_iter().enumerate() {
        let mut s = Span::new(titles[i % titles.len()], first.add(a + len), first.add(a), i as u8 % 7);
        if i % 2 == 1 { s.kind = Kind::Todo { done: i % 4 == 1 } }
        if i % 3 == 0 { s.time = Some((10, 30)) }
        s.sign = Sign::from_number(i as u8);
        c.spans.push(s);
    }
    c.ddays = vec![("아주 긴 이름의 기념일 준비 기간".into(), 1234), ("시험".into(), 0), ("결혼".into(), -365)];
    c
}

/// Windows of a day in the states they can be in, for images and tests.
pub fn forms() -> Vec<(&'static str, Form, panel::Day, Option<usize>)> {
    let d = |k| Date::new(2026, 12, k).unwrap();
    let entry = |when: &str, title: &str, color: usize, done| panel::Entry { when: when.into(), title: title.into(), color: THEMES[0].mark(color as u8), done, note: String::new() };
    let head = |entries: Vec<panel::Entry>| panel::Day { number: "24".into(), weekday: "목".into(), lunar: "음 11.16".into(), entries, ..Default::default() };
    let two = || head(vec![entry("17:00", "케이크 찾기", 1, None), entry("19:30", "헬스", 2, None)]);
    let many = || panel::Day { number: "25".into(), weekday: "금".into(), red: true, holiday: "성탄절".into(), words: "야간".into(), lunar: "음 11.17".into(), entries: (0..11).map(|i| entry(["", "09:00", "~12/31"][i % 3], ["장보기", "부서 전체 분기 실적 발표 및 다음 분기 계획 공유 회의 자료 정리", "연말 휴가"][i % 3], i % 7, [Some(i % 2 == 0), None, None][i % 3])).collect() };
    let new = |title: &str, kind, does: &[Do]| { let mut f = Form::new(d(24), d(22), kind, 4); f.write_title(title); for a in does { f.press(*a) } f };
    let list = |l| Do::List(l);
    let gym = Draft { date: d(24), line: Line { title: "헬스".into(), time: Some((19, 30)), repeat: Some(Repeat { until: Date::new(2027, 6, 30), holidays: Holidays::Next, ..Repeat::new(On::Week(0b11110)) }), remind: vec![5, 10, 30, 60, 1440], ..Line::default() }, more: More { until: Some((21, 0)), place: "성수동 체육관 3층".into(), link: "https://a.kr/0412".into(), memo: "수건\n물통과 갈아입을 옷, 회원 카드는 가방 앞주머니에 있음".into(), sign: Some(Sign::Heart) }, color: 2 };
    let old = |does: &[Do]| { let mut f = Form::of(d(24), d(22), gym.clone(), true); for a in does { f.press(*a) } f };
    let mut held = new("제주 여행", Sort::Event, &[list(List::Date)]);
    held.hold(d(24));
    held.reach(d(29));
    vec![
        ("new", new("관리비 이체", Sort::Todo, &[list(List::Repeat), Do::Rule(4), list(List::Remind), Do::Remind(2880), list(List::Remind), list(List::Remind)]), two(), None),
        ("empty", new("", Sort::Event, &[]), head(vec![]), None),
        ("read", new("내일 오후 6시 30분 저녁 약속 1시간 전 알림", Sort::Event, &[]), many(), None),
        ("dates", held, two(), None),
        ("last", { let mut f = new("제주 여행", Sort::Event, &[list(List::Date), Do::Day(d(24)), list(List::Last), Do::Day(d(29)), list(List::Last)]); f.press(Do::Turn(1)); f }, two(), None),
        ("times", new("저녁 약속", Sort::Event, &[Do::Time((18, 30)), Do::Length(90), list(List::Time)]), two(), None),
        ("time-off", new("저녁 약속", Sort::Event, &[list(List::Time)]), two(), None),
        ("rules", new("관리비 이체", Sort::Todo, &[list(List::Repeat), Do::Rule(4), Do::Holidays(Holidays::Next)]), two(), None),
        ("week", new("운동", Sort::Todo, &[list(List::Repeat), Do::Rule(3), Do::Weekday(1), Do::Ends(Ends::Count)]), two(), None),
        ("remind", new("관리비 이체", Sort::Dday, &[list(List::Remind), Do::Remind(0), Do::Remind(2880)]), two(), None),
        ("remind-time", new("회의", Sort::Event, &[Do::Time((9, 0)), list(List::Remind), Do::Remind(30)]), two(), None),
        ("change", old(&[Do::Color(1), Do::Kind(Sort::Todo)]), two(), Some(1)),
        ("change-list", old(&[list(List::Repeat)]), many(), Some(7)),
        ("remove", old(&[Do::Remove]), two(), Some(1)),
    ]
}
