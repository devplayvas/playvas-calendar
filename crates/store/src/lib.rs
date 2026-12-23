//! Entries and settings in one SQLite file.
//!
//! Removed entries keep their row (`deleted`), and every row knows when it was last changed.
//! Sync between computers builds on both.
use playvas_calendar_core::{date::Date, note::Line};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub use rusqlite::Error;
pub type Result<T> = std::result::Result<T, Error>;

const VERSION: i32 = 1;
const UNDO_LIMIT: usize = 100;
const BACKUPS: usize = 7;
/// Colour of new entries.
pub const COLOR: u8 = 4;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Entry {
    pub id: String,
    pub date: Date,
    pub line: Line,
    pub color: u8,
    sort: i64,
    deleted: bool,
}

/// Rows before and after one action. `None` = the row did not exist.
type Change = Vec<(Option<Entry>, Entry)>;

pub struct Store { db: Connection, path: PathBuf, undo: Vec<Change>, redo: Vec<Change> }

const COLUMNS: &str = "id, day, minute, title, done, color, sort, deleted";
fn entry(r: &Row) -> Result<Entry> {
    let minute: Option<u16> = r.get(2)?;
    Ok(Entry {
        id: r.get(0)?,
        date: Date::from_number(r.get(1)?),
        line: Line { time: minute.map(|m| ((m / 60 % 24) as u8, (m % 60) as u8)), title: r.get(3)?, done: r.get(4)? },
        color: r.get(5)?, sort: r.get(6)?, deleted: r.get(7)?,
    })
}
fn write(t: &Transaction, e: &Entry) -> Result<()> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    t.prepare_cached("INSERT INTO entry (id, day, minute, title, done, color, sort, deleted, changed) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
        ON CONFLICT (id) DO UPDATE SET day = ?2, minute = ?3, title = ?4, done = ?5, color = ?6, sort = ?7, deleted = ?8, changed = ?9")?
        .execute(params![e.id, e.date.number(), e.line.time.map(|(h, m)| h as u16 * 60 + m as u16), e.line.title, e.line.done, e.color, e.sort, e.deleted, now])?;
    Ok(())
}

/// Finds the entry each line continues: unchanged lines first, then lines with the same title.
/// Any other line continues the entry at its place, right after the one above it. A line written elsewhere is new.
pub fn match_lines(old: &[Entry], lines: &[Line]) -> Vec<Option<usize>> {
    let mut from: Vec<Option<usize>> = vec![None; lines.len()];
    let mut free = vec![true; old.len()];
    let same: [fn(&Line, &Line) -> bool; 2] = [|a, b| a == b, |a, b| a.title == b.title];
    for same in same {
        for (i, line) in lines.iter().enumerate() {
            if from[i].is_none() && let Some(k) = (0..old.len()).find(|&k| free[k] && same(&old[k].line, line)) { from[i] = Some(k); free[k] = false }
        }
    }
    let mut next = 0;
    for f in &mut from {
        if f.is_none() && free.get(next) == Some(&true) { *f = Some(next); free[next] = false }
        if let Some(k) = f { next = *k + 1 }
    }
    from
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
        if version == 0 {
            let t = db.transaction()?;
            t.execute_batch("
                CREATE TABLE entry (id TEXT PRIMARY KEY, day INTEGER NOT NULL, minute INTEGER, title TEXT NOT NULL, done INTEGER,
                    color INTEGER NOT NULL, sort INTEGER NOT NULL, deleted INTEGER NOT NULL, changed INTEGER NOT NULL) STRICT;
                CREATE INDEX entry_day ON entry (day);
                CREATE TABLE setting (key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;")?;
            t.pragma_update(None, "user_version", VERSION)?;
            t.commit()?;
        }
        Ok(Store { db, path: path.into(), undo: Vec::new(), redo: Vec::new() })
    }

    /// Entries from `from` to `to`, both included, in the order they are shown.
    pub fn range(&self, from: Date, to: Date) -> Result<Vec<Entry>> {
        self.db.prepare_cached(&format!("SELECT {COLUMNS} FROM entry WHERE day BETWEEN ?1 AND ?2 AND deleted = 0 ORDER BY day, sort, id"))?
            .query_map([from.number(), to.number()], entry)?.collect()
    }
    fn get(&self, id: &str) -> Result<Option<Entry>> {
        self.db.prepare_cached(&format!("SELECT {COLUMNS} FROM entry WHERE id = ?1"))?.query_row([id], entry).optional()
    }

    /// Applies the edited text of a day. `base` = the entries as they were when editing began.
    /// Only what the user changed is written, so changes made elsewhere in the meantime are kept.
    /// Lines that stay keep their identity and colour.
    pub fn set_day(&mut self, date: Date, base: &[Entry], lines: &[Line]) -> Result<bool> {
        let now = self.range(date, date)?;
        let from = match_lines(base, lines);
        // The day as it will be: state before, state after
        let mut day: Vec<(Option<Entry>, Entry)> = Vec::new();
        for (line, k) in lines.iter().zip(&from) {
            let Some(was) = k.map(|k| &base[k]) else {
                day.push((None, Entry { id: self.new_id()?, date, line: line.clone(), color: COLOR, sort: -1, deleted: false }));
                continue;
            };
            let before = match now.iter().find(|e| e.id == was.id) {
                Some(e) => e.clone(),
                None if was.line == *line => continue, // removed elsewhere and not touched here
                None => self.get(&was.id)?.unwrap_or_else(|| was.clone()),
            };
            let mut after = Entry { deleted: false, date, ..before.clone() };
            if line.title != was.line.title { after.line.title = line.title.clone() }
            if line.time != was.line.time { after.line.time = line.time }
            if line.done != was.line.done { after.line.done = line.done }
            day.push((Some(before), after));
        }
        day.extend(now.iter().filter(|e| !base.iter().any(|b| b.id == e.id)).map(|e| (Some(e.clone()), e.clone())));
        // Positions stay as they are while they are in order
        let mut sort = Vec::new();
        for (before, _) in &day {
            let last = sort.last().copied().unwrap_or(-1);
            sort.push(before.as_ref().map_or(last + 1, |e| e.sort));
        }
        if !sort.is_sorted_by(|a, b| a < b) { sort = (0..day.len() as i64).collect() }
        for (d, s) in day.iter_mut().zip(sort) { d.1.sort = s }
        let mut change: Change = day.into_iter().filter(|(before, after)| before.as_ref() != Some(after)).collect();
        let gone = |k: &usize| !from.contains(&Some(*k));
        change.extend((0..base.len()).filter(gone).filter_map(|k| now.iter().find(|e| e.id == base[k].id)).map(|e| (Some(e.clone()), Entry { deleted: true, ..e.clone() })));
        self.apply(change)
    }
    pub fn set_done(&mut self, id: &str, done: bool) -> Result<bool> { self.edit(id, |e| e.line.done = Some(done)) }
    pub fn set_color(&mut self, id: &str, color: u8) -> Result<bool> { self.edit(id, |e| e.color = color) }
    pub fn remove(&mut self, id: &str) -> Result<bool> { self.edit(id, |e| e.deleted = true) }

    /// Moves an entry to another day: with a time before the first later one, otherwise to the end.
    pub fn move_to(&mut self, id: &str, date: Date) -> Result<bool> {
        let Some(before) = self.get(id)?.filter(|e| !e.deleted && e.date != date) else { return Ok(false) };
        let there = self.range(date, date)?;
        let later = |e: &Entry| before.line.time.is_some_and(|t| e.line.time.is_some_and(|o| o > t));
        let at = there.iter().position(later).unwrap_or(there.len());
        let mut last = at.checked_sub(1).map_or(0, |i| there[i].sort + 1);
        let mut change = vec![(Some(before.clone()), Entry { date, sort: last, ..before })];
        // Entries after it make room as far as needed
        for e in &there[at..] {
            if e.sort > last { break }
            last += 1;
            change.push((Some(e.clone()), Entry { sort: last, ..e.clone() }));
        }
        self.apply(change)
    }

    fn edit(&mut self, id: &str, f: impl Fn(&mut Entry)) -> Result<bool> {
        let Some(before) = self.get(id)?.filter(|e| !e.deleted) else { return Ok(false) };
        let mut after = before.clone();
        f(&mut after);
        if after == before { return Ok(false) }
        self.apply(vec![(Some(before), after)])
    }
    fn new_id(&self) -> Result<String> { self.db.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0)) }

    /// Writes all rows or none. Returns whether anything changed.
    fn apply(&mut self, change: Change) -> Result<bool> {
        if change.is_empty() { return Ok(false) }
        self.write_all(change.iter().map(|c| c.1.clone()))?;
        self.redo.clear();
        self.undo.push(change);
        if self.undo.len() > UNDO_LIMIT { self.undo.remove(0); }
        Ok(true)
    }
    fn write_all(&mut self, rows: impl Iterator<Item = Entry>) -> Result<()> {
        let t = self.db.transaction()?;
        for e in rows { write(&t, &e)? }
        t.commit()
    }
    pub fn can_undo(&self) -> bool { !self.undo.is_empty() }
    pub fn can_redo(&self) -> bool { !self.redo.is_empty() }
    /// Takes back the last action and returns the day to look at.
    pub fn undo(&mut self) -> Result<Option<Date>> {
        let Some(change) = self.undo.last().cloned() else { return Ok(None) };
        self.write_all(change.iter().map(|(before, after)| before.clone().unwrap_or(Entry { deleted: true, ..after.clone() })))?;
        self.redo.extend(self.undo.pop());
        Ok(change.first().map(|(before, after)| before.as_ref().unwrap_or(after).date))
    }
    pub fn redo(&mut self) -> Result<Option<Date>> {
        let Some(change) = self.redo.last().cloned() else { return Ok(None) };
        self.write_all(change.iter().map(|c| c.1.clone()))?;
        self.undo.extend(self.redo.pop());
        Ok(change.first().map(|c| c.1.date))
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
        std::fs::create_dir_all(&folder)?;
        // Written under another name first, so that a file with the final name is always complete
        let part = file.with_extension("part");
        if part.exists() { std::fs::remove_file(&part)? }
        self.db.execute("VACUUM INTO ?1", [part.to_str().ok_or("path is not Unicode")?])?;
        std::fs::rename(&part, &file)?;
        let mut all: Vec<PathBuf> = std::fs::read_dir(&folder)?.filter_map(|f| Some(f.ok()?.path()))
            .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("calendar-") && n.ends_with(".db") && n.len() == 20)).collect();
        // Dates after today come from a clock that was wrong and must not push out the others
        let future = |p: &PathBuf| *p > file;
        all.sort_by(|a, b| (!future(a), a).cmp(&(!future(b), b)));
        for old in all.iter().rev().skip(BACKUPS) { std::fs::remove_file(old)? }
        Ok(true)
    }
}
