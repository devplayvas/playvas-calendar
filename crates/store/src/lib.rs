//! Entries and settings in one SQLite file.
//!
//! Removed entries keep their row (`deleted`), and every row knows when it was last changed.
//! Sync between computers (`sync`) builds on both.
//!
//! An entry that repeats is one row with a rule. A day that differs from the rule has a row of its own,
//! which names the entry (`series`) and the day the rule gives (`origin`).
use playvas_calendar_core::{date::Date, more::{More, Sign}, note::{Line, MORNING, REMIND_MOST}, repeat::Repeat, style::Style};
use rusqlite::{Connection, OptionalExtension, Row as Found, Transaction, params, types::Type};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

mod change;
mod decor;
mod exchange;
mod look;
mod own;
pub mod sync;
mod todo;
mod trash;
pub use change::Scope;
use decor::Day;
pub use own::Made;
pub use exchange::Count;
pub use look::{Kind, Match};
pub use todo::Todo;
pub use trash::{KEPT, Trashed};
pub use rusqlite::Error;
pub type Result<T> = std::result::Result<T, Error>;

const VERSION: i32 = 6;
const UNDO_LIMIT: usize = 100;
const BACKUPS: usize = 7;
/// Copies kept of what was there before a restore.
const BEFORE: usize = 5;
/// Colour of new entries, unless another one is chosen.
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
    pub more: More,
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
    /// Nothing the user removed: taken back, moved elsewhere, or no longer kept. The trash does not list it.
    Gone = 3,
}
/// A stored row.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Row {
    id: String,
    /// First day. The first day of `line.span`, if there is one.
    date: Date,
    line: Line,
    more: More,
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
    fn single(self) -> Entry { Entry { id: self.id, origin: None, date: self.date, line: self.line, more: self.more, color: self.color, sort: self.sort } }
    /// One day of this repeating entry.
    fn day(&self, origin: Date, shown: Date) -> Entry {
        let mut r = self.clone();
        r.put(shown);
        Entry { origin: Some(origin), ..r.single() }
    }
}

/// Rows before and after one action. `None` = the row did not exist.
#[derive(Clone)]
struct Change { rows: Vec<(Option<Row>, Row)>, todos: Vec<(Option<Todo>, Todo)>, /// What is put on days.
    decor: Vec<(Option<Day>, Day)>, /// The day to look at after undo and after redo.
    days: Option<(Date, Date)>, /// Entries that are found under another key afterwards.
    keys: Vec<(Key, Key)> }

pub struct Store { /// Colour of new entries.
    pub color: u8, /// Milliseconds added to the clock of the computer. For tests.
    pub ahead: i64, db: Connection, path: PathBuf, undo: Vec<Change>, redo: Vec<Change> }

const COLUMNS: &str = "id, day, minute, title, done, color, sort, deleted, last, repeat, remind, series, origin, dday, until, place, link, memo, mark, style";
fn row(r: &Found) -> Result<Row> {
    let wrong = |column, what: &str| Error::FromSqlConversionFailure(column, Type::Text, what.into());
    let date = |column| Ok::<_, Error>(r.get::<_, Option<i32>>(column)?.map(Date::from_number));
    let clock = |column| Ok::<_, Error>(r.get::<_, Option<u16>>(column)?.map(|m| ((m / 60 % 24) as u8, (m % 60) as u8)));
    let day = Date::from_number(r.get(1)?);
    let repeat = r.get::<_, Option<String>>(9)?.map(|c| Repeat::from_code(&c).ok_or_else(|| wrong(9, "unknown rule"))).transpose()?;
    let remind: String = r.get(10)?;
    Ok(Row {
        id: r.get(0)?,
        date: day,
        line: Line {
            time: clock(2)?, title: r.get(3)?, done: r.get(4)?,
            span: date(8)?.map(|last| (day, last)), repeat,
            remind: remind.split(',').filter(|m| !m.is_empty()).map(|m| m.parse().map_err(|_| wrong(10, "unknown reminder"))).collect::<Result<_>>()?,
            dday: r.get(13)?,
        },
        more: More { until: clock(14)?, place: r.get(15)?, link: r.get(16)?, memo: r.get(17)?, sign: r.get::<_, Option<u8>>(18)?.and_then(Sign::from_number), style: Style::from_code(&r.get::<_, String>(19)?) },
        color: r.get(5)?, sort: r.get(6)?,
        state: match r.get(7)? { 0 => State::Live, 2 => State::Skipped, 3 => State::Gone, _ => State::Deleted },
        of: r.get::<_, Option<String>>(11)?.zip(date(12)?),
    })
}
fn write(t: &Transaction, r: &Row, now: i64) -> Result<()> {
    let (l, more) = (&r.line, &r.more);
    let minutes = |t: Option<(u8, u8)>| t.map(|(h, m)| h as u16 * 60 + m as u16);
    let remind = l.remind.iter().map(u16::to_string).collect::<Vec<_>>().join(",");
    t.prepare_cached("INSERT INTO entry (id, day, minute, title, done, color, sort, deleted, last, repeat, remind, series, origin, changed, dday, until, place, link, memo, mark, style)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)
        ON CONFLICT (id) DO UPDATE SET day = ?2, minute = ?3, title = ?4, done = ?5, color = ?6, sort = ?7, deleted = ?8, last = ?9, repeat = ?10, remind = ?11, series = ?12, origin = ?13, changed = ?14, dday = ?15,
        until = ?16, place = ?17, link = ?18, memo = ?19, mark = ?20, style = ?21")?
        .execute(params![r.id, r.date.number(), minutes(l.time), l.title, l.done, r.color, r.sort, r.state as i32, l.span.map(|s| s.1.number()),
            l.repeat.as_ref().map(Repeat::code), remind, r.of.as_ref().map(|o| &o.0), r.of.as_ref().map(|o| o.1.number()), now, l.dday,
            minutes(more.until), more.place, more.link, more.memo, more.sign.map(|s| s as u8), more.style.code()])?;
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
            if version < 2 {
                t.execute_batch("
                    ALTER TABLE entry ADD COLUMN last INTEGER;
                    ALTER TABLE entry ADD COLUMN repeat TEXT;
                    ALTER TABLE entry ADD COLUMN remind TEXT NOT NULL DEFAULT '';
                    ALTER TABLE entry ADD COLUMN series TEXT;
                    ALTER TABLE entry ADD COLUMN origin INTEGER;
                    CREATE INDEX entry_repeat ON entry (id) WHERE repeat IS NOT NULL;
                    CREATE INDEX entry_series ON entry (series, origin) WHERE series IS NOT NULL;
                    CREATE TABLE snooze (id TEXT NOT NULL, origin INTEGER NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (id, origin)) STRICT;")?;
            }
            if version < 3 {
                t.execute_batch("
                    ALTER TABLE entry ADD COLUMN dday INTEGER NOT NULL DEFAULT 0;
                    CREATE INDEX entry_dday ON entry (id) WHERE dday = 1;")?;
            }
            // `off` is for days off. In `todo`, `done` is the day it was done on.
            if version < 4 { t.execute_batch("
                ALTER TABLE entry ADD COLUMN until INTEGER;
                ALTER TABLE entry ADD COLUMN place TEXT NOT NULL DEFAULT '';
                ALTER TABLE entry ADD COLUMN link TEXT NOT NULL DEFAULT '';
                ALTER TABLE entry ADD COLUMN memo TEXT NOT NULL DEFAULT '';
                ALTER TABLE entry ADD COLUMN mark INTEGER;
                ALTER TABLE entry ADD COLUMN off INTEGER NOT NULL DEFAULT 0;
                CREATE TABLE todo (id TEXT PRIMARY KEY, title TEXT NOT NULL, done INTEGER, color INTEGER, sort INTEGER NOT NULL,
                    deleted INTEGER NOT NULL, changed INTEGER NOT NULL) STRICT;")?; }
            // In `decor`, `day` is a day, one of every month, or month * 100 + day of every year. `theme` is for those the user makes.
            if version < 5 { t.execute_batch("
                ALTER TABLE entry ADD COLUMN style TEXT NOT NULL DEFAULT '';
                ALTER TABLE todo ADD COLUMN style TEXT NOT NULL DEFAULT '';
                CREATE TABLE decor (every INTEGER NOT NULL, day INTEGER NOT NULL, color INTEGER, part INTEGER NOT NULL, sticker TEXT NOT NULL,
                    deleted INTEGER NOT NULL, changed INTEGER NOT NULL, PRIMARY KEY (every, day)) STRICT;
                CREATE TABLE theme (id TEXT PRIMARY KEY, name TEXT NOT NULL, value TEXT NOT NULL, deleted INTEGER NOT NULL, changed INTEGER NOT NULL) STRICT;")?; }
            // For sync: what is known of each row, the files that were read, the computers, texts that were replaced, and its own state
            t.execute_batch("
                CREATE TABLE base (kind TEXT NOT NULL, id TEXT NOT NULL, data TEXT NOT NULL, due INTEGER NOT NULL, held TEXT, PRIMARY KEY (kind, id)) STRICT;
                CREATE INDEX base_due ON base (kind, id) WHERE due > 0;
                CREATE TABLE seen (device TEXT NOT NULL, number INTEGER NOT NULL, mark TEXT NOT NULL, PRIMARY KEY (device, number, mark)) STRICT;
                CREATE TABLE device (id TEXT PRIMARY KEY, name TEXT NOT NULL, at INTEGER NOT NULL) STRICT;
                CREATE TABLE lost (kind TEXT NOT NULL, id TEXT NOT NULL, part TEXT NOT NULL, at INTEGER NOT NULL, value TEXT NOT NULL, kept INTEGER NOT NULL, PRIMARY KEY (kind, id, part, at)) STRICT;
                CREATE TABLE sync (key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;")?;
            t.pragma_update(None, "user_version", VERSION)?;
            t.commit()?;
        }
        Ok(Store { color: COLOR, ahead: 0, db, path: path.into(), undo: Vec::new(), redo: Vec::new() })
    }

    /// Milliseconds since 1970.
    fn now(&self) -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64) + self.ahead }
    fn rows(&self, which: &str, values: impl rusqlite::Params) -> Result<Vec<Row>> {
        self.db.prepare_cached(&format!("SELECT {COLUMNS} FROM entry WHERE {which}"))?.query_map(values, row)?.collect()
    }
    /// Entries shown on at least one day from `from` to `to`, both included, in the order they are shown.
    /// An entry that covers several days is returned once.
    pub fn range(&self, from: Date, to: Date) -> Result<Vec<Entry>> {
        let early = from.add(-playvas_calendar_core::note::LONGEST);
        let series = self.series()?;
        let mut out = Vec::new();
        for r in self.rows("day BETWEEN ?1 AND ?2 AND repeat IS NULL AND deleted = 0", [early.number(), to.number()])? {
            if r.line.span.map_or(r.date, |s| s.1) >= from { out.push(shown(r, &series)) }
        }
        let own: HashSet<(String, i32)> = self.db.prepare_cached("SELECT series, origin FROM entry WHERE series IS NOT NULL AND deleted IN (0, 2) AND origin BETWEEN ?1 AND ?2")?
            .query_map([early.add(-SHIFT).number(), to.number()], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_>>()?;
        for s in series.values() {
            let Some(rule) = &s.line.repeat else { continue };
            for (origin, day) in rule.days(s.date, from.add(-s.length()), to) {
                if own.is_empty() || !own.contains(&(s.id.clone(), origin.number())) { out.push(s.day(origin, day)) }
            }
        }
        Ok(arrange(out))
    }
    /// Whether nothing was ever kept: no entry and nothing to do.
    pub fn is_empty(&self) -> Result<bool> { self.db.query_row("SELECT NOT EXISTS (SELECT 1 FROM entry WHERE deleted = 0) AND NOT EXISTS (SELECT 1 FROM todo WHERE deleted = 0) AND NOT EXISTS (SELECT 1 FROM decor WHERE deleted = 0)", [], |r| r.get(0)) }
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
    fn own(&self, series: &str, origin: Date) -> Result<Option<Row>> { Ok(self.rows("series = ?1 AND origin = ?2 AND deleted IN (0, 2)", params![series, origin.number()])?.pop()) }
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
        if change.rows.is_empty() && change.todos.is_empty() && change.decor.is_empty() { return Ok(false) }
        self.write_all(change.rows.iter().map(|c| c.1.clone()), change.todos.iter().map(|c| c.1.clone()), change.decor.iter().map(|c| c.1.clone()), &change.keys)?;
        self.redo.clear();
        self.undo.push(change);
        if self.undo.len() > UNDO_LIMIT { self.undo.remove(0); }
        Ok(true)
    }
    fn write_all(&mut self, rows: impl Iterator<Item = Row>, todos: impl Iterator<Item = Todo>, decor: impl Iterator<Item = Day>, keys: &[(Key, Key)]) -> Result<()> {
        // The same for all, which tells what was removed together
        let now = self.now();
        let t = self.db.transaction()?;
        for r in rows { write(&t, &r, now)? }
        for r in todos { todo::write(&t, &r, now)? }
        for r in decor { decor::write(&t, &r, now)? }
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
        // What was new and has not been told to anyone was never there
        let known = |kind: &str, id: &str| self.db.prepare_cached("SELECT 1 FROM base WHERE kind = ?1 AND id = ?2")?.exists([kind, id]);
        let (mut rows, mut todos, mut decor, mut never) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for (before, after) in &change.rows {
            match before {
                Some(b) => rows.push(b.clone()),
                None if known("entry", &after.id)? => rows.push(self.as_before(after, &change)?),
                None => never.push(("DELETE FROM entry WHERE id = ?1", after.id.clone())),
            }
        }
        for (before, after) in &change.todos {
            match before {
                Some(b) => todos.push(b.clone()),
                None if known("todo", &after.id)? => todos.push(Todo { state: State::Gone, ..after.clone() }),
                None => never.push(("DELETE FROM todo WHERE id = ?1", after.id.clone())),
            }
        }
        for (before, after) in &change.decor {
            let id = format!("{}:{}", after.every as u8, after.day);
            match before {
                Some(b) => decor.push(b.clone()),
                None if known("decor", &id)? => decor.push(Day { decor: Default::default(), ..after.clone() }),
                None => never.push(("DELETE FROM decor WHERE every || ':' || day = ?1", id)),
            }
        }
        self.with_days(&mut rows)?;
        self.write_all(rows.into_iter(), todos.into_iter(), decor.into_iter(), &back)?;
        for (how, id) in never { self.db.execute(how, [id])?; }
        self.redo.extend(self.undo.pop());
        Ok(change.days.map(|d| d.0))
    }
    /// Days that stayed as rows after they were taken back go with their entry.
    fn with_days(&self, rows: &mut Vec<Row>) -> Result<()> {
        // Its entry was removed elsewhere in the meantime
        for n in 0..rows.len() {
            let Some((series, _)) = rows[n].of.clone().filter(|_| rows[n].state == State::Live) else { continue };
            let of = match rows.iter().find(|r| r.id == series) { Some(r) => Some(r.clone()), None => self.get(&series)? };
            if let Some(of) = of && of.state != State::Live && of.line.repeat.is_some() { rows[n].state = of.state }
        }
        let gone: Vec<(String, State)> = rows.iter().filter(|r| r.of.is_none() && (r.state != State::Live || r.line.repeat.is_none())).map(|r| (r.id.clone(), if r.state == State::Live { State::Gone } else { r.state })).collect();
        for (id, state) in gone {
            let days = self.rows("series = ?1 AND deleted = 0", [&id])?;
            for d in days { if !rows.iter().any(|r| r.id == d.id) { rows.push(Row { state, ..d }) } }
        }
        Ok(())
    }
    /// A new row that another computer may know, after it was taken back. A single day is as its entry again:
    /// what was changed for it elsewhere stays.
    fn as_before(&self, after: &Row, change: &Change) -> Result<Row> {
        let gone = Row { state: State::Gone, ..after.clone() };
        let Some((series, origin)) = &after.of else { return Ok(gone) };
        let entry = match change.rows.iter().find(|r| r.1.id == *series) { Some((before, _)) => before.clone(), None => self.get(series)? };
        let Some((entry, rule)) = entry.filter(|r| r.state == State::Live).and_then(|r| { let rule = r.line.repeat.clone()?; Some((r, rule)) }) else { return Ok(gone) };
        let Some((_, shown)) = rule.days(entry.date, *origin, origin.add(SHIFT)).into_iter().find(|d| d.0 == *origin) else { return Ok(gone) };
        let mut r = Row { id: after.id.clone(), of: after.of.clone(), ..entry };
        r.line.repeat = None;
        r.put(shown);
        Ok(r)
    }
    pub fn redo(&mut self) -> Result<Option<Date>> {
        let Some(change) = self.redo.last().cloned() else { return Ok(None) };
        let mut rows: Vec<Row> = change.rows.into_iter().map(|c| c.1).collect();
        self.with_days(&mut rows)?;
        self.write_all(rows.into_iter(), change.todos.into_iter().map(|c| c.1), change.decor.into_iter().map(|c| c.1), &change.keys)?;
        self.undo.extend(self.redo.pop());
        Ok(change.days.map(|d| d.1))
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        self.db.prepare_cached("SELECT value FROM setting WHERE key = ?1")?.query_row([key], |r| r.get(0)).optional()
    }
    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.db.prepare_cached("INSERT INTO setting (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = ?2 WHERE value <> ?2")?.execute([key, value])?;
        Ok(())
    }

    /// One copy per day next to the file, the newest seven are kept. Nothing is copied while there are no entries.
    /// `again` = also when there is one of today, which is replaced.
    pub fn backup(&self, today: Date, again: bool) -> std::result::Result<bool, Box<dyn std::error::Error>> {
        let folder = self.path.with_file_name("backup");
        let (y, m, d) = today.ymd();
        let file = folder.join(format!("calendar-{y:04}{m:02}{d:02}.db"));
        let empty: bool = self.db.query_row("SELECT NOT EXISTS (SELECT 1 FROM entry) AND NOT EXISTS (SELECT 1 FROM todo) AND NOT EXISTS (SELECT 1 FROM decor) AND NOT EXISTS (SELECT 1 FROM setting WHERE key = 'memo' AND value <> '')", [], |r| r.get(0))?;
        if empty || (!again && file.exists()) { return Ok(false) }
        copy(&self.db, &file)?;
        let mut all: Vec<PathBuf> = std::fs::read_dir(&folder)?.filter_map(|f| Some(f.ok()?.path()))
            .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("calendar-") && n.ends_with(".db") && n.len() == 20)).collect();
        // Dates after today come from a clock that was wrong and must not push out the others
        let future = |p: &PathBuf| *p > file;
        all.sort_by(|a, b| (!future(a), a).cmp(&(!future(b), b)));
        for old in all.iter().rev().skip(BACKUPS) { std::fs::remove_file(old)? }
        Ok(true)
    }
    pub fn backup_folder(&self) -> PathBuf { self.path.with_file_name("backup") }
    /// Copies that can be restored, the newest first. Those made before a restore come last.
    pub fn backups(&self) -> Vec<Backup> {
        let read = |file: PathBuf| {
            let n = file.file_name()?.to_str()?.strip_prefix("calendar-")?.strip_suffix(".db")?;
            let (n, before) = n.strip_prefix("before-").map_or((n, false), |n| (n, true));
            if n.len() != if before { 12 } else { 8 } || !n.bytes().all(|b| b.is_ascii_digit()) { return None }
            let part = |a: usize, b: usize| n[a..b].parse::<u32>().ok();
            let day = Date::new(part(0, 4)? as i32, part(4, 6)?, part(6, 8)?)?;
            let before = if before { Some((part(8, 10)?, part(10, 12)?)) } else { None };
            Some(Backup { day, before, file })
        };
        let files = std::fs::read_dir(self.backup_folder()).into_iter().flatten().filter_map(|f| Some(f.ok()?.path()));
        let mut all: Vec<_> = files.filter_map(read).collect();
        all.sort_by_key(|c| (c.before.is_some(), std::cmp::Reverse((c.day, c.before))));
        all
    }
    /// Copies the entries of now before others take their place, unless a copy that stays has the same ones:
    /// trying one copy after another must not push out what was there at first. The copy of today can still be replaced.
    fn keep_before(&self, minute: i64, keep: &impl Fn(&str) -> bool) -> std::result::Result<(), Box<dyn std::error::Error>> {
        let (today, now) = (Date::from_number(minute.div_euclid(1440) as i32), contents(&self.db, keep)?);
        let same = |c: &Backup| Connection::open_with_flags(&c.file, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).and_then(|db| contents(&db, keep)).is_ok_and(|c| c == now);
        if self.backups().iter().filter(|c| c.before.is_some() || c.day != today).any(same) { return Ok(()) }
        let name = |minute: i64| {
            let ((y, m, d), t) = (Date::from_number(minute.div_euclid(1440) as i32).ymd(), minute.rem_euclid(1440));
            self.backup_folder().join(format!("calendar-before-{y:04}{m:02}{d:02}{:02}{:02}.db", t / 60, t % 60))
        };
        let file = (minute..).map(name).find(|f| !f.exists()).ok_or("no name is left")?;
        copy(&self.db, &file)?;
        // The new one stays, also when the clock was wrong before
        for old in self.backups().iter().filter(|c| c.before.is_some() && c.file != file).skip(BEFORE - 1) { std::fs::remove_file(&old.file)? }
        Ok(())
    }
    /// The file could not be opened again after a restore. It is complete, but only a new start reads it.
    pub fn lost(&self) -> bool { self.db.path().is_none_or(str::is_empty) }
    /// Takes the entries of a copy. Those of now are copied first, and settings that `keep` accepts stay as they are.
    /// `minute` = now, counted from 1970 in local time.
    pub fn restore(&mut self, file: &Path, minute: i64, keep: impl Fn(&str) -> bool) -> std::result::Result<(), Box<dyn std::error::Error>> {
        // A copy of the copy, so that it stays as it is, brought to the current version and checked before anything is replaced
        let new = self.path.with_extension("restore");
        if new.exists() { std::fs::remove_file(&new)? }
        std::fs::copy(file, &new)?;
        let check = || -> std::result::Result<(), Box<dyn std::error::Error>> {
            let db = Connection::open(&new)?;
            let state: String = db.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
            let version: i32 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
            if state != "ok" || version < 1 { return Err("not a calendar file".into()) }
            drop(db);
            let store = Store::open(&new)?;
            store.db.execute("DELETE FROM snooze", [])?;
            for (key, _) in store.settings()?.iter().filter(|s| keep(&s.0)) { store.db.execute("DELETE FROM setting WHERE key = ?1", [key])?; }
            for (key, value) in self.settings()?.iter().filter(|s| keep(&s.0)) { store.set_setting(key, value)? }
            // Themes are settings too
            store.db.execute("DELETE FROM theme", [])?;
            for (id, name, value, deleted, changed) in self.db.prepare("SELECT id, name, value, deleted, changed FROM theme ORDER BY rowid")?.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?, r.get::<_, i64>(4)?)))?.collect::<Result<Vec<_>>>()? {
                store.db.execute("INSERT INTO theme (id, name, value, deleted, changed) VALUES (?1, ?2, ?3, ?4, ?5)", params![id, name, value, deleted, changed])?;
            }
            self.hand_over(&store.db)?;
            store.range(Date::from_number(0), Date::from_number(0))?;
            store.db.close().map_err(|e| e.1)?;
            Ok(())
        };
        let done = check().and_then(|_| self.keep_before(minute, &keep));
        if let Err(e) = done { let _ = std::fs::remove_file(&new); return Err(e) }
        let (color, ahead) = (self.color, self.ahead);
        // The file can only be replaced while it is closed
        self.db = Connection::open_in_memory()?;
        let replaced = again(|| std::fs::rename(&new, &self.path));
        *self = Store { color, ahead, ..again(|| Store::open(&self.path))? };
        if replaced.is_err() { let _ = std::fs::remove_file(&new); }
        Ok(replaced?)
    }
    fn settings(&self) -> Result<Vec<(String, String)>> { self.db.prepare("SELECT key, value FROM setting")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect() }
}

/// A copy in the folder for backups.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Backup { pub day: Date, /// Hour and minute, when it was made before a restore.
    pub before: Option<(u32, u32)>, pub file: PathBuf }

/// Tries for up to two seconds. Other programs may hold a file for a moment.
fn again<T, E>(f: impl Fn() -> std::result::Result<T, E>) -> std::result::Result<T, E> {
    for _ in 0..20 { if let Ok(t) = f() { return Ok(t) } std::thread::sleep(std::time::Duration::from_millis(100)) }
    f()
}
/// Everything a restore replaces.
fn contents(db: &Connection, keep: &impl Fn(&str) -> bool) -> Result<Vec<Vec<rusqlite::types::Value>>> {
    let all = |sql: &str| -> Result<Vec<Vec<rusqlite::types::Value>>> {
        let mut q = db.prepare(sql)?;
        let n = q.column_count();
        q.query_map([], |r| (0..n).map(|i| r.get(i)).collect())?.collect()
    };
    // Copies of the version before this one have no looks, which is the same as none
    let mut out = Vec::new();
    for t in ["entry", "todo"] {
        let styled: bool = db.query_row("SELECT EXISTS (SELECT 1 FROM pragma_table_info(?1) WHERE name = 'style')", [t], |r| r.get(0))?;
        out.extend(all(&format!("SELECT *{} FROM {t} ORDER BY id", if styled { "" } else { ", ''" }))?);
    }
    // A copy of an older version has none
    let has = |t: &str| db.query_row("SELECT EXISTS (SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = ?1)", [t], |r| r.get::<_, bool>(0));
    if has("decor")? { out.extend(all("SELECT * FROM decor ORDER BY 1, 2")?) }
    out.extend(all("SELECT key, value FROM setting ORDER BY key")?.into_iter().filter(|r| !matches!(&r[0], rusqlite::types::Value::Text(k) if keep(k))));
    Ok(out)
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
