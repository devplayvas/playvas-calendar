use playvas_calendar_core::{style::{self, Style}, date::Date, form::*, more::{More, Sign}, note::{LONGEST, Line, REMIND_MOST}, repeat::*};

fn d(y: i32, m: u32, k: u32) -> Date { Date::new(y, m, k).unwrap() }
fn day() -> Date { d(2026, 12, 24) }
fn new(title: &str) -> Form { let mut f = Form::new(day(), d(2026, 12, 23), Sort::Event, 4); f.write_title(title); f }
fn draft(line: Line) -> Draft { Draft { date: day(), line, more: More::default(), color: 4 } }
fn old(line: Line, repeats: bool) -> Form { Form::of(day(), d(2026, 12, 23), draft(line), repeats) }

#[test]
fn what_is_written_is_read_and_can_be_left_as_it_is() {
    let mut f = new("내일 오후 3시 치과");
    // The day of the window is not counted from, the one of today is
    let r = f.result().unwrap();
    assert_eq!((r.date, r.line.time, &*r.line.title), (d(2026, 12, 24), Some((15, 0)), "치과"));
    assert_eq!((f.reads(), f.title()), (Some(true), "내일 오후 3시 치과"));
    // The first button takes it out of the title
    f.press(Do::List(List::Remind));
    assert_eq!((f.title(), f.time_name(), f.reads()), ("치과", "15:00".into(), Some(true)));
    // And back
    f.press(Do::Read);
    assert_eq!((f.title(), f.time_name(), f.reads(), f.list), ("내일 오후 3시 치과", "하루 종일".into(), Some(false), None));
    assert_eq!(f.result().unwrap().line, Line { title: "내일 오후 3시 치과".into(), ..Line::default() });
    f.press(Do::Read);
    assert_eq!(f.result().unwrap().line.title, "치과");
    // After something was chosen it stays
    f.press(Do::List(List::Remind));
    f.press(Do::Remind(10));
    assert_eq!((f.reads(), f.title(), f.remind_name()), (None, "치과", "10분 전".into()));
    // Nothing to read, or nothing but a day
    for t in ["치과", "내일", "15:00", "3시 회의", ""] { let f = new(t); assert_eq!(f.reads(), None, "{t}"); assert_eq!(f.result().map(|r| r.line.title), Some(t.to_string()).filter(|t| !t.is_empty())) }
    // An entry that is changed keeps its title
    let mut f = old(Line { title: "회의".into(), ..Line::default() }, false);
    f.write_title("내일 회의");
    assert_eq!((f.reads(), &*f.result().unwrap().line.title, f.result().unwrap().date), (None, "내일 회의", day()));
}
#[test]
fn rules_and_spans_are_read_too() {
    let r = new("매주 수 15:30 회의 30분 전 알림").result().unwrap();
    assert_eq!((r.date, r.line.repeat, r.line.time, r.line.remind, &*r.line.title), (d(2026, 12, 30), Some(Repeat::new(On::Week(1 << 3))), Some((15, 30)), vec![30], "회의"));
    let r = new("12/28~12/31 휴가").result().unwrap();
    assert_eq!((r.date, r.line.span), (d(2026, 12, 28), Some((d(2026, 12, 28), d(2026, 12, 31)))));
}
#[test]
fn an_entry_is_one_of_three_kinds() {
    let mut f = new("원고");
    for (k, done, dday) in [(Sort::Todo, Some(false), false), (Sort::Dday, None, true), (Sort::Event, None, false)] {
        f.press(Do::Kind(k));
        let l = f.result().unwrap().line;
        assert_eq!((l.done, l.dday), (done, dday));
    }
    // A done to-do stays done, and one that is counted to stays both
    let both = Line { title: "마감".into(), done: Some(true), dday: true, ..Line::default() };
    let mut f = old(both.clone(), false);
    f.press(Do::Kind(Sort::Dday));
    assert_eq!(f.result().unwrap().line, both);
    assert!(!f.changed());
}
#[test]
fn days_are_chosen_with_the_mouse() {
    let mut f = new("여행");
    let drag = |f: &mut Form, list, from, to| { f.press(Do::List(list)); f.hold(from); f.reach(to); f.let_go() };
    drag(&mut f, List::Date, d(2026, 12, 29), d(2026, 12, 26));
    assert_eq!(f.result().unwrap().line.span, Some((d(2026, 12, 26), d(2026, 12, 29))));
    assert_eq!(f.list, None);
    // One day moves all of them
    drag(&mut f, List::Date, d(2027, 1, 1), d(2027, 1, 1));
    assert_eq!(f.result().unwrap().line.span, Some((d(2027, 1, 1), d(2027, 1, 4))));
    // The last day, which is never before the first
    f.press(Do::List(List::Last));
    assert_eq!(f.month, (2027, 1));
    f.hold(d(2026, 12, 31));
    assert!(!f.holds());
    f.press(Do::Day(d(2027, 1, 9)));
    assert_eq!(f.result().unwrap().line.span, Some((d(2027, 1, 1), d(2027, 1, 9))));
    drag(&mut f, List::Last, d(2027, 1, 1), d(2027, 1, 1));
    assert_eq!((f.result().unwrap().date, f.result().unwrap().line.span), (d(2027, 1, 1), None));
    // Not longer than a year
    drag(&mut f, List::Date, d(2027, 1, 1), d(2029, 1, 1));
    let (a, b) = f.result().unwrap().line.span.unwrap();
    assert_eq!(b.days_since(a), LONGEST - 1);
    // A rule goes along
    let mut f = new("관리비");
    f.press(Do::List(List::Repeat));
    let month = 1 + f.rules().iter().position(|r| r.on == On::Month(24)).unwrap();
    f.press(Do::Rule(month));
    f.press(Do::Day(d(2026, 12, 28)));
    assert_eq!(f.rule_name(), "매월 28일");
}
#[test]
fn a_time_has_a_length() {
    let mut f = new("저녁");
    f.press(Do::List(List::Time));
    f.press(Do::Length(30));
    assert_eq!(f.time_name(), "하루 종일");
    f.press(Do::Time((18, 30)));
    f.press(Do::Length(90));
    assert_eq!((f.time_name(), f.length()), ("18:30 – 20:00".into(), 90));
    f.press(Do::Time((23, 0)));
    assert_eq!(f.time_name(), "23:00 – 다음 날 00:30");
    f.write_small(false, "9");
    f.write_small(true, "1130");
    f.write_small(true, "점심");
    assert_eq!((f.time_name(), f.small()), ("09:00 – 11:30".into(), ["09:00".into(), "11:30".into()]));
    f.write_small(true, "");
    assert_eq!(f.time_name(), "09:00");
    f.press(Do::Length(60));
    f.press(Do::AllDay(true));
    assert_eq!((f.result().unwrap().line.time, f.result().unwrap().more.until), (None, None));
}
#[test]
fn rules_are_put_together() {
    let mut f = new("운동");
    f.press(Do::List(List::Repeat));
    let names: Vec<String> = f.rules().iter().map(|r| { let (a, b) = rule(r); format!("{a} {b}").trim().to_string() }).collect();
    assert_eq!(names, ["매일", "평일", "매주 목", "매월 24일", "매월 넷째 목", "매년 12/24", "매년 음력 11/16"]);
    f.press(Do::Rule(3));
    for w in [1, 5] { f.press(Do::Weekday(w)) }
    assert_eq!((f.rule_name(), f.rule()), ("매주 월목금".into(), Some(2)));
    // The last one stays
    for w in [1, 5, 4] { f.press(Do::Weekday(w)) }
    assert_eq!(f.rule_name(), "매주 목");
    f.write_small(false, "2");
    f.write_small(false, "0");
    f.press(Do::Ends(Ends::Count));
    f.write_small(true, "3");
    assert_eq!(f.rule_name(), "격주 목 ~ 2027/1/21");
    // The end follows
    f.press(Do::Day(d(2026, 12, 31)));
    assert_eq!(f.rule_name(), "격주 목 ~ 2027/1/28");
    f.press(Do::List(List::Repeat));
    assert_eq!((f.ends(), f.small()), (Ends::Count, ["2".into(), "3".into()]));
    f.press(Do::Ends(Ends::Day));
    f.write_small(true, "2026-01-01");
    assert_eq!(f.rule_name(), "격주 목 ~ 2027/1/28");
    f.write_small(true, "2027-03-01");
    f.press(Do::Holidays(Holidays::Next));
    assert_eq!(f.rule_name(), "격주 목 다음 평일 ~ 2027/3/1");
    // On workdays there is another rule for holidays
    f.press(Do::Rule(2));
    assert_eq!(f.result().unwrap().line.repeat.map(|r| r.holidays), Some(Holidays::Skip));
    f.press(Do::Rule(4));
    assert_eq!(f.result().unwrap().line.repeat.map(|r| r.holidays), Some(Holidays::Keep));
    f.press(Do::Rule(0));
    assert_eq!((f.rule_name(), f.rule(), f.ends()), ("안 함".into(), None, Ends::Never));
}
#[test]
fn counted_turns_end_with_the_calendar() {
    for (rule, n) in [(1, "999"), (6, "50"), (6, "999"), (7, "200")] {
        let mut f = new("a");
        f.press(Do::List(List::Repeat));
        f.press(Do::Rule(rule));
        f.press(Do::Ends(Ends::Count));
        f.write_small(true, n);
        let r = f.result().unwrap().line.repeat.unwrap();
        assert!(r.until.is_some_and(|u| u.ymd().0 <= 2101 && u > day()), "{rule} {n} {:?}", r.until);
        if rule == 1 { assert_eq!(r.until.unwrap().days_since(day()), 998) }
        if n == "50" { assert_eq!(r.until, Some(d(2075, 12, 24))) }
    }
}
#[test]
fn reminders_are_named_and_added() {
    assert_eq!([(0, false), (1440, false), (2880, false), (900, false), (10_080, false), (0, true), (90, true)].map(|(m, t)| reminder(m, t)), ["당일 09:00", "1일 전 09:00", "2일 전 09:00", "1일 전 18:00", "1주 전 09:00", "정각", "90분 전"]);
    let mut f = new("세금");
    f.press(Do::List(List::Remind));
    for m in [0, 2880] { f.press(Do::Remind(m)) }
    assert_eq!(f.remind_name(), "2일 전, 당일 09:00");
    // `3일 전 18:00`
    f.write_small(false, "3");
    f.write_small(true, "18");
    f.press(Do::AddRemind);
    assert_eq!(f.remind_name(), "3일 전 18:00, 2일 전 09:00, 당일 09:00");
    assert_eq!(f.new_reminder(), None);
    // After the morning of the day itself, and too early
    f.write_small(false, "0");
    assert_eq!(f.new_reminder(), None);
    f.write_small(true, "7:30");
    assert_eq!(f.new_reminder(), Some(90));
    f.write_small(false, "29");
    assert_eq!(f.new_reminder(), None);
    f.press(Do::Remind(1440));
    f.press(Do::Remind(10_080));
    f.press(Do::Remind(REMIND_MOST));
    assert_eq!(f.result().unwrap().line.remind.len(), 5);
    // With a time there are units
    let mut f = new("a");
    f.press(Do::Time((9, 0)));
    f.press(Do::List(List::Remind));
    f.write_small(false, "2");
    assert_eq!([Unit::Minutes, Unit::Hours, Unit::Days].map(|u| { f.press(Do::Unit(u)); f.new_reminder() }), [Some(2), Some(120), Some(2880)]);
}
#[test]
fn a_repeating_entry_asks_which_days_are_meant() {
    let weekly = Line { title: "헬스".into(), time: Some((19, 30)), repeat: Some(Repeat::new(On::Week(1 << 4))), ..Line::default() };
    let f = old(weekly.clone(), true);
    assert_eq!((f.scope(), f.changed()), (None, false));
    let change = |what: &dyn Fn(&mut Form)| { let mut f = old(weekly.clone(), true); what(&mut f); f };
    assert_eq!(change(&|f| f.write_title("  헬스 ")).changed(), false);
    assert_eq!(change(&|f| f.write_title("수영")).scope(), Some((0, [true; 3])));
    // A look alone is meant for all of them at first
    assert_eq!(change(&|f| f.press(Do::Back(Some(1)))).scope(), Some((2, [true; 3])));
    assert_eq!(change(&|f| { f.press(Do::Bold); f.write_title("수영") }).scope(), Some((0, [true; 3])));
    assert_eq!(change(&|f| f.press(Do::Kind(Sort::Todo))).scope(), Some((0, [true; 3])));
    assert_eq!(change(&|f| { f.write_title("수영"); f.press(Do::Scope(2)) }).scope(), Some((2, [true; 3])));
    // One day cannot have a rule of its own
    let f = change(&|f| { f.press(Do::Scope(0)); f.press(Do::List(List::Repeat)); f.press(Do::Weekday(1)) });
    assert_eq!((f.scope(), f.counts()), (Some((1, [false, true, true])), false));
    // Only this day is moved, with the rule it had
    let mut f = change(&|f| { f.press(Do::List(List::Repeat)); f.press(Do::Weekday(1)); f.press(Do::Day(d(2026, 12, 26))) });
    assert_eq!((f.scope(), f.fixed(), f.result().unwrap().line.repeat), (Some((0, [true, false, false])), true, weekly.repeat.clone()));
    f.press(Do::List(List::Repeat));
    assert_eq!(f.list, None);
}
#[test]
fn details_belong_to_the_entry() {
    let mut f = new("케이크");
    f.write_more(" 성수동  12 ", "a.kr", "하나\r\n둘\r\n");
    f.press(Do::Sign(Sign::Gift));
    f.press(Do::Ink(Some(2)));
    let r = f.result().unwrap();
    assert_eq!((r.more, r.color), (More { until: None, place: "성수동 12".into(), link: "a.kr".into(), memo: "하나\n둘".into(), sign: Some(Sign::Gift), style: Style { ink: Some(2), ..Style::default() }, ..More::default() }, 4));
    f.press(Do::Sign(Sign::Gift));
    assert_eq!(f.result().unwrap().more.sign, None);
    // Shown at once when there is something, and what was stored with other spaces is no change
    let was = Draft { more: More { place: "a  b".into(), ..More::default() }, ..draft(Line { title: "x".into(), ..Line::default() }) };
    let mut f = Form::of(day(), day(), was, false);
    assert!(f.more);
    f.write_more("a  b", "", "");
    assert!(!f.changed());
    // Without a title the old one stays
    f.write_title(" ");
    assert_eq!(f.result().unwrap().line.title, "x");
}
#[test]
fn what_is_written_is_seen_before_it_is_stored() {
    let c = playvas_calendar_core::sample::december();
    let shown = |was: Option<At>, d: &Draft| { let mut n = c.clone(); preview(&mut n, was, was.is_none(), d); n };
    let titles = |c: &playvas_calendar_core::layout::Content, k| c.items.get(&d(2026, 12, k)).map_or(String::new(), |l| l.iter().map(|i| &*i.title).collect::<Vec<_>>().join(" "));
    let count = |c: &playvas_calendar_core::layout::Content| c.items.values().map(Vec::len).sum::<usize>();
    // A new one, every day of its rule
    let mut f = new("매주 목 요가");
    let n = shown(None, &f.result().unwrap());
    assert_eq!(titles(&n, 24), "케이크 찾기 헬스 요가");
    assert_eq!((titles(&n, 31), titles(&n, 17)), ("해돋이 출발 요가".into(), "헬스".into()));
    assert!(count(&n) > count(&c) + 2);
    // Over several days it is a bar
    f.write_title("여행");
    let f = f.over(d(2026, 12, 24), d(2026, 12, 26));
    let n = shown(None, &f.result().unwrap());
    assert_eq!((n.spans.len(), count(&n)), (c.spans.len() + 1, count(&c)));
    // One that is changed keeps its place, or leaves it
    let mut e = draft(Line { title: "수영".into(), ..Line::default() });
    let n = shown(Some(At::Day(day(), 1)), &e);
    assert_eq!((titles(&n, 24), count(&n)), ("케이크 찾기 수영".into(), count(&c)));
    e.date = d(2026, 12, 25);
    let n = shown(Some(At::Day(day(), 1)), &e);
    assert_eq!((titles(&n, 24), titles(&n, 25), count(&n)), ("케이크 찾기".into(), "가족 식사 수영".into(), count(&c)));
    let n = shown(Some(At::Span(0)), &e);
    assert_eq!((n.spans.len(), count(&n)), (c.spans.len() - 1, count(&c) + 1));
    // It may be gone by now
    assert_eq!(count(&shown(Some(At::Day(day(), 9)), &e)), count(&c) + 1);
}
#[test]
fn nothing_is_lost_without_a_title() {
    let mut f = new("");
    assert_eq!(f.result(), None);
    f.write_more("", "a.kr", "\r\n 우유\r\n달걀");
    assert_eq!(f.result().unwrap().line.title, "우유");
    f.write_more("마트", "", "우유");
    assert_eq!(f.result().unwrap().line.title, "마트");
}

#[test]
fn a_tick_goes_on_with_what_is_written() {
    let todo = Line { title: "빨래".into(), done: Some(false), ..Line::default() };
    let mut f = old(todo.clone(), true);
    f.write_title("빨래 널기");
    f.tick(true);
    let r = f.result().unwrap();
    assert_eq!((&*r.line.title, r.line.done, f.changed()), ("빨래 널기", Some(true), true));
    f.write_title("빨래");
    assert!(!f.changed(), "the tick itself is stored already");
    // To another kind and back
    f.press(Do::Kind(Sort::Event));
    assert_eq!(f.result().unwrap().line.done, None);
    f.press(Do::Kind(Sort::Todo));
    assert_eq!((f.result().unwrap().line.done, f.changed()), (Some(true), false));
}
#[test]
fn a_day_of_a_rule_is_shown_once_in_another_month() {
    let c = playvas_calendar_core::sample::december();
    let d = draft(Line { title: "운동".into(), repeat: Some(Repeat::new(On::Day)), ..Line::default() });
    let count = |new| { let mut n = c.clone(); preview(&mut n, None, new, &d); n.items.values().flatten().filter(|i| i.title == "운동").count() };
    assert_eq!(count(false), 1);
    assert!(count(true) > 7);
}

#[test]
fn a_look_is_chosen_in_a_few_clicks() {
    let mut f = new("a");
    f.press(Do::List(List::Look));
    let look = |f: &Form| f.shown().more.style.code();
    // A colour goes behind the title, unless it has a bar
    f.press(Do::Back(Some(0xff9d3d)));
    assert_eq!((look(&f), f.list), ("marker back=ff9d3d".into(), Some(List::Look)));
    f.press(Do::Form(style::Form::Bar));
    f.press(Do::Back(Some(1)));
    f.press(Do::Bold);
    f.press(Do::Size(style::Size::Large));
    f.press(Do::Ink(Some(0xffffff)));
    assert_eq!(look(&f), "bar ink=ffffff back=000001 bold large");
    f.press(Do::Ink(None));
    f.press(Do::Back(None));
    assert_eq!(look(&f), "bar bold large");
    f.recent = vec![Style::from_code("full back=000002"), Style::default()];
    f.press(Do::Recent(0));
    assert_eq!(look(&f), "full back=000002");
    f.press(Do::Recent(7));
    f.press(Do::Recent(1));
    assert_eq!(look(&f), "");
    // What was read in the title is kept
    f.write_title("내일 18:00 저녁");
    f.press(Do::Strike);
    let d = f.result().unwrap();
    assert_eq!((&*d.line.title, d.line.time, d.more.style.code()), ("저녁", Some((18, 0)), "strike".into()));
}
