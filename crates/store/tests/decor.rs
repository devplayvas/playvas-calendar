use playvas_calendar_core::{date::Date, more::{More, Sign}, note, style::*};
use playvas_calendar_store::*;
use std::path::PathBuf;

struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Folder {
        let p = std::env::temp_dir().join(format!("playvas-calendar-decor-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Folder(p)
    }
    fn file(&self) -> PathBuf { self.0.join("calendar.db") }
    fn open(&self) -> Store { Store::open(&self.file()).unwrap() }
}
impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

fn on(m: u32, k: u32) -> Date { Date::new(2026, m, k).unwrap() }
fn d(k: u32) -> Date { on(12, k) }
fn cake(color: u32) -> Decor { Decor { wash: Some(Wash { color, part: 60 }), sticker: "🎂".into() } }
/// The days of a year with something on them.
fn days(s: &Store, year: i32) -> Vec<(u32, u32)> {
    let mut all: Vec<_> = s.decors(Date::new(year, 1, 1).unwrap(), Date::new(year, 12, 31).unwrap()).unwrap().into_keys().map(|d| (d.month(), d.day())).collect();
    all.sort();
    all
}

#[test]
fn a_day_carries_a_colour_and_a_sticker() {
    let f = Folder::new("day");
    let mut s = f.open();
    assert_eq!(s.decor(d(24)).unwrap(), (Decor::default(), Every::Once));
    assert!(!s.set_decor(d(24), &Decor::default(), Every::Once, None).unwrap() && s.is_empty().unwrap());
    assert!(s.set_decor(d(24), &cake(1), Every::Once, None).unwrap() && !s.set_decor(d(24), &cake(1), Every::Once, None).unwrap());
    assert!(!s.is_empty().unwrap() && s.backup(d(24), true).unwrap());
    // Another choice takes its place
    s.set_decor(d(24), &cake(2), Every::Month, Some(Every::Once)).unwrap();
    assert_eq!((days(&s, 2026).len(), s.decor(on(3, 24)).unwrap()), (12, (cake(2), Every::Month)));
    s.set_decor(on(3, 24), &cake(2), Every::Year, Some(Every::Month)).unwrap();
    assert_eq!((days(&s, 2026), days(&s, 2030)), (vec![(3, 24)], vec![(3, 24)]));
    for n in [12, 1] { assert_eq!(s.undo().unwrap().map(|_| days(&s, 2026).len()), Some(n)) }
    assert_eq!(s.decor(d(24)).unwrap().0, cake(1));
    s.undo().unwrap();
    assert!(days(&s, 2026).is_empty() && !s.can_undo());
    for _ in 0..3 { s.redo().unwrap(); }
    assert_eq!(days(&s, 2026), [(3, 24)]);
    // Away, and still gone after a new start
    s.set_decor(on(3, 24), &Decor::default(), Every::Year, None).unwrap();
    drop(s);
    assert!(days(&f.open(), 2026).is_empty());
}

#[test]
fn the_closest_one_is_shown() {
    let f = Folder::new("closest");
    let mut s = f.open();
    s.set_decor(d(24), &cake(1), Every::Month, None).unwrap();
    // It is changed as a whole on a day that shows it, and another one for the day alone lies above it
    let mut t = f.open();
    t.set_decor(on(5, 24), &cake(2), Every::Month, None).unwrap();
    assert_eq!(s.decor(d(24)).unwrap().0, cake(2));
    s.set_decor(d(25), &cake(5), Every::Year, None).unwrap();
    s.set_decor(on(1, 25), &cake(3), Every::Month, None).unwrap();
    assert_eq!([d(25), on(6, 25)].map(|d| s.decor(d).unwrap().0), [cake(5), cake(3)]);
    // One for a day alone leaves the others as they are, also when it is taken away and chosen again
    s.set_decor(on(6, 25), &cake(7), Every::Once, None).unwrap();
    assert_eq!([on(6, 25), on(7, 25)].map(|d| s.decor(d).unwrap()), [(cake(7), Every::Once), (cake(3), Every::Month)]);
    s.set_decor(on(6, 25), &Decor::default(), Every::Once, Some(Every::Once)).unwrap();
    assert_eq!(s.decor(on(6, 25)).unwrap(), (cake(3), Every::Month));
    s.set_decor(on(6, 25), &cake(8), Every::Once, Some(Every::Once)).unwrap();
    assert_eq!([on(6, 25), on(7, 25)].map(|d| s.decor(d).unwrap().0), [cake(8), cake(3)]);
}

#[test]
fn the_last_day_stands_for_those_a_month_does_not_have() {
    let f = Folder::new("last");
    let mut s = f.open();
    s.set_decor(on(1, 31), &cake(1), Every::Month, None).unwrap();
    assert_eq!(days(&s, 2026), [(1, 31), (2, 28), (3, 31), (4, 30), (5, 31), (6, 30), (7, 31), (8, 31), (9, 30), (10, 31), (11, 30), (12, 31)]);
    // Changed from such a day it stays that of the 31st
    s.set_decor(on(2, 28), &cake(2), Every::Month, None).unwrap();
    assert_eq!((s.decor(on(3, 31)).unwrap().0, s.decor(on(3, 28)).unwrap().0), (cake(2), Decor::default()));
    s.set_decor(on(2, 28), &Decor::default(), Every::Month, None).unwrap();
    assert!(days(&s, 2026).is_empty());
    s.set_decor(Date::new(2028, 2, 29).unwrap(), &cake(3), Every::Year, None).unwrap();
    assert_eq!((days(&s, 2026), days(&s, 2028)), (vec![(2, 28)], vec![(2, 29)]));
}

#[test]
fn a_look_belongs_to_an_entry() {
    let f = Folder::new("look");
    let mut s = f.open();
    let look = Style::from_code("marker ink=b3221a back=ffe27a bold large");
    let more = More { style: look, sign: Some(Sign::Gift), ..More::default() };
    s.add_all(d(2), note::parse("매주 수 회의", d(2)).unwrap(), more, 4).unwrap();
    let at = |s: &Store, k: u32| s.range(d(k), d(k)).unwrap().remove(0);
    assert_eq!((at(&s, 2).more.style, at(&s, 30).more.style), (look, look));
    // One day alone
    let (e, other) = (at(&s, 9), Style::default().formed(Form::Full));
    s.revise(&e, d(9), &e.line, &More { style: other, ..e.more.clone() }, e.color, Scope::This).unwrap();
    assert_eq!([2, 9, 16].map(|k| at(&s, k).more.style), [look, other, look]);
    // All that look alike, from one of them
    s.style_all(&[at(&s, 16)], |e| e.more.style.formed(Form::Bar)).unwrap();
    assert_eq!([2, 9, 16].map(|k| at(&s, k).more.style.form), [Form::Bar, Form::Full, Form::Bar]);
    // A colour of the palette takes the place of the other one
    s.set_color(&at(&s, 2), 1).unwrap();
    assert!([2, 9, 16].iter().all(|k| at(&s, *k).more.style.back.is_none() && at(&s, *k).color == 1));
    s.undo().unwrap();
    assert_eq!(at(&s, 2).more.style.back, Some(YELLOW));
    // Several at once are one action
    for t in ["가", "나"] { s.add(d(3), note::parse(t, d(3)).unwrap(), None).unwrap(); }
    let both = s.range(d(3), d(3)).unwrap();
    s.style_all(&both, |_| look).unwrap();
    assert!(s.range(d(3), d(3)).unwrap().iter().all(|e| e.more.style == look));
    s.remove_all(&both).unwrap();
    assert!(s.range(d(3), d(3)).unwrap().is_empty());
    s.undo().unwrap(); s.undo().unwrap();
    assert!(s.range(d(3), d(3)).unwrap().iter().all(|e| e.more.style == Style::default()));
    // Something to do keeps it when it gets a day
    s.add_todo("장보기", None).unwrap();
    let t = s.todos(d(1)).unwrap().remove(0);
    s.style_todo(&t.id, look).unwrap();
    assert_eq!(s.todos(d(1)).unwrap()[0].style, look);
    s.plan(&t.id, d(5)).unwrap();
    assert_eq!(at(&s, 5).more.style, look);
}

/// Every row as text, without what was added.
fn rows(file: &std::path::Path) -> Vec<String> {
    let db = rusqlite::Connection::open(file).unwrap();
    let all = |sql: &str, n: usize| db.prepare(sql).unwrap().query_map([], |r| Ok((0..n).map(|i| format!("{:?}", r.get::<_, rusqlite::types::Value>(i).unwrap())).collect::<Vec<_>>().join("|"))).unwrap().map(Result::unwrap).collect::<Vec<_>>();
    [all("SELECT id, day, minute, title, done, color, sort, deleted, last, repeat, remind, series, origin, dday, until, place, link, memo, mark, off, changed FROM entry ORDER BY id", 21), all("SELECT id, title, done, color, sort, deleted, changed FROM todo ORDER BY id", 7), all("SELECT * FROM setting ORDER BY key", 2)].concat()
}
const FOURTH: &str = "DROP TABLE base; DROP TABLE seen; DROP TABLE device; DROP TABLE lost; DROP TABLE sync; DROP TABLE decor; DROP TABLE theme; ALTER TABLE entry DROP COLUMN style; ALTER TABLE todo DROP COLUMN style; PRAGMA user_version = 4";

#[test]
fn files_of_the_fourth_version_are_carried_over() {
    let f = Folder::new("fourth");
    {
        let mut s = f.open();
        for (k, t) in [(9, "매주 수 10:00 회의 30분 전 알림"), (10, "D-day 여행"), (11, "12/11~12/14 출장"), (12, "☑ 세탁")] { s.add(d(k), note::parse(t, d(k)).unwrap(), Some(2)).unwrap(); }
        let e = s.range(d(10), d(10)).unwrap().remove(0);
        s.revise(&e, d(10), &e.line, &More { place: "제주".into(), memo: "하나\n둘".into(), sign: Some(Sign::Plane), ..More::default() }, e.color, Scope::This).unwrap();
        s.add_todo("장보기", Some(3)).unwrap();
        s.set_setting("theme", "2").unwrap();
    }
    { rusqlite::Connection::open(f.file()).unwrap().execute_batch(FOURTH).unwrap(); }
    let before = rows(&f.file());
    let s = f.open();
    assert_eq!((rows(&f.file()), rows(&f.0.join("backup/calendar-v4.db"))), (before.clone(), before.clone()));
    assert!(s.range(d(1), d(31)).unwrap().iter().all(|e| e.more.style == Style::default()) && s.decors(d(1), d(31)).unwrap().is_empty());
    assert_eq!(rusqlite::Connection::open(f.file()).unwrap().query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0)).unwrap(), "ok");
    drop(s);

    // Stopped on the way: the file is as it was, and the next start carries it over
    let g = Folder::new("stopped");
    std::fs::copy(f.0.join("backup/calendar-v4.db"), g.file()).unwrap();
    { rusqlite::Connection::open(g.file()).unwrap().execute_batch("CREATE TABLE theme (x INTEGER)").unwrap(); }
    assert!(Store::open(&g.file()).is_err());
    {
        let db = rusqlite::Connection::open(g.file()).unwrap();
        assert_eq!(db.pragma_query_value(None, "user_version", |r| r.get::<_, i32>(0)).unwrap(), 4);
        assert_eq!(db.query_row("SELECT count(*) FROM pragma_table_info('entry') WHERE name = 'style'", [], |r| r.get::<_, i32>(0)).unwrap(), 0);
        db.execute_batch("DROP TABLE theme").unwrap();
    }
    assert_eq!(rows(&g.file()), before);
    drop(g.open());
    assert_eq!(rows(&g.file()), before);
}

#[test]
fn a_restore_brings_back_what_was_on_the_days() {
    let f = Folder::new("restore");
    let mut s = f.open();
    s.set_decor(d(24), &cake(1), Every::Once, None).unwrap();
    s.backup(d(1), false).unwrap();
    s.set_decor(d(24), &cake(2), Every::Once, None).unwrap();
    let copy = s.backups().remove(0);
    s.restore(&copy.file, d(2).number() as i64 * 1440, |_| true).unwrap();
    assert_eq!(s.decor(d(24)).unwrap().0, cake(1));
    // What was there before was kept, as it was not the same
    let before = s.backups().into_iter().find(|c| c.before.is_some()).unwrap();
    s.restore(&before.file, d(2).number() as i64 * 1440, |_| true).unwrap();
    assert_eq!(s.decor(d(24)).unwrap().0, cake(2));
}

#[test]
fn copies_of_the_version_before_are_compared_as_well() {
    let f = Folder::new("compared");
    let mut s = f.open();
    s.add(d(1), note::parse("처음", d(1)).unwrap(), None).unwrap();
    s.add_todo("이불", None).unwrap();
    s.backup(d(1), false).unwrap();
    let file = s.backups()[0].file.clone();
    rusqlite::Connection::open(&file).unwrap().execute_batch("ALTER TABLE entry DROP COLUMN style; ALTER TABLE todo DROP COLUMN style; DROP TABLE decor; DROP TABLE theme; DROP TABLE base; DROP TABLE seen; DROP TABLE device; DROP TABLE lost; DROP TABLE sync; PRAGMA user_version = 4").unwrap();
    // The entries of now are in that copy already
    for n in 0..3 { s.restore(&file, d(2).number() as i64 * 1440 + n, |_| true).unwrap(); }
    assert!(s.backups().iter().all(|b| b.before.is_none()));
    // Something new is copied once
    s.set_decor(d(1), &cake(1), Every::Once, None).unwrap();
    for n in 0..3 { s.restore(&file, d(2).number() as i64 * 1440 + n, |_| true).unwrap(); }
    assert_eq!(s.backups().iter().filter(|b| b.before.is_some()).count(), 1);
}
