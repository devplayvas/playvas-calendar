use playvas_calendar_core::{date::Date, note};
use playvas_calendar_store::*;
use std::path::PathBuf;

struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Folder {
        let p = std::env::temp_dir().join(format!("playvas-calendar-store-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Folder(p)
    }
    fn file(&self) -> PathBuf { self.0.join("calendar.db") }
    fn open(&self) -> Store { Store::open(&self.file()).unwrap() }
}
impl Drop for Folder { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

fn d(day: u32) -> Date { Date::new(2026, 12, day).unwrap() }
fn lines(text: &str) -> Vec<note::Line> { on(d(1), text) }
fn on(day: Date, text: &str) -> Vec<note::Line> { text.lines().filter_map(|l| note::parse(l, day)).collect() }
fn write(s: &mut Store, day: Date, to: &[note::Line]) -> Result<bool> { let now = s.range(day, day)?; s.set_day(day, &now, to, &[], Scope::This) }
fn text(s: &Store, day: u32) -> String { s.range(d(day), d(day)).unwrap().iter().map(|e| note::format(&e.line, d(day))).collect::<Vec<_>>().join("\n") }

#[test]
fn entries_survive_a_restart() {
    let f = Folder::new("restart");
    let all = "15:30 은행 상담\n☐ 장보기\n☑ 00:00 '따옴표'; DROP TABLE entry\n🇰🇷 경기";
    {
        let mut s = f.open();
        assert!(write(&mut s, d(22), &lines(all)).unwrap());
        assert!(!write(&mut s, d(22), &lines(all)).unwrap(), "nothing changed");
        s.set_setting("theme", "1").unwrap();
        s.set_setting("theme", "2").unwrap();
    }
    let s = f.open();
    assert_eq!(text(&s, 22), all);
    assert_eq!((text(&s, 21), s.setting("theme").unwrap().as_deref(), s.setting("none").unwrap()), (String::new(), Some("2"), None));
}

#[test]
fn colours_stay_with_their_lines() {
    let f = Folder::new("colour");
    let mut s = f.open();
    write(&mut s, d(1), &lines("가\n나\n다")).unwrap();
    let second = s.range(d(1), d(1)).unwrap()[1].clone();
    let id = second.id.clone();
    s.set_color(&second, 0).unwrap();
    let find = |s: &Store| s.range(d(1), d(1)).unwrap().into_iter().find(|e| e.id == id).map(|e| (e.line.title, e.color));
    // moved, given a time, and finally renamed in place
    for (text, title) in [("나\n새 줄\n가\n다", "나"), ("10:00 나\n가", "나"), ("10:00 나 바꿈\n가", "나 바꿈")] {
        write(&mut s, d(1), &lines(text)).unwrap();
        assert_eq!(find(&s), Some((title.to_string(), 0)), "{text}");
    }
    write(&mut s, d(1), &lines("가")).unwrap();
    assert_eq!(find(&s), None);
}

#[test]
fn undo_and_redo() {
    let f = Folder::new("undo");
    let mut s = f.open();
    let mut states = vec![String::new()];
    for t in ["가", "가\n나", "나", "☐ 나\n다\n라", ""] {
        write(&mut s, d(5), &lines(t)).unwrap();
        states.push(text(&s, 5));
    }
    for want in states.iter().rev().skip(1) {
        assert_eq!(s.undo().unwrap(), Some(d(5)));
        assert_eq!(&text(&s, 5), want);
    }
    assert_eq!((s.undo().unwrap(), s.can_undo()), (None, false));
    for want in &states[1..] { s.redo().unwrap(); assert_eq!(&text(&s, 5), want) }
    assert!(!s.can_redo());
    s.undo().unwrap();
    let e = s.range(d(5), d(5)).unwrap()[0].clone();
    assert!(s.set_done(&e, true).unwrap() && !s.can_redo() && !s.set_done(&e, true).unwrap());
    let missing = { let mut m = e.clone(); m.id = "missing".into(); m };
    assert!(s.remove(&e, Scope::This).unwrap() && !s.remove(&e, Scope::This).unwrap() && !s.set_color(&missing, 1).unwrap());
    assert_eq!(text(&s, 5), "다\n라");
    s.undo().unwrap();
    assert_eq!(text(&s, 5), "☑ 나\n다\n라");
}

#[test]
fn backups_keep_seven_days() {
    let f = Folder::new("backup");
    let mut s = f.open();
    assert!(!s.backup(d(1), false).unwrap(), "nothing to copy yet");
    write(&mut s, d(1), &lines("가")).unwrap();
    let folder = f.0.join("backup");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("note.txt"), "mine").unwrap();
    std::fs::write(folder.join("calendar-20261201.part"), "cut off").unwrap();
    for day in 1..=10 { assert!(s.backup(d(day), false).unwrap() && !s.backup(d(day), false).unwrap()) }
    let mut names: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    assert_eq!(names.len(), 8);
    assert_eq!((names[0].as_str(), names[7].as_str()), ("calendar-20261204.db", "note.txt"));
    assert_eq!(text(&Store::open(&folder.join("calendar-20261210.db")).unwrap(), 1), "가");
}

#[test]
fn unreadable_files_are_left_alone() {
    let f = Folder::new("damaged");
    let junk = vec![7u8; 5000];
    std::fs::write(f.file(), &junk).unwrap();
    assert!(Store::open(&f.file()).is_err());
    assert_eq!(std::fs::read(f.file()).unwrap(), junk);
    std::fs::remove_file(f.file()).unwrap();
    let old = f.open();
    drop(old);
    rusqlite::Connection::open(f.file()).unwrap().pragma_update(None, "user_version", 99).unwrap();
    let before = std::fs::read(f.file()).unwrap();
    assert!(Store::open(&f.file()).is_err());
    assert_eq!(std::fs::read(f.file()).unwrap(), before);
}

#[test]
fn only_what_was_edited_is_written() {
    let f = Folder::new("merge");
    let mut s = f.open();
    write(&mut s, d(3), &lines("☐ 가\n☐ 나\n다\n라")).unwrap();
    let base = s.range(d(3), d(3)).unwrap();
    // Meanwhile: one is done, one is removed, one gets a colour
    s.set_done(&base[0], true).unwrap();
    s.remove(&base[2], Scope::This).unwrap();
    s.set_color(&base[1], 0).unwrap();
    s.set_day(d(3), &base, &lines("☐ 10:00 가\n☐ 나 바꿈\n다\n라\n마"), &[], Scope::This).unwrap();
    assert_eq!(text(&s, 3), "☑ 10:00 가\n☐ 나 바꿈\n라\n마");
    assert_eq!(s.range(d(3), d(3)).unwrap()[1].color, 0);
    // An entry from elsewhere is kept, one that was edited here comes back
    let base = s.range(d(3), d(3)).unwrap();
    write(&mut s, d(3), &lines("☐ 나 바꿈\n라\n마\n바")).unwrap();
    s.set_day(d(3), &base, &lines("☑ 10:00 가 바꿈\n☐ 나 바꿈\n라\n마"), &[], Scope::This).unwrap();
    assert_eq!(text(&s, 3), "☑ 10:00 가 바꿈\n☐ 나 바꿈\n라\n마\n바");
}

#[test]
fn a_new_line_is_a_new_entry() {
    let f = Folder::new("identity");
    let mut s = f.open();
    write(&mut s, d(4), &lines("치과\n장보기")).unwrap();
    let old = s.range(d(4), d(4)).unwrap();
    s.set_color(&old[0], 0).unwrap();
    write(&mut s, d(4), &lines("장보기\n회식")).unwrap();
    let now = s.range(d(4), d(4)).unwrap();
    assert_eq!((&now[0].id, now[1].color, now[1].id == old[0].id), (&old[1].id, COLOR, false));
}

#[test]
fn opening_and_closing_a_day_changes_nothing() {
    let f = Folder::new("untouched");
    let mut s = f.open();
    write(&mut s, d(6), &lines("☐ 가\n나\n다")).unwrap();
    let e = s.range(d(6), d(6)).unwrap()[1].clone();
    s.remove(&e, Scope::This).unwrap();
    s.set_done(&s.range(d(6), d(6)).unwrap()[0].clone(), true).unwrap();
    s.undo().unwrap();
    assert!(!write(&mut s, d(6), &lines("☐ 가\n다")).unwrap() && s.can_redo());
}

#[test]
fn backups_survive_a_wrong_clock() {
    let f = Folder::new("clock");
    let mut s = f.open();
    write(&mut s, d(1), &lines("가")).unwrap();
    for day in 20..=28 { s.backup(d(day), false).unwrap(); }
    for day in 1..=9 { s.backup(d(day), false).unwrap(); assert!(f.0.join(format!("backup/calendar-2026120{day}.db")).exists()) }
    let names: Vec<_> = std::fs::read_dir(f.0.join("backup")).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    assert!(names.len() == 7 && names.iter().all(|n| n.as_str() < "calendar-20261210.db"), "{names:?}");
}

#[test]
fn entries_move_to_another_day() {
    let f = Folder::new("move");
    let mut s = f.open();
    write(&mut s, d(1), &lines("12:00 점심\n☐ 우유\n07:00 운동")).unwrap();
    write(&mut s, d(2), &lines("09:00 회의\n메모\n18:00 저녁\n끝")).unwrap();
    let find = |s: &Store, day: u32, title: &str| s.range(d(day), d(day)).unwrap().into_iter().find(|e| e.line.title == title).unwrap();
    let (lunch, milk, run) = (find(&s, 1, "점심"), find(&s, 1, "우유"), find(&s, 1, "운동"));
    s.set_color(&lunch, 2).unwrap();
    let (one, two) = (text(&s, 1), text(&s, 2));
    let none = { let mut n = lunch.clone(); n.id = "none".into(); n };
    assert!(!s.move_by(&lunch, 0).unwrap() && !s.move_by(&none, 1).unwrap());

    // Between the times, at the start, at the end, and to an empty day
    assert!(s.move_by(&lunch, 1).unwrap() && s.move_by(&run, 1).unwrap() && s.move_by(&milk, 1).unwrap());
    assert_eq!((text(&s, 1).as_str(), text(&s, 2).as_str()), ("", "07:00 운동\n09:00 회의\n메모\n12:00 점심\n18:00 저녁\n끝\n☐ 우유"));
    let moved = s.range(d(2), d(2)).unwrap();
    assert!(moved.iter().any(|e| e.id == lunch.id && e.color == 2), "identity and colour stay");
    assert!(s.move_by(&find(&s, 2, "점심"), 3).unwrap());
    assert_eq!(text(&s, 5), "12:00 점심");

    // Undo shows the day the entry came back to, redo the day it went to
    assert_eq!(s.undo().unwrap(), Some(d(2)));
    for _ in 0..3 { assert_eq!(s.undo().unwrap(), Some(d(1))) }
    assert_eq!((text(&s, 1), text(&s, 2)), (one, two));
    assert_eq!(s.redo().unwrap(), Some(d(2)));
    s.remove(&milk, Scope::This).unwrap();
    assert!(!s.move_by(&milk, 7).unwrap(), "a removed entry stays where it is");
}

#[test]
fn one_entry_is_added_without_touching_the_others() {
    let f = Folder::new("add");
    let mut s = f.open();
    write(&mut s, d(24), &on(d(24), "09:00 회의\n장보기\n18:00 저녁\n매주 목 12:00 점심\n12/23~12/26 여행")).unwrap();
    let before = s.range(d(20), d(31)).unwrap();
    // The same title and time as another one is still an entry of its own
    for (text, color) in [("15:30 은행", Some(2)), ("메모", None), ("09:00 회의", None), ("12/24~12/25 출장", None)] { assert!(s.add(d(24), on(d(24), text).remove(0), color).unwrap()) }
    let after = s.range(d(20), d(31)).unwrap();
    for e in &before { assert_eq!(after.iter().filter(|a| a.key() == e.key() && a.line == e.line && a.color == e.color).count(), 1, "{e:?}") }
    assert_eq!(after.len(), before.len() + 4);
}
#[test]
fn an_added_entry_is_put_at_its_time_and_undone_at_once() {
    let f = Folder::new("add-order");
    let mut s = f.open();
    write(&mut s, d(24), &lines("09:00 회의\n장보기\n18:00 저녁")).unwrap();
    s.add(d(24), lines("15:30 은행").remove(0), Some(2)).unwrap();
    s.add(d(24), lines("메모").remove(0), None).unwrap();
    assert_eq!(text(&s, 24), "09:00 회의\n장보기\n15:30 은행\n18:00 저녁\n메모");
    assert_eq!(s.range(d(24), d(24)).unwrap().iter().map(|e| e.color).collect::<Vec<_>>(), [COLOR, COLOR, 2, COLOR, COLOR]);
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(text(&s, 24), "09:00 회의\n장보기\n18:00 저녁");
    // Also next to one over several days with a time of its own
    let long = Folder::new("add-long");
    let mut l = long.open();
    write(&mut l, d(24), &on(d(24), "12/24~12/26 18:00 여행\n09:00 회의\n장보기\n12:00 점심")).unwrap();
    l.add(d(24), lines("10:00 은행").remove(0), None).unwrap();
    let titles: Vec<String> = l.range(d(24), d(24)).unwrap().into_iter().filter(|e| e.line.span.is_none()).map(|e| e.line.title).collect();
    assert_eq!(titles, ["회의", "장보기", "은행", "점심"]);
    // A rule begins on the first day it gives
    let mut rule = on(d(24), "매주 월 07:00 수영").remove(0);
    rule.done = Some(false);
    s.add(d(24), rule, None).unwrap();
    assert_eq!((text(&s, 24), text(&s, 28)), ("09:00 회의\n장보기\n18:00 저녁".into(), "☐ 매주 월 07:00 수영".into()));
}
