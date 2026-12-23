use playvas_calendar_core::{date::Date, note::{follow, parse}, remind::*, repeat::*};

#[test]
fn a_reminder_says_when() {
    let d = Date::new(2026, 12, 22).unwrap();
    let now = d.number() as i64 * 1440 + 19 * 60 + 42;
    let say = |text: &str, days: i32| { let date = d.add(days); when(&parse(text, date).unwrap(), date, now) };
    assert_eq!(say("20:00 영화", 0), "오후 8:00 · 18분 후");
    assert_eq!(say("21:42 영화", 0), "오후 9:42 · 2시간 후");
    assert_eq!(say("22:00 영화", 0), "오후 10:00 · 2시간 18분 후");
    assert_eq!(say("19:42 영화", 0), "오후 7:42");
    assert_eq!(say("08:30 검진", 0), "오전 8:30");
    assert_eq!(say("00:10 검진", 1), "내일 오전 12:10 · 4시간 28분 후");
    assert_eq!(say("19:42 치과", 1), "내일 오후 7:42");
    assert_eq!(say("12:00 치과", 7), "12/29 화 오후 12:00 · 7일 후");
    assert_eq!((say("생일", 0), say("생일", 1), say("생일", 3), say("생일", -1), say("생일", -2)), ("오늘".into(), "내일".into(), "12/25 금 · 3일 후".into(), "어제".into(), "12/20 일".into()));
    assert_eq!(say("12/28~12/31 휴가", 6), "12/28~12/31 · 6일 후");
}

#[test]
fn choices_are_written_and_read_the_same() {
    let start = Date::new(2026, 1, 1).unwrap();
    for i in 0..800 {
        let d = start.add(i);
        let all = Repeat::choices(d);
        assert!((7..=11).contains(&all.len()), "{:?}", d.ymd());
        for r in all {
            assert!(r.matches(d) || r == Repeat::workdays());
            assert_eq!(parse(&format!("{r} 가"), d).unwrap().repeat, Some(r));
        }
    }
    let names: Vec<_> = Repeat::choices(Date::new(2026, 12, 23).unwrap()).iter().map(|r| r.to_string()).collect();
    assert_eq!(names, ["매일", "평일마다", "매주 수", "격주 수", "매월 23일", "매월 넷째 수", "매년 12/23", "매년 음력 11/15"]);
}

#[test]
fn lines_keep_what_belongs_to_them() {
    let f = |a: &str, b: &str| follow(&a.split('/').map(String::from).collect::<Vec<_>>(), &b.split('/').map(String::from).collect::<Vec<_>>());
    assert_eq!(f("a/b/c", "a/b/c"), [Some(0), Some(1), Some(2)]);
    assert_eq!(f("a/b/c", "a/bx/c"), [Some(0), Some(1), Some(2)]);
    assert_eq!(f("a/b/c", "a/c"), [Some(0), Some(2)]);
    assert_eq!(f("a/b/c", "a/new/b/c"), [Some(0), None, Some(1), Some(2)]);
    assert_eq!(f("a/b", "new/a/b"), [None, Some(0), Some(1)]);
    assert_eq!(f("a", "a/"), [Some(0), None]);
    assert_eq!(f("a/b/c", ""), [Some(0)]);
    assert_eq!(f("", "x/y"), [Some(0), None]);
}
