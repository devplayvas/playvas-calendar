use playvas_calendar_core::{date::Date, note::{self, *}, repeat::*};

fn d(y: i32, m: u32, k: u32) -> Date { Date::new(y, m, k).unwrap() }
/// Wednesday
fn day() -> Date { d(2026, 12, 23) }
fn parse(text: &str) -> Option<Line> { note::parse(text, day()) }
fn format(l: &Line) -> String { note::format(l, day()) }

fn line(done: Option<bool>, time: Option<(u8, u8)>, title: &str) -> Option<Line> {
    Some(Line { done, time, title: title.into(), ..Default::default() })
}

#[test]
fn recognised_lines() {
    for (text, want) in [
        ("병원 예약 확인", line(None, None, "병원 예약 확인")),
        ("15:30 은행 상담", line(None, Some((15, 30)), "은행 상담")),
        ("9:05  헬스", line(None, Some((9, 5)), "헬스")),
        ("[] 우유, 계란", line(Some(false), None, "우유, 계란")),
        ("[x] 9:00 세탁소", line(Some(true), Some((9, 0)), "세탁소")),
        ("☑ 장보기", line(Some(true), None, "장보기")),
        ("오후 3시 회의", line(None, Some((15, 0)), "회의")),
        ("오후3시 반 회의", line(None, Some((15, 30)), "회의")),
        ("저녁 7시 20분 약속", line(None, Some((19, 20)), "약속")),
        ("오전 12시 출발", line(None, Some((0, 0)), "출발")),
        ("오후 12:10 점심", line(None, Some((12, 10)), "점심")),
        ("밤 12시 해돋이 출발", line(None, Some((0, 0)), "해돋이 출발")),
        ("밤 1시 출발", line(None, Some((1, 0)), "출발")),
        ("밤 2시 30분 비행기", line(None, Some((2, 30)), "비행기")),
        ("새벽 5시 등산", line(None, Some((5, 0)), "등산")),
        ("아침 7시 산책", line(None, Some((7, 0)), "산책")),
        ("밤 11시 영화", line(None, Some((23, 0)), "영화")),
    ] { assert_eq!(parse(text), want, "{text}") }
}

#[test]
fn text_that_only_looks_like_a_time() {
    for text in ["3시 회의", "오후 3시간 운동", "24:00 마감", "12:60 숫자", "1:5 비율", "10:30", "오후 13시 회의", "저녁 12시 약속", "아침 12시 약속", "저녁 3시 약속", "새벽 9시 약속", "밤 0시 출발", "2026 계획", "오전", "100:20 점수", "15:30분 회의"] {
        assert_eq!(parse(text), line(None, None, text));
    }
    for empty in ["", "  \t", "[ ]", "☐  "] { assert_eq!(parse(empty), None) }
}

#[test]
fn writing_a_line_and_reading_it_back() {
    for text in ["15:30 은행", "☐ 07:00 10:00 두 시각", "☑ 장보기", "[ ] [ ] 겹친 네모", "오후 1시 반 오후 2시", "☐ 10:30", "🇰🇷 15:30 경기", "a\tb\u{b}c"] {
        let once = parse(text).unwrap();
        assert_eq!(parse(&format(&once)), Some(once), "{text}");
    }
}

#[test]
fn check_box_on_and_off() {
    assert_eq!(toggle_box("장보기"), "☐ 장보기");
    assert_eq!(toggle_box("☑ 장보기"), "장보기");
    assert_eq!(toggle_box(""), "☐ ");
}

fn rule(text: &str) -> String {
    let Some(l) = parse(&format!("{text} 일정")) else { return "nothing".into() };
    match l.repeat { Some(r) => format!("{r}{} | {}", r.until.map_or(String::new(), |u| format!(" ~{:?}", u.ymd())), l.title), None => format!("- | {}", l.title) }
}

#[test]
fn recognised_rules() {
    for (text, want) in [
        ("매일", "매일"), ("날마다", "매일"), ("3일마다", "3일마다"), ("평일마다", "평일마다"), ("매 평일", "평일마다"), ("매주 월 수 금", "매주 월수금"), ("매주 월~금", "매주 월화수목금"), ("매주 금요일~일요일", "매주 금토일"), ("매월 말", "매월 말일"), ("매월 마지막 날", "매월 말일"),
        ("매주 수", "매주 수"), ("매주 수요일", "매주 수"), ("매주수요일", "매주 수"), ("매주", "매주 수"), ("격주 금", "격주 금"), ("2주마다 금", "격주 금"), ("3주마다", "3주마다 수"),
        ("매주 월수금", "매주 월수금"), ("매주 월, 수, 금", "매주 월수금"), ("매주 월·수·금", "매주 월수금"), ("매주 월요일 수요일", "매주 월수"), ("매주 주말", "매주 토일"), ("주말마다", "매주 토일"), ("매주 일", "매주 일"),
        ("매월 25일", "매월 25일"), ("매달", "매월 23일"), ("매월 말일", "매월 말일"), ("매월 31일", "매월 말일"), ("격월 1일", "격월 1일"), ("3개월마다 5일", "3개월마다 5일"),
        ("매월 셋째 수", "매월 셋째 수"), ("매월 마지막 주 금요일", "매월 마지막 금"), ("매월 첫째 월요일", "매월 첫째 월"),
        ("매년", "매년 12/23"), ("매년 1/15", "매년 1/15"), ("해마다 1월 15일", "매년 1/15"), ("매년 음력 8/15", "매년 음력 8/15"), ("매년 음력 8월 15일", "매년 음력 8/15"), ("매년 음력", "매년 음력 11/15"), ("2년마다 3/2", "2년마다 3/2"),
        ("매주 수 공휴일 제외", "매주 수 공휴일 제외"), ("매월 25일 다음 평일", "매월 25일 다음 평일"), ("매월 25일 공휴일 다음 평일", "매월 25일 다음 평일"), ("매주 월화수목금", "매주 월화수목금"),
        ("매주 수 6/30까지", "매주 수 ~(2027, 6, 30)"), ("매주 수 ~6/30", "매주 수 ~(2027, 6, 30)"), ("매일 31일까지", "매일 ~(2026, 12, 31)"), ("매일 2028-02-29까지 공휴일 제외", "매일 공휴일 제외 ~(2028, 2, 29)"), ("매주 수 공휴일 제외 12월 30일까지", "매주 수 공휴일 제외 ~(2026, 12, 30)"),
    ] { assert_eq!(rule(text), format!("{want} | 일정"), "{text}") }
}

#[test]
fn text_that_only_looks_like_a_rule() {
    for text in ["매일경제 구독", "매주말고 가끔", "매월 셋째 수금 회의록", "0일마다", "100일마다 기념", "12/25까지 제출", "공휴일 제외", "12/28 여행", "3박 4일 여행", "1/2~1/3컵 설탕", "9:00~10:00 회의", "13/1~13/5 이상한 날", "30분 전", "재고 알림", "5주 전 알림", "0분 전 알림", "회의30분 전 알림"] {
        let l = parse(text).unwrap();
        assert!(l.span.is_none() && l.repeat.as_ref().is_none_or(|_| text.starts_with("매월 셋째")) && l.remind.is_empty(), "{text}: {l:?}");
        if l.repeat.is_none() { assert_eq!(l.title, text) }
    }
    // Nothing but a rule is a title, like a time
    for text in ["매주 수", "21:00", "12/28~12/31", "30분 전 알림"] { assert_eq!(parse(text), Some(Line { title: text.into(), ..Default::default() })) }
    // With a time next to it, the time is the title and the rest still counts
    for (text, back) in [("매주 수 21:00", "매주 수 21:00 21:00"), ("15:00 10분 전 알림", "15:00 15:00 10분 전 알림")] {
        let l = parse(text).unwrap();
        assert!(l.time.is_some() && l.title.len() == 5 && (l.repeat.is_some() || l.remind == [10]));
        assert_eq!((format(&l), parse(back)), (back.into(), Some(l)));
    }
}

#[test]
fn several_days() {
    let span = |text: &str| parse(&format!("{text} 휴가")).and_then(|l| (l.title == "휴가").then_some(l.span?));
    let to = |a: Date, b: Date| Some((a, b));
    for text in ["12/28~12/31", "12/28 ~ 12/31", "28일~31일", "12월 28일~31일", "12월 28일 ~ 12월 31일", "2026-12-28~12/31", "2026.12.28～2026.12.31"] { assert_eq!(span(text), to(d(2026, 12, 28), d(2026, 12, 31)), "{text}") }
    assert_eq!(span("~12/31"), to(day(), d(2026, 12, 31)));
    assert_eq!(span("~2일"), to(day(), d(2027, 1, 2)));
    assert_eq!(span("12/28~1/2"), to(d(2026, 12, 28), d(2027, 1, 2)));
    // Seen from a day in the new year
    assert_eq!(note::parse("12/28~1/2 휴가", d(2027, 1, 1)).unwrap().span, to(d(2026, 12, 28), d(2027, 1, 2)));
    for text in ["12/28~12/28", "2026-12-28~2028-01-01", "~12/23", "2/30~3/2"] { assert_eq!(span(text), None, "{text}") }
    // A rule without its own day follows the first day, wherever the range stands
    for text in ["12/28~12/31 매년 휴가", "매년 12/28~12/31 휴가", "매년 28일~31일 휴가"] {
        let l = parse(text).unwrap();
        assert_eq!((l.title.as_str(), l.span, l.repeat), ("휴가", to(d(2026, 12, 28), d(2026, 12, 31)), Some(Repeat::new(On::Year(12, 28)))), "{text}");
    }
}

#[test]
fn reminders() {
    for (text, title, want) in [
        ("치과 30분 전 알림", "치과", vec![30]), ("치과 30분전 알림", "치과", vec![30]), ("치과 30분 전에 알림", "치과", vec![30]), ("치과 1시간 전, 하루 전 알림", "치과", vec![60, 1440]), ("치과 1일 전, 10분 전, 10분 전 알림", "치과", vec![10, 1440]),
        ("약 정각 알림", "약", vec![0]), ("생일 당일, 일주일 전 알림", "생일", vec![0, 10_080]), ("우유, 한 시간 전 알림", "우유,", vec![60]), ("신청 4주 전 알림", "신청", vec![40_320]), ("시험 90분 전 알림", "시험", vec![90]),
    ] { let l = parse(text).unwrap(); assert_eq!((l.title.as_str(), l.remind), (title, want), "{text}") }
    assert_eq!(format(&parse("☐ 매주 수 오후 9시 기타 연습 하루 전, 90분 전 알림").unwrap()), "☐ 매주 수 21:00 기타 연습 90분 전, 1일 전 알림");
    assert_eq!(format(&parse("생일 정각 알림").unwrap()), "생일 당일 알림");
}

/// Whatever is stored, the text of the entry window gives it back.
#[test]
fn every_entry_can_be_written_and_read_back() {
    let titles = ["회의", "15:30", "D-day", "디데이 준비", "매주 수", "매일 약", "30분 전 알림", "약 30분 전 알림", "12/28~12/31", "~12/31 휴가", "6/30까지 제출", "공휴일 제외", "다음 평일 확인", "☐ 네모", "[x]", "수 목", "월, 화", "알림", "우유,", "1일 전,", "음력 8/15", "말일", "🇰🇷 경기", "25일", "까지", "오후 3시", "2027/6/30까지 남기기"];
    let mut seed = 7u64;
    let mut pick = |n: u64| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; seed % n };
    let mut guarded = 0;
    for _ in 0..200_000 {
        let day = d(2026, 1, 1).add(pick(900) as i32);
        let on = match pick(6) { 0 => On::Day, 1 => On::Week(1 + pick(127) as u8), 2 => On::Month(1 + pick(31) as u32), 3 => On::Weekday(1 + pick(5) as u32, pick(7) as u32), 4 => On::Year(1 + pick(12) as u32, 1 + pick(28) as u32), _ => On::Lunar(1 + pick(12) as u32, 1 + pick(30) as u32) };
        let from = day.add(-(pick(300) as i32));
        let mut remind: Vec<u16> = (0..pick(4)).map(|_| [0, 5, 30, 60, 90, 1440, 2880, 10_080, 40_320][pick(9) as usize]).collect();
        remind.sort(); remind.dedup();
        let l = Line {
            done: [None, Some(false), Some(true)][pick(3) as usize],
            time: (pick(2) == 0).then(|| (pick(24) as u8, pick(60) as u8)),
            title: titles[pick(titles.len() as u64) as usize].into(),
            span: (pick(3) == 0).then(|| (from, from.add(1 + pick(365) as i32))),
            repeat: (pick(2) == 0).then(|| Repeat { every: 1 + pick(4) as u16, on, until: (pick(3) == 0).then(|| day.add(pick(900) as i32 - 100)), holidays: [Holidays::Keep, Holidays::Skip, Holidays::Next][pick(3) as usize] }),
            remind,
            dday: pick(3) == 0,
        };
        let text = note::format(&l, day);
        assert_eq!(note::parse(&text, day).as_ref(), Some(&l), "{text:?} on {:?}", day.ymd());
        guarded += text.contains(GUARD) as u32;
        if let Some(r) = &l.repeat { assert_eq!(Repeat::from_code(&r.code()).as_ref(), Some(r), "{}", r.code()) }
    }
    assert!(guarded > 1000, "titles that look like something else were tried: {guarded}");
    assert!(!format(&parse("매주 수 21:00 기타 연습 30분 전 알림").unwrap()).contains(GUARD));
}

#[test]
fn recognised_parts_can_be_turned_back_into_text() {
    let l = parse(&as_text("☐ 매일 신문 30분 전 알림")).unwrap();
    assert_eq!(l, Line { done: Some(false), title: "매일 신문 30분 전 알림".into(), ..Default::default() });
    assert_eq!(parse(&format(&l)), Some(l.clone()));
    assert_eq!(parse(&as_text(&as_text("매일 신문"))).unwrap().title, "매일 신문");
}

#[test]
fn parts_are_changed_from_the_menu() {
    let set = |text: &str, f: fn(&mut Line)| { let (s, at) = edit(text, day(), f); (s[..at].to_string(), s[at..].to_string()) };
    assert_eq!(set("오후 9시 기타 연습", |l| l.repeat = Some(Repeat::new(On::Week(8)))), ("매주 수 21:00 기타 연습".into(), String::new()));
    assert_eq!(set("매주 수 기타", |l| l.repeat = None), ("기타".into(), String::new()));
    assert_eq!(set("☐ 기타 30분 전 알림", |l| l.span = Some((d(2026, 12, 23), d(2026, 12, 25)))), ("☐ 12/23~12/25 기타".into(), " 30분 전 알림".into()));
    // An empty line waits for its title
    let (text, at) = edit("", day(), |l| { l.repeat = Some(Repeat::new(On::Day)); l.remind = vec![10] });
    assert_eq!((&text[..at], &text[at..]), ("매일 ", " 10분 전 알림"));
    assert_eq!(parse(&format!("{}약{}", &text[..at], &text[at..])).unwrap().title, "약");
}

#[test]
fn ordinary_words_are_not_rules() {
    let same = |text: &str| assert_eq!(parse(text), Some(Line { title: text.into(), ..Default::default() }), "{text}");
    for text in ["평일 근무표", "평일 휴가 신청", "평일 저녁 약속 잡기", "매월 첫째, 셋째 토요일 봉사", "매월 10일, 20일 결제", "매월 10일 20일 결제", "매년 5월 종합소득세", "매년 음력 13/40 제사",
        "12/31~12/28 휴가", "1/3~1/2 컵 줄이기", "1/4~1/2 분량 읽기"] { same(text) }
    assert!(parse("평일 09:00 출근").unwrap().repeat == Some(Repeat::workdays()) && parse("평일 저녁 7시 운동").unwrap().time == Some((19, 0)));
    assert_eq!(parse("매월 10만원 저축").unwrap().title, "10만원 저축");
    for (text, title) in [("오후 3시 반찬 만들기", "반찬 만들기"), ("오후 3시 10분컷 요리", "10분컷 요리"), ("오후 3시 반 회의", "회의")] { let l = parse(text).unwrap(); assert_eq!((l.time.unwrap().0, l.title.as_str()), (15, title)) }
}

#[test]
fn a_range_without_its_year() {
    let on = |y, m, k, text: &str| { let l = note::parse(text, Date::new(y, m, k).unwrap()).unwrap(); l.span.map(|(a, b)| (a.ymd(), b.ymd())) };
    // Next summer, one that has just passed, the one it is written in, and over the end of the year
    assert_eq!(on(2026, 12, 23, "8/1~8/5 여름휴가"), Some(((2027, 8, 1), (2027, 8, 5))));
    assert_eq!(on(2026, 12, 23, "12/10~12/15 출장"), Some(((2026, 12, 10), (2026, 12, 15))));
    assert_eq!(on(2027, 1, 5, "12/20~1/10 여행"), Some(((2026, 12, 20), (2027, 1, 10))));
    assert_eq!(on(2027, 1, 5, "12/20~12/24 여행"), Some(((2026, 12, 20), (2026, 12, 24))));
    assert_eq!(on(2026, 12, 23, "28일~3일 여행"), Some(((2026, 12, 28), (2027, 1, 3))));
    assert_eq!(on(2026, 12, 23, "12/20~2027/6/30 파견"), Some(((2026, 12, 20), (2027, 6, 30))));
    assert_eq!(on(2026, 3, 1, "2/29~3/5 가"), Some(((2028, 2, 29), (2028, 3, 5))));
}

#[test]
fn days_can_be_counted_down_to() {
    for (text, title) in [("D-day 제주 여행", "제주 여행"), ("디데이 시험", "시험"), ("☐ d-DAY 매년 1/1 신정", "신정"), ("매년 음력 8/15 D-Day 09:00 추석 1일 전 알림", "추석")] {
        let l = parse(text).unwrap();
        assert!(l.dday && l.title == title, "{text} {l:?}");
        assert_eq!(parse(&format(&l)), Some(l.clone()));
    }
    for text in ["D-day", "디데이", "D-days 준비", "디데이트", "여행 D-day", "D-10 시험"] { assert!(!parse(text).unwrap().dday, "{text}") }
    // A title that looks like it stays a title
    let l = Line { title: "D-day 준비".into(), ..Default::default() };
    assert_eq!(parse(&format(&l)), Some(l));
}

/// What a line says when it is written on 2026-12-23, a Wednesday: `day time | title`.
fn quick_on(text: &str, today: Date) -> String {
    let q = note::quick(text, today, Near { today });
    let date = q.date.map_or("-".into(), |d| { let (y, m, k) = d.ymd(); format!("{y}-{m}-{k}") });
    let time = q.line.time.map_or(String::new(), |(h, m)| format!(" {h:02}:{m:02}"));
    let rule = q.line.repeat.map_or(String::new(), |r| format!(" [{r}]"));
    let more = if q.line.remind.is_empty() { String::new() } else { format!(" {:?}", q.line.remind) };
    format!("{date}{time}{rule}{more} | {}", q.line.title)
}

#[test]
fn days_in_a_quick_line() {
    for (text, want) in [
        ("목요일 오후 5시 반 치과 30분 전 알림", "2026-12-24 17:30 [30] | 치과"),
        ("오늘 장보기", "2026-12-23 | 장보기"), ("내일 회의", "2026-12-24 | 회의"), ("모레 회의", "2026-12-25 | 회의"), ("내일모레 회의", "2026-12-25 | 회의"), ("글피 회의", "2026-12-26 | 회의"),
        // The day of today means next week, as one would say today
        ("수요일 회의", "2026-12-30 | 회의"), ("화요일 회의", "2026-12-29 | 회의"), ("일요일 등산", "2026-12-27 | 등산"),
        ("이번 주 금 회식", "2026-12-25 | 회식"), ("이번 주 월요일 회의록", "2026-12-21 | 회의록"), ("다음 주 금 회식", "2027-1-1 | 회식"), ("다음주 금요일 회식", "2027-1-1 | 회식"), ("이번 주 일요일 등산", "2026-12-27 | 등산"), ("다음 주 일요일 등산", "2027-1-3 | 등산"), ("다다음 주 월 출장", "2027-1-4 | 출장"),
        ("3일 뒤 택배", "2026-12-26 | 택배"), ("10일 후 결과", "2027-1-2 | 결과"), ("2주 뒤 검진", "2027-1-6 | 검진"), ("일주일 뒤 검진", "2026-12-30 | 검진"), ("한 달 뒤 검진", "2027-1-23 | 검진"), ("3개월 후 검진", "2027-3-23 | 검진"),
        ("1/5 시무식", "2027-1-5 | 시무식"), ("12/28 여행", "2026-12-28 | 여행"), ("12/20 지난 일", "2026-12-20 | 지난 일"), ("1월 5일 시무식", "2027-1-5 | 시무식"), ("1월5일 화요일 시무식", "2027-1-5 | 시무식"), ("1/5(화) 시무식", "2027-1-5 | 시무식"), ("12/27(일) 등산", "2026-12-27 | 등산"),
        ("1/5 월요일 시무식", "2027-1-5 | 월요일 시무식"), ("2027년 3월 2일 개학", "2027-3-2 | 개학"), ("2027-03-02 개학", "2027-3-2 | 개학"), ("2/29 윤일", "2028-2-29 | 윤일"),
        ("28일 월세", "2026-12-28 | 월세"), ("5일 월세", "2027-1-5 | 월세"), ("23일 월세", "2026-12-23 | 월세"), ("말일 정산", "2026-12-31 | 정산"), ("이번 달 30일 정산", "2026-12-30 | 정산"), ("다음 달 5일 월세", "2027-1-5 | 월세"), ("다음 달 말일 정산", "2027-1-31 | 정산"), ("내년 3월 2일 개학", "2027-3-2 | 개학"), ("내년 12/25 여행", "2027-12-25 | 여행"),
        // Any order, and the endings of spoken language
        ("오후 3시 내일 회의", "2026-12-24 15:00 | 회의"), ("내일 오후 3시에 회의", "2026-12-24 15:00 | 회의"), ("금요일에 저녁 7시 반에 약속", "2026-12-25 19:30 | 약속"), ("금요일까지 보고서 제출", "2026-12-25 | 보고서 제출"), ("[] 내일 우유", "2026-12-24 | 우유"), ("내일 [] 우유", "2026-12-24 | 우유"), ("내일 [ ] 오후 5시 우유", "2026-12-24 17:00 | 우유"), ("오늘 밤 9시 영화", "2026-12-23 21:00 | 영화"), ("내일 15:30 은행", "2026-12-24 15:30 | 은행"),
        // Together with the other parts of a line
        ("12/28~12/31 여행", "2026-12-28 | 여행"), ("매주 목 19:00 헬스", "- 19:00 [매주 목] | 헬스"), ("1/5 매월 월세", "2027-1-5 [매월 5일] | 월세"), ("내일 매주 회의", "2026-12-24 [매주 목] | 회의"), ("5일마다 물 주기", "- [5일마다] | 물 주기"),
        // Not finished yet
        ("목요일", "2026-12-24 | "), ("내일 오후 5시", "2026-12-24 17:00 | "), ("", "- | "),
    ] { assert_eq!(quick_on(text, day()), want, "{text}") }
}

#[test]
fn quick_lines_that_can_be_read_in_two_ways_stay_text() {
    for text in ["금 시세 확인", "일 마무리", "화 내지 않기", "목 스트레칭", "다음 주 회의 준비", "다음 주 일 정리", "이번 주 정리", "월말 정산", "연말 파티", "연말정산 서류", "3일 동안 여행", "3일간 여행", "3일 연속 운동", "2일차 교육", "내일은 쉬는 날", "오늘의 할 일", "내일배움카드", "13/1 이상한 날", "2/30 없는 날", "1.5리터 물", "3시 회의", "다음 달 31일도 확인", "다음 달 여행 예약", "100일 기념", "0일", "주말 등산", "30분 뒤 전화", "어제 일기", "1월 계획", "2027 계획", "이번 달 32일"] {
        assert_eq!(quick_on(text, day()), format!("- | {text}"));
    }
}

#[test]
fn quick_lines_at_the_ends_of_months_and_years() {
    for (today, text, want) in [
        (d(2026, 12, 31), "내일 떡국", "2027-1-1"), (d(2026, 12, 31), "말일 정산", "2026-12-31"), (d(2026, 12, 31), "1/1 떡국", "2027-1-1"), (d(2026, 12, 31), "목요일 회의", "2027-1-7"), (d(2026, 12, 31), "한 달 뒤 검진", "2027-1-31"), (d(2027, 1, 31), "한 달 뒤 검진", "2027-2-28"), (d(2028, 1, 31), "한 달 뒤 검진", "2028-2-29"),
        (d(2027, 1, 31), "30일 월세", "2027-3-30"), (d(2027, 1, 31), "31일 월세", "2027-1-31"), (d(2027, 2, 1), "31일 월세", "2027-3-31"), (d(2027, 1, 3), "12/31 지난 일", "2026-12-31"), (d(2027, 1, 31), "다음 달 말일 정산", "2027-2-28"), (d(2026, 12, 26), "이번 주 일요일 등산", "2026-12-27"), (d(2026, 12, 27), "다음 주 월 회의", "2026-12-28"),
    ] { assert_eq!(quick_on(text, today).split(" |").next(), Some(want), "{text} on {today:?}") }
}

#[test]
fn quick_lines_with_ends_nights_and_lengths() {
    for (text, want) in [
        // Only whole words make a length of time
        ("5일 치과", "2027-1-5 | 치과"), ("5일 전화", "2027-1-5 | 전화"), ("5일 전체 회의", "2027-1-5 | 전체 회의"), ("5일 남편 생일", "2027-1-5 | 남편 생일"), ("5일 연속극", "2027-1-5 | 연속극"), ("5일 만두", "2027-1-5 | 만두"), ("5일 차량 점검", "2027-1-5 | 차량 점검"), ("5일 3시 회의", "2027-1-5 | 3시 회의"),
        // Days without a month that are over belong to the next one
        ("5일~8일 여행", "2027-1-5 | 여행"), ("20일~25일 여행", "2026-12-20 | 여행"), ("28일~3일 여행", "2026-12-28 | 여행"),
        // An end of a rule
        ("1/5까지 매일 운동", "- [매일 ~2027-1-5] | 운동"), ("금요일까지 매일 운동", "- [매일 ~2026-12-25] | 운동"), ("매일 금요일까지 운동", "- [매일 ~2026-12-25] | 운동"), ("매일 말일까지 약", "- [매일 ~2026-12-31] | 약"), ("1/31까지 매주 월 회의", "- [매주 월 ~2027-1-31] | 회의"), ("매주 금요일까지 보고서", "2026-12-25 [매주 금] | 보고서"),
        // The days of a rule
        ("매주 월요일, 수요일에 회의", "- [매주 월수] | 회의"), ("매주 월, 수에 회의", "- [매주 월수] | 회의"), ("매주 화요일 목요일에 오후 7시 요가", "- 19:00 [매주 화목] | 요가"), ("매일 일요일 제외 운동", "- [매일] | 일요일 제외 운동"), ("매주 월요일에 회의", "- [매주 월] | 회의"), ("매월 5일에 월세", "- [매월 5일] | 월세"), ("평일 오후 3시에 운동", "- 15:00 [평일마다] | 운동"), ("매년 1/5에 생일", "- [매년 1/5] | 생일"),
        // The night goes on after midnight
        ("오늘 밤 12시 마감", "2026-12-24 00:00 | 마감"), ("밤 12시 30분 경기", "2026-12-24 00:30 | 경기"), ("토요일 밤 1시 경기", "2026-12-27 01:00 | 경기"), ("내일 새벽 1시 경기", "2026-12-24 01:00 | 경기"), ("매일 밤 12시 약", "- 00:00 [매일] | 약"),
        ("내일 모레 회의", "2026-12-25 | 회의"), ("오늘 1/5~1/8 휴가 신청", "2026-12-23 | 1/5~1/8 휴가 신청"), ("내일 ~12/31 휴가", "2026-12-24 | 휴가"),
    ] {
        let q = note::quick(text, day(), Near { today: day() });
        let end = q.line.repeat.as_ref().and_then(|r| r.until).map(|d| { let (y, m, k) = d.ymd(); format!(" ~{y}-{m}-{k}]") });
        let got = quick_on(text, day());
        assert_eq!(end.map_or(got.clone(), |e| got.replacen(']', &e, 1)), want, "{text}");
    }
    for text in ["2일 이상 연차 신청", "3일 만에 복귀", "10일 정도 걸림", "3일 미만 보관", "2일 넘게 비움", "3일 간격으로 물", "1일 3회 복용", "5일 전까지 신청", "3일 치 약", "3일 남은 쿠폰"] { assert_eq!(quick_on(text, day()), format!("- | {text}")) }
}

#[test]
fn a_quick_line_uses_the_given_day_when_it_says_none() {
    let (today, chosen) = (day(), d(2027, 1, 5));
    let done = |text| note::quick(text, chosen, Near { today }).line.done;
    assert_eq!([done("[] 내일 우유"), done("내일 [] 우유"), done("내일 [x] 우유"), done("내일 우유 []")], [Some(false), Some(false), Some(true), None]);
    let q = note::quick("매월 월세", chosen, Near { today });
    assert_eq!((q.date, q.line.repeat.unwrap().on), (None, On::Month(5)));
    // Words count from today, also when another day is chosen
    assert_eq!(note::quick("내일 회의", chosen, Near { today }).date, Some(d(2026, 12, 24)));
}
