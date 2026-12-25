use playvas_calendar_core::{style::*, date::Date, more::{More, Sign}, note};
use playvas_calendar_store::*;
use std::path::PathBuf;

struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Folder {
        let p = std::env::temp_dir().join(format!("playvas-calendar-repeat-{}-{name}", std::process::id()));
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
fn text(s: &Store, k: i32) -> String { day(s, k).iter().map(|e| note::format(&e.line, d(k))).collect::<Vec<_>>().join("\n") }
/// Writes a whole day anew.
fn write(s: &mut Store, k: i32, text: &str, scope: Scope) -> bool {
    let base = day(s, k);
    let lines: Vec<_> = text.lines().filter_map(|l| note::parse(l, d(k))).collect();
    s.set_day(d(k), &base, &lines, &[], scope).unwrap()
}
/// Titles and marks of December and January: `2 가, 9 가`
fn list(s: &Store) -> String {
    s.range(d(1), d(62)).unwrap().iter().map(|e| {
        let mark = match e.line.done { None => "", Some(false) => "☐", Some(true) => "☑" };
        let time = e.line.time.map_or(String::new(), |(h, _)| format!("{h}시"));
        let to = if e.last() != e.date { format!("~{}", e.last().days_since(d(0))) } else { String::new() };
        format!("{}{to} {mark}{time}{}", e.date.days_since(d(0)), e.line.title)
    }).collect::<Vec<_>>().join(", ")
}

#[test]
fn a_repeating_entry_is_shown_on_its_days() {
    let f = Folder::new("shown");
    let mut s = f.open();
    // Written on a Tuesday, begins on the Wednesday
    assert!(write(&mut s, 1, "매주 수 30일까지 21:00 기타", Scope::This));
    assert_eq!(list(&s), "2 21시기타, 9 21시기타, 16 21시기타, 23 21시기타, 30 21시기타");
    assert_eq!((text(&s, 1), text(&s, 16)), (String::new(), "매주 수 12/30까지 21:00 기타".into()));
    let same = text(&s, 16);
    assert!(!write(&mut s, 16, &same, Scope::This), "opening and closing changes nothing");
    let ids: std::collections::HashSet<_> = s.range(d(1), d(31)).unwrap().into_iter().map(|e| e.id).collect();
    assert_eq!(ids.len(), 1);
    drop(s);
    assert_eq!(text(&f.open(), 9), "매주 수 12/30까지 21:00 기타");
}

#[test]
fn a_rule_without_days_leaves_the_entry_where_it_was_written() {
    let f = Folder::new("never");
    let mut s = f.open();
    write(&mut s, 25, "매년 공휴일 제외 가\n매주 월 26일까지 나", Scope::This);
    assert_eq!(list(&s), "25 가, 25 나");
}

#[test]
fn checking_off_belongs_to_one_day() {
    let f = Folder::new("done");
    let mut s = f.open();
    write(&mut s, 2, "☑ 매주 수 물 주기", Scope::This);
    assert_eq!(list(&s), "2 ☑물 주기, 9 ☐물 주기, 16 ☐물 주기, 23 ☐물 주기, 30 ☐물 주기, 37 ☐물 주기, 44 ☐물 주기, 51 ☐물 주기, 58 ☐물 주기");
    let e = day(&s, 16).remove(0);
    s.set_done(&e, true).unwrap();
    // In the text, together with a change of all days
    write(&mut s, 23, "☑ 매주 수 08:00 화분", Scope::All);
    assert_eq!(list(&s), "2 ☑8시화분, 9 ☐8시화분, 16 ☑8시화분, 23 ☑8시화분, 30 ☐8시화분, 37 ☐8시화분, 44 ☐8시화분, 51 ☐8시화분, 58 ☐8시화분");
    s.set_done(&day(&s, 2).remove(0), false).unwrap();
    assert!(list(&s).starts_with("2 ☐8시화분, 9 ☐"));
    // No longer a to-do
    write(&mut s, 9, "매주 수 08:00 화분", Scope::All);
    assert!(!list(&s).contains(['☐', '☑']));
}

#[test]
fn this_day_later_days_or_all_days() {
    let f = Folder::new("scope");
    let mut s = f.open();
    write(&mut s, 2, "매주 수 1/6까지 10:00 회의", Scope::This);
    let first = list(&s);
    write(&mut s, 16, "매주 수 1/6까지 11:00 회의", Scope::This);
    assert_eq!(list(&s), "2 10시회의, 9 10시회의, 16 11시회의, 23 10시회의, 30 10시회의, 37 10시회의");
    write(&mut s, 23, "매주 수 1/6까지 10:00 점검", Scope::Later);
    assert_eq!(list(&s), "2 10시회의, 9 10시회의, 16 11시회의, 23 10시점검, 30 10시점검, 37 10시점검");
    // The day that has its own time keeps it
    write(&mut s, 2, "매주 수 22일까지 09:00 조회", Scope::All);
    assert_eq!(list(&s), "2 9시조회, 9 9시조회, 16 11시조회, 23 10시점검, 30 10시점검, 37 10시점검");
    for _ in 0..3 { s.undo().unwrap(); }
    assert_eq!(list(&s), first);
    for _ in 0..3 { s.redo().unwrap(); }
    assert!(list(&s).starts_with("2 9시조회") && !s.can_redo());
}

#[test]
fn removing_days() {
    let f = Folder::new("remove");
    let mut s = f.open();
    write(&mut s, 2, "매일 6일까지 약", Scope::This);
    let e = |s: &Store, k| day(s, k).remove(0);
    s.remove(&e(&s, 3), Scope::This).unwrap();
    assert_eq!(list(&s), "2 약, 4 약, 5 약, 6 약");
    s.remove(&e(&s, 5), Scope::Later).unwrap();
    assert_eq!(list(&s), "2 약, 4 약");
    assert_eq!(s.undo().unwrap(), Some(d(5)));
    s.undo().unwrap();
    assert_eq!(list(&s), "2 약, 3 약, 4 약, 5 약, 6 약");
    // Removed again after undo, and removed in the text
    s.remove(&e(&s, 3), Scope::This).unwrap();
    write(&mut s, 4, "", Scope::This);
    assert_eq!(list(&s), "2 약, 5 약, 6 약");
    s.remove(&e(&s, 6), Scope::All).unwrap();
    assert_eq!(list(&s), "");
    s.undo().unwrap();
    assert_eq!(list(&s), "2 약, 5 약, 6 약");
    s.remove(&e(&s, 2), Scope::Later).unwrap();
    assert_eq!(list(&s), "", "from the first day on is everything");
}

#[test]
fn another_entry_written_over_a_repeating_one_does_not_end_it() {
    let f = Folder::new("over");
    let mut s = f.open();
    write(&mut s, 2, "매주 수 16일까지 21:00 기타", Scope::This);
    write(&mut s, 9, "회식", Scope::This);
    assert_eq!(list(&s), "2 21시기타, 9 회식, 16 21시기타");
}

#[test]
fn a_changed_rule() {
    let f = Folder::new("rule");
    let mut s = f.open();
    write(&mut s, 2, "☐ 매주 수 1/6까지 청소", Scope::This);
    s.set_done(&day(&s, 2)[0].clone(), true).unwrap();
    s.set_done(&day(&s, 30)[0].clone(), true).unwrap();
    write(&mut s, 23, "☐ 매주 수 1/6까지 대청소", Scope::This);
    // A rule cannot change for one day: from this day on, and in the same week
    write(&mut s, 16, "☐ 매주 화목 1/6까지 청소", Scope::This);
    assert_eq!(list(&s), "2 ☑청소, 9 ☐청소, 15 ☐청소, 17 ☐청소, 22 ☐청소, 23 ☐대청소, 24 ☐청소, 29 ☐청소, 31 ☐청소, 36 ☐청소");
    s.undo().unwrap();
    // Taking the rule away ends it and leaves this day
    write(&mut s, 16, "☑ 청소", Scope::This);
    assert_eq!(list(&s), "2 ☑청소, 9 ☐청소, 16 ☑청소");
    s.undo().unwrap();
    write(&mut s, 16, "☐ 청소", Scope::All);
    assert_eq!(list(&s), "16 ☐청소");
}

#[test]
fn moved_days_stay_part_of_the_entry() {
    let f = Folder::new("moved");
    let mut s = f.open();
    write(&mut s, 2, "매주 수 23일까지 10:00 회의", Scope::This);
    let e = day(&s, 9).remove(0);
    assert!(s.move_by(&e, 1).unwrap());
    assert_eq!(list(&s), "2 10시회의, 10 10시회의, 16 10시회의, 23 10시회의");
    assert_eq!(text(&s, 10), "매주 수 12/23까지 10:00 회의");
    assert!(!s.move_by(&e, 0).unwrap());
    let moved = day(&s, 10).remove(0);
    assert_eq!(moved.key(), e.key());
    s.move_by(&moved, 1).unwrap();
    write(&mut s, 2, "매주 수 23일까지 10:00 점검", Scope::All);
    assert_eq!(list(&s), "2 10시점검, 11 10시점검, 16 10시점검, 23 10시점검");
    assert_eq!((s.undo().unwrap(), s.undo().unwrap(), s.redo().unwrap()), (Some(d(2)), Some(d(10)), Some(d(11))));
}

#[test]
fn repeating_entries_stand_at_their_time() {
    let f = Folder::new("order");
    let mut s = f.open();
    write(&mut s, 2, "매일 12:00 약\n매일 일기", Scope::This);
    let new = format!("09:00 가\n{}\n18:00 나\n다", text(&s, 5));
    write(&mut s, 5, &new, Scope::This);
    assert_eq!(day(&s, 5).iter().map(|e| e.line.title.as_str()).collect::<Vec<_>>(), ["가", "약", "나", "다", "일기"]);
    let all = text(&s, 5);
    assert!(!write(&mut s, 5, &all, Scope::This));
    // Checked off, it stays where it is
    write(&mut s, 6, "☐ 매일 13:00 운동\n10:00 라\n20:00 마", Scope::This);
    let e = day(&s, 6).into_iter().find(|e| e.line.title == "운동").unwrap();
    let before: Vec<_> = day(&s, 6).into_iter().map(|e| e.line.title).collect();
    s.set_done(&e, true).unwrap();
    assert_eq!(day(&s, 6).into_iter().map(|e| e.line.title).collect::<Vec<_>>(), before);
}

#[test]
fn entries_over_several_days() {
    let f = Folder::new("span");
    let mut s = f.open();
    write(&mut s, 20, "28일~31일 휴가\n장보기", Scope::This);
    assert_eq!(list(&s), "28~31 휴가, 20 장보기");
    assert_eq!((text(&s, 27), text(&s, 28), text(&s, 30), text(&s, 32)), (String::new(), "12/28~12/31 휴가".into(), "12/28~12/31 휴가".into(), String::new()));
    let e = day(&s, 30).remove(0);
    s.move_by(&e, -2).unwrap();
    assert_eq!(list(&s), "26~29 휴가, 20 장보기");
    write(&mut s, 28, "26일~1/3 긴 휴가\n메모", Scope::This);
    assert_eq!(list(&s), "26~34 긴 휴가, 20 장보기, 28 메모");
    s.set_span(&e, d(30), d(27)).unwrap();
    assert_eq!(list(&s), "27~30 긴 휴가, 20 장보기, 28 메모");
    s.set_span(&e, d(28), d(28)).unwrap();
    assert_eq!(text(&s, 28), "메모\n긴 휴가");
    assert!(!s.set_span(&e, d(1), d(400)).unwrap());
    s.undo().unwrap();
    // Reduced to the day it is written on
    write(&mut s, 29, "긴 휴가", Scope::This);
    assert_eq!(list(&s), "20 장보기, 28 메모, 29 긴 휴가");
}

#[test]
fn several_days_that_repeat() {
    let f = Folder::new("spans");
    let mut s = f.open();
    write(&mut s, 4, "4일~6일 매월 캠핑", Scope::This);
    assert_eq!(list(&s), "4~6 캠핑, 35~37 캠핑");
    assert_eq!(text(&s, 36), "1/4~1/6 매월 4일 캠핑");
    write(&mut s, 36, "1/4~1/5 매월 4일 캠핑", Scope::All);
    assert_eq!(list(&s), "4~5 캠핑, 35~36 캠핑");
    write(&mut s, 5, "12/5~12/7 매월 4일 캠핑", Scope::This);
    assert_eq!(list(&s), "5~7 캠핑, 35~36 캠핑");
    assert_eq!(s.range(d(7), d(7)).unwrap().len(), 1);
}

#[test]
fn reminders_are_due_once() {
    let f = Folder::new("due");
    let mut s = f.open();
    let at = |k: i32, h: i64, m: i64| d(k).number() as i64 * 1440 + h * 60 + m;
    write(&mut s, 9, "10:00 치과 30분 전, 1일 전 알림\n생일 당일, 1주 전 알림\n☑ 11:00 끝난 일 정각 알림\n☐ 매일 11일까지 20:00 약 정각 알림", Scope::This);
    let due = |s: &Store, a, b| s.due(a, b).unwrap().iter().map(|x| (x.at, x.entry.line.title.clone())).collect::<Vec<_>>();
    assert_eq!(due(&s, at(1, 0, 0), at(12, 0, 0)), [(at(2, 9, 0), "생일".into()), (at(8, 10, 0), "치과".into()), (at(9, 9, 0), "생일".into()), (at(9, 9, 30), "치과".into()), (at(9, 20, 0), "약".into()), (at(10, 20, 0), "약".into()), (at(11, 20, 0), "약".into())]);
    assert_eq!(due(&s, at(9, 9, 30), at(9, 19, 59)), []);
    assert_eq!(due(&s, at(9, 9, 29), at(9, 9, 30)).len(), 1);
    // Done today, still due tomorrow
    let e = day(&s, 9).into_iter().find(|e| e.line.title == "약").unwrap();
    s.set_done(&e, true).unwrap();
    assert_eq!(due(&s, at(9, 12, 0), at(10, 23, 0)), [(at(10, 20, 0), "약".into())]);
    // Put off, also over a restart, and not when the entry is gone
    let e = day(&s, 9).into_iter().find(|e| e.line.title == "치과").unwrap();
    s.snooze(&e.key(), at(9, 9, 40)).unwrap();
    s.snooze(&e.key(), at(9, 9, 45)).unwrap();
    drop(s);
    let mut s = f.open();
    assert_eq!(due(&s, at(9, 9, 30), at(9, 9, 44)), []);
    assert_eq!(due(&s, at(9, 9, 40), at(9, 9, 51)), [(at(9, 9, 45), "치과".into())]);
    assert_eq!(due(&s, at(9, 9, 45), at(9, 9, 51)), [], "one that was not shown at its time does not come back");
    s.remove(&e, Scope::This).unwrap();
    assert_eq!(due(&s, at(9, 9, 40), at(9, 9, 51)), []);
    s.undo().unwrap();
    s.forget_snoozed(at(9, 9, 51)).unwrap();
    assert_eq!(due(&s, at(9, 9, 40), at(9, 9, 51)), []);
}

#[test]
fn files_of_the_first_version_are_carried_over() {
    let f = Folder::new("version");
    let old = rusqlite::Connection::open(f.file()).unwrap();
    old.execute_batch("CREATE TABLE entry (id TEXT PRIMARY KEY, day INTEGER NOT NULL, minute INTEGER, title TEXT NOT NULL, done INTEGER, color INTEGER NOT NULL, sort INTEGER NOT NULL, deleted INTEGER NOT NULL, changed INTEGER NOT NULL) STRICT;
        CREATE INDEX entry_day ON entry (day); CREATE TABLE setting (key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;
        INSERT INTO setting VALUES ('theme', '2');").unwrap();
    for (sort, (id, title, minute, deleted)) in [("a", "매주 회의", Some(600), 0), ("b", "지운 일정", None, 1), ("c", "12/28~12/31", None, 0)].into_iter().enumerate() {
        old.execute("INSERT INTO entry VALUES (?1, ?2, ?3, ?4, NULL, 2, ?6, ?5, 5)", rusqlite::params![id, d(9).number(), minute, title, deleted, sort as i64]).unwrap();
    }
    old.pragma_update(None, "user_version", 1).unwrap();
    drop(old);
    let mut s = f.open();
    assert_eq!(list(&s), "9 10시매주 회의, 9 12/28~12/31");
    // Titles that look like a rule stay titles
    let all = text(&s, 9);
    assert!(!write(&mut s, 9, &all, Scope::This));
    assert_eq!((s.setting("theme").unwrap().as_deref(), day(&s, 9)[0].color), (Some("2"), 2));
    let copy = rusqlite::Connection::open(f.0.join("backup/calendar-v1.db")).unwrap();
    assert_eq!(copy.query_row("SELECT count(*) FROM entry", [], |r| r.get::<_, i32>(0)).unwrap(), 3);
    assert_eq!(copy.pragma_query_value(None, "user_version", |r| r.get::<_, i32>(0)).unwrap(), 1);
}

/// Random actions. Each one may only touch the days it is meant for, undo takes everything back and redo repeats it.
#[test]
fn random_actions_stay_within_their_days() {
    // More of them after a change of the rules: SEEDS=400. Eight at a time, as each one keeps every state it has seen.
    let seeds: u64 = std::env::var("SEEDS").ok().and_then(|n| n.parse().ok()).unwrap_or(8);
    for first in (1..=seeds).step_by(8) { std::thread::scope(|t| for seed in first..=seeds.min(first + 7) { t.spawn(move || {
        let f = Folder::new(&format!("random{seed}"));
        let mut s = f.open();
        let mut x = seed * 7919;
        let mut pick = |n: u64| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x % n) as usize };
        let state = |s: &Store| s.range(d(-20), d(120)).unwrap();
        // With what is on the days
        let whole = |s: &Store| { let mut all: Vec<_> = s.decors(d(-20), d(120)).unwrap().into_iter().collect(); all.sort_by_key(|d| d.0); (state(s), all) };
        let mut states = vec![whole(&s)];
        let rules = ["매일", "매주 월수", "격주 금", "매월 15일", "평일마다", "매월 25일 다음 평일", "3일마다 1/20까지", "매주 토일 공휴일 제외", "매월 셋째 수"];
        for step in 0..400 {
            let before = state(&s);
            let k = pick(45) as i32 + 1;
            let here = day(&s, k);
            let scope = [Scope::This, Scope::Later, Scope::All][pick(3)];
            let what = pick(15);
            let changed = if what == 13 {
                let decor = Decor { wash: [None, Some(Wash { color: COLORS[pick(24)], part: 60 })][pick(2)], sticker: ["", "🎂"][pick(2)].into() };
                let done = s.set_decor(d(k), &decor, Every::ALL[pick(3)], [None, Some(Every::ALL[pick(3)])][pick(2)]).unwrap();
                assert_eq!(state(&s), before);
                done
            } else if here.is_empty() || what == 0 {
                let new = format!("{}{}{} {}{step}", ["", "☐ ", "☑ "][pick(3)], ["", "D-day "][pick(2)], ["", rules[pick(9)], "12/20~12/24", rules[pick(9)]][pick(4)], ["", "10:00 "][pick(2)]);
                let all = format!("{}\n{new}", text(&s, k));
                let done = write(&mut s, k, &all, scope);
                let after = state(&s);
                assert!(before.iter().all(|e| after.iter().any(|a| a.key() == e.key() && a.line == e.line && a.date == e.date)), "seed {seed} step {step}: a new line changed another entry");
                done
            } else {
                let e = here[pick(here.len() as u64)].clone();
                let edited = |s: &mut Store, f: &dyn Fn(&mut note::Line)| {
                    let base = day(s, k);
                    let mut lines: Vec<_> = base.iter().map(|e| e.line.clone()).collect();
                    f(&mut lines[base.iter().position(|b| b.key() == e.key()).unwrap()]);
                    // Through the text, as in the entry window
                    let lines: Vec<_> = lines.iter().map(|l| note::parse(&note::format(l, d(k)), d(k)).unwrap()).collect();
                    let marks: Vec<_> = (0..base.len()).map(|n| Mark { color: None, was: Some(n) }).collect();
                    s.set_day(d(k), &base, &lines, &marks, scope).unwrap()
                };
                let rule = rules[pick(9)];
                let days = pick(9) as i32 - 4;
                let (done, scope) = match what {
                    1 => (s.set_done(&e, e.line.done != Some(true)).unwrap(), Scope::This),
                    2 => (s.remove(&e, scope).unwrap(), scope),
                    3 => (s.move_by(&e, days).unwrap(), Scope::This),
                    4 => (s.set_color(&e, pick(7) as u8).unwrap(), Scope::All),
                    9 | 10 => {
                        let mut more = e.more.clone();
                        match pick(6) { 5 => more.style = Style { ink: Some(step as u32), bold: pick(2) == 1, ..e.more.style.formed(Form::ALL[pick(5)].0) }, 0 => more.place = format!("곳{step}"), 1 => more.memo = format!("글{step}\n둘"), 2 => more.link = format!("a.kr/{step}"), 3 => more.sign = Sign::from_number(pick(6) as u8), _ => more.until = e.line.time.map(|_| (step as u8 % 24, 5)) }
                        let to = if what == 9 { e.date } else { e.date.add(days) };
                        let line = note::Line { span: e.line.span.map(|(a, b)| (to, to.add(b.days_since(a)))), ..e.line.clone() };
                        (s.revise(&e, to, &line, &more, e.color, scope).unwrap(), scope)
                    }
                    14 => (s.style_all(std::slice::from_ref(&e), |e| e.more.style.backed(Some(step as u32))).unwrap(), Scope::All),
                    11 => (s.copy_by(&e, days).unwrap(), Scope::This),
                    // Removed and brought back
                    12 => {
                        let seen = |s: &Store| { let mut all: Vec<_> = state(s).iter().map(|e| (e.date, Line2::of(e))).collect(); all.sort_by_key(|a| format!("{a:?}")); all };
                        let was = seen(&s);
                        let known: Vec<_> = s.trash().unwrap().into_iter().map(|t| t.id).collect();
                        s.remove(&e, scope).unwrap();
                        // Not the first one: two may have been removed in the same millisecond
                        let t = s.trash().unwrap().into_iter().find(|t| !known.contains(&t.id)).unwrap();
                        assert!(s.bring_back(&t).unwrap(), "seed {seed} step {step}");
                        assert_eq!(seen(&s), was, "seed {seed} step {step} {scope:?} {:?}", e.line);
                        s.undo().unwrap(); s.undo().unwrap();
                        (false, scope)
                    }
                    5 => (edited(&mut s, &|l| l.title = format!("바꿈{step}")), scope),
                    6 => (edited(&mut s, &|l| { l.time = Some((step as u8 % 24, 0)); l.remind = vec![step as u16] }), scope),
                    7 => (edited(&mut s, &|l| l.repeat = note::parse(&format!("{rule} 가"), d(k)).unwrap().repeat), if scope == Scope::All { scope } else { Scope::Later }),
                    _ => (edited(&mut s, &|l| l.repeat = None), if scope == Scope::All { scope } else { Scope::Later }),
                };
                // Other entries stay as they are, and so do the days of this one that were not meant
                let after = state(&s);
                let same = |a: &Entry, b: &Entry| a.date == b.date && Line2::of(a) == Line2::of(b);
                for o in &before {
                    let own = o.id == e.id;
                    let meant = own && (o.origin == e.origin || match scope { Scope::This => false, Scope::Later => o.origin >= e.origin, Scope::All => true });
                    if meant || (matches!(what, 4 | 14) && own) { continue }
                    // A changed rule may start earlier in the same week or month, but never on a day before the previous one
                    assert!(after.iter().any(|a| same(a, o)), "seed {seed} step {step} action {what} {scope:?} on {:?}: lost {:?} {:?}", e.date.ymd(), o.date.ymd(), o.line);
                }
                done
            };
            let after = whole(&s);
            assert_eq!(changed, { let last = states.len(); changed || states[last - 1] != after }, "seed {seed} step {step}: a change was not reported");
            if changed { states.push(after) }
            let mut keys: Vec<_> = state(&s).iter().map(Entry::key).collect();
            let n = keys.len();
            keys.sort(); keys.dedup();
            assert_eq!(keys.len(), n, "seed {seed} step {step}: a day is shown twice");
        }
        // Bringing back takes two of the 100 steps for a moment
        let undo = (states.len() - 1).min(98);
        for i in 1..=undo { s.undo().unwrap(); assert_eq!(whole(&s), states[states.len() - 1 - i], "seed {seed} undo {i}") }
        for i in (0..undo).rev() { s.redo().unwrap(); assert_eq!(whole(&s), states[states.len() - 1 - i], "seed {seed} redo {i}") }
        drop(s);
        assert_eq!(&whole(&f.open()), states.last().unwrap());
    }); }) }
}
/// What is seen of an entry besides its rule, whose last day changes when it is split.
#[derive(PartialEq, Debug)]
struct Line2(String, Option<(u8, u8)>, Option<bool>, Vec<u16>, Option<(Date, Date)>, More);
impl Line2 { fn of(e: &Entry) -> Line2 { let l = &e.line; Line2(l.title.clone(), l.time, l.done, l.remind.clone(), l.span, e.more.clone()) } }

#[test]
fn colours_are_saved_with_the_text() {
    let f = Folder::new("colours");
    let c = |color| Mark { color, was: None };
    let mut s = f.open();
    let lines: Vec<_> = ["가", "매주 수 나", "12/9~12/11 다"].iter().map(|l| note::parse(l, d(9)).unwrap()).collect();
    s.set_day(d(9), &[], &lines, &[c(Some(1)), c(Some(2)), c(None)], Scope::This).unwrap();
    let colors = |s: &Store, k| day(s, k).iter().map(|e| (e.line.title.clone(), e.color)).collect::<Vec<_>>();
    assert_eq!(colors(&s, 9), [("다".into(), COLOR), ("가".into(), 1), ("나".into(), 2)]);
    // A repeating entry has one colour on all days, whatever else is changed on one of them
    s.set_done(&day(&s, 16)[0].clone(), true).unwrap();
    let base = day(&s, 16);
    s.set_day(d(16), &base, &[note::parse("매주 수 라", d(16)).unwrap()], &[Mark { was: Some(0), color: Some(5) }], Scope::This).unwrap();
    assert_eq!((colors(&s, 16), colors(&s, 23)), (vec![("라".into(), 5)], vec![("나".into(), 5)]));
    s.undo().unwrap();
    assert_eq!(colors(&s, 16), [("나".into(), 2)]);
    let base = day(&s, 9);
    let same: Vec<_> = base.iter().map(|e| e.line.clone()).collect();
    assert!(s.set_day(d(9), &base, &same, &[Mark { was: Some(0), color: None }, Mark { was: Some(1), color: Some(6) }], Scope::This).unwrap());
    assert!(!s.set_day(d(9), &day(&s, 9), &same, &[Mark { was: Some(0), color: None }, Mark { was: Some(1), color: Some(6) }], Scope::This).unwrap());
    assert_eq!(colors(&s, 9)[1].1, 6);
}

#[test]
fn a_changed_line_stays_with_its_entry_when_another_is_removed() {
    let f = Folder::new("marks");
    let mut s = f.open();
    let parse = |l: &str| note::parse(l, d(9)).unwrap();
    s.set_day(d(9), &[], &[parse("회의"), parse("장보기"), parse("매주 수 기타")], &[Mark { color: Some(0), was: None }, Mark { color: Some(2), was: None }, Mark::default()], Scope::This).unwrap();
    let base = day(&s, 9);
    let was = |n| Mark { color: None, was: Some(n) };
    // The first line is gone and the other two have new titles
    s.set_day(d(9), &base, &[parse("장보기 우유"), parse("매주 수 기타 연습")], &[was(1), was(2)], Scope::This).unwrap();
    let now = day(&s, 9);
    assert_eq!((now[0].id.as_str(), now[0].color, now[1].key()), (base[1].id.as_str(), 2, base[2].key()));
    assert_eq!((day(&s, 16).len(), day(&s, 16)[0].line.title.as_str()), (1, "기타"));
    // Lines that changed places and one that was cut and put back
    let lines = [parse("매주 수 기타"), parse("장보기"), parse("회의")];
    assert_eq!(match_lines(&base, &lines, &[was(2), Mark::default(), was(0)]), [Some(2), Some(1), Some(0)]);
    assert_eq!(match_lines(&base, &[parse("새 일")], &[Mark::default()]), [None], "a new line is not taken for a removed one");
}

#[test]
fn a_day_with_its_own_text_keeps_it_when_the_rule_is_taken_away() {
    for scope in [Scope::Later, Scope::All] {
        let f = Folder::new(&format!("own{scope:?}"));
        let mut s = f.open();
        write(&mut s, 2, "매주 수 10:00 회의", Scope::This);
        write(&mut s, 16, "매주 수 14:00 치과 1일 전 알림", Scope::This);
        write(&mut s, 16, "14:00 치과 1일 전 알림", scope);
        assert_eq!((text(&s, 16).as_str(), day(&s, 23).len()), ("14:00 치과 1일 전 알림", 0));
    }
}

#[test]
fn an_entry_that_has_ended_does_not_come_back() {
    let f = Folder::new("ended");
    let mut s = f.open();
    write(&mut s, 2, "매주 수 회의", Scope::This);
    write(&mut s, 30, "매주 수 특별 회의", Scope::This);
    write(&mut s, 2, "매주 수 2026/12/10까지 회의", Scope::All);
    let before = list(&s);
    assert_eq!(before, "2 회의, 9 회의, 30 특별 회의");
    let e = day(&s, 30).remove(0);
    s.remove(&e, Scope::Later).unwrap();
    assert_eq!(list(&s), "2 회의, 9 회의");
    s.undo().unwrap();
    let base = day(&s, 30);
    let line = note::Line { title: "아주 특별한 회의".into(), ..base[0].line.clone() };
    s.set_day(d(30), &base, &[line], &[], Scope::Later).unwrap();
    assert_eq!(list(&s), "2 회의, 9 회의, 30 아주 특별한 회의");
}

#[test]
fn removing_a_moved_day_and_the_later_ones() {
    let f = Folder::new("both");
    let mut s = f.open();
    write(&mut s, 2, "매일 6일까지 약", Scope::This);
    let e = day(&s, 3).remove(0);
    s.move_by(&e, 1).unwrap();
    assert_eq!(day(&s, 4).len(), 2);
    write(&mut s, 4, "", Scope::Later);
    assert_eq!(list(&s), "2 약");
}

#[test]
fn a_scope_is_not_forced_on_other_lines() {
    let f = Folder::new("others");
    let mut s = f.open();
    write(&mut s, 2, "매주 수 1/6까지 가\n매주 수 1/6까지 나", Scope::This);
    let base = day(&s, 16);
    let lines: Vec<_> = base.iter().filter(|e| e.line.title == "가").map(|e| note::Line { repeat: note::parse("매주 수목 1/6까지 가", d(16)).unwrap().repeat, ..e.line.clone() }).collect();
    assert_eq!(Scope::needed(&base, &lines, &[]), Some(false), "one day can be chosen for the removed line");
    assert_eq!(Scope::needed(&base[..1], &[note::Line { repeat: lines[0].repeat.clone(), ..base[0].line.clone() }], &[]), Some(true));
    s.set_day(d(16), &base, &lines, &[], Scope::This).unwrap();
    assert_eq!(s.range(d(1), d(40)).unwrap().iter().filter(|e| e.line.title == "나").count(), 5);
    assert_eq!(day(&s, 17).len(), 1);
}

#[test]
fn checking_off_never_divides_an_entry() {
    let f = Folder::new("whole");
    let mut s = f.open();
    write(&mut s, 2, "☐ 매주 수 청소\n매주 수 회의", Scope::This);
    let id = day(&s, 2).iter().find(|e| e.line.title == "청소").unwrap().id.clone();
    let new = text(&s, 16).replace('☐', "☑").replace("매주 수 회의", "매주 수 11:00 회의");
    write(&mut s, 16, &new, Scope::Later);
    let of = |s: &Store, k| day(s, k).into_iter().find(|e| e.line.title == "청소").unwrap();
    assert!((9..=30).step_by(7).all(|k| of(&s, k).id == id && of(&s, k).line.done == Some(k == 16)));
}

#[test]
fn every_other_week_keeps_its_turn() {
    let f = Folder::new("turn");
    let mut s = f.open();
    write(&mut s, 2, "매주 수 회의", Scope::This);
    write(&mut s, 9, "매주 수 특별 회의", Scope::This);
    write(&mut s, 2, "격주 수 회의", Scope::All);
    assert_eq!(list(&s), "2 회의, 9 특별 회의, 16 회의, 30 회의, 44 회의, 58 회의");
    write(&mut s, 9, "격주 수 10:00 특별 회의", Scope::Later);
    assert_eq!(s.range(d(1), d(62)).unwrap().iter().map(|e| e.date.days_since(d(0))).collect::<Vec<_>>(), [2, 9, 16, 30, 44, 58]);
}

#[test]
fn moved_days_of_a_longer_entry_are_not_ignored() {
    let f = Folder::new("shift");
    let mut s = f.open();
    write(&mut s, 4, "12/4~12/6 매월 4일 캠핑", Scope::This);
    assert!(write(&mut s, 5, "12/5~12/7 매월 4일 캠핑", Scope::All));
    assert_eq!(list(&s), "5~7 캠핑, 35~37 캠핑");
}

#[test]
fn a_reminder_put_off_follows_its_entry() {
    let f = Folder::new("follow");
    let mut s = f.open();
    let at = d(16).number() as i64 * 1440 + 11 * 60;
    let due = |s: &Store| s.due(at - 1, at).unwrap().len();
    write(&mut s, 2, "매주 수 10:50 회의 정각 알림", Scope::This);
    s.snooze(&day(&s, 16)[0].key(), at).unwrap();
    assert_eq!(due(&s), 1);
    write(&mut s, 16, "매주 수 10:50 점검 정각 알림", Scope::Later);
    assert_eq!(due(&s), 1);
    s.undo().unwrap();
    assert_eq!(due(&s), 1);
    s.redo().unwrap();
    write(&mut s, 16, "10:50 점검 정각 알림", Scope::Later);
    assert_eq!(due(&s), 1);
    write(&mut s, 16, "매일 10:50 점검 정각 알림", Scope::This);
    assert_eq!(due(&s), 1);
    // Not after it was moved to another week
    let e = day(&s, 16).remove(0);
    s.move_by(&e, 7).unwrap();
    assert_eq!(due(&s), 0);
}

#[test]
fn a_first_day_that_moves_on_is_checked_off_where_it_is_shown() {
    let f = Folder::new("first");
    let mut s = f.open();
    write(&mut s, 25, "☑ 매월 25일 다음 평일 이체", Scope::This);
    assert_eq!(list(&s), "28 ☑이체, 56 ☐이체");
}
