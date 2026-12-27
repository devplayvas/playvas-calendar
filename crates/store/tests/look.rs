use playvas_calendar_core::{date::Date, note::{self, Line}, repeat::{On, Repeat}};
use playvas_calendar_store::*;
use std::path::PathBuf;

struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Folder {
        let p = std::env::temp_dir().join(format!("playvas-calendar-look-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Folder(p)
    }
    fn file(&self) -> PathBuf { self.0.join("calendar.db") }
    fn open(&self) -> Store { Store::open(&self.file()).unwrap() }
}
impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

/// Day of December 2026. The 2nd, 9th, 16th, 23rd and 30th are Wednesdays.
fn d(day: i32) -> Date { Date::new(2026, 12, 1).unwrap().add(day - 1) }
fn day(s: &Store, k: i32) -> Vec<Entry> { s.range(d(k), d(k)).unwrap() }
fn add(s: &mut Store, k: i32, text: &str) {
    let base = day(s, k);
    let lines: Vec<_> = base.iter().map(|e| e.line.clone()).chain(note::parse(text, d(k))).collect();
    assert!(s.set_day(d(k), &base, &lines, &[], Scope::This).unwrap());
}
fn ddays(s: &Store, today: i32) -> String { s.ddays(d(today)).unwrap().iter().map(|(e, n)| format!("{} {n}", e.line.title)).collect::<Vec<_>>().join(", ") }

#[test]
fn days_left_are_counted() {
    let f = Folder::new("ddays");
    let mut s = f.open();
    add(&mut s, 25, "D-day 성탄절");
    add(&mut s, 20, "D-day 12/20~12/24 여행");
    add(&mut s, 1, "☑ D-day 끝난 일");
    add(&mut s, 3, "D-day 이사");
    add(&mut s, 9, "그냥");
    assert_eq!(ddays(&s, 23), "여행 0, 성탄절 2, 이사 -20");
    assert_eq!(ddays(&s, 25), "성탄절 0, 여행 -5, 이사 -22");
    // From the menu, and back
    let e = day(&s, 9)[0].clone();
    assert!(s.set_dday(&e, true).unwrap() && !s.set_dday(&e, true).unwrap());
    assert_eq!(ddays(&s, 8), "그냥 1, 여행 12, 성탄절 17, 이사 -5");
    s.undo().unwrap();
    assert!(!ddays(&s, 8).contains("그냥"));
}

#[test]
fn the_next_day_of_a_repeating_entry_counts() {
    let f = Folder::new("next");
    let mut s = f.open();
    add(&mut s, 2, "☐ D-day 매주 수 수업");
    assert_eq!(ddays(&s, 3), "수업 6");
    assert_eq!(ddays(&s, 9), "수업 0");
    // Done, removed and moved days
    let on = |s: &Store, k| day(s, k)[0].clone();
    let e = on(&s, 9); s.set_done(&e, true).unwrap();
    assert_eq!(ddays(&s, 9), "수업 7");
    let e = on(&s, 16); s.remove(&e, Scope::This).unwrap();
    assert_eq!(ddays(&s, 9), "수업 14");
    let e = on(&s, 23); s.move_by(&e, -2).unwrap();
    assert_eq!(ddays(&s, 9), "수업 12");
    assert_eq!(ddays(&s, 22), "수업 8");
    let e = on(&s, 30); s.remove(&e, Scope::Later).unwrap();
    assert_eq!(ddays(&s, 22), "");
    // Every year, also when the next one is years away
    add(&mut s, 5, "D-day 10년마다 12/5 총회");
    assert_eq!(ddays(&s, 6), format!("수업 15, 총회 {}", Date::new(2036, 12, 5).unwrap().days_since(d(6))));
}

#[test]
fn a_single_day_can_be_left_out_of_the_countdown() {
    let f = Folder::new("one");
    let mut s = f.open();
    add(&mut s, 2, "D-day 매주 수 수업");
    let base = day(&s, 9);
    let line = note::Line { dday: false, ..base[0].line.clone() };
    assert_eq!(Scope::needed(&base, std::slice::from_ref(&line), &[]), Some(false));
    s.set_day(d(9), &base, std::slice::from_ref(&line), &[], Scope::This).unwrap();
    assert_eq!(ddays(&s, 9), "수업 7");
    s.undo().unwrap();
    s.set_day(d(9), &base, &[line], &[], Scope::All).unwrap();
    assert_eq!(ddays(&s, 9), "");
}

#[test]
fn searching_finds_entries_of_every_kind() {
    let f = Folder::new("search");
    let mut s = f.open();
    add(&mut s, 3, "매주 목 19:30 헬스");
    add(&mut s, 19, "헬스 등록 연장");
    add(&mut s, 20, "☐ D-day 헬스장 옮기기");
    add(&mut s, 21, "헬스 지움");
    let e = day(&s, 21)[0].clone(); s.remove(&e, Scope::This).unwrap();
    let e = day(&s, 10).into_iter().find(|e| e.line.title == "헬스").unwrap(); s.remove(&e, Scope::This).unwrap();
    let find = |text: &str, kind| s.search(text, kind, d(23)).unwrap().iter().map(|m| format!("{} {}", m.entry.date.days_since(d(0)), m.entry.line.title)).collect::<Vec<_>>().join(", ");
    assert_eq!(find("헬스", Kind::All), "24 헬스, 20 헬스장 옮기기, 19 헬스 등록 연장, 17 헬스, 3 헬스");
    assert_eq!(find("ㅎㅅ 연장", Kind::All), "19 헬스 등록 연장");
    assert_eq!((find("헬스", Kind::Todos), find("", Kind::Ddays), find("없음", Kind::All)), ("20 헬스장 옮기기".into(), "20 헬스장 옮기기".into(), String::new()));
    assert_eq!(find("헬스", Kind::Events), "24 헬스, 19 헬스 등록 연장, 17 헬스, 3 헬스");
    // Every match can be opened
    for m in s.search("헬스", Kind::All, d(23)).unwrap() { assert_eq!(s.find(&m.entry.key()).unwrap().as_ref(), Some(&m.entry)); }
}

#[test]
fn a_copy_can_be_restored_and_taken_back() {
    let f = Folder::new("restore");
    let mut s = f.open();
    s.color = 2;
    add(&mut s, 1, "처음");
    s.set_setting("duty", "old").unwrap();
    s.set_setting("theme", "1").unwrap();
    assert!(s.backup(d(1), false).unwrap());
    add(&mut s, 1, "나중");
    s.set_setting("duty", "new").unwrap();
    s.set_setting("theme", "2").unwrap();
    // The one of today can be made again, and none is made for a later day by looking
    assert!(!s.backup(d(1), false).unwrap());
    let files = s.backups();
    assert_eq!(files.iter().map(|b| (b.day, b.before)).collect::<Vec<_>>(), [(d(1), None)]);
    s.restore(&files[0].file, at(1, 754), |k| k != "duty").unwrap();
    let titles = |s: &Store| day(s, 1).iter().map(|e| e.line.title.clone()).collect::<Vec<_>>().join(" ");
    let set = |s: &Store, k: &str| s.setting(k).unwrap().unwrap();
    assert_eq!((titles(&s), set(&s, "duty"), set(&s, "theme"), s.color, s.can_undo()), ("처음".into(), "old".into(), "2".into(), 2, false));
    let last = s.backups();
    assert_eq!(last.iter().map(|b| (b.day, b.before)).collect::<Vec<_>>(), [(d(1), None), (d(1), Some((12, 34)))]);
    s.restore(&last[1].file, at(1, 755), |k| k != "duty").unwrap();
    assert_eq!((titles(&s), set(&s, "duty")), ("처음 나중".into(), "new".into()));
    drop(s);
    assert_eq!(titles(&f.open()), "처음 나중");
}

fn at(day: i32, minute: i64) -> i64 { d(day).number() as i64 * 1440 + minute }

#[test]
fn trying_copies_never_loses_what_was_there_at_first() {
    let f = Folder::new("tries");
    let mut s = f.open();
    for k in 1..=7 { add(&mut s, k, &format!("일정{k}")); assert!(s.backup(d(k), false).unwrap()); }
    add(&mut s, 7, "마지막");
    let titles = |s: &Store| (1..=7).flat_map(|k| day(s, k)).map(|e| e.line.title).collect::<Vec<_>>();
    let all = titles(&s);
    // One after the other, twice, and the copy of today is made again in between
    for round in 0..2 { for k in 0..7 {
        let file = s.backups()[k].file.clone();
        s.restore(&file, at(7, 600), |_| true).unwrap();
        s.backup(d(7), true).unwrap();
        assert!(s.backups().iter().filter(|c| c.before.is_some()).count() <= 5, "{round} {k}");
    } }
    let first = s.backups().into_iter().filter(|c| c.before.is_some()).last().unwrap();
    s.restore(&first.file, at(7, 601), |_| true).unwrap();
    assert_eq!(titles(&s), all);
    // Changes after a restore are kept too, the last five of them
    for n in 0..9 { add(&mut s, 7, &format!("더{n}")); let file = s.backups()[3].file.clone(); s.restore(&file, at(8, n), |_| true).unwrap(); }
    let before: Vec<_> = s.backups().into_iter().filter_map(|c| Some((c.day, c.before?))).collect();
    assert_eq!(before, (4..9).rev().map(|n| (d(8), (0, n))).collect::<Vec<_>>());
}

#[test]
fn settings_of_another_computer_stay_out() {
    let f = Folder::new("foreign");
    { let mut s = f.open(); add(&mut s, 1, "일정"); s.set_setting("weeks", "2").unwrap(); s.set_setting("duty_order", "x").unwrap(); s.backup(d(1), false).unwrap(); }
    let g = Folder::new("own");
    let mut s = g.open();
    s.restore(&f.0.join("backup/calendar-20261201.db"), at(1, 0), |k| !k.starts_with("duty_")).unwrap();
    assert_eq!((s.setting("weeks").unwrap(), s.setting("duty_order").unwrap(), s.lost()), (None, Some("x".into()), false));
}

#[test]
fn rare_and_ended_entries_are_found() {
    let f = Folder::new("rare");
    let mut s = f.open();
    let rare = |every, until| Line { title: "드문 일".into(), dday: true, repeat: Some(Repeat { every, until, ..Repeat::new(On::Year(3, 5)) }), ..Default::default() };
    assert!(s.set_day(Date::new(2010, 3, 5).unwrap(), &[], &[rare(20, None)], &[], Scope::This).unwrap());
    let days = s.ddays(d(1)).unwrap();
    assert_eq!(days.iter().map(|x| x.0.date).collect::<Vec<_>>(), [Date::new(2030, 3, 5).unwrap()]);
    assert!(s.set_day(Date::new(2005, 3, 5).unwrap(), &[], &[rare(1, Date::new(2007, 12, 31))], &[], Scope::This).unwrap());
    let years: Vec<_> = s.search("드문", Kind::All, d(1)).unwrap().iter().map(|m| m.entry.date.ymd().0).collect();
    assert_eq!(years, [2030, 2010, 2007, 2006, 2005]);
}

#[test]
fn a_broken_copy_changes_nothing() {
    let f = Folder::new("broken");
    let mut s = f.open();
    add(&mut s, 1, "처음");
    let bad = f.0.join("bad.db");
    for content in [&b""[..], b"not a file of SQLite, but long enough to look like one at first"] {
        std::fs::write(&bad, content).unwrap();
        assert!(s.restore(&bad, 0, |_| true).is_err());
    }
    let other = rusqlite::Connection::open(f.0.join("other.db")).unwrap();
    other.execute_batch("CREATE TABLE a (b); PRAGMA user_version = 3").unwrap();
    drop(other);
    assert!(s.restore(&f.0.join("other.db"), 0, |_| true).is_err());
    assert!(s.restore(&f.0.join("missing.db"), 0, |_| true).is_err());
    assert_eq!(day(&s, 1).len(), 1);
    add(&mut s, 1, "계속");
    assert!(s.backups().is_empty() && !f.0.join("calendar.restore").exists());
}

/// Takes away what versions 5 and 4 added.
const OLDER: &str = "DROP TABLE base; DROP TABLE seen; DROP TABLE device; DROP TABLE lost; DROP TABLE sync; DROP TABLE decor; DROP TABLE theme; ALTER TABLE entry DROP COLUMN style; DROP TABLE todo; ALTER TABLE entry DROP COLUMN until; ALTER TABLE entry DROP COLUMN place; ALTER TABLE entry DROP COLUMN link;
    ALTER TABLE entry DROP COLUMN memo; ALTER TABLE entry DROP COLUMN mark; ALTER TABLE entry DROP COLUMN off; PRAGMA user_version = 3";

#[test]
fn files_of_the_second_version_are_carried_over() {
    let f = Folder::new("version");
    { let mut s = f.open(); add(&mut s, 9, "매주 수 회의"); }
    let old = rusqlite::Connection::open(f.file()).unwrap();
    old.execute_batch(OLDER).unwrap();
    old.execute_batch("DROP INDEX entry_dday; ALTER TABLE entry DROP COLUMN dday; PRAGMA user_version = 2").unwrap();
    drop(old);
    let s = f.open();
    assert_eq!((day(&s, 16)[0].line.title.as_str(), day(&s, 16)[0].line.dday, ddays(&s, 9)), ("회의", false, String::new()));
    let copy = rusqlite::Connection::open(f.0.join("backup/calendar-v2.db")).unwrap();
    assert_eq!(copy.pragma_query_value(None, "user_version", |r| r.get::<_, i32>(0)).unwrap(), 2);
}

/// Every row as text, without the columns that were added later.
fn rows(file: &std::path::Path) -> Vec<String> {
    let db = rusqlite::Connection::open(file).unwrap();
    let mut q = db.prepare("SELECT id, day, minute, title, done, color, sort, deleted, last, repeat, remind, series, origin, dday, changed FROM entry ORDER BY id").unwrap();
    let all = q.query_map([], |r| Ok((0..15).map(|i| format!("{:?}", r.get::<_, rusqlite::types::Value>(i).unwrap())).collect::<Vec<_>>().join("|"))).unwrap();
    all.map(Result::unwrap).collect()
}
#[test]
fn files_of_the_third_version_are_carried_over() {
    let f = Folder::new("third");
    {
        let mut s = f.open();
        for (k, t) in [(9, "매주 수 10:00 회의 30분 전 알림"), (10, "D-day 여행"), (11, "12/11~12/14 출장"), (12, "☑ 세탁")] { add(&mut s, k, t) }
        s.set_done(&day(&s, 12)[1].clone(), false).unwrap();
        let e = day(&s, 16)[0].clone();
        s.move_by(&e, 1).unwrap();
        let e = day(&s, 23)[0].clone();
        s.remove(&e, Scope::This).unwrap();
        s.set_setting("theme", "2").unwrap();
    }
    { rusqlite::Connection::open(f.file()).unwrap().execute_batch(OLDER).unwrap(); }
    let before = rows(&f.file());
    let s = f.open();
    assert_eq!((rows(&f.file()), s.setting("theme").unwrap().as_deref()), (before.clone(), Some("2")));
    assert_eq!(rows(&f.0.join("backup/calendar-v3.db")), before);
    let e = &day(&s, 17)[0];
    assert_eq!((e.line.title.as_str(), &e.more), ("회의", &Default::default()));
    drop(s);

    // Stopped on the way: the file is as it was, and the next start carries it over
    let g = Folder::new("stopped");
    std::fs::copy(f.0.join("backup/calendar-v3.db"), g.file()).unwrap();
    { rusqlite::Connection::open(g.file()).unwrap().execute_batch("CREATE TABLE todo (x INTEGER)").unwrap(); }
    assert!(Store::open(&g.file()).is_err());
    {
        let db = rusqlite::Connection::open(g.file()).unwrap();
        assert_eq!(db.pragma_query_value(None, "user_version", |r| r.get::<_, i32>(0)).unwrap(), 3);
        assert_eq!(db.query_row("SELECT count(*) FROM pragma_table_info('entry') WHERE name = 'until'", [], |r| r.get::<_, i32>(0)).unwrap(), 0);
        db.execute_batch("DROP TABLE todo").unwrap();
    }
    assert_eq!(rows(&g.file()), before);
    let s = g.open();
    assert_eq!((rows(&g.file()), day(&s, 17).len()), (before, 1));
}

#[test]
fn themes_that_the_user_made_are_kept_changed_and_dropped() {
    let f = std::env::temp_dir().join(format!("playvas-calendar-own-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&f);
    let made = |id: &str, name: &str, value: &str| Made { id: id.into(), name: name.into(), value: value.into() };
    {
        let s = Store::open(&f).unwrap();
        let (a, b) = (s.fresh_id().unwrap(), s.fresh_id().unwrap());
        assert!(a != b && a.len() == 32);
        s.keep_theme(&made(&a, "하나", "base=plain")).unwrap();
        s.keep_theme(&made(&b, "둘", "base=two")).unwrap();
        // One that is changed keeps its place
        s.keep_theme(&made(&a, "첫째", "base=photo")).unwrap();
        assert_eq!(s.themes().unwrap(), [made(&a, "첫째", "base=photo"), made(&b, "둘", "base=two")]);
        s.drop_theme(&a).unwrap();
        assert_eq!(s.themes().unwrap(), [made(&b, "둘", "base=two")]);
    }
    let s = Store::open(&f).unwrap();
    assert_eq!(s.themes().unwrap().len(), 1);
    drop(s);
    let _ = std::fs::remove_file(&f);
}

#[test]
fn a_restore_leaves_the_themes_as_they_are() {
    let dir = std::env::temp_dir().join(format!("playvas-calendar-themes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("calendar.db");
    let mut s = Store::open(&f).unwrap();
    let made = |id: &str, name: &str| Made { id: id.into(), name: name.into(), value: "base=plain".into() };
    s.keep_theme(&made("a", "before")).unwrap();
    let copy = dir.join("copy.db");
    drop(s);
    std::fs::copy(&f, &copy).unwrap();
    s = Store::open(&f).unwrap();
    s.drop_theme("a").unwrap();
    s.keep_theme(&made("c", "third")).unwrap();
    s.keep_theme(&made("b", "after")).unwrap();
    s.restore(&copy, 1, |_| true).unwrap();
    assert_eq!(s.themes().unwrap(), [made("c", "third"), made("b", "after")]);
    drop(s);
    let _ = std::fs::remove_dir_all(&dir);
}
