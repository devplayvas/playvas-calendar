//! Several computers with one place between them.
use playvas_calendar_core::{date::Date, more::More, note::{self, Line}, style::*};
use playvas_calendar_store::{sync::*, *};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const HOUR: i64 = 3_600_000;
const START: i64 = 1_800_000_000_000;
fn d(day: i32) -> Date { Date::new(2026, 12, 1).unwrap().add(day - 1) }
fn line(s: &str) -> Line { note::parse(s, d(1)).unwrap() }

struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Dir {
        let p = std::env::temp_dir().join(format!("playvas-calendar-sync-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Dir(p)
    }
}
/// KEEP leaves the files of a failure behind.
impl Drop for Dir { fn drop(&mut self) { if std::thread::panicking() && std::env::var("KEEP").is_ok() { return } let _ = std::fs::remove_dir_all(&self.0); } }

/// A place that can fail in every way a real one does.
#[derive(Default)]
struct Cloud { files: RefCell<BTreeMap<String, Vec<u8>>>, x: RefCell<u64>, /// One in so many goes wrong. 0 = none.
    bad: RefCell<u64> }
impl Cloud {
    fn pick(&self, n: u64) -> u64 { let mut x = self.x.borrow_mut(); *x ^= *x << 13; *x ^= *x >> 7; *x ^= *x << 17; *x % n }
    fn fails(&self) -> bool { let n = *self.bad.borrow(); n > 0 && self.pick(n) == 0 }
}
impl Place for Cloud {
    fn list(&self) -> Reach<Vec<String>> {
        if self.fails() { return Err(Fail::Away("list".into())) }
        Ok(self.files.borrow().keys().filter(|_| !self.fails()).cloned().collect())
    }
    fn get(&self, name: &str) -> Reach<Option<Vec<u8>>> {
        if self.fails() { return Err(Fail::Away("get".into())) }
        let mut data = self.files.borrow().get(name).cloned();
        // Only a part of it has come
        if self.fails() && let Some(d) = &mut data { let n = self.pick(d.len() as u64) as usize; d.truncate(n) }
        Ok(data)
    }
    fn put(&self, name: &str, data: &[u8]) -> Reach<()> {
        if self.fails() { return Err(Fail::Away("put".into())) }
        assert!(self.files.borrow_mut().insert(name.into(), data.into()).is_none(), "{name} was replaced");
        // It was written, but nobody hears of it
        if self.fails() { return Err(Fail::Away("answer".into())) }
        Ok(())
    }
    fn remove(&self, name: &str) -> Reach<()> { if self.fails() { return Err(Fail::Away("remove".into())) } self.files.borrow_mut().remove(name); Ok(()) }
}

/// Sets the clock of a computer.
fn at(s: &mut Store, now: i64) { s.ahead = now - SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64 }
fn sync_at(s: &mut Store, place: &dyn Place, now: i64, name: &str) -> Reach<Step> {
    at(s, now);
    let found = fetch(place, &s.known().unwrap())?;
    let step = s.merge(found, name).unwrap();
    send(place, &step)?;
    s.sent(&step).unwrap();
    Ok(step)
}
fn open(path: &str, machine: &str) -> Store { let mut s = Store::open(path.as_ref()).unwrap(); s.join(machine, "place").unwrap(); s }
fn computer(machine: &str) -> Store { open(":memory:", machine) }
fn titles(s: &Store) -> String { s.range(d(-30), d(400)).unwrap().iter().map(|e| format!("{} {}", e.date.days_since(d(0)), e.line.title)).collect::<Vec<_>>().join(", ") }
fn only(s: &Store) -> Entry { let mut all = s.range(d(-30), d(400)).unwrap(); assert_eq!(all.len(), 1, "{all:?}"); all.remove(0) }
/// All that the user sees.
fn seen(s: &Store) -> String {
    let all = s.range(d(-40), d(160)).unwrap();
    let mut decors: Vec<_> = s.decors(d(-40), d(160)).unwrap().into_iter().collect();
    decors.sort_by_key(|x| x.0);
    let mut themes = s.themes().unwrap();
    themes.sort_by(|a, b| a.id.cmp(&b.id));
    let settings: Vec<_> = ["memo", "duty_order", "duty_colors"].map(|k| s.setting(k).unwrap().unwrap_or_default()).into();
    format!("{all:#?}\n{:#?}\n{decors:?}\n{themes:?}\n{settings:?}", s.todos(d(-1000)).unwrap())
}
/// Four times around, so that everyone has heard everything.
fn settle(all: &mut [Store], place: &dyn Place, now: i64) { for r in 0..4 { for (n, s) in all.iter_mut().enumerate() { sync_at(s, place, now + r * 1000 + n as i64, "PC").unwrap(); } } }

#[test]
fn both_changes_of_one_entry_stay() {
    let (cloud, mut a, mut b) = (Cloud::default(), computer("a"), computer("b"));
    a.add(d(3), line("10:00 회의"), None).unwrap();
    assert!(!sync_at(&mut a, &cloud, START, "집").unwrap().changed);
    assert!(sync_at(&mut b, &cloud, START, "회사").unwrap().changed);
    assert_eq!(only(&b), only(&a));
    // The title here, the colour and the day there
    let e = only(&a);
    a.revise(&e, e.date, &Line { title: "주간 회의".into(), ..e.line.clone() }, &e.more, e.color, Scope::This).unwrap();
    b.set_color(&e, 1).unwrap();
    b.move_by(&e, 2).unwrap();
    let mut all = [a, b];
    settle(&mut all, &cloud, START + HOUR);
    let [a, b] = &all;
    let e = only(a);
    assert_eq!((e.line.title.as_str(), e.color, e.date, e.line.time), ("주간 회의", 1, d(5), Some((10, 0))));
    assert_eq!(seen(a), seen(b));
    let names: Vec<_> = a.devices().unwrap().into_iter().map(|x| (x.name, x.here)).collect();
    assert_eq!(names, [("PC".to_string(), true), ("PC".into(), false)]);
    // Nothing new, nothing written
    let mut all = all;
    let before = cloud.files.borrow().clone();
    for s in &mut all { let step = sync_at(s, &cloud, START + 2 * HOUR, "PC").unwrap(); assert!(step.is_empty() && !step.changed) }
    assert_eq!(*cloud.files.borrow(), before);
}

#[test]
fn the_later_one_of_two_stays_and_the_other_is_kept() {
    let (cloud, dir) = (Cloud::default(), Dir::new("later"));
    let path = dir.0.join("calendar.db");
    let (mut a, mut b) = (open(path.to_str().unwrap(), "a"), computer("b"));
    a.add(d(3), line("가"), None).unwrap();
    let both = |a: &mut Store, b: &mut Store, t| for s in [a, b] { sync_at(s, &cloud, t, "PC").unwrap(); };
    both(&mut a, &mut b, START);
    let e = only(&a);
    let rename = |s: &mut Store, t: &str| { s.revise(&e, e.date, &Line { title: t.into(), ..e.line.clone() }, &e.more, e.color, Scope::This).unwrap(); };
    // The first one is switched off right after it, and comes back when the other one was used
    at(&mut a, START + HOUR);
    rename(&mut a, "먼저");
    at(&mut b, START + 2 * HOUR);
    rename(&mut b, "나중");
    both(&mut b, &mut a, START + 3 * HOUR);
    both(&mut a, &mut b, START + 4 * HOUR);
    assert_eq!((titles(&a), titles(&b)), ("3 나중".into(), "3 나중".into()));
    drop(a);
    let lost: String = rusqlite::Connection::open(&path).unwrap().query_row("SELECT value FROM lost", [], |r| r.get(0)).unwrap();
    assert_eq!(lost, "\"먼저\"");
}

#[test]
fn removed_and_changed() {
    for (later, left) in [("change", "3 고침"), ("remove", "")] {
        let (cloud, mut a, mut b) = (Cloud::default(), computer("a"), computer("b"));
        a.add(d(3), line("가"), None).unwrap();
        for s in [&mut a, &mut b] { sync_at(s, &cloud, START, "PC").unwrap(); }
        let e = only(&a);
        at(&mut a, START + if later == "remove" { 2 } else { 1 } * HOUR);
        at(&mut b, START + if later == "remove" { 1 } else { 2 } * HOUR);
        a.remove(&e, Scope::This).unwrap();
        b.revise(&e, e.date, &Line { title: "고침".into(), ..e.line.clone() }, &e.more, e.color, Scope::This).unwrap();
        for n in 5..8 { for s in [&mut a, &mut b] { sync_at(s, &cloud, START + n * HOUR, "PC").unwrap(); } }
        assert_eq!((titles(&a), titles(&b)), (left.into(), left.into()), "{later}");
    }
}

#[test]
fn what_was_brought_back_is_not_cleared_with_the_trash() {
    let (cloud, mut a, mut b) = (Cloud::default(), computer("a"), computer("b"));
    a.add_all(d(3), line("10:00 가"), More { place: "곳".into(), memo: "글".into(), ..More::default() }, 2).unwrap();
    for s in [&mut a, &mut b] { sync_at(s, &cloud, START, "PC").unwrap(); }
    let e = only(&a);
    a.remove(&e, Scope::This).unwrap();
    for s in [&mut a, &mut b] { sync_at(s, &cloud, START + HOUR, "PC").unwrap(); }
    let t = b.trash().unwrap().remove(0);
    assert!(b.bring_back(&t).unwrap());
    sync_at(&mut b, &cloud, START + 2 * HOUR, "PC").unwrap();
    // Much later here, and without having heard of it
    a.clear_trash(true).unwrap();
    let mut all = [a, b];
    settle(&mut all, &cloud, START + 9 * HOUR);
    for s in &all { let now = only(s); assert_eq!((now.line, now.more), (e.line.clone(), e.more.clone())) }
    // Cleared everywhere it is no longer listed
    let [a, _] = &mut all;
    a.remove(&only(a), Scope::This).unwrap();
    a.clear_trash(true).unwrap();
    settle(&mut all, &cloud, START + 10 * HOUR);
    for s in &all { assert!(s.trash().unwrap().is_empty() && s.range(d(1), d(9)).unwrap().is_empty()) }
}

#[test]
fn one_day_changed_on_both_computers_is_one_day() {
    let (cloud, mut a, mut b) = (Cloud::default(), computer("a"), computer("b"));
    a.add(d(2), line("☐ 매주 수 기타"), None).unwrap();
    for s in [&mut a, &mut b] { sync_at(s, &cloud, START, "PC").unwrap(); }
    let nine = |s: &Store| s.range(d(9), d(9)).unwrap().remove(0);
    let e = nine(&a);
    a.set_done(&e, true).unwrap();
    b.revise(&e, d(9), &Line { title: "합주".into(), ..e.line.clone() }, &e.more, e.color, Scope::This).unwrap();
    let mut all = [a, b];
    settle(&mut all, &cloud, START + HOUR);
    for s in &all {
        assert_eq!(s.range(d(9), d(9)).unwrap().len(), 1);
        assert_eq!((nine(s).line.title.as_str(), nine(s).line.done, s.range(d(2), d(2)).unwrap().len()), ("합주", Some(true), 1));
    }
    assert_eq!(seen(&all[0]), seen(&all[1]));
}

#[test]
fn an_empty_place_never_removes_anything() {
    let (cloud, mut a, mut b) = (Cloud::default(), computer("a"), computer("b"));
    a.add(d(3), line("가"), None).unwrap();
    b.add(d(4), line("나"), None).unwrap();
    let mut all = [a, b];
    settle(&mut all, &cloud, START);
    let was = seen(&all[0]);
    cloud.files.borrow_mut().clear();
    settle(&mut all, &cloud, START + HOUR);
    for s in &all { assert_eq!(seen(s), was) }
    // Only one of the files is lost
    all[0].add(d(5), line("다"), None).unwrap();
    sync_at(&mut all[0], &cloud, START + HOUR, "PC").unwrap();
    cloud.files.borrow_mut().retain(|n, _| !n.ends_with(".log"));
    settle(&mut all, &cloud, START + HOUR);
    assert_eq!(titles(&all[1]), "3 가, 4 나, 5 다");
    let was = seen(&all[0]);
    // A third one gets everything from what was written again
    let mut c = computer("c");
    sync_at(&mut c, &cloud, START + 2 * HOUR, "PC").unwrap();
    assert_eq!(seen(&c), was);
    // Another place
    let other = Cloud::default();
    for s in &mut all { s.join(if seen(s).is_empty() { "" } else { "moved" }, "other").unwrap(); }
    settle(&mut all, &other, START + 3 * HOUR);
    for s in &all { assert_eq!(seen(s), was) }
}

/// A clock that is wrong does not matter for what was seen before it was changed.
#[test]
fn a_slow_clock_does_not_lose_changes() {
    let (cloud, mut a, mut b) = (Cloud::default(), computer("a"), computer("b"));
    a.add(d(3), line("가"), None).unwrap();
    for s in [&mut a, &mut b] { sync_at(s, &cloud, START, "PC").unwrap(); }
    a.set_color(&only(&a), 1).unwrap();
    sync_at(&mut a, &cloud, START + 1000 * HOUR, "PC").unwrap();
    sync_at(&mut b, &cloud, START - 1000 * HOUR, "PC").unwrap();
    b.set_color(&only(&b), 2).unwrap();
    sync_at(&mut b, &cloud, START - 999 * HOUR, "PC").unwrap();
    sync_at(&mut a, &cloud, START + 1001 * HOUR, "PC").unwrap();
    assert_eq!((only(&a).color, only(&b).color), (2, 2));
}

#[test]
fn cleared_text_stays_away() {
    let (cloud, dir) = (Cloud::default(), Dir::new("cleared"));
    let path = dir.0.join("calendar.db");
    let (mut a, mut b) = (open(path.to_str().unwrap(), "a"), computer("b"));
    a.add(d(3), line("비밀"), None).unwrap();
    for s in [&mut a, &mut b] { sync_at(s, &cloud, START, "PC").unwrap(); }
    a.remove(&only(&a), Scope::This).unwrap();
    a.clear_trash(true).unwrap();
    sync_at(&mut a, &cloud, START + HOUR, "PC").unwrap();
    // The other one writes everything again, with the text
    cloud.files.borrow_mut().retain(|n, _| n.ends_with(".log"));
    sync_at(&mut b, &cloud, START - HOUR, "PC").unwrap();
    assert!(cloud.files.borrow().values().any(|f| String::from_utf8_lossy(f).contains("비밀")));
    sync_at(&mut a, &cloud, START + 2 * HOUR, "PC").unwrap();
    drop(a);
    let db = rusqlite::Connection::open(&path).unwrap();
    let left: i32 = db.query_row("SELECT (SELECT count(*) FROM entry WHERE title <> '') + (SELECT count(*) FROM base WHERE data LIKE '%비밀%')", [], |r| r.get(0)).unwrap();
    assert_eq!(left, 0);
}

#[test]
fn thousands_of_entries_take_no_time() {
    let (cloud, dir) = (Cloud::default(), Dir::new("many"));
    let (mut a, mut b) = (open(dir.0.join("a.db").to_str().unwrap(), "a"), open(dir.0.join("b.db").to_str().unwrap(), "b"));
    for n in 0..5000 { a.add(d(n / 5), line(&format!("10:00 일정 번호 {n}")), None).unwrap(); }
    let time = |what: &str, s: &mut Store, hour| { let t = std::time::Instant::now(); let step = sync_at(s, &cloud, START + hour * HOUR, "PC").unwrap(); println!("{what}: {:?}, {} bytes", t.elapsed(), cloud.files.borrow().values().map(Vec::len).sum::<usize>()); step };
    time("first", &mut a, 0);
    time("taken over", &mut b, 1);
    time("nothing new", &mut b, 2);
    b.add(d(1), line("하나"), None).unwrap();
    time("one more", &mut b, 3);
    time("one taken over", &mut a, 4);
    assert_eq!(a.range(d(-30), d(1200)).unwrap().len(), 5001);
}

#[test]
fn two_notes_become_one() {
    let (cloud, a, b) = (Cloud::default(), computer("a"), computer("b"));
    a.set_setting("memo", "장보기").unwrap();
    b.set_setting("memo", "전화").unwrap();
    b.set_setting("duty_order", "x").unwrap();
    let mut all = [a, b];
    settle(&mut all, &cloud, START);
    for s in &all {
        let memo = s.setting("memo").unwrap().unwrap();
        assert!(memo.contains("장보기") && memo.contains("전화") && memo.lines().count() == 2, "{memo}");
        assert_eq!(s.setting("duty_order").unwrap().unwrap(), "x");
    }
    assert_eq!(seen(&all[0]), seen(&all[1]));
    // From then on the later one
    all[1].set_setting("memo", "전화만").unwrap();
    settle(&mut all, &cloud, START + HOUR);
    for s in &all { assert_eq!(s.setting("memo").unwrap().unwrap(), "전화만") }
}

#[test]
fn an_action_is_not_taken_back_over_a_change_from_elsewhere() {
    let (cloud, mut a, mut b) = (Cloud::default(), computer("a"), computer("b"));
    a.add(d(3), line("가"), None).unwrap();
    for s in [&mut a, &mut b] { sync_at(s, &cloud, START, "PC").unwrap(); }
    b.add(d(5), line("나"), None).unwrap();
    for s in [&mut b, &mut a] { sync_at(s, &cloud, START + HOUR, "PC").unwrap(); }
    assert!(a.can_undo(), "another entry does not matter");
    let e = b.range(d(3), d(3)).unwrap().remove(0);
    b.set_color(&e, 1).unwrap();
    for s in [&mut b, &mut a] { sync_at(s, &cloud, START + 2 * HOUR, "PC").unwrap(); }
    assert!(!a.can_undo());
}

#[test]
fn what_a_newer_version_wrote_is_passed_on() {
    let (cloud, mut a) = (Cloud::default(), computer("a"));
    let text = |rows: &str| format!("PLAYVAS-CALENDAR 1\n{{\"device\":\"00000000000000ff\",\"name\":\"새 PC\",\"at\":5,\"rows\":[{rows}]}}").into_bytes();
    let by = "\"00000000000000ff\"";
    cloud.files.borrow_mut().insert("00000000000000ff/00000001-0000abcd.all".into(), text(&format!("[\"entry\",\"e1\",[[70000,{by},{{\"when\":[20790,null,null],\"title\":\"가\",\"state\":0,\"smell\":\"rose\",\"color\":\"#fff\"}}]]],
        [\"entry\",\"e2\",[[70000,{by},{{\"when\":[20790,null,\"EVERY=eclipse\"],\"title\":\"나\",\"state\":0}}]]],
        [\"entry\",\"e3\",[[70000,{by},{{\"when\":[99999999999,null,null],\"title\":\"다\",\"state\":0}}]]],
        [\"decor\",\"9:9\",[[70000,{by},{{\"sticker\":\"x\"}}]]], [\"habit\",\"h\",[[70000,{by},{{\"x\":1}}]]]")));
    cloud.files.borrow_mut().insert("00000000000000fe/00000001-0000abcd.all".into(), b"PLAYVAS-CALENDAR 2 sealed\n...".into());
    cloud.files.borrow_mut().insert("00000000000000fd/00000001-0000abcd.log".into(), b"PLAYVAS-CALENDAR 1\n{\"dev".into());
    cloud.files.borrow_mut().insert("../../x/00000001-0000abcd.log".into(), b"".into());
    let step = sync_at(&mut a, &cloud, START, "PC").unwrap();
    assert_eq!((step.unread, step.newer), (2, true));
    // What can be shown is
    let e = only(&a);
    assert_eq!((e.line.title.as_str(), e.color), ("가", 4));
    // It is still there after a change here, for others to read
    a.revise(&e, e.date, &Line { title: "가가".into(), ..e.line.clone() }, &e.more, e.color, Scope::This).unwrap();
    let step = sync_at(&mut a, &cloud, START + HOUR, "PC").unwrap();
    assert!(!step.changed);
    let files = cloud.files.borrow();
    let ours: Vec<_> = files.iter().filter(|f| !f.0.starts_with("0000") && !f.0.starts_with("..")).collect();
    assert_eq!(ours.len(), 2);
    let all = |n: usize| String::from_utf8(ours[n].1.clone()).unwrap();
    for word in ["rose", "#fff", "eclipse", "habit", "9:9", "99999999999"] { assert!(all(0).contains(word), "{word}") }
    for word in ["rose", "#fff", "가가"] { assert!(all(1).contains(word), "{word}") }
}

#[test]
fn a_folder_is_a_place() {
    assert_eq!(Folder::meant("/share/Playvas Calendar".into()), PathBuf::from("/share"));
    assert_eq!(Folder::meant("/share/Calendar".into()), PathBuf::from("/share/Calendar"));
    let dir = Dir::new("folder");
    let chosen = dir.0.join("OneDrive");
    let place = Folder::new(&chosen);
    assert!(matches!(place.list(), Err(Fail::Away(_))), "a folder that is not there is not an empty one");
    std::fs::create_dir(&chosen).unwrap();
    assert_eq!(place.list(), Ok(vec![]));
    let (mut a, mut b) = (computer("a"), computer("b"));
    a.add(d(3), line("가"), None).unwrap();
    // Many small changes are put together
    for n in 0..70 {
        let e = only(&a);
        a.set_color(&e, (n % 6) as u8).unwrap();
        sync_at(&mut a, &place, START + n * HOUR, "집").unwrap();
        assert!(place.list().unwrap().len() <= 65);
    }
    std::fs::write(place.0.join("desktop.ini"), "x").unwrap();
    assert!(place.list().unwrap().len() < 10);
    sync_at(&mut b, &place, START + 80 * HOUR, "회사").unwrap();
    assert_eq!(seen(&a), seen(&b));
    assert!(place.put("0123456789abcdef/../x.log", b"").is_err() && place.get("../calendar.db").is_err());
    let name = place.list().unwrap().remove(0);
    assert!(place.put(&name, b"").is_err(), "nothing is replaced");
}

#[test]
fn pictures_of_themes_go_along() {
    let (dir, a_dir, b_dir) = (Dir::new("pictures"), Dir::new("pictures-a"), Dir::new("pictures-b"));
    let place = Folder::new(&dir.0);
    let (mut a, mut b) = (computer("a"), computer("b"));
    let name = format!("{}.jpg", a.fresh_id().unwrap());
    let jpg = [&[0xff, 0xd8][..], &[7; 5000], &[0xff, 0xd9]].concat();
    std::fs::write(a_dir.0.join(&name), &jpg).unwrap();
    let used = [name.clone()];
    let step = sync_at(&mut a, &place, START, "A").unwrap();
    assert!(!exchange(&place, &step, &used, &a_dir.0).unwrap());
    // Only a part of it has come
    let shared = dir.0.join("Playvas Calendar").join("photos").join(&name);
    std::fs::write(&shared, &jpg[..900]).unwrap();
    let step = sync_at(&mut b, &place, START + 1, "B").unwrap();
    assert!(!exchange(&place, &step, &used, &b_dir.0).unwrap() && !b_dir.0.join(&name).exists());
    std::fs::write(&shared, &jpg).unwrap();
    assert!(exchange(&place, &step, &used, &b_dir.0).unwrap());
    assert_eq!(std::fs::read(b_dir.0.join(&name)).unwrap(), jpg);
    // Names that lead elsewhere are never followed
    let bad = ["../../calendar.db".to_string(), "..\\x.jpg".into(), "a.jpg".into(), name.clone()];
    std::fs::write(dir.0.join("calendar.db"), &jpg).unwrap();
    std::fs::write(shared.with_file_name("a.jpg"), &jpg).unwrap();
    assert!(!exchange(&place, &step, &bad, &b_dir.0).unwrap());
    assert_eq!(std::fs::read_dir(&b_dir.0).unwrap().count(), 1);
    // Nobody has the theme any more
    assert!(shared.exists());
    let step = sync_at(&mut a, &place, START + 2, "A").unwrap();
    exchange(&place, &step, &[], &a_dir.0).unwrap();
    assert!(shared.exists(), "the theme may still come");
    let step = sync_at(&mut a, &place, START + 24 * 4 * HOUR, "A").unwrap();
    exchange(&place, &step, &used, &a_dir.0).unwrap();
    assert!(shared.exists(), "it is used");
    exchange(&place, &step, &[], &a_dir.0).unwrap();
    assert!(!shared.exists());
}

#[test]
fn a_restore_is_a_change_and_an_old_copy_is_not() {
    let (cloud, dir) = (Cloud::default(), Dir::new("restore"));
    let path = dir.0.join("calendar.db");
    let (mut a, mut b) = (open(path.to_str().unwrap(), "a"), computer("b"));
    a.add(d(3), line("가"), None).unwrap();
    for s in [&mut a, &mut b] { sync_at(s, &cloud, START, "PC").unwrap(); }
    a.backup(d(3), true).unwrap();
    let backup = a.backups().remove(0).file;
    let old = dir.0.join("old.db");
    std::fs::copy(&backup, &old).unwrap();
    let e = only(&a);
    a.set_color(&e, 1).unwrap();
    a.add(d(4), line("나"), None).unwrap();
    a.add_todo("다", None).unwrap();
    a.set_decor(d(5), &Decor { wash: None, sticker: "🎂".into() }, Every::Once, None).unwrap();
    for s in [&mut a, &mut b] { sync_at(s, &cloud, START + HOUR, "PC").unwrap(); }
    let was = seen(&b);
    assert_eq!(seen(&a), was);
    // A file from before takes the place of the one of now, without anyone wanting to go back
    drop(a);
    std::fs::copy(&old, &path).unwrap();
    let mut a = open(path.to_str().unwrap(), "a");
    for s in [&mut a, &mut b] { sync_at(s, &cloud, START + 2 * HOUR, "PC").unwrap(); }
    assert_eq!((seen(&a), seen(&b)), (was.clone(), was));
    // The user goes back
    a.restore(&backup, 0, |k| k != "memo").unwrap();
    for s in [&mut a, &mut b] { sync_at(s, &cloud, START + 3 * HOUR, "PC").unwrap(); }
    assert_eq!((titles(&b).as_str(), only(&b).color), ("3 가", 4));
    assert!(b.todos(d(1)).unwrap().is_empty() && b.decors(d(1), d(9)).unwrap().is_empty());
    assert_eq!(seen(&a), seen(&b));
    // A copy on another computer is another one
    let copy = dir.0.join("copy.db");
    drop(a);
    std::fs::copy(&path, &copy).unwrap();
    let (mut a, mut c) = (open(path.to_str().unwrap(), "a"), open(copy.to_str().unwrap(), "c"));
    a.add(d(6), line("라"), None).unwrap();
    c.add(d(7), line("마"), None).unwrap();
    let mut all = [a, b, c];
    settle(&mut all, &cloud, START + 4 * HOUR);
    for s in &all { assert_eq!(titles(s), "3 가, 6 라, 7 마") }
    let devices: HashSet<_> = cloud.files.borrow().keys().map(|k| k[..16].to_string()).collect();
    assert_eq!(devices.len(), 3);
}

/// One thing that a user does.
fn act(s: &mut Store, pick: &mut dyn FnMut(u64) -> usize, step: usize) {
    let rules = ["매일", "매주 월수", "격주 금", "매월 15일", "평일마다", "3일마다 1/20까지", "매주 토일 공휴일 제외", "매월 셋째 수"];
    let k = pick(45) as i32 + 1;
    let here = s.range(d(k), d(k)).unwrap();
    let scope = [Scope::This, Scope::Later, Scope::All][pick(3)];
    let what = pick(20);
    if what < 3 || (here.is_empty() && what < 12) {
        let text = format!("{}{} {}일정{step}", ["", "☐ ", "☑ "][pick(3)], ["", rules[pick(8)], "12/20~12/24"][pick(3)], ["", "10:00 "][pick(2)]);
        if let Some(l) = note::parse(&text, d(k)) { s.add(d(k), l, None).unwrap(); }
        return;
    }
    let todos = s.todos(d(1)).unwrap();
    if what < 12 {
        let e = here[pick(here.len() as u64)].clone();
        let days = pick(9) as i32 - 4;
        match what {
            3 => { s.set_done(&e, e.line.done != Some(true)).unwrap(); }
            4 => { s.remove(&e, scope).unwrap(); }
            5 => { s.move_by(&e, days).unwrap(); }
            6 => { s.set_color(&e, pick(7) as u8).unwrap(); }
            7 | 8 => {
                let mut l = Line { title: format!("바꿈{step}"), ..e.line.clone() };
                if pick(3) == 0 { l.time = Some((pick(24) as u8, 0)) }
                if pick(4) == 0 { l.repeat = note::parse(&format!("{} 가", rules[pick(8)]), d(k)).unwrap().repeat }
                let more = More { place: format!("곳{step}"), ..e.more.clone() };
                s.revise(&e, e.date, &l, &more, e.color, scope).unwrap();
            }
            9 => { s.set_span(&e, e.date, e.date.add(days.abs())).unwrap(); }
            10 => { s.put_at(&e, pick(3)).unwrap(); }
            _ => { s.style_all(std::slice::from_ref(&e), |e| e.more.style.backed(Some(step as u32))).unwrap(); }
        }
        return;
    }
    match what {
        12 => { let decor = Decor { wash: [None, Some(Wash { color: COLORS[pick(24)], part: 60 })][pick(2)], sticker: ["", "🎂"][pick(2)].into() }; s.set_decor(d(k), &decor, Every::ALL[pick(3)], None).unwrap(); }
        13 => { s.add_todo(&format!("할 일{step}"), None).unwrap(); }
        14 if !todos.is_empty() => { let t = &todos[pick(todos.len() as u64)]; match pick(4) { 0 => s.rename_todo(&t.id, &format!("고침{step}")), 1 => s.check_todo(&t.id, Some(d(k))), 2 => s.remove_todo(&t.id), _ => s.plan(&t.id, d(k)) }.unwrap(); }
        15 => { let trash = s.trash().unwrap(); if !trash.is_empty() { s.bring_back(&trash[pick(trash.len() as u64)]).unwrap(); } }
        16 => { if pick(6) == 0 { s.clear_trash(true).unwrap() } else { s.undo().unwrap(); } }
        17 => { s.undo().unwrap(); if pick(2) == 0 { s.redo().unwrap(); } }
        18 => { s.set_setting(["memo", "duty_order"][pick(2)], &format!("글{step}")).unwrap() }
        _ => { let all = s.themes().unwrap(); if all.is_empty() || pick(2) == 0 { let id = s.fresh_id().unwrap(); s.keep_theme(&Made { id, name: format!("테마{step}"), value: "x".into() }).unwrap() } else { s.drop_theme(&all[pick(all.len() as u64)].id).unwrap() } }
    }
}

/// Three computers whose clocks differ by days, a place that fails, and programs that stop at any time. In the end all show the same.
#[test]
fn in_the_end_all_show_the_same() {
    let seeds: u64 = std::env::var("SEEDS").ok().and_then(|n| n.parse().ok()).unwrap_or(24);
    // Other ones, so that several runs can share the work
    let from: u64 = std::env::var("FROM").ok().and_then(|n| n.parse().ok()).unwrap_or(1);
    let seeds = from + seeds - 1;
    for first in (from..=seeds).step_by(8) { std::thread::scope(|t| for seed in first..=seeds.min(first + 7) { t.spawn(move || {
        let dir = Dir::new(&format!("random{seed}"));
        let mut x = seed * 7919;
        let mut pick = |n: u64| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x % n) as usize };
        let cloud = Cloud { x: RefCell::new(seed * 104_729), ..Cloud::default() };
        // With files a program can stop and begin again. The others are in memory, which is much faster
        let files = seed % 4 == 0 || std::env::var("FILES").is_ok();
        let restores = seed % 8 == 0 || std::env::var("RESTORE").is_ok();
        let path = |n: usize| if files { { let f = dir.0.join(n.to_string()); std::fs::create_dir_all(&f).unwrap(); f.join("calendar.db") }.to_str().unwrap().to_string() } else { ":memory:".into() };
        let mut all: Vec<Store> = (0..3).map(|n| open(&path(n), &format!("pc{n}"))).collect();
        let skew = [0, (pick(200) as i64 - 100) * HOUR, (pick(200) as i64 - 100) * HOUR];
        for step in 0..if files { 150 } else { 500 } {
            let (n, now) = (pick(3), START + step as i64 * 60_000);
            *cloud.bad.borrow_mut() = [0, 5, 20][pick(3)];
            at(&mut all[n], now + skew[n]);
            for _ in 0..pick(4) { act(&mut all[n], &mut pick, step) }
            if pick(3) > 0 {
                if let Ok(found) = fetch(&cloud, &all[n].known().unwrap()) {
                    let made = all[n].merge(found, "PC").unwrap();
                    // Something is done while it is written
                    if pick(4) == 0 { act(&mut all[n], &mut pick, step) }
                    let ok = send(&cloud, &made).is_ok();
                    if ok && pick(10) > 0 { all[n].sent(&made).unwrap() }
                }
            }
            // It is known when something was changed, also while the place cannot be reached
            if pick(3) == 0 { all[n].note().unwrap() }
            if files && pick(15) == 0 { all[n] = open(&path((n + 1) % 3 + 3), "none"); all[n] = open(&path(n), &format!("pc{n}")) }
            if files && restores && pick(25) == 0 {
                let copies = all[n].backups();
                if copies.is_empty() || pick(2) == 0 { all[n].backup(d(1 + (step / 20) as i32), true).unwrap(); } else { all[n].restore(&copies[pick(copies.len() as u64)].file, step as i64, |k| k != "memo" && !k.starts_with("duty_")).unwrap() }
            }
            for s in &all { for e in s.range(d(-20), d(80)).unwrap() { assert!(!e.line.title.is_empty(), "seed {seed}, step {step}: {e:?}") } }
        }
        *cloud.bad.borrow_mut() = 0;
        settle(&mut all, &cloud, START + 10_000 * HOUR);
        let want = seen(&all[0]);
        for (n, s) in all.iter().enumerate() { if seen(s) != want {
            let (one, two) = (want.lines().map(String::from).collect::<Vec<_>>(), seen(s).lines().map(String::from).collect::<Vec<_>>());
            // What is around the first difference
            if let Some(k) = (0..one.len().max(two.len())).find(|k| one.get(*k) != two.get(*k)) { for all in [&one, &two] { println!("seed {seed}, {n}:\n{}", all[k.saturating_sub(12).min(all.len())..(k + 30).min(all.len())].join("\n")) } }
            panic!("seed {seed}: computer {n} shows something else")
        } }
        // And then it is quiet
        let mut rounds = 0;
        while { let mut some = false; for s in &mut all { some |= !sync_at(s, &cloud, START + 10_001 * HOUR, "PC").unwrap().is_empty(); } some } { rounds += 1; assert!(rounds < 6, "seed {seed}: no end") }
        if rounds > 0 { println!("rounds {rounds}") }
        for (n, s) in all.iter_mut().enumerate() { let step = sync_at(s, &cloud, START + 10_001 * HOUR, "PC").unwrap(); assert!(step.is_empty() && !step.changed, "seed {seed}: computer {n} still has something, {step:?}") }
        // One that comes new gets the same. It may find the look of an entry that all others have cleared and that is back again,
        // so they hear of it once more
        all.push(open(&path(9), "new"));
        settle(&mut all, &cloud, START + 10_002 * HOUR);
        let want = seen(&all[3]);
        for (n, s) in all.iter_mut().enumerate() {
            assert!(seen(s) == want, "seed {seed}: computer {n} and the new one differ");
            assert!(sync_at(s, &cloud, START + 10_003 * HOUR, "PC").unwrap().is_empty(), "seed {seed}: computer {n} has something for the new one");
        }
        assert!(want.lines().count() > 50, "something is left to compare");
    }); }); }
}

fn both(a: &mut Store, b: &mut Store, place: &dyn Place, t: i64) { for s in [a, b] { sync_at(s, place, t, "PC").unwrap(); } }
fn on(s: &Store, day: i32) -> Entry { let mut all = s.range(d(day), d(day)).unwrap(); assert_eq!(all.len(), 1, "{all:?}"); all.remove(0) }
fn title(l: &Line, t: &str) -> Line { Line { title: t.into(), ..l.clone() } }
fn memo(s: &Store) -> String { s.setting("memo").unwrap().unwrap_or_default() }

#[test]
fn a_new_computer_does_not_bring_an_old_note_back() {
    let (cloud, mut a, mut b) = (Cloud::default(), computer("a"), computer("b"));
    a.set_setting("memo", "처음").unwrap();
    both(&mut a, &mut b, &cloud, START);
    b.set_setting("memo", "최신").unwrap();
    both(&mut b, &mut a, &cloud, START + HOUR);
    // It reads the first files of both and the later one, and has no note of its own
    let mut c = computer("c");
    sync_at(&mut c, &cloud, START + 2 * HOUR, "PC").unwrap();
    assert_eq!(memo(&c), "최신");
    let mut all = [a, b, c];
    settle(&mut all, &cloud, START + 3 * HOUR);
    for s in &all { assert_eq!(memo(s), "최신") }
    // An emptied one stays empty, and one that comes with its own adds only that
    all[0].set_setting("memo", "").unwrap();
    settle(&mut all, &cloud, START + 4 * HOUR);
    let own = computer("d");
    own.set_setting("memo", "내 것").unwrap();
    let [a, b, c] = all;
    let mut all = [a, b, c, own];
    settle(&mut all, &cloud, START + 5 * HOUR);
    for s in &all { assert_eq!(memo(s), "내 것") }
}

#[test]
fn three_first_notes_all_stay() {
    for order in [[0, 1, 2], [2, 0, 1], [1, 2, 0]] {
        let cloud = Cloud::default();
        let mut all = [computer("a"), computer("b"), computer("c")];
        for (s, t) in all.iter().zip(["하나", "둘", "셋"]) { s.set_setting("memo", t).unwrap() }
        for r in 0..3 { for n in order { sync_at(&mut all[n], &cloud, START + r * HOUR, "PC").unwrap(); } }
        for s in &all { assert_eq!((memo(s).lines().collect::<HashSet<_>>(), memo(s)), (HashSet::from(["하나", "둘", "셋"]), memo(&all[0]))) }
    }
}

#[test]
fn days_of_a_repeating_entry() {
    let start = || {
        let (cloud, mut a, mut b) = (Cloud::default(), computer("a"), computer("b"));
        a.add(d(2), line("☐ 매주 수 기타"), None).unwrap();
        both(&mut a, &mut b, &cloud, START);
        (cloud, a, b)
    };
    // Changed there while all were removed here: gone everywhere, also on the computer that changed it
    let (cloud, mut a, mut b) = start();
    at(&mut b, START + HOUR);
    b.set_done(&on(&b, 9), true).unwrap();
    at(&mut a, START + 2 * HOUR);
    a.remove(&on(&a, 9), Scope::All).unwrap();
    let mut all = [a, b];
    settle(&mut all, &cloud, START + 3 * HOUR);
    for s in &all { assert_eq!(titles(s), "") }
    // Removed here with a day of its own, but changed later there: both the entry and that day are there again
    let (cloud, mut a, mut b) = start();
    let e = on(&a, 9);
    a.revise(&e, d(9), &title(&e.line, "합주"), &e.more, e.color, Scope::This).unwrap();
    both(&mut a, &mut b, &cloud, START + HOUR);
    both(&mut a, &mut b, &cloud, START + HOUR);
    at(&mut a, START + 2 * HOUR);
    a.remove(&on(&a, 16), Scope::All).unwrap();
    at(&mut b, START + 3 * HOUR);
    let e = on(&b, 16);
    b.revise(&e, d(16), &title(&e.line, "피아노"), &e.more, e.color, Scope::All).unwrap();
    let mut all = [a, b];
    settle(&mut all, &cloud, START + 4 * HOUR);
    for s in &all { assert_eq!(on(s, 16).line.title, "피아노"); on(s, 9); }
    assert_eq!(seen(&all[0]), seen(&all[1]));
    // An action on the whole is not taken back over a day that came from elsewhere
    let (cloud, mut a, mut b) = start();
    a.set_color(&on(&a, 2), 1).unwrap();
    assert!(a.can_undo());
    b.set_done(&on(&b, 9), true).unwrap();
    both(&mut b, &mut a, &cloud, START + HOUR);
    let had = a.can_undo();
    a.undo().unwrap();
    both(&mut a, &mut b, &cloud, START + 2 * HOUR);
    both(&mut a, &mut b, &cloud, START + 2 * HOUR);
    assert_eq!((on(&a, 9).line.done, seen(&a)), (Some(true), seen(&b)), "{had}");
}

#[test]
fn a_cleared_text_stays_where_it_is_still_used() {
    // The first one changes the title, removes the entry and clears the trash. The other one, later, still uses it
    for third in [false, true] {
        let (cloud, mut a, mut b, mut c) = (Cloud::default(), computer("a"), computer("b"), computer("c"));
        a.add_all(d(3), line("가"), More { place: "곳".into(), ..More::default() }, 2).unwrap();
        for s in [&mut a, &mut b, &mut c] { sync_at(s, &cloud, START, "PC").unwrap(); }
        at(&mut a, START + HOUR);
        let e = only(&a);
        a.revise(&e, e.date, &title(&e.line, "나"), &e.more, e.color, Scope::This).unwrap();
        a.remove(&only(&a), Scope::This).unwrap();
        a.clear_trash(true).unwrap();
        at(&mut b, START + 2 * HOUR);
        b.move_by(&only(&b), 1).unwrap();
        // Whoever hears of the removal first forgets the text as well
        if third { both(&mut a, &mut c, &cloud, START + 3 * HOUR) }
        let mut all = [a, b, c];
        settle(&mut all, &cloud, START + 4 * HOUR);
        for s in &all { let e = only(s); assert_eq!((e.line.title.as_str(), e.more.place.as_str(), e.date), ("가", "곳", d(4)), "{third}") }
    }
}

#[test]
fn an_emptied_text_and_a_usual_value_are_the_same_everywhere() {
    let (cloud, mut a, mut b) = (Cloud::default(), computer("a"), computer("b"));
    a.add_all(d(3), line("10:00 가"), More { place: "곳".into(), memo: "글".into(), ..More::default() }, 2).unwrap();
    both(&mut a, &mut b, &cloud, START);
    let e = only(&a);
    a.revise(&e, e.date, &Line { time: None, ..e.line.clone() }, &More::default(), 4, Scope::This).unwrap();
    // Old files come again to one that has forgotten what it read
    let mut c = computer("c");
    both(&mut a, &mut c, &cloud, START + HOUR);
    c.join("c", "elsewhere").unwrap();
    c.join("c", "place").unwrap();
    let mut all = [a, b, c];
    settle(&mut all, &cloud, START + 2 * HOUR);
    for s in &all { let e = only(s); assert_eq!((e.line.time, e.more, e.color), (None, More::default(), 4)) }
}

#[test]
fn a_computer_that_was_set_back_is_heard() {
    let (cloud, dir) = (Cloud::default(), Dir::new("back"));
    let (path, old) = (dir.0.join("calendar.db"), dir.0.join("old.db"));
    let (mut a, mut b) = (open(path.to_str().unwrap(), "a"), computer("b"));
    a.add(d(3), line("가"), None).unwrap();
    both(&mut a, &mut b, &cloud, START);
    drop(a);
    std::fs::copy(&path, &old).unwrap();
    let mut a = open(path.to_str().unwrap(), "a");
    a.add(d(4), line("나"), None).unwrap();
    // The other one has read the next file before this one is set back, and the files in the place as well
    let before = cloud.files.borrow().clone();
    both(&mut a, &mut b, &cloud, START + HOUR);
    drop(a);
    std::fs::copy(&old, &path).unwrap();
    *cloud.files.borrow_mut() = before;
    let mut a = open(path.to_str().unwrap(), "a");
    a.add(d(5), line("다"), None).unwrap();
    let mut all = [a, b];
    settle(&mut all, &cloud, START + 2 * HOUR);
    assert_eq!(titles(&all[1]), "3 가, 4 나, 5 다");
    // What only the other one has comes back when it writes everything again, at the latest after some days
    settle(&mut all, &cloud, START + 24 * 9 * HOUR);
    all[1].add(d(6), line("라"), None).unwrap();
    settle(&mut all, &cloud, START + 24 * 9 * HOUR);
    for s in &all { assert_eq!(titles(s), "3 가, 4 나, 5 다, 6 라") }
}

#[test]
fn a_fast_clock_does_not_clear_the_trash_of_others() {
    let (cloud, mut a, mut b) = (Cloud::default(), computer("a"), computer("b"));
    a.add(d(3), line("가"), None).unwrap();
    both(&mut a, &mut b, &cloud, START);
    at(&mut a, START + HOUR);
    a.remove(&only(&a), Scope::This).unwrap();
    both(&mut a, &mut b, &cloud, START + HOUR);
    at(&mut b, START + 24 * 100 * HOUR);
    b.clear_trash(false).unwrap();
    assert!(b.trash().unwrap().is_empty());
    sync_at(&mut b, &cloud, START + 24 * 100 * HOUR, "PC").unwrap();
    sync_at(&mut a, &cloud, START + 2 * HOUR, "PC").unwrap();
    let t = a.trash().unwrap().remove(0);
    a.bring_back(&t).unwrap();
    let mut all = [a, b];
    settle(&mut all, &cloud, START + 24 * 101 * HOUR);
    for s in &all { assert_eq!(titles(s), "3 가") }
}

/// A place where one file cannot be read.
struct Locked<'a>(&'a Cloud, String);
impl Place for Locked<'_> {
    fn list(&self) -> Reach<Vec<String>> { self.0.list() }
    fn get(&self, name: &str) -> Reach<Option<Vec<u8>>> { if name == self.1 { Ok(None) } else { self.0.get(name) } }
    fn put(&self, name: &str, data: &[u8]) -> Reach<()> { self.0.put(name, data) }
    fn remove(&self, _: &str) -> Reach<()> { Err(Fail::Away("remove".into())) }
}

#[test]
fn damaged_and_locked_files() {
    let (cloud, mut a, mut b, mut c) = (Cloud::default(), computer("a"), computer("b"), computer("c"));
    b.add(d(4), line("나"), None).unwrap();
    sync_at(&mut b, &cloud, START, "PC").unwrap();
    let other = cloud.files.borrow().keys().next().unwrap().clone();
    a.add(d(3), line("가"), None).unwrap();
    sync_at(&mut a, &cloud, START, "PC").unwrap();
    let first = cloud.files.borrow().keys().find(|k| **k != other).unwrap().clone();
    // The others are still read
    let place = Locked(&cloud, first.clone());
    let step = sync_at(&mut c, &place, START, "PC").unwrap();
    assert_eq!((titles(&c).as_str(), step.unread), ("4 나", 1));
    // Damaged for good: what it had comes with the next file that has everything
    cloud.files.borrow_mut().insert(first, vec![]);
    let step = sync_at(&mut c, &cloud, START + HOUR, "PC").unwrap();
    assert_eq!(step.unread, 1);
    a.add(d(5), line("다"), None).unwrap();
    sync_at(&mut a, &cloud, START + 24 * 8 * HOUR, "PC").unwrap();
    assert_eq!(sync_at(&mut c, &cloud, START + 24 * 8 * HOUR, "PC").unwrap().unread, 0);
    assert_eq!(titles(&c), "3 가, 4 나, 5 다");
    // Nothing can be removed. Still not everything is written every time
    for n in 0..200 { a.set_color(&on(&a, 5), (n % 5) as u8).unwrap(); sync_at(&mut a, &place, START + (24 * 8 + n) * HOUR, "PC").unwrap(); }
    let whole = cloud.files.borrow().keys().filter(|k| k.ends_with(".all")).count();
    assert!(whole < 12, "{whole}");
}

#[test]
fn values_from_nowhere_do_no_harm() {
    let (cloud, mut a) = (Cloud::default(), computer("a"));
    let text = |rows: &str| format!("PLAYVAS-CALENDAR 1\n{{\"device\":\"00000000000000ff\",\"name\":\"새 PC\",\"at\":5,\"rows\":[{rows}]}}").into_bytes();
    let by = "\"00000000000000ff\"";
    // A mark and a look of a newer version, a setting that is not known here, a time far from now, and the last number that there is
    cloud.files.borrow_mut().insert("00000000000000ff/00000001-0000abcd.all".into(), text(&format!("[\"entry\",\"e1\",[[70000,{by},{{\"when\":[20790,null,null],\"title\":\"가\",\"state\":0,\"mark\":77,\"style\":\"glow bold\"}}]]],
        [\"setting\",\"moon\",[[70000,{by},{{\"value\":\"x\"}}]]]")));
    let far = 1i64 << 61;
    cloud.files.borrow_mut().insert("00000000000000ff/00000002-0000abcd.log".into(), text(&format!("[\"entry\",\"e2\",[[{far},{by},{{\"when\":[20791,null,null],\"title\":\"나\",\"state\":0}}]]]")));
    cloud.files.borrow_mut().insert("00000000000000ff/99999999-0000abcd.log".into(), text(""));
    sync_at(&mut a, &cloud, START, "PC").unwrap();
    assert!(!sync_at(&mut a, &cloud, START + 1, "PC").unwrap().changed, "an unknown setting is not a change");
    let e = a.range(d(-30), d(400)).unwrap().into_iter().find(|e| e.line.title == "가").unwrap();
    a.revise(&e, e.date, &title(&e.line, "가가"), &e.more, e.color, Scope::This).unwrap();
    sync_at(&mut a, &cloud, START + HOUR, "PC").unwrap();
    let last = cloud.files.borrow().iter().filter(|f| !f.0.starts_with("0000")).map(|f| String::from_utf8(f.1.clone()).unwrap()).next_back().unwrap();
    for word in ["77", "glow bold", "가가"] { assert!(last.contains(word), "{word}: {last}") }
    let mut b = computer("b");
    both(&mut b, &mut a, &cloud, START + 2 * HOUR);
    let e = a.range(d(-30), d(400)).unwrap().into_iter().find(|e| e.line.title == "가가").unwrap();
    b.set_color(&e, 1).unwrap();
    both(&mut b, &mut a, &cloud, START + 3 * HOUR);
    assert_eq!(seen(&a), seen(&b));
}

/// Two computers with one entry that both know.
fn pair(text: &str) -> (Cloud, Store, Store) {
    let (cloud, mut a, mut b) = (Cloud::default(), computer("a"), computer("b"));
    a.add(d(2), line(text), None).unwrap();
    both(&mut a, &mut b, &cloud, START);
    (cloud, a, b)
}
/// Brings both together until nothing is left. They have to show the same then.
fn agreed(cloud: &Cloud, a: Store, b: Store, t: i64) -> Store {
    let mut all = [a, b];
    settle(&mut all, cloud, t);
    let [a, b] = all;
    assert_eq!(seen(&a), seen(&b));
    a
}

#[test]
fn what_was_written_later_stays_also_when_it_arrives_first() {
    // The first one was written without a connection, hours before the other one, and comes along long after it
    for order in [false, true] {
        let (cloud, mut a, mut b) = (Cloud::default(), computer("a"), computer("b"));
        a.set_setting("memo", "처음").unwrap();
        both(&mut a, &mut b, &cloud, START);
        at(&mut a, START + HOUR);
        a.set_setting("memo", "한 시").unwrap();
        a.note().unwrap();
        at(&mut b, START + 20 * HOUR);
        b.set_setting("memo", "스무 시").unwrap();
        b.note().unwrap();
        if order { std::mem::swap(&mut a, &mut b) }
        assert_eq!(memo(&agreed(&cloud, a, b, START + 30 * HOUR)), "스무 시");
    }
}

#[test]
fn a_day_of_an_entry_that_was_brought_back_has_its_title() {
    let (cloud, mut a, mut b) = pair("☐ 매주 수 기타");
    at(&mut a, START + HOUR);
    a.set_done(&on(&a, 9), true).unwrap();
    both(&mut a, &mut b, &cloud, START + HOUR);
    at(&mut a, START + 2 * HOUR);
    a.remove(&on(&a, 16), Scope::All).unwrap();
    both(&mut a, &mut b, &cloud, START + 2 * HOUR);
    // The trash is cleared here, and brought back there without knowing of it
    at(&mut a, START + 3 * HOUR);
    a.clear_trash(true).unwrap();
    at(&mut b, START + 4 * HOUR);
    let t = b.trash().unwrap().remove(0);
    b.bring_back(&t).unwrap();
    let a = agreed(&cloud, a, b, START + 5 * HOUR);
    for day in [2, 9, 16] { assert_eq!(on(&a, day).line.title, "기타", "{day}") }
    assert_eq!(on(&a, 9).line.done, Some(true));
}

#[test]
fn undo_leaves_what_was_done_elsewhere() {
    // A day was checked off here and renamed there. Taking the check back leaves the name
    let (cloud, mut a, mut b) = pair("☐ 매주 수 기타");
    at(&mut a, START + HOUR);
    a.set_done(&on(&a, 9), true).unwrap();
    both(&mut a, &mut b, &cloud, START + HOUR);
    at(&mut b, START + 2 * HOUR);
    let e = on(&b, 9);
    b.revise(&e, d(9), &title(&e.line, "합주"), &e.more, e.color, Scope::This).unwrap();
    at(&mut a, START + 3 * HOUR);
    a.undo().unwrap();
    let a = agreed(&cloud, a, b, START + 4 * HOUR);
    assert_eq!((on(&a, 9).line.title.as_str(), on(&a, 9).line.done, on(&a, 16).line.title.as_str()), ("합주", Some(false), "기타"));
    // The whole was removed there. Taking back the change of one day does not bring that day back alone
    let (cloud, mut a, mut b) = pair("☐ 매주 수 기타");
    at(&mut a, START + HOUR);
    a.set_done(&on(&a, 9), true).unwrap();
    a.remove(&on(&a, 9), Scope::This).unwrap();
    both(&mut a, &mut b, &cloud, START + HOUR);
    at(&mut b, START + 2 * HOUR);
    b.remove(&on(&b, 16), Scope::All).unwrap();
    both(&mut b, &mut a, &cloud, START + 2 * HOUR);
    at(&mut a, START + 3 * HOUR);
    a.undo().unwrap();
    assert_eq!(titles(&agreed(&cloud, a, b, START + 4 * HOUR)), "");
}

#[test]
fn a_sticker_and_a_wash_of_two_computers_are_both_there() {
    let (cloud, mut a, mut b) = (Cloud::default(), computer("a"), computer("b"));
    let wash = Wash { color: COLORS[3], part: 60 };
    at(&mut a, START);
    a.set_decor(d(5), &Decor { wash: None, sticker: "🎂".into() }, Every::Once, None).unwrap();
    at(&mut b, START + HOUR);
    b.set_decor(d(5), &Decor { wash: Some(wash), sticker: String::new() }, Every::Once, None).unwrap();
    let a = agreed(&cloud, a, b, START + 2 * HOUR);
    assert_eq!(a.decors(d(5), d(5)).unwrap()[&d(5)].0, Decor { wash: Some(wash), sticker: "🎂".into() });
}

#[test]
fn a_repeating_entry_is_changed_on_both() {
    // Done here, and it repeats there from now on: not all days are done
    let (cloud, mut a, mut b) = pair("☐ 약");
    at(&mut a, START + HOUR);
    a.set_done(&only(&a), true).unwrap();
    at(&mut b, START + 2 * HOUR);
    let e = only(&b);
    b.revise(&e, e.date, &Line { repeat: line("매일 약").repeat, ..e.line.clone() }, &e.more, e.color, Scope::This).unwrap();
    let a = agreed(&cloud, a, b, START + 3 * HOUR);
    assert_ne!(on(&a, 5).line.done, Some(true));
    // All get another title and colour here, while one day is done there: that day has them as well, in any order
    for order in [false, true] {
        let (cloud, mut a, mut b) = pair("☐ 매주 수 기타");
        at(&mut a, START + HOUR);
        let e = on(&a, 2);
        a.revise(&e, e.date, &title(&e.line, "합주"), &e.more, e.color, Scope::All).unwrap();
        a.set_color(&on(&a, 2), 5).unwrap();
        at(&mut b, START + if order { 2 } else { 0 } * HOUR);
        b.set_done(&on(&b, 9), true).unwrap();
        let a = agreed(&cloud, a, b, START + 3 * HOUR);
        assert_eq!((on(&a, 9).line.title.as_str(), on(&a, 9).color, on(&a, 9).line.done), ("합주", 5, Some(true)), "{order}");
    }
    // A day is done there, and from an earlier one on they are removed here
    let (cloud, mut a, mut b) = pair("☐ 매주 수 기타");
    at(&mut b, START + HOUR);
    b.set_done(&on(&b, 16), true).unwrap();
    at(&mut a, START + 2 * HOUR);
    a.remove(&on(&a, 9), Scope::Later).unwrap();
    assert_eq!(titles(&agreed(&cloud, a, b, START + 3 * HOUR)), "2 기타");
    // The same, and it does not repeat any more
    let (cloud, mut a, mut b) = pair("☐ 매주 수 기타");
    at(&mut b, START + HOUR);
    b.set_done(&on(&b, 16), true).unwrap();
    at(&mut a, START + 2 * HOUR);
    let e = on(&a, 2);
    a.revise(&e, e.date, &Line { repeat: None, ..e.line.clone() }, &e.more, e.color, Scope::All).unwrap();
    assert_eq!(titles(&agreed(&cloud, a, b, START + 3 * HOUR)), "2 기타");
}

#[test]
fn a_copy_from_before_an_entry_had_arrived_does_not_lose_it() {
    let (cloud, dir) = (Cloud::default(), Dir::new("early"));
    let (mut a, mut b) = (computer("a"), open(dir.0.join("calendar.db").to_str().unwrap(), "b"));
    a.add(d(2), line("☐ 매주 수 기타"), None).unwrap();
    sync_at(&mut a, &cloud, START, "PC").unwrap();
    let first = cloud.files.borrow().keys().next().unwrap().clone();
    at(&mut a, START + HOUR);
    a.set_done(&on(&a, 9), true).unwrap();
    sync_at(&mut a, &cloud, START + HOUR, "PC").unwrap();
    // The file with the entry could not be read yet when the copy was made
    sync_at(&mut b, &Locked(&cloud, first), START + 2 * HOUR, "PC").unwrap();
    b.backup(d(2), true).unwrap();
    both(&mut b, &mut a, &cloud, START + 3 * HOUR);
    let copy = b.backups().remove(0).file;
    b.restore(&copy, 0, |_| true).unwrap();
    let a = agreed(&cloud, a, b, START + 4 * HOUR);
    assert_eq!((on(&a, 2).line.title.as_str(), on(&a, 9).line.done), ("기타", Some(true)));
}

fn trashed(s: &Store) -> Vec<String> { let mut all: Vec<_> = s.trash().unwrap().into_iter().map(|t| t.title).collect(); all.sort(); all }

#[test]
fn a_restore_reaches_what_was_cleared_elsewhere() {
    let (cloud, dir) = (Cloud::default(), Dir::new("again"));
    let (mut a, mut b) = (computer("a"), open(dir.0.join("calendar.db").to_str().unwrap(), "b"));
    at(&mut a, START);
    a.add(d(2), line("☐ 매주 수 기타"), None).unwrap();
    let e = on(&a, 9);
    a.revise(&e, d(9), &title(&e.line, "합주"), &e.more, e.color, Scope::This).unwrap();
    for _ in 0..2 { both(&mut a, &mut b, &cloud, START) }
    b.backup(d(2), true).unwrap();
    at(&mut a, START + HOUR);
    a.remove(&on(&a, 16), Scope::All).unwrap();
    a.clear_trash(true).unwrap();
    for n in 1..4 { both(&mut a, &mut b, &cloud, START + n * HOUR) }
    let copy = b.backups().remove(0).file;
    at(&mut b, START + 5 * HOUR);
    b.restore(&copy, 0, |_| true).unwrap();
    assert_eq!(on(&agreed(&cloud, a, b, START + 5 * HOUR), 9).line.title, "합주");
}

#[test]
fn a_restore_does_not_bring_a_cleared_text_back() {
    let (cloud, dir) = (Cloud::default(), Dir::new("without"));
    let (mut a, mut b) = (open(dir.0.join("calendar.db").to_str().unwrap(), "a"), computer("b"));
    at(&mut a, START);
    a.add(d(3), line("가"), None).unwrap();
    both(&mut a, &mut b, &cloud, START);
    a.backup(d(2), true).unwrap();
    at(&mut a, START + HOUR);
    let e = only(&a);
    a.revise(&e, e.date, &e.line, &More { memo: "비밀".into(), ..e.more.clone() }, e.color, Scope::This).unwrap();
    both(&mut a, &mut b, &cloud, START + HOUR);
    at(&mut a, START + 2 * HOUR);
    a.remove(&only(&a), Scope::This).unwrap();
    a.clear_trash(true).unwrap();
    for n in 2..4 { both(&mut a, &mut b, &cloud, START + n * HOUR) }
    let copy = a.backups().remove(0).file;
    at(&mut a, START + 5 * HOUR);
    a.restore(&copy, 0, |_| true).unwrap();
    assert_eq!(only(&agreed(&cloud, a, b, START + 5 * HOUR)).more.memo, "");
}

#[test]
fn a_day_that_was_left_out_is_cleared_everywhere() {
    let (cloud, mut a, mut b) = pair("☐ 매주 수 기타");
    at(&mut a, START + HOUR);
    let e = on(&a, 9);
    a.revise(&e, d(9), &title(&e.line, "비밀"), &e.more, e.color, Scope::This).unwrap();
    a.remove(&on(&a, 9), Scope::This).unwrap();
    both(&mut a, &mut b, &cloud, START + HOUR);
    assert_eq!(trashed(&b), ["비밀"]);
    at(&mut a, START + 2 * HOUR);
    a.clear_trash(true).unwrap();
    for n in 3..5 { both(&mut a, &mut b, &cloud, START + n * HOUR) }
    assert!(trashed(&a).is_empty() && trashed(&b).is_empty());
    assert_eq!(titles(&b).matches("기타").count(), titles(&a).matches("기타").count());
    assert!(b.range(d(9), d(9)).unwrap().is_empty());
}

#[test]
fn a_day_whose_entry_does_not_repeat_any_more_is_one_like_others() {
    let (cloud, mut a, mut b) = pair("☐ 매주 수 기타");
    at(&mut a, START + HOUR);
    let e = on(&a, 2);
    a.revise(&e, e.date, &Line { repeat: None, ..e.line.clone() }, &e.more, e.color, Scope::All).unwrap();
    at(&mut b, START + 2 * HOUR);
    let e = on(&b, 16);
    b.revise(&e, d(16), &title(&e.line, "합주"), &e.more, e.color, Scope::This).unwrap();
    let mut a = agreed(&cloud, a, b, START + 3 * HOUR);
    assert_eq!(a.late(d(20)).unwrap().len(), 2);
    a.remove(&on(&a, 16), Scope::This).unwrap();
    assert_eq!(trashed(&a), ["합주"]);
    let t = a.trash().unwrap().remove(0);
    a.bring_back(&t).unwrap();
    assert_eq!(titles(&a), "2 기타, 16 합주");
}

#[test]
fn the_same_done_twice_is_there_once() {
    // It does not repeat any more, and is done on the day that is left
    let (cloud, mut a, mut b) = pair("☐ 매주 수 기타");
    at(&mut a, START + HOUR);
    let e = on(&a, 9);
    a.revise(&e, e.date, &Line { repeat: None, ..e.line.clone() }, &e.more, e.color, Scope::All).unwrap();
    at(&mut b, START + 2 * HOUR);
    b.set_done(&on(&b, 9), true).unwrap();
    assert_eq!(titles(&agreed(&cloud, a, b, START + 3 * HOUR)), "9 기타");
    // Changed from the same day on
    let (cloud, mut a, mut b) = pair("☐ 매주 수 기타");
    for (s, t, h) in [(&mut a, "합주", 1), (&mut b, "피아노", 2)] {
        at(s, START + h * HOUR);
        let e = on(s, 16);
        s.revise(&e, e.date, &title(&e.line, t), &e.more, e.color, Scope::Later).unwrap();
    }
    let a = agreed(&cloud, a, b, START + 3 * HOUR);
    assert_eq!([9, 16, 23].map(|n| on(&a, n).line.title), ["기타", "피아노", "피아노"]);
    // Taken back and done again
    let (cloud, mut a, mut b) = pair("☐ 매주 수 기타");
    for n in 1..4 {
        at(&mut a, START + n * HOUR);
        let e = on(&a, 16);
        a.revise(&e, e.date, &title(&e.line, "합주"), &e.more, e.color, Scope::Later).unwrap();
        if n == 1 { both(&mut a, &mut b, &cloud, START + n * HOUR) }
        if n < 3 { a.undo().unwrap(); }
    }
    let a = agreed(&cloud, a, b, START + 5 * HOUR);
    assert_eq!([9, 16, 23].map(|n| on(&a, n).line.title), ["기타", "합주", "합주"]);
    // A to-do that gets a day
    let (cloud, mut a, mut b) = (Cloud::default(), computer("a"), computer("b"));
    a.add_todo("장보기", None).unwrap();
    both(&mut a, &mut b, &cloud, START);
    let id = a.todos(d(1)).unwrap()[0].id.clone();
    for (s, h) in [(&mut a, 1), (&mut b, 2)] { at(s, START + h * HOUR); s.plan(&id, d(5)).unwrap(); }
    assert_eq!(titles(&agreed(&cloud, a, b, START + 3 * HOUR)), "5 장보기");
}

#[test]
fn a_time_from_the_end_of_all_times_is_not_read() {
    let (cloud, mut a, mut b) = (Cloud::default(), computer("a"), computer("b"));
    let by = "\"00000000000000ff\"";
    cloud.files.borrow_mut().insert("00000000000000ff/00000001-0000abcd.log".into(), format!("PLAYVAS-CALENDAR 1\n{{\"device\":{by},\"name\":\"x\",\"at\":5,\"rows\":[[\"entry\",\"e2\",[[{},{by},{{\"when\":[20791,null,null],\"title\":\"나\",\"state\":0}}]]]]}}", (1i64 << 62) - 1).into_bytes());
    for n in 1..5 {
        a.set_setting("memo", &format!("글{n}")).unwrap();
        assert_eq!(sync_at(&mut a, &cloud, START + n * HOUR, "PC").unwrap().unread, 1);
        sync_at(&mut b, &cloud, START + n * HOUR, "PC").unwrap();
        assert_eq!(memo(&b), format!("글{n}"));
    }
}

#[test]
fn a_day_that_is_gone_is_not_changed_with_its_entry() {
    // One day is done, all are removed and brought back without it, and then they have another time and an end before that day
    let (cloud, mut a, mut b) = pair("☐ 10:00 매주 수 기타");
    at(&mut a, START + HOUR);
    a.set_done(&on(&a, 23), true).unwrap();
    both(&mut a, &mut b, &cloud, START + HOUR);
    at(&mut a, START + 2 * HOUR);
    a.remove(&on(&a, 16), Scope::Later).unwrap();
    both(&mut a, &mut b, &cloud, START + 2 * HOUR);
    at(&mut b, START + 3 * HOUR);
    let e = on(&b, 2);
    b.revise(&e, e.date, &Line { time: Some((21, 0)), ..e.line.clone() }, &e.more, e.color, Scope::All).unwrap();
    assert_eq!(titles(&b), "2 기타, 9 기타");
    assert_eq!(titles(&agreed(&cloud, a, b, START + 4 * HOUR)), "2 기타, 9 기타");
}

/// One computer after the other is used. What was seen there right after a change, also in the trash, is what all show.
#[test]
fn whoever_comes_next_sees_what_was_left() {
    let read = |name: &str, usual: u64| std::env::var(name).ok().and_then(|n| n.parse().ok()).unwrap_or(usual);
    let (from, count) = (read("FROM", 1), read("SEEDS", 24));
    let restores = std::env::var("RESTORE").is_ok();
    for first in (from..from + count).step_by(8) { std::thread::scope(|t| for seed in first..(from + count).min(first + 8) { t.spawn(move || {
        let dir = Dir::new(&format!("turns{seed}"));
        let mut x = seed * 6271;
        let mut pick = |n: u64| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x % n) as usize };
        let cloud = Cloud::default();
        let mut all: Vec<Store> = (0..2).map(|n| open(&if restores { dir.0.join(format!("{n}.db")).to_str().unwrap().to_string() } else { ":memory:".into() }, &format!("pc{n}"))).collect();
        for step in 0..150 {
            let (n, now) = (pick(2), START + step as i64 * HOUR);
            at(&mut all[n], now);
            for _ in 0..1 + pick(3) { act(&mut all[n], &mut pick, step) }
            if restores && pick(12) == 0 {
                let copies = all[n].backups();
                if copies.is_empty() || pick(2) == 0 { all[n].backup(d(1 + (step / 20) as i32), true).unwrap(); } else { all[n].restore(&copies[pick(copies.len() as u64)].file, step as i64, |k| k != "memo" && !k.starts_with("duty_")).unwrap() }
            }
            let want = (seen(&all[n]), trashed(&all[n]));
            for k in [n, 1 - n, n] { sync_at(&mut all[k], &cloud, now + 1000, "PC").unwrap(); }
            for (k, s) in all.iter().enumerate() {
                let got = (seen(s), trashed(s));
                if got != want {
                    let (one, two): (Vec<_>, Vec<_>) = (want.0.lines().collect(), got.0.lines().collect());
                    let at = (0..one.len().max(two.len())).find(|i| one.get(*i) != two.get(*i));
                    if let Some(i) = at { for all in [&one, &two] { println!("{}", all[i.saturating_sub(20).min(all.len())..(i + 14).min(all.len())].join("\n")) } }
                    panic!("seed {seed}, step {step}: used {n}, computer {k} differs, trash {:?} / {:?}", want.1, got.1)
                }
            }
        }
    }); }); }
}
