//! Entries and settings in one SQLite file.
//!
//! Removed entries keep their row (`deleted`), and every row knows when it was last changed.
//! Sync between computers builds on both.
//!
//! An entry that repeats is one row with a rule. A day that differs from the rule has a row of its own,
//! which names the entry (`series`) and the day the rule gives (`origin`).
use playvas_calendar_core::{date::Date, note::{Line, MORNING, REMIND_MOST}, repeat::Repeat};
use rusqlite::{Connection, OptionalExtension, Row as Found, Transaction, params, types::Type};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

mod change;
pub use change::Scope;
pub use rusqlite::Error;
pub type Result<T> = std::result::Result<T, Error>;

const VERSION: i32 = 2;
const UNDO_LIMIT: usize = 100;
const BACKUPS: usize = 7;
/// Colour of new entries.
pub const COLOR: u8 = 4;
/// How far a holiday can move a day, and more.
const SHIFT: i32 = 20;

/// An entry as it is shown: a single one, or one day of an entry that repeats.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Entry {
    pub id: String,
    /// `Some` when it repeats: the day its rule gives, which stays the same when this day is moved.
    pub origin: Option<Date>,
    /// First day it is shown on.
    pub date: Date,
    pub line: Line,
    pub color: u8,
    sort: i64,
}
/// Tells the days of a repeating entry apart.
pub type Key = (String, Option<Date>);
impl Entry {
    pub fn key(&self) -> Key { (self.id.clone(), self.origin) }
    pub fn last(&self) -> Date { self.line.span.map_or(self.date, |s| s.1) }
    /// Minute since 1970 that its reminders count from.
    pub fn starts(&self) -> i64 { self.date.number() as i64 * 1440 + self.line.time.map_or(MORNING as i64, |(h, m)| h as i64 * 60 + m as i64) }
}
/// A reminder and the minute since 1970, local time, it is due.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Due { pub entry: Entry, pub at: i64 }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Live = 0,
    Deleted = 1,
    /// A day left out of a repeating entry.
    Skipped = 2,
}
/// A stored row.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Row {
    id: String,
    /// First day. The first day of `line.span`, if there is one.
    date: Date,
    line: Line,
    color: u8,
    sort: i64,
    state: State,
    /// Entry and day that this row replaces.
    of: Option<(String, Date)>,
}
impl Row {
    fn put(&mut self, date: Date) {
        if let Some((a, b)) = &mut self.line.span { *b = date.add(b.days_since(*a)); *a = date }
        self.date = date;
    }
    fn length(&self) -> i32 { self.line.span.map_or(0, |(a, b)| b.days_since(a)) }
    fn single(self) -> Entry { Entry { id: self.id, origin: None, date: self.date, line: self.line, color: self.color, sort: self.sort } }
    /// One day of this repeating entry.
    fn day(&self, origin: Date, shown: Date) -> Entry {
        let mut r = self.clone();
        r.put(shown);
        Entry { origin: Some(origin), ..r.single() }
    }
}

/// Rows before and after one action. `None` = the row did not exist.
#[derive(Clone)]
struct Change { rows: Vec<(Option<Row>, Row)>, /// The day to look at after undo and after redo.
    days: (Date, Date), /// Entries that are found under another key afterwards.
    keys: Vec<(Key, Key)> }

pub struct Store { db: Connection, path: PathBuf, undo: Vec<Change>, redo: Vec<Change> }

const COLUMNS: &str = "id, day, minute, title, done, color, sort, deleted, last, repeat, remind, series, origin";
fn row(r: &Found) -> Result<Row> {
    let wrong = |column, what: &str| Error::FromSqlConversionFailure(column, Type::Text, what.into());
    let date = |column| Ok::<_, Error>(r.get::<_, Option<i32>>(column)?.map(Date::from_number));
    let minute: Option<u16> = r.get(2)?;
    let day = Date::from_number(r.get(1)?);
    let repeat = r.get::<_, Option<String>>(9)?.map(|c| Repeat::from_code(&c).ok_or_else(|| wrong(9, "unknown rule"))).transpose()?;
    let remind: String = r.get(10)?;
    Ok(Row {
        id: r.get(0)?,
        date: day,
        line: Line {
            time: minute.map(|m| ((m / 60 % 24) as u8, (m % 60) as u8)), title: r.get(3)?, done: r.get(4)?,
            span: date(8)?.map(|last| (day, last)), repeat,
            remind: remind.split(',').filter(|m| !m.is_empty()).map(|m| m.parse().map_err(|_| wrong(10, "unknown reminder"))).collect::<Result<_>>()?,
        },
        color: r.get(5)?, sort: r.get(6)?,
        state: match r.get(7)? { 0 => State::Live, 2 => State::Skipped, _ => State::Deleted },
        of: r.get::<_, Option<String>>(11)?.zip(date(12)?),
    })
}
fn write(t: &Transaction, r: &Row) -> Result<()> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    let l = &r.line;
    let remind = l.remind.iter().map(u16::to_string).collect::<Vec<_>>().join(",");
    t.prepare_cached("INSERT INTO entry (id, day, minute, title, done, color, sort, deleted, last, repeat, remind, series, origin, changed) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
        ON CONFLICT (id) DO UPDATE SET day = ?2, minute = ?3, title = ?4, done = ?5, color = ?6, sort = ?7, deleted = ?8, last = ?9, repeat = ?10, remind = ?11, series = ?12, origin = ?13, changed = ?14")?
        .execute(params![r.id, r.date.number(), l.time.map(|(h, m)| h as u16 * 60 + m as u16), l.title, l.done, r.color, r.sort, r.state as i32, l.span.map(|s| s.1.number()),
            l.repeat.as_ref().map(Repeat::code), remind, r.of.as_ref().map(|o| &o.0), r.of.as_ref().map(|o| o.1.number()), now])?;
    Ok(())
}

/// What is known about an edited line besides its text.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Mark {
    /// Another colour than before
    pub color: Option<u8>,
    /// The entry that the line was when editing began
    pub was: Option<usize>,
}
/// Finds the entry each line continues. Lines with a known origin and the same title come first,
/// then unchanged lines, lines with the same title, and lines whose title was changed.
/// Without `marks` a changed line continues the entry at its place, right after the one above it.
pub fn match_lines(old: &[Entry], lines: &[Line], marks: &[Mark]) -> Vec<Option<usize>> {
    let mut from: Vec<Option<usize>> = vec![None; lines.len()];
    let mut free = vec![true; old.len()];
    let was = |i: usize| marks.get(i).and_then(|m| m.was);
    for (i, line) in lines.iter().enumerate() {
        if let Some(k) = was(i) && free.get(k) == Some(&true) && old[k].line.title == line.title { from[i] = Some(k); free[k] = false }
    }
    let same: [fn(&Line, &Line) -> bool; 2] = [|a, b| a == b, |a, b| a.title == b.title];
    for same in same {
        for (i, line) in lines.iter().enumerate() {
            if from[i].is_none() && let Some(k) = (0..old.len()).find(|&k| free[k] && same(&old[k].line, line)) { from[i] = Some(k); free[k] = false }
        }
    }
    let mut next = 0;
    for (i, (f, line)) in from.iter_mut().zip(lines).enumerate() {
        let k = if marks.is_empty() { next } else { was(i).unwrap_or(usize::MAX) };
        // Another title without a rule in place of a repeating entry is something else on that day
        if f.is_none() && free.get(k) == Some(&true) && (old[k].origin.is_none() || line.repeat.is_some()) { *f = Some(k); free[k] = false }
        if let Some(k) = f { next = *k + 1 }
    }
    from
}

/// The order of a day: several days first, then single entries as they were written.
/// Entries that repeat stand before the first later time, or at the end.
fn arrange(mut all: Vec<Entry>) -> Vec<Entry> {
    all.sort_by(|a, b| (a.date, &a.id, a.origin).cmp(&(b.date, &b.id, b.origin)));
    let (mut out, mut rest): (Vec<_>, Vec<_>) = all.into_iter().partition(|e| e.line.span.is_some());
    out.sort_by_key(|e| (e.date, -e.last().days_since(e.date)));
    rest.sort_by_key(|e| e.date);
    for day in rest.chunk_by(|a, b| a.date == b.date) {
        let (mut plain, mut repeat): (Vec<_>, Vec<_>) = day.iter().cloned().partition(|e| e.origin.is_none());
        plain.sort_by_key(|e| e.sort);
        repeat.sort_by_key(|e| (e.line.time.is_none(), e.line.time, e.sort));
        for e in repeat { let at = place(&plain, &e); plain.insert(at, e) }
        out.extend(plain);
    }
    out
}
/// Where an entry goes that has no place of its own yet.
fn place(day: &[Entry], e: &Entry) -> usize {
    let later = |o: &Entry| e.line.time.is_some_and(|t| o.line.time.is_some_and(|o| o > t));
    day.iter().position(later).unwrap_or(day.len())
}

impl Store {
    /// Opens the file, or creates it. A file made by a newer version is refused and left alone.
    pub fn open(path: &Path) -> Result<Store> {
        let mut db = Connection::open(path)?;
        db.busy_timeout(std::time::Duration::from_secs(3))?;
        db.pragma_update(None, "cache_size", -256)?;
        let version: i32 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version > VERSION {
            return Err(Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CANTOPEN), Some(format!("file version {version} is newer than {VERSION}"))));
        }
        if version < VERSION {
            if version > 0 {
                // A copy as it was, once
                let file = path.with_file_name("backup").join(format!("calendar-v{version}.db"));
                if !file.exists() { copy(&db, &file).map_err(|e| Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CANTOPEN), Some(format!("backup: {e}"))))? }
            }
            let t = db.transaction()?;
            if version < 1 {
                t.execute_batch("
                    CREATE TABLE entry (id TEXT PRIMARY KEY, day INTEGER NOT NULL, minute INTEGER, title TEXT NOT NULL, done INTEGER,
                        color INTEGER NOT NULL, sort INTEGER NOT NULL, deleted INTEGER NOT NULL, changed INTEGER NOT NULL) STRICT;
                    CREATE INDEX entry_day ON entry (day);
                    CREATE TABLE setting (key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;")?;
            }
            t.execute_batch("
                ALTER TABLE entry ADD COLUMN last INTEGER;
                ALTER TABLE entry ADD COLUMN repeat TEXT;
                ALTER TABLE entry ADD COLUMN remind TEXT NOT NULL DEFAULT '';
                ALTER TABLE entry ADD COLUMN series TEXT;
                ALTER TABLE entry ADD COLUMN origin INTEGER;
                CREATE INDEX entry_repeat ON entry (id) WHERE repeat IS NOT NULL;
                CREATE INDEX entry_series ON entry (series, origin) WHERE series IS NOT NULL;
                CREATE TABLE snooze (id TEXT NOT NULL, origin INTEGER NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (id, origin)) STRICT;")?;
            t.pragma_update(None, "user_version", VERSION)?;
            t.commit()?;
        }
        Ok(Store { db, path: path.into(), undo: Vec::new(), redo: Vec::new() })
    }

    fn rows(&self, which: &str, values: impl rusqlite::Params) -> Result<Vec<Row>> {
        self.db.prepare_cached(&format!("SELECT {COLUMNS} FROM entry WHERE {which}"))?.query_map(values, row)?.collect()
    }
    /// Entries shown on at least one day from `from` to `to`, both included, in the order they are shown.
    /// An entry that covers several days is returned once.
    pub fn range(&self, from: Date, to: Date) -> Result<Vec<Entry>> {
        let early = from.add(-playvas_calendar_core::note::LONGEST);
        let series: HashMap<String, Row> = self.rows("repeat IS NOT NULL AND deleted = 0", [])?.into_iter().map(|r| (r.id.clone(), r)).collect();
        let mut out = Vec::new();
        for r in self.rows("day BETWEEN ?1 AND ?2 AND repeat IS NULL AND deleted = 0", [early.number(), to.number()])? {
            if r.line.span.map_or(r.date, |s| s.1) >= from { out.push(shown(r, &series)) }
        }
        let own: HashSet<(String, i32)> = self.db.prepare_cached("SELECT series, origin FROM entry WHERE series IS NOT NULL AND deleted <> 1 AND origin BETWEEN ?1 AND ?2")?
            .query_map([early.add(-SHIFT).number(), to.number()], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_>>()?;
        for s in series.values() {
            let Some(rule) = &s.line.repeat else { continue };
            for (origin, day) in rule.days(s.date, from.add(-s.length()), to) {
                if own.is_empty() || !own.contains(&(s.id.clone(), origin.number())) { out.push(s.day(origin, day)) }
            }
        }
        Ok(arrange(out))
    }
    /// The entry as it is now. `None` when it is not shown any more.
    pub fn find(&self, (id, origin): &Key) -> Result<Option<Entry>> {
        let Some(r) = self.get(id)?.filter(|r| r.state == State::Live) else { return Ok(None) };
        let (Some(origin), Some(rule)) = (origin, &r.line.repeat) else { return Ok((origin.is_none() && r.line.repeat.is_none()).then(|| r.single())) };
        if let Some(own) = self.own(id, *origin)? {
            return Ok((own.state == State::Live).then(|| shown(own, &HashMap::from([(id.clone(), r)]))));
        }
        Ok(rule.days(r.date, *origin, origin.add(SHIFT)).into_iter().find(|d| d.0 == *origin).map(|d| r.day(d.0, d.1)))
    }
    fn get(&self, id: &str) -> Result<Option<Row>> { Ok(self.rows("id = ?1", [id])?.pop()) }
    /// The row of a single day of a repeating entry.
    fn own(&self, series: &str, origin: Date) -> Result<Option<Row>> { Ok(self.rows("series = ?1 AND origin = ?2 AND deleted <> 1", params![series, origin.number()])?.pop()) }
    fn new_id(&self) -> Result<String> { self.db.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0)) }

    /// Reminders after one minute up to another, the earliest first. Entries that are done have none.
    pub fn due(&self, after: i64, upto: i64) -> Result<Vec<Due>> {
        let day = |minute: i64| Date::from_number(minute.div_euclid(1440) as i32);
        let mut out = Vec::new();
        if after < upto {
            for entry in self.range(day(after), day(upto + REMIND_MOST as i64))? {
                if entry.line.done == Some(true) { continue }
                for m in &entry.line.remind {
                    let at = entry.starts() - *m as i64;
                    if at > after && at <= upto { out.push(Due { entry: entry.clone(), at }) }
                }
            }
        }
        // Put off by the user
        let later: Vec<(String, i32, i64)> = self.db.prepare_cached("SELECT id, origin, at FROM snooze WHERE at > ?1 AND at <= ?2")?.query_map([after, upto], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_>>()?;
        for (id, origin, at) in later {
            if let Some(entry) = self.find(&(id, (origin != NONE).then(|| Date::from_number(origin))))? && entry.line.done != Some(true)
                // Not when it was moved so far that no reminder would have come yet
                && entry.line.remind.iter().max().is_some_and(|m| at >= entry.starts() - *m as i64) { out.push(Due { entry, at }) }
        }
        out.sort_by_key(|d| d.at);
        Ok(out)
    }
    /// Shows a reminder again at a given minute.
    pub fn snooze(&self, (id, origin): &Key, at: i64) -> Result<()> {
        self.db.execute("INSERT INTO snooze (id, origin, at) VALUES (?1, ?2, ?3) ON CONFLICT (id, origin) DO UPDATE SET at = ?3", params![id, origin.map_or(NONE, Date::number), at])?;
        Ok(())
    }
    /// Forgets reminders that were put off to a minute up to this one, after they were shown.
    pub fn forget_snoozed(&self, upto: i64) -> Result<()> { self.db.execute("DELETE FROM snooze WHERE at <= ?1", [upto])?; Ok(()) }

    /// Writes all rows or none. Returns whether anything changed.
    fn apply(&mut self, change: Change) -> Result<bool> {
        if change.rows.is_empty() { return Ok(false) }
        self.write_all(change.rows.iter().map(|c| c.1.clone()), &change.keys)?;
        self.redo.clear();
        self.undo.push(change);
        if self.undo.len() > UNDO_LIMIT { self.undo.remove(0); }
        Ok(true)
    }
    fn write_all(&mut self, rows: impl Iterator<Item = Row>, keys: &[(Key, Key)]) -> Result<()> {
        let t = self.db.transaction()?;
        for r in rows { write(&t, &r)? }
        // Reminders that were put off follow their entry
        let number = |o: Option<Date>| o.map_or(NONE, Date::number);
        for (a, b) in keys { t.execute("UPDATE OR REPLACE snooze SET id = ?1, origin = ?2 WHERE id = ?3 AND origin = ?4", params![b.0, number(b.1), a.0, number(a.1)])?; }
        t.commit()
    }
    pub fn can_undo(&self) -> bool { !self.undo.is_empty() }
    pub fn can_redo(&self) -> bool { !self.redo.is_empty() }
    /// Takes back the last action and returns the day to look at.
    pub fn undo(&mut self) -> Result<Option<Date>> {
        let Some(change) = self.undo.last().cloned() else { return Ok(None) };
        let back: Vec<(Key, Key)> = change.keys.iter().rev().map(|(a, b)| (b.clone(), a.clone())).collect();
        self.write_all(change.rows.into_iter().map(|(before, after)| before.unwrap_or(Row { state: State::Deleted, ..after })), &back)?;
        self.redo.extend(self.undo.pop());
        Ok(Some(change.days.0))
    }
    pub fn redo(&mut self) -> Result<Option<Date>> {
        let Some(change) = self.redo.last().cloned() else { return Ok(None) };
        self.write_all(change.rows.into_iter().map(|c| c.1), &change.keys)?;
        self.undo.extend(self.redo.pop());
        Ok(Some(change.days.1))
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        self.db.prepare_cached("SELECT value FROM setting WHERE key = ?1")?.query_row([key], |r| r.get(0)).optional()
    }
    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.db.prepare_cached("INSERT INTO setting (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = ?2 WHERE value <> ?2")?.execute([key, value])?;
        Ok(())
    }

    /// One copy per day next to the file, the newest seven are kept. Nothing is copied while there are no entries.
    pub fn backup(&self, today: Date) -> std::result::Result<bool, Box<dyn std::error::Error>> {
        let folder = self.path.with_file_name("backup");
        let (y, m, d) = today.ymd();
        let file = folder.join(format!("calendar-{y:04}{m:02}{d:02}.db"));
        let empty: bool = self.db.query_row("SELECT NOT EXISTS (SELECT 1 FROM entry)", [], |r| r.get(0))?;
        if empty || file.exists() { return Ok(false) }
        copy(&self.db, &file)?;
        let mut all: Vec<PathBuf> = std::fs::read_dir(&folder)?.filter_map(|f| Some(f.ok()?.path()))
            .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("calendar-") && n.ends_with(".db") && n.len() == 20)).collect();
        // Dates after today come from a clock that was wrong and must not push out the others
        let future = |p: &PathBuf| *p > file;
        all.sort_by(|a, b| (!future(a), a).cmp(&(!future(b), b)));
        for old in all.iter().rev().skip(BACKUPS) { std::fs::remove_file(old)? }
        Ok(true)
    }
}

/// Stands for "does not repeat" in the table of snoozed reminders.
const NONE: i32 = i32::MIN;

/// A row without a rule as it is shown. A day of a repeating entry gets the rule of that entry.
fn shown(r: Row, series: &HashMap<String, Row>) -> Entry {
    let Some((of, origin)) = &r.of else { return r.single() };
    let Some(s) = series.get(of) else { return r.single() };
    let (id, origin, sort) = (of.clone(), Some(*origin), s.sort);
    let mut e = r.single();
    e.line.repeat = s.line.repeat.clone();
    Entry { id, origin, sort, ..e }
}

fn copy(db: &Connection, file: &Path) -> std::result::Result<(), Box<dyn std::error::Error>> {
    if let Some(folder) = file.parent() { std::fs::create_dir_all(folder)? }
    // Written under another name first, so that a file with the final name is always complete
    let part = file.with_extension("part");
    if part.exists() { std::fs::remove_file(&part)? }
    db.execute("VACUUM INTO ?1", [part.to_str().ok_or("path is not Unicode")?])?;
    std::fs::rename(&part, file)?;
    Ok(())
}
