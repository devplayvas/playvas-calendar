//! Made-up entries for tests and previews.
use crate::{date::Date, duty::{self, Duties}, holiday, layout::*, lunar};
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
    let ev = |time: &str, title: &str, color| Item { title: title.into(), time: time.split_once(':').map(|(h, m)| (h.parse().unwrap(), m.parse().unwrap())), kind: Kind::Event, color };
    let todo = |title: &str, done| Item { title: title.into(), time: None, kind: Kind::Todo { done }, color: 6 };
    for (d, list) in [
        (1, vec![ev("10:00", "팀 회의", 4)]), (2, vec![ev("15:00", "치과", 1)]), (4, vec![todo("KTX 예매 확인", true)]), (5, vec![ev("18:00", "광안리", 3)]),
        (6, vec![todo("짐 정리", true)]), (8, vec![ev("10:00", "팀 회의", 4), todo("관리비", true)]), (10, vec![ev("19:30", "헬스", 2), ev("", "카드 결제일", 1)]),
        (11, vec![ev("19:00", "저녁 약속", 5)]), (13, vec![ev("", "어머니 생신", 0)]), (14, vec![ev("", "자동차 보험 갱신", 1)]), (15, vec![ev("10:00", "팀 회의", 4), todo("세탁소", true)]),
        (17, vec![ev("19:30", "헬스", 2)]), (18, vec![ev("18:30", "송년회", 5), todo("선물 교환", true)]), (21, vec![ev("08:30", "건강검진", 0)]),
        (22, vec![ev("10:00", "팀 회의", 4), todo("택배 반품", true), todo("장보기", false), ev("20:00", "영화", 5)]),
        (24, vec![ev("17:00", "케이크 찾기", 1), ev("19:30", "헬스", 2)]), (25, vec![ev("12:00", "가족 식사", 0)]),
        (29, vec![ev("10:00", "팀 회의", 4)]), (30, vec![todo("여권 갱신", false)]), (31, vec![ev("23:00", "해돋이 출발", 1)]),
    ] { c.items.insert(day(d), list); }
    c.spans = vec![Span::new("부산 여행", day(4), day(6), 3), Span::new("연말 휴가", day(28), day(31), 4)];
    c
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
        }).collect();
        c.items.insert(first.add(i), list);
        c.info.get_mut(&first.add(i)).unwrap().lunar = Some(format!("윤{}.{}", 1 + i.rem_euclid(12), 10 + i.rem_euclid(20)));
        if i % 15 == 0 { c.info.get_mut(&first.add(i)).unwrap().term = Some("입춘".into()) }
    }
    for (i, (a, len)) in [(-4, 9), (2, 1), (3, 14), (3, 3), (9, 2), (12, 20), (20, 4)].into_iter().enumerate() {
        let mut s = Span::new(titles[i % titles.len()], first.add(a + len), first.add(a), i as u8 % 7);
        if i % 2 == 1 { s.kind = Kind::Todo { done: i % 4 == 1 } }
        if i % 3 == 0 { s.time = Some((10, 30)) }
        c.spans.push(s);
    }
    c.ddays = vec![("아주 긴 이름의 기념일 준비 기간".into(), 1234), ("시험".into(), 0), ("결혼".into(), -365)];
    c
}
