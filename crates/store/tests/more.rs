use playvas_calendar_core::{date::Date, ics, more::{More, Sign}, note::{self, Line}};
use playvas_calendar_store::*;
use std::path::PathBuf;

struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Folder {
        let p = std::env::temp_dir().join(format!("playvas-calendar-more-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Folder(p)
    }
    fn open(&self) -> Store { Store::open(&self.0.join("calendar.db")).unwrap() }
}
impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

fn d(day: i32) -> Date { Date::new(2026, 12, 1).unwrap().add(day - 1) }
fn day(s: &Store, k: i32) -> Vec<Entry> { s.range(d(k), d(k)).unwrap() }
fn text(s: &Store, k: i32) -> String { day(s, k).iter().map(|e| note::format(&e.line, d(k))).collect::<Vec<_>>().join("\n") }
fn add(s: &mut Store, k: i32, text: &str) { s.add(d(k), note::parse(text, d(k)).unwrap(), None).unwrap(); }
/// Writes the text of a day as the entry window does.
fn write(s: &mut Store, k: i32, text: &str, scope: Scope) {
    let base = day(s, k);
    let lines: Vec<Line> = text.lines().filter_map(|l| note::parse(l, d(k))).collect();
    s.set_day(d(k), &base, &lines, &[], scope).unwrap();
}
fn place(p: &str) -> More { More { place: p.into(), ..More::default() } }
fn trash(s: &Store) -> String { s.trash().unwrap().iter().map(|t| format!("{}{}{}", t.title, t.date.map_or(String::new(), |d| format!(" {}", d.day())), if t.repeats { " 반복" } else { "" })).collect::<Vec<_>>().join(", ") }

#[test]
fn what_belongs_to_an_entry_survives_editing_its_line() {
    let f = Folder::new("line");
    let mut s = f.open();
    add(&mut s, 24, "17:00 케이크 찾기");
    let e = day(&s, 24)[0].clone();
    let more = More { until: Some((17, 30)), place: "성수동 제과점".into(), link: "a.kr/0412".into(), memo: "예약 번호 0412\n초 6개".into(), sign: Some(Sign::Gift), ..More::default() };
    assert!(s.revise(&e, d(24), &e.line, &more, 1, Scope::This).unwrap());
    assert_eq!((day(&s, 24)[0].more.clone(), day(&s, 24)[0].color), (more.clone(), 1));
    // The end moves with the beginning
    write(&mut s, 24, "18:00 케이크 찾기\n장보기", Scope::This);
    assert_eq!(day(&s, 24)[0].more, More { until: Some((18, 30)), ..more.clone() });
    write(&mut s, 24, "케이크 찾기\n장보기", Scope::This);
    assert_eq!(day(&s, 24)[0].more, More { until: None, ..more.clone() });
    s.undo().unwrap(); s.undo().unwrap();
    assert_eq!(day(&s, 24)[0].more, more);
    s.undo().unwrap();
    assert_eq!((day(&s, 24)[0].more.clone(), day(&s, 24)[0].color), (More::default(), 4), "colour and more are one action");
    s.redo().unwrap();
    drop(s);
    assert_eq!(day(&f.open(), 24)[0].more, more);
}

#[test]
fn an_edited_entry_can_change_its_day() {
    let f = Folder::new("day");
    let mut s = f.open();
    for t in ["10:00 회의", "20:00 영화"] { add(&mut s, 24, t) }
    add(&mut s, 23, "17:00 케이크");
    let e = day(&s, 23)[0].clone();
    let line = Line { title: "케이크 찾기".into(), ..e.line.clone() };
    s.revise(&e, d(24), &line, &place("성수동"), e.color, Scope::This).unwrap();
    assert_eq!((text(&s, 23), text(&s, 24)), (String::new(), "10:00 회의\n17:00 케이크 찾기\n20:00 영화".into()));
    // Nothing that was changed elsewhere in the meantime is overwritten
    let e = day(&s, 24)[1].clone();
    write(&mut s, 24, "10:00 회의\n17:00 케이크 두 개\n20:00 영화", Scope::This);
    s.revise(&e, d(24), &e.line, &place("서울숲"), e.color, Scope::This).unwrap();
    assert_eq!((day(&s, 24)[1].line.title.as_str(), day(&s, 24)[1].more.place.as_str()), ("케이크 두 개", "서울숲"));
}

#[test]
fn a_repeating_entry_keeps_what_was_written_for_one_day() {
    let f = Folder::new("repeat");
    let mut s = f.open();
    add(&mut s, 1, "매주 화 10:00 회의");
    let places = |s: &Store| [1, 8, 15, 22].map(|k| day(s, k).first().map_or("-".into(), |e| e.more.place.clone())).join(",");
    let set = |s: &mut Store, k: i32, p: &str, scope| { let e = day(s, k)[0].clone(); s.revise(&e, d(k), &e.line, &More { place: p.into(), ..e.more.clone() }, e.color, scope).unwrap(); };
    set(&mut s, 8, "3층", Scope::This);
    assert_eq!(places(&s), ",3층,,");
    set(&mut s, 1, "본관", Scope::All);
    assert_eq!(places(&s), "본관,3층,본관,본관");
    set(&mut s, 15, "별관", Scope::Later);
    assert_eq!(places(&s), "본관,3층,별관,별관");
    // A day with a memo of its own is not dropped with the rule
    let e = day(&s, 22)[0].clone();
    s.revise(&e, d(22), &e.line, &More { memo: "발표".into(), ..e.more.clone() }, e.color, Scope::This).unwrap();
    write(&mut s, 15, "매월 15일 10:00 회의", Scope::All);
    assert_eq!((day(&s, 22)[0].more.memo.as_str(), day(&s, 29).len()), ("발표", 0));
    // Another day is for this day only
    let e = day(&s, 8)[0].clone();
    s.revise(&e, d(9), &e.line, &e.more, e.color, Scope::All).unwrap();
    assert_eq!((day(&s, 8).len(), day(&s, 9)[0].more.place.as_str(), day(&s, 1).len()), (0, "3층", 1));
}

#[test]
fn copies_stand_alone() {
    let f = Folder::new("copy");
    let mut s = f.open();
    add(&mut s, 1, "☑ 매일 09:00 약 10분 전 알림");
    let e = day(&s, 2)[0].clone();
    s.revise(&e, d(2), &e.line, &place("약국"), 2, Scope::This).unwrap();
    s.set_done(&day(&s, 2)[0].clone(), true).unwrap();
    add(&mut s, 1, "12/20~12/22 여행");
    s.copy_by(&day(&s, 2)[0].clone(), 40).unwrap();
    s.copy_by(&day(&s, 21)[0].clone(), 45).unwrap();
    let c = &s.range(d(42), d(42)).unwrap();
    let c = c.iter().find(|e| e.origin.is_none()).unwrap();
    assert_eq!((c.line.title.as_str(), c.line.time, c.line.done, c.line.remind.as_slice(), c.more.place.as_str(), c.color), ("약", Some((9, 0)), Some(false), &[10u16][..], "약국", 2));
    assert!(day(&s, 65).iter().any(|e| e.line.title == "여행" && e.last() == d(67)) && day(&s, 20).iter().any(|e| e.line.title == "여행"));
    s.undo().unwrap(); s.undo().unwrap();
    assert!(s.range(d(42), d(42)).unwrap().iter().all(|e| e.origin.is_some()));
    assert_eq!(trash(&s), "", "what was taken back is not in the trash");
}

#[test]
fn the_trash_gives_back_what_was_removed() {
    let f = Folder::new("trash");
    let mut s = f.open();
    for (k, t) in [(1, "매주 화 회의"), (3, "치과"), (4, "12/4~12/6 부산")] { add(&mut s, k, t) }
    let list = |s: &Store| s.range(d(1), d(40)).unwrap().iter().map(|e| format!("{} {}{}", e.date.days_since(d(0)), e.line.title, e.more.memo)).collect::<Vec<_>>().join(", ");
    let e = day(&s, 8)[0].clone();
    s.revise(&e, d(9), &e.line, &More { memo: "!".into(), ..More::default() }, e.color, Scope::This).unwrap();
    let all = list(&s);
    // One day, the later days and everything
    for (k, scope, gone) in [(15, Scope::This, "회의 15"), (15, Scope::Later, "회의 15 반복"), (9, Scope::Later, "회의 8 반복"), (9, Scope::All, "회의 1 반복"), (4, Scope::This, "부산 4")] {
        let e = day(&s, k)[0].clone();
        s.remove(&e, scope).unwrap();
        assert_ne!(list(&s), all);
        assert_eq!(trash(&s), gone);
        let t = s.trash().unwrap().remove(0);
        s.bring_back(&t).unwrap();
        assert_eq!((list(&s), trash(&s)), (all.clone(), String::new()), "{gone}");
        assert!(!s.bring_back(&t).unwrap(), "only once");
        s.undo().unwrap();
        assert_eq!(trash(&s), gone);
        s.undo().unwrap();
        assert_eq!((list(&s), trash(&s)), (all.clone(), String::new()), "{gone} taken back");
    }
    // A line removed in the entry window, and a rule that was taken away: the day with a memo of its own can be found again
    write(&mut s, 3, "", Scope::This);
    write(&mut s, 1, "회의", Scope::All);
    let mut gone: Vec<_> = trash(&s).split(", ").map(str::to_string).collect();
    gone.sort();
    assert_eq!(gone, ["치과 3", "회의 9"]);
    s.clear_trash(true).unwrap();
    assert_eq!(trash(&s), "");
    // What was removed last is still there to be taken back
    s.undo().unwrap(); s.undo().unwrap();
    assert_eq!(list(&s), all);
}

#[test]
fn to_dos_without_a_day() {
    let f = Folder::new("todo");
    let mut s = f.open();
    let list = |s: &Store, k: i32| s.todos(d(k)).unwrap().iter().map(|t| format!("{}{}", if t.done.is_some() { "x" } else { "" }, t.title)).collect::<Vec<_>>().join(",");
    for t in ["이불  꺼내기", "서류", " ", "책장", "자전거"] { s.add_todo(t, None).unwrap(); }
    let id = |s: &Store, t: &str| s.todos(d(1)).unwrap().into_iter().find(|x| x.title == t).unwrap().id;
    assert_eq!(list(&s, 1), "이불 꺼내기,서류,책장,자전거");
    let (a, b, c, e) = (id(&s, "이불 꺼내기"), id(&s, "서류"), id(&s, "책장"), id(&s, "자전거"));
    s.check_todo(&a, Some(d(22))).unwrap();
    s.rename_todo(&b, "연말정산 서류").unwrap();
    s.paint_todo(&b, Some(1)).unwrap();
    s.remove_todo(&c).unwrap();
    assert_eq!((list(&s, 22), list(&s, 23), trash(&s)), ("연말정산 서류,자전거,x이불 꺼내기".into(), "연말정산 서류,자전거".into(), "책장".into()));
    // On a day it is an ordinary to-do, and one step back it has none again
    s.plan(&b, d(28)).unwrap();
    s.plan(&e, d(28)).unwrap();
    let there: Vec<_> = day(&s, 28).into_iter().map(|e| (e.line.title, e.line.done, e.color)).collect();
    assert_eq!(there, [("연말정산 서류".into(), Some(false), 1), ("자전거".into(), Some(false), 4)]);
    assert_eq!((list(&s, 23), trash(&s)), (String::new(), "책장".into()));
    assert_eq!(s.undo().unwrap(), Some(d(28)));
    assert_eq!((list(&s, 23), text(&s, 28)), ("자전거".into(), "☐ 연말정산 서류".into()));
    let t = s.trash().unwrap().remove(0);
    s.bring_back(&t).unwrap();
    assert_eq!(s.undo().unwrap(), None);
    s.redo().unwrap();
    drop(s);
    let mut s = f.open();
    assert_eq!(list(&s, 23), "책장,자전거");
    // They are part of a copy
    s.backup(d(23), false).unwrap();
    s.remove_todo(&e).unwrap();
    let file = s.backups()[0].file.clone();
    s.restore(&file, d(24).number() as i64 * 1440, |_| true).unwrap();
    assert_eq!((list(&s, 23), s.backups().len()), ("책장,자전거".into(), 2));
}

#[test]
fn a_to_do_alone_is_worth_a_backup() {
    let f = Folder::new("backup");
    let mut s = f.open();
    assert!(!s.backup(d(1), false).unwrap());
    s.set_setting("memo", "주차 등록").unwrap();
    assert!(s.backup(d(1), false).unwrap());
    s.add_todo("가", None).unwrap();
    assert!(s.backup(d(2), false).unwrap());
}

#[test]
fn late_to_dos() {
    let f = Folder::new("late");
    let mut s = f.open();
    for (k, t) in [(17, "☐ 보험 서류"), (19, "☐ 우체국"), (18, "☑ 끝낸 일"), (18, "회의"), (20, "☐ 12/20~12/22 정리"), (20, "☐ 12/20~12/23 이사"), (22, "☐ 오늘 일"), (1, "☐ 매일 약"), (1, "☐ 매주 월 분리수거"), (1, "☐ 매월 15일 월세"), (1, "☐ 매월 10일 카드")] { add(&mut s, k, t) }
    let list = |s: &Store, k: i32| s.late(d(k)).unwrap().iter().map(|e| format!("{} {}", e.last().day(), e.line.title)).collect::<Vec<_>>().join(", ");
    let e = day(&s, 10).into_iter().find(|e| e.line.title == "카드").unwrap();
    s.set_done(&e, true).unwrap();
    assert_eq!(list(&s, 22), "15 월세, 17 보험 서류, 19 우체국, 21 분리수거");
    let next: Vec<_> = s.late(d(23)).unwrap().into_iter().skip(4).map(|e| e.line.title).collect();
    assert!(next.len() == 2 && next.contains(&"정리".to_string()) && next.contains(&"오늘 일".to_string()), "{next:?}");
    assert_eq!(list(&s, 28).matches("분리수거").count(), 0, "the next one has come");
    // A later day of a repeating one that was moved to a day before today
    let e = day(&s, 28).into_iter().find(|e| e.line.title == "분리수거").unwrap();
    s.move_by(&e, -4).unwrap();
    assert!(list(&s, 25).contains("24 분리수거") && !list(&s, 23).contains("24 분리수거"));
}

/// A file with entries of every kind, twice the same day in the wrong order.
const FILE: &str = "BEGIN:VCALENDAR
BEGIN:VEVENT\nUID:a\nDTSTART:20261224T200000\nSUMMARY:영화\nEND:VEVENT
BEGIN:VEVENT\nUID:b\nDTSTART:20261224T090000\nDTEND:20261224T100000\nSUMMARY:병원\nLOCATION:3층\nEND:VEVENT
BEGIN:VEVENT\nUID:c\nDTSTART:20261201T100000\nRRULE:FREQ=WEEKLY;BYDAY=TU\nEXDATE:20261208T100000\nSUMMARY:회의\nEND:VEVENT
BEGIN:VEVENT\nUID:c\nRECURRENCE-ID:20261215T100000\nDTSTART:20261216T140000\nSUMMARY:회의 옮김\nEND:VEVENT
BEGIN:VEVENT\nUID:e\nDTSTART;VALUE=DATE:20261228\nDTEND;VALUE=DATE:20270101\nSUMMARY:휴가\nEND:VEVENT
BEGIN:VTODO\nUID:t\nSUMMARY:이불\nEND:VTODO
BEGIN:VTODO\nUID:u\nSUMMARY:끝난 일\nSTATUS:COMPLETED\nEND:VTODO
END:VCALENDAR";

#[test]
fn a_file_is_taken_in_once() {
    let f = Folder::new("file");
    let mut s = f.open();
    for t in ["10:00 회의실", "19:00 저녁"] { add(&mut s, 24, t) }
    let r = ics::read(FILE, &|m| m + 540).unwrap();
    let list = |s: &Store| s.range(d(1), d(40)).unwrap().iter().map(|e| format!("{} {}{}", e.date.days_since(d(0)), e.line.title, e.more.place)).collect::<Vec<_>>().join(", ");
    let before = list(&s);
    assert_eq!(s.count_new(&r.entries, &r.loose).unwrap(), Count { new: 6, known: 0 });
    assert!(s.take_in(&r.entries, &r.loose).unwrap());
    let all = "28 휴가, 1 회의, 16 회의 옮김, 22 회의, 24 병원3층, 24 회의실, 24 저녁, 24 영화, 29 회의, 36 회의";
    assert_eq!(list(&s), all);
    assert_eq!(s.todos(d(1)).unwrap().iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["이불"]);
    // The same file again adds nothing, and what was changed here stays
    let e = day(&s, 24)[0].clone();
    s.revise(&e, d(24), &e.line, &place("5층"), e.color, Scope::This).unwrap();
    assert_eq!(s.count_new(&r.entries, &r.loose).unwrap(), Count { new: 0, known: 6 });
    assert!(!s.take_in(&r.entries, &r.loose).unwrap());
    assert_eq!(list(&s), all.replace("3층", "5층"));
    s.undo().unwrap();
    // One step back takes everything away, and nothing of it is in the trash
    assert_eq!(s.undo().unwrap(), Some(d(1)));
    assert_eq!((list(&s), trash(&s), s.todos(d(1)).unwrap().len()), (before.clone(), String::new(), 0));
    s.redo().unwrap();
    assert_eq!(list(&s), all);
    // Days that a file leaves out were not removed here
    assert_eq!(trash(&s), "");
    // Removed ones come back with the file, each day once
    let e = day(&s, 16)[0].clone();
    s.remove(&e, Scope::All).unwrap();
    assert_eq!(s.count_new(&r.entries, &r.loose).unwrap(), Count { new: 1, known: 5 });
    s.take_in(&r.entries, &r.loose).unwrap();
    assert_eq!((list(&s), trash(&s)), (all.into(), String::new()));
    s.undo().unwrap(); s.undo().unwrap();
    assert_eq!(list(&s), all);
}

#[test]
fn another_calendar_gets_the_same_entries() {
    let (f, g) = (Folder::new("from"), Folder::new("to"));
    let (mut s, mut t) = (f.open(), g.open());
    for (k, text) in [(1, "☐ 매주 화목 10:00 회의 30분 전 알림"), (3, "매년 음력 11/15 제사"), (4, "D-day 12/4~12/6 부산"), (5, "☑ 세탁"), (90, "먼 일정")] { add(&mut s, k, text) }
    let e = day(&s, 8)[0].clone();
    s.revise(&e, d(9), &e.line, &More { until: Some((11, 30)), memo: "하루만".into(), ..place("2층") }, e.color, Scope::This).unwrap();
    s.remove(&day(&s, 10)[0].clone(), Scope::This).unwrap();
    s.set_done(&day(&s, 15)[0].clone(), true).unwrap();
    s.set_color(&day(&s, 5)[1].clone(), 2).unwrap();
    s.add_todo("이불", Some(3)).unwrap();
    let text = |s: &Store| { let (e, l) = s.give_out(d(1), d(60)).unwrap(); ics::write(&e, &l, "20261223T000000Z") };
    let r = ics::read(&text(&s), &|m| m).unwrap();
    assert!(r.left.is_empty() && r.altered.is_empty());
    assert_eq!(r.entries.len(), 4, "the last one is out of the range");
    t.take_in(&r.entries, &r.loose).unwrap();
    let seen = |s: &Store| s.range(d(1), d(60)).unwrap().into_iter().map(|e| (e.key(), e.date, e.line, e.more, e.color)).collect::<Vec<_>>();
    assert_eq!(seen(&t), seen(&s));
    assert_eq!(text(&t), text(&s));
    // Back in the first one there is nothing new
    assert_eq!(s.count_new(&r.entries, &r.loose).unwrap().new, 0);
    assert_eq!(s.extent().unwrap(), Some((d(1), d(90))));
}

/// Beginning and end of an entry on every day that has one.
fn clocks(s: &Store) -> String {
    let t = |t: Option<(u8, u8)>| t.map_or("-".into(), |t| format!("{}:{:02}", t.0, t.1));
    s.range(d(1), d(31)).unwrap().iter().map(|e| format!("{} {}~{}", e.date.day(), t(e.line.time), t(e.more.until))).collect::<Vec<_>>().join(", ")
}
#[test]
fn the_beginning_and_the_end_stay_together() {
    let f = Folder::new("clocks");
    let mut s = f.open();
    let set = |s: &mut Store, k: i32, from: (u8, u8), until: Option<(u8, u8)>, scope| {
        let e = day(s, k)[0].clone();
        s.revise(&e, e.date, &Line { time: Some(from), ..e.line.clone() }, &More { until, ..e.more.clone() }, e.color, scope).unwrap();
    };
    add(&mut s, 1, "매주 화 09:00 회의");
    set(&mut s, 1, (9, 0), Some((10, 0)), Scope::All);
    set(&mut s, 8, (9, 0), Some((11, 0)), Scope::This);
    set(&mut s, 15, (8, 0), Some((10, 0)), Scope::This);
    let before = "1 9:00~10:00, 8 9:00~11:00, 15 8:00~10:00, 22 9:00~10:00, 29 9:00~10:00";
    assert_eq!(clocks(&s), before);
    set(&mut s, 1, (14, 0), Some((15, 0)), Scope::All);
    assert_eq!(clocks(&s), "1 14:00~15:00, 8 14:00~16:00, 15 8:00~10:00, 22 14:00~15:00, 29 14:00~15:00");
    s.undo().unwrap();
    assert_eq!(clocks(&s), before);
    write(&mut s, 1, "매주 화 14:00 회의", Scope::All);
    assert_eq!(clocks(&s), "1 14:00~15:00, 8 14:00~16:00, 15 8:00~10:00, 22 14:00~15:00, 29 14:00~15:00");
    s.undo().unwrap();
    // Only the end
    set(&mut s, 22, (9, 0), Some((9, 30)), Scope::Later);
    assert_eq!(clocks(&s), "1 9:00~10:00, 8 9:00~11:00, 15 8:00~10:00, 22 9:00~9:30, 29 9:00~9:30");
    s.undo().unwrap();
    set(&mut s, 15, (8, 0), Some((8, 30)), Scope::All);
    assert_eq!(clocks(&s), "1 9:00~9:30, 8 9:00~11:00, 15 8:00~8:30, 22 9:00~9:30, 29 9:00~9:30");
}

#[test]
fn what_was_written_on_a_day_outlives_the_rule() {
    let f = Folder::new("outlives");
    let mut s = f.open();
    add(&mut s, 1, "매주 화 09:00 회의");
    let e = day(&s, 15)[0].clone();
    s.revise(&e, e.date, &e.line, &More { memo: "발표 자료 3쪽".into(), ..More::default() }, 4, Scope::This).unwrap();
    let e = day(&s, 8)[0].clone();
    s.revise(&e, e.date, &Line { repeat: None, ..e.line.clone() }, &e.more, 4, Scope::Later).unwrap();
    assert_eq!((clocks(&s).as_str(), trash(&s).as_str()), ("1 9:00~-, 8 9:00~-", "회의 15"));
    let t = s.trash().unwrap().remove(0);
    s.bring_back(&t).unwrap();
    assert_eq!((day(&s, 15)[0].more.memo.as_str(), trash(&s).as_str()), ("발표 자료 3쪽", ""));
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!((clocks(&s).as_str(), trash(&s).as_str()), ("1 9:00~-, 8 9:00~-, 15 9:00~-, 22 9:00~-, 29 9:00~-", ""));
}

#[test]
fn a_file_read_again_leaves_days_of_other_entries() {
    let f = Folder::new("again");
    let mut s = f.open();
    let r = ics::read("BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:c\nDTSTART:20261201T100000\nRRULE:FREQ=WEEKLY;BYDAY=TU\nEXDATE:20261222T100000\nSUMMARY:회의\nEND:VEVENT
BEGIN:VEVENT\nUID:c\nRECURRENCE-ID:20261229T100000\nDTSTART:20261230T140000\nSUMMARY:옮김\nEND:VEVENT\nEND:VCALENDAR", &|m| m).unwrap();
    s.take_in(&r.entries, &r.loose).unwrap();
    let e = day(&s, 15)[0].clone();
    s.revise(&e, e.date, &e.line, &place("본관"), e.color, Scope::Later).unwrap();
    let e = day(&s, 1)[0].clone();
    s.remove(&e, Scope::All).unwrap();
    let list = |s: &Store, p: &str| s.range(d(1), d(31)).unwrap().iter().filter(|e| e.more.place == p).map(|e| format!("{} {}", e.date.day(), e.line.title)).collect::<Vec<_>>().join(", ");
    assert_eq!((list(&s, "본관"), list(&s, "")), ("15 회의, 30 옮김".into(), String::new()));
    s.take_in(&r.entries, &r.loose).unwrap();
    assert_eq!((list(&s, "본관"), list(&s, "")), ("15 회의, 30 옮김".into(), "1 회의, 8 회의, 15 회의, 30 옮김".into()));
}

#[test]
fn the_order_of_a_day_goes_along() {
    let (f, g) = (Folder::new("order"), Folder::new("order-other"));
    let (mut s, mut t) = (f.open(), g.open());
    write(&mut s, 5, "저녁 약속\n18:00 운동\n09:00 회의\n장보기", Scope::This);
    let (a, b) = s.give_out(d(1), d(31)).unwrap();
    let r = ics::read(&ics::write(&a, &b, "20261223T000000Z"), &|m| m).unwrap();
    t.take_in(&r.entries, &r.loose).unwrap();
    assert_eq!(text(&t, 5), text(&s, 5));
}

#[test]
fn a_large_file_is_taken_in_quickly() {
    let f = Folder::new("large");
    let mut s = f.open();
    let file = |from: usize| ics::read(&format!("BEGIN:VCALENDAR\n{}END:VCALENDAR", (from..from + 6000).map(|n| format!("BEGIN:VEVENT\nUID:{n}\nDTSTART:20261224T{:02}{:02}00\nSUMMARY:{n}\nEND:VEVENT\n", n % 24, n % 60)).collect::<String>()), &|m| m).unwrap();
    let begin = std::time::Instant::now();
    for from in [0, 6000] { let r = file(from); s.take_in(&r.entries, &r.loose).unwrap(); }
    println!("{:?}", begin.elapsed());
    let all = day(&s, 24);
    assert!(all.len() == 12_000 && all.is_sorted_by_key(|e| e.line.time) && begin.elapsed().as_secs() < 20);
}
#[test]
fn an_entry_is_added_with_everything_it_says() {
    let f = Folder::new("all");
    let mut s = f.open();
    assert!(s.is_empty().unwrap());
    add(&mut s, 24, "19:30 헬스");
    let line = note::parse("17:00 케이크 찾기", d(24)).unwrap();
    s.add_all(d(24), line, More { until: Some((17, 30)), ..place("성수동") }, 2).unwrap();
    let e = &day(&s, 24)[0];
    assert_eq!((&*e.line.title, e.more.until, &*e.more.place, e.color), ("케이크 찾기", Some((17, 30)), "성수동", 2));
    assert!(!s.is_empty().unwrap());
    // Every day of a rule has it, and so has an entry over several days
    s.add_all(d(24), note::parse("매주 금 회의", d(24)).unwrap(), place("3층"), 1).unwrap();
    assert_eq!([25, 32].map(|k| day(&s, k)[0].more.place.clone()), ["3층", "3층"]);
    s.add_all(d(28), note::parse("12/28~12/31 휴가", d(28)).unwrap(), place("제주"), 1).unwrap();
    assert_eq!((day(&s, 30)[0].more.place.clone(), day(&s, 30)[0].date), ("제주".into(), d(28)));
    for _ in 0..4 { s.undo().unwrap(); }
    assert!(s.is_empty().unwrap());
}
#[test]
fn the_order_of_a_day_can_be_changed() {
    let f = Folder::new("put");
    let mut s = f.open();
    for t in ["하나", "둘", "셋", "매주 목 21:00 헬스", "12/24~12/25 여행"] { add(&mut s, 24, t) }
    let titles = |s: &Store| day(s, 24).iter().map(|e| e.line.title.clone()).collect::<Vec<_>>().join(" ");
    let one = |s: &Store, t: &str| day(s, 24).into_iter().find(|e| e.line.title == t).unwrap();
    assert_eq!(titles(&s), "여행 하나 둘 셋 헬스");
    let e = one(&s, "셋");
    assert!(s.put_at(&e, 0).unwrap());
    assert_eq!(titles(&s), "여행 셋 하나 둘 헬스");
    let e = one(&s, "셋");
    assert!(s.put_at(&e, 9).unwrap());
    assert!(!s.put_at(&e, 2).unwrap(), "it is there already");
    assert_eq!(titles(&s), "여행 하나 둘 셋 헬스");
    // Those have no place of their own
    for t in ["헬스", "여행"] { let e = one(&s, t); assert!(!s.put_at(&e, 0).unwrap()) }
    s.undo().unwrap();
    assert_eq!(titles(&s), "여행 셋 하나 둘 헬스");
}
