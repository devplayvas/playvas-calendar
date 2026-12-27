//! Brings the calendars of several computers together, without a server of our own.
//!
//! Every computer writes files into a place that all of them reach, and only it writes and removes those. A file holds the
//! whole state of the rows that were changed (`.log`) or of all rows (`.all`, which takes the place of the files before it).
//! Every part of a row, such as its title or its time, knows when and where it was written, and the later one stays.
//! The order in which files are read does not matter, and neither does reading one twice.
//!
//! Parts are never forgotten, not even those that say nothing: otherwise an older value would come back from elsewhere.
//! A text that was cleared from the trash is kept as `null` with its time, so that the text itself is gone.
//! A single day of a repeating entry keeps only what was changed for that day. All else follows the entry (`Kind::whole`).
//!
//! What was last known of a row is in the table `base`. The difference to the row itself is what the user did since then,
//! so nothing else in this crate has to know about sync.
mod folder;
pub mod google;
mod parts;
pub use folder::Folder;
use crate::*;
use parts::{Fields, KINDS, Kind, SHIFTED, Say};
use rusqlite::types::Value as Cell;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// Files of one computer before they are put together into one.
const MOST: usize = 64;
/// Larger files are not read.
pub const LARGEST: u64 = 64 << 20;
const PICTURES: &str = "photos";
const HEAD: &str = "PLAYVAS-CALENDAR 1\n";
/// Days after which everything is written again. A file that was damaged on its way does not matter for longer.
const AGAIN: i64 = 7;
const DAY: i64 = 86_400_000;
/// Days that a text is kept which another computer has replaced.
const LOST: i64 = 30;
/// Days that a picture stays without a theme.
const SPARE: i64 = 3;
/// Milliseconds that a time in a file may be ahead, about a hundred years. Later ones would leave no time for what comes after them.
const AHEAD: i64 = 100 * 365 * DAY;

/// Why a place could not be used.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Fail {
    /// It cannot be reached now.
    Away(String),
    /// The user has to sign in again.
    SignIn,
    /// There is no room left.
    Full,
}
pub type Reach<T> = std::result::Result<T, Fail>;
/// Where the files are. Names look like `0123456789abcdef/00000012-89abcdef.log`.
pub trait Place {
    fn list(&self) -> Reach<Vec<String>>;
    /// `None` = there is no such file any more, or it has not come completely.
    fn get(&self, name: &str) -> Reach<Option<Vec<u8>>>;
    /// Writes a new file. One that exists is never replaced.
    fn put(&self, name: &str, data: &[u8]) -> Reach<()>;
    fn remove(&self, name: &str) -> Reach<()>;
}

/// The computer, the number and the mark of a file, and whether it holds everything. The mark is chosen at random:
/// a computer that was set back to an earlier state may use a number again, for something else.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Name<'a> { device: &'a str, number: i64, mark: &'a str, whole: bool }
fn parse(name: &str) -> Option<Name<'_>> {
    let (device, file) = name.split_once('/')?;
    let (stem, kind) = file.split_once('.')?;
    let (number, mark) = stem.split_once('-')?;
    let whole = match kind { "all" => true, "log" => false, _ => return None };
    let hex = |s: &str| s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    (is_device(device) && number.len() == 8 && number.bytes().all(|b| b.is_ascii_digit()) && mark.len() == 8 && hex(mark)).then_some(())?;
    // Far more than there can be. Nobody has to count on from the last one
    Some(Name { device, number: number.parse().ok().filter(|n| *n < 90_000_000)?, mark, whole })
}
fn is_device(s: &str) -> bool { s.len() == 16 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) }

/// A picture of a theme, which never changes.
fn is_picture(name: &str) -> bool { name.strip_prefix(PICTURES).and_then(|n| n.strip_prefix('/')).and_then(|n| n.strip_suffix(".jpg")).is_some_and(|n| n.len() == 32 && n.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))) }

/// The files that were read or written before.
#[derive(Clone, Default, Debug)]
pub struct Known(HashSet<(String, i64, String)>);
impl Known {
    /// The files to read now. Those before one that holds everything are not needed.
    fn wanted<'a>(&self, names: &'a [String]) -> Vec<&'a String> {
        let mut from: HashMap<&str, i64> = HashMap::new();
        for n in names.iter().filter_map(|n| parse(n)).filter(|n| n.whole) { let f = from.entry(n.device).or_insert(0); *f = n.number.max(*f) }
        names.iter().filter(|n| parse(n).is_some_and(|n| n.number >= from.get(n.device).copied().unwrap_or(0) && !self.0.contains(&(n.device.into(), n.number, n.mark.into())))).collect()
    }
}
/// What was found in the place.
#[derive(Clone, Default, Debug)]
pub struct Found { names: Vec<String>, files: Vec<(String, Vec<u8>)>, /// Files that could not be read now.
    missing: usize }
/// Looks for files of other computers. This may take long and does not need the store.
pub fn fetch(place: &dyn Place, known: &Known) -> Reach<Found> {
    let names = place.list()?;
    let mut found = Found::default();
    for n in known.wanted(&names) { match place.get(n)? { Some(data) => found.files.push((n.clone(), data)), None => found.missing += 1 } }
    found.names = names;
    Ok(found)
}
/// What there is to do after files were read.
#[derive(Clone, Default, Debug)]
pub struct Step {
    /// Something is shown differently now.
    pub changed: bool,
    /// Files that could not be read. They are tried again.
    pub unread: usize,
    /// A newer version of the program wrote some of them.
    pub newer: bool,
    put: Option<(String, Vec<u8>)>,
    remove: Vec<String>,
    upto: i64,
    pictures: Vec<String>,
    /// Pictures that no theme has had for a while.
    unused: Vec<String>,
}
impl Found { /// Nothing was found that was not read before.
    pub fn is_empty(&self) -> bool { self.files.is_empty() } }
impl Step { pub fn is_empty(&self) -> bool { self.put.is_none() && self.remove.is_empty() } }
/// Writes what is new here. Afterwards the store has to know (`Store::sent`).
pub fn send(place: &dyn Place, step: &Step) -> Reach<()> {
    if let Some((name, data)) = &step.put { place.put(name, data)? }
    // Files that stay are removed the next time
    for n in &step.remove { let _ = place.remove(n); }
    Ok(())
}
/// Brings the pictures of themes to where they are missing. `used` = the files that the themes have, in `folder`.
/// Returns whether some have come.
pub fn exchange(place: &dyn Place, step: &Step, used: &[String], folder: &Path) -> Reach<bool> {
    let mut come = false;
    for u in used {
        let (name, file) = (format!("{PICTURES}/{u}"), folder.join(u));
        if !is_picture(&name) { continue }
        match (file.exists(), step.pictures.contains(&name)) {
            (true, false) => if let Ok(data) = std::fs::read(&file) { place.put(&name, &data)? },
            // One that has come only in part is taken the next time
            (false, true) => if let Some(data) = place.get(&name)?.filter(|d| d.starts_with(&[0xff, 0xd8]) && d.ends_with(&[0xff, 0xd9])) {
                let part = file.with_extension("part");
                let write = || { std::fs::create_dir_all(folder)?; std::fs::write(&part, data)?; std::fs::rename(&part, &file) };
                match write() { Ok(()) => come = true, Err(e) => { let _ = std::fs::remove_file(&part); eprintln!("picture not written: {e}") } }
            },
            _ => {}
        }
    }
    for n in step.unused.iter().filter(|n| !used.iter().any(|u| n.ends_with(u.as_str()))) { let _ = place.remove(n); }
    Ok(come)
}
/// A computer that takes part.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Device { pub name: String, /// This one.
    pub here: bool, /// Milliseconds since 1970 when it last wrote something.
    pub at: i64 }

/// The state of a row as it is kept and sent: parts written together stand together.
/// Many say nothing special and were written at once, which `true` stands for: all other parts are as they are without a word.
fn encode(kind: Option<&Kind>, fields: &Fields) -> Value {
    let plain = kind.map(Kind::plain).filter(|p| p.iter().all(|p| fields.contains_key(p.0))).unwrap_or_default();
    let mut count: BTreeMap<(i64, &str), usize> = BTreeMap::new();
    let is_plain = |name: &str, v: &Value| plain.iter().any(|p| p.0 == name && p.1 == *v);
    for (name, f) in fields { if is_plain(name, &f.0) { *count.entry((f.1, &f.2)).or_default() += 1 } }
    let rest = count.into_iter().max_by_key(|c| c.1).filter(|c| c.1 > 1).map(|c| c.0);
    let mut all: BTreeMap<(i64, &str), Map<String, Value>> = BTreeMap::new();
    for (name, (value, at, by)) in fields {
        let group = all.entry((*at, by)).or_default();
        if rest != Some((*at, by)) || !is_plain(name, value) { group.insert(name.clone(), value.clone()); }
    }
    all.into_iter().map(|((at, by), m)| if rest == Some((at, by)) { json!([at, by, m, true]) } else { json!([at, by, m]) }).collect()
}
fn decode(kind: Option<&Kind>, v: &Value) -> Option<Fields> {
    let (mut out, mut rest) = (Fields::new(), None);
    for g in v.as_array()? {
        let (at, by, m) = match g.as_array()?.as_slice() { [at, by, Value::Object(m)] => (at, by, m), [at, by, Value::Object(m), Value::Bool(true)] => { rest = Some((at.as_i64()?, by.as_str()?.to_string())); (at, by, m) } _ => return None };
        let (at, by) = (at.as_i64().filter(|a| (1..1 << 62).contains(a))?, by.as_str().filter(|b| is_device(b))?);
        for (name, value) in m { out.insert(name.clone(), (value.clone(), at, by.into())); }
    }
    if let (Some((at, by)), Some(kind)) = (rest, kind) { for (name, value) in kind.plain() { out.entry(name.to_string()).or_insert_with(|| (value.clone(), at, by.clone())); } }
    Some(out)
}
/// Which of two stays. The value decides only when a computer was set back and its clock as well. A text says more than that it was cleared.
fn rank(f: &(Value, i64, String)) -> (i64, &str, String) { (f.1, &f.2, if f.0.is_null() { String::new() } else { f.0.to_string() }) }
fn kind_of(name: &str) -> Option<&'static Kind> { KINDS.iter().find(|k| k.name == name) }
type Row3 = (String, String, Fields);
/// What a file says. `Err(true)` = a newer version wrote it.
fn read(device: &str, data: &[u8], now: i64) -> std::result::Result<(String, i64, Vec<Row3>), bool> {
    let text = std::str::from_utf8(data).map_err(|_| false)?;
    let Some(body) = text.strip_prefix(HEAD) else { return Err(text.starts_with("PLAYVAS-CALENDAR ")) };
    let v: Value = serde_json::from_str(body).map_err(|_| false)?;
    let all = || {
        if v["device"].as_str()? != device { return None }
        let rows = v["rows"].as_array()?.iter().map(|r| {
            let [kind, id, state] = r.as_array()?.as_slice() else { return None };
            let kind = kind.as_str()?;
            Some((kind.into(), id.as_str().filter(|i| i.len() <= 100)?.into(), decode(kind_of(kind), state).filter(|f| f.values().all(|f| f.1 >> SHIFTED < now + AHEAD))?))
        }).collect::<Option<_>>()?;
        Some((v["name"].as_str()?.chars().filter(|c| !c.is_control()).take(40).collect(), v["at"].as_i64()?, rows))
    };
    all().ok_or(false)
}

/// What was changed by files of others, for the actions that can be taken back.
#[derive(Default)]
struct Touched(HashSet<(&'static str, String)>);
impl Touched {
    fn meets(&self, c: &Change) -> bool {
        let has = |kind, id: &str| self.0.contains(&(kind, id.to_string()));
        c.rows.iter().any(|(a, b)| has("entry", &b.id) || a.iter().chain([b]).any(|r| r.of.as_ref().is_some_and(|o| has("entry", &o.0))))
            || c.todos.iter().any(|t| has("todo", &t.1.id)) || c.decor.iter().any(|d| has("decor", &format!("{}:{}", d.1.every as u8, d.1.day)))
    }
}

/// One exchange: the clock, and who writes.
struct Run<'a> { t: &'a Connection, me: String, clock: i64, now: i64, touched: Touched, /// Entries of which something is known that was not before.
    stirred: HashSet<String> }
type Known3 = (Fields, i64, Option<Map<String, Value>>);
impl Run<'_> {
    fn tick(&mut self) -> i64 { self.clock = (self.clock + 1).max(self.now << SHIFTED); self.clock }
    fn base(&self, kind: &str, id: &str) -> Result<Option<Known3>> {
        self.t.prepare_cached("SELECT data, due, held FROM base WHERE kind = ?1 AND id = ?2")?
            .query_row([kind, id], |r| Ok((stored(kind_of(kind), r.get(0)?), r.get(1)?, r.get::<_, Option<String>>(2)?.map(held_of)))).optional()
    }
    fn keep(&mut self, kind: &str, id: &str, fields: &Fields, due: i64, held: Option<&Map<String, Value>>) -> Result<()> {
        self.t.prepare_cached("INSERT INTO base (kind, id, data, due, held) VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (kind, id) DO UPDATE SET data = ?3, due = ?4, held = ?5")?
            .execute(params![kind, id, encode(kind_of(kind), fields).to_string(), due, held.map(|h| Value::Object(h.clone()).to_string())])?;
        if kind == "entry" { self.stirred.insert(id.into()); }
        Ok(())
    }

    /// What is known of the repeating entry of a row, as it is shown.
    fn entry_of(&self, fields: &Fields) -> Result<Option<Fields>> {
        let Some(id) = fields.get("of").and_then(|o| o.0.get(0)?.as_str()) else { return Ok(None) };
        Ok(self.base("entry", id)?.zip(kind_of("entry")).map(|(b, k)| k.whole(b.0, None)))
    }

    /// Takes down what the user changed since the last time.
    fn collect(&mut self) -> Result<()> {
        let before = self.clock;
        let stamp = self.tick();
        let mut some = false;
        // What came with a restored copy was changed then, not when it was written
        let restored = count(self.t, "restored")?;
        let say = Say { stamp, since: restored, me: self.me.clone() };
        for kind in KINDS {
            let (mut new, mut days) = (Vec::new(), Vec::new());
            kind.each(self.t, |id, row, base| {
                let (old, held) = base.unzip();
                let (old, held) = (old.map(|o| stored(Some(kind), o)), held.flatten().map(held_of));
                // Single days come after their entries
                if let Some(series) = kind.series(&row) { days.push((id, series, row, old, held)); return Ok(()) }
                if let Some((fields, held)) = kind.differs(&id, &row, old, held, &say, None) { new.push((id, fields, held)) }
                Ok(())
            })?;
            some |= !new.is_empty();
            for (id, fields, held) in new { self.keep(kind.name, &id, &fields, stamp, held.as_ref())? }
            let mut entries: HashMap<String, Option<Fields>> = HashMap::new();
            for (id, series, row, old, held) in days {
                if !entries.contains_key(&series) { let e = self.base(kind.name, &series)?.map(|b| kind.whole(b.0, None)); entries.insert(series.clone(), e); }
                if let Some((fields, held)) = kind.differs(&id, &row, old, held, &say, entries[&series].as_ref()) { some = true; self.keep(kind.name, &id, &fields, stamp, held.as_ref())? }
            }
        }
        if restored > 0 { self.t.execute("DELETE FROM sync WHERE key = 'restored'", [])?; }
        // Nothing is written when nothing was changed
        if !some && before > 0 { self.clock = before }
        Ok(())
    }

    /// Takes over what is later than what is here.
    fn receive(&mut self, name: &str, id: &str, theirs: Fields) -> Result<()> {
        let kind = kind_of(name);
        let texts = kind.is_some_and(Kind::has_title);
        let (mut fields, mut due, _) = self.base(name, id)?.unwrap_or_default();
        for f in theirs.values() { self.clock = self.clock.max(f.1) }
        // Removed later than it was here, and what was in the trash there can be brought back
        let again = theirs.get("state").is_some_and(|new| new.0 != json!(3) && fields.get("state").is_none_or(|old| rank(old) < rank(new)));
        let (text, rest): (Vec<_>, Vec<_>) = theirs.into_iter().partition(|(p, _)| texts && parts::is_text(p));
        let mut some = false;
        for (part, new) in rest {
            if let Some(old) = fields.get(&part) {
                if rank(old) >= rank(&new) { continue }
                let was = if id == "memo" && let Some(t) = old.0.get(0) { t } else { &old.0 };
                if name == "setting" { self.put_by(name, id, &part, old, was, &new)? }
            }
            fields.insert(part, new);
            some = true;
        }
        let live = match kind { Some(k) if texts => k.joined(fields.clone(), self.entry_of(&fields)?.as_ref()).get("state").is_none_or(|s| s.0 == json!(0)), _ => true };
        for (part, new) in text {
            if let Some(old) = fields.get(&part) {
                if live && new.0.is_null() && !old.0.is_null() {
                    // Cleared there, but it is still in use, and this computer has the text. The other one has to hear of it
                    if rank(old) < rank(&new) { let kept = (old.0.clone(), new.1, new.2); fields.insert(part, kept); }
                    due = self.clock;
                    some = true;
                    continue;
                }
                if rank(old) >= rank(&new) { continue }
                // What was cleared from the trash here does not come back with a computer that still has it
                if !live && !again && old.0.is_null() && (old.1, &old.2) == (new.1, &new.2) { continue }
                self.put_by(name, id, &part, old, &old.0, &new)?;
            }
            fields.insert(part, new);
            some = true;
        }
        if some { self.settle(kind, name, id, &fields, due) } else { Ok(()) }
    }
    /// Keeps a text for a while that was written here and has to give way.
    fn put_by(&self, name: &str, id: &str, part: &str, old: &(Value, i64, String), was: &Value, new: &(Value, i64, String)) -> Result<()> {
        if old.2 != self.me || was.is_null() || *was == json!("") || new.0.is_null() || old.0 == new.0 { return Ok(()) }
        self.t.prepare_cached("INSERT OR IGNORE INTO lost (kind, id, part, at, value, kept) VALUES (?1, ?2, ?3, ?4, ?5, ?6)")?.execute(params![name, id, part, old.1, was.to_string(), self.now])?;
        Ok(())
    }
    /// Brings the row in line with what is known of it. What this version cannot show is held back, and still passed on.
    fn settle(&mut self, kind: Option<&Kind>, name: &str, id: &str, fields: &Fields, mut due: i64) -> Result<()> {
        let Some(kind) = kind else { return self.keep(name, id, fields, due, Some(&Map::new())) };
        let was = kind.one(self.t, id)?;
        let (row, held) = kind.fitted(id, &kind.whole(fields.clone(), self.entry_of(fields)?.as_ref()), was.as_deref());
        let none = row.is_none() && was.is_none();
        if let Some(row) = row && was.as_ref() != Some(&row) {
            kind.write(self.t, id, &row)?;
            if was.as_ref().is_none_or(|w| kind.looks_other(w, &row)) {
                // Whoever takes back a repeating entry would leave its day alone
                if let Some(series) = kind.series(&row) { self.touched.0.insert((kind.name, series)); }
                self.touched.0.insert((kind.name, id.into()));
            }
            // It is there again. Whoever has cleared the text may need that of this computer
            if was.is_some_and(|w| kind.is_back(&w, &row)) { due = self.clock.max(1) }
        }
        self.keep(name, id, fields, due, (!held.is_empty() || none).then_some(&held))
    }
    /// Single days follow their repeating entry.
    fn align(&mut self) -> Result<()> {
        if self.stirred.is_empty() { return Ok(()) }
        let days: Vec<(String, String)> = self.t.prepare("SELECT id, series FROM entry WHERE series IS NOT NULL")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_>>()?;
        let stirred = std::mem::take(&mut self.stirred);
        for (id, series) in days {
            if !stirred.contains(&series) { continue }
            if let Some((fields, due, _)) = self.base("entry", &id)? { self.settle(kind_of("entry"), "entry", &id, &fields, due)? }
        }
        Ok(())
    }
}
fn stored(kind: Option<&Kind>, s: String) -> Fields { serde_json::from_str(&s).ok().and_then(|v| decode(kind, &v)).unwrap_or_default() }
fn held_of(s: String) -> Map<String, Value> { serde_json::from_str(&s).unwrap_or_default() }

fn state(t: &Connection, key: &str) -> Result<Option<String>> { t.prepare_cached("SELECT value FROM sync WHERE key = ?1")?.query_row([key], |r| r.get(0)).optional() }
fn set_state(t: &Connection, key: &str, value: impl ToString) -> Result<()> {
    t.prepare_cached("INSERT INTO sync (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = ?2 WHERE value <> ?2")?.execute([key, &value.to_string()])?;
    Ok(())
}
fn count(t: &Connection, key: &str) -> Result<i64> { Ok(state(t, key)?.and_then(|v| v.parse().ok()).unwrap_or(0)) }

impl Store {
    /// Makes this calendar one of those that are brought together. `machine` tells the computer and the file apart from
    /// others: a file that was copied becomes a computer of its own. `place` = where the files are, in words that change with it.
    /// Returns whether it is another place than before.
    pub fn join(&mut self, machine: &str, place: &str) -> Result<bool> {
        let t = self.db.transaction()?;
        if state(&t, "machine")?.as_deref() != Some(machine) {
            set_state(&t, "me", t.query_row("SELECT lower(hex(randomblob(8)))", [], |r| r.get::<_, String>(0))?)?;
            set_state(&t, "machine", machine)?;
            set_state(&t, "number", 0)?;
            t.execute("DELETE FROM seen", [])?;
        }
        let other = state(&t, "place")?.as_deref() != Some(place);
        if other {
            set_state(&t, "place", place)?;
            t.execute("DELETE FROM seen", [])?;
            t.execute("DELETE FROM device", [])?;
        }
        t.commit()?;
        Ok(other)
    }
    /// The place of `join` that was used last, also when none is used now.
    pub fn place(&self) -> Result<Option<String>> { state(&self.db, "place") }
    /// Copies everything as it is now, before others are brought in. `minute` as for a restore.
    pub fn copy_before(&self, minute: i64) -> std::result::Result<(), Box<dyn std::error::Error>> { self.keep_before(minute, &|key| !key.starts_with("duty_") && key != "memo") }
    /// Another number after every change of the file.
    pub fn changes(&self) -> u64 { self.db.total_changes() }
    pub fn known(&self) -> Result<Known> {
        Ok(Known(self.db.prepare_cached("SELECT device, number, mark FROM seen")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_>>()?))
    }
    pub fn devices(&self) -> Result<Vec<Device>> {
        let me = state(&self.db, "me")?.unwrap_or_default();
        self.db.prepare_cached("SELECT id, name, at FROM device ORDER BY id <> ?1, name, id")?.query_map([&me], |r| Ok(Device { here: r.get::<_, String>(0)? == me, name: r.get(1)?, at: r.get(2)? }))?.collect()
    }
    /// Takes down what was changed until now, so that it is known when that was. Files are not needed for it.
    pub fn note(&mut self) -> Result<()> {
        let now = self.now();
        let t = self.db.transaction()?;
        let Some(me) = state(&t, "me")? else { return Ok(()) };
        let mut run = Run { clock: count(&t, "clock")?, t: &t, me, now, touched: Touched::default(), stirred: HashSet::new() };
        run.collect()?;
        let clock = run.clock;
        set_state(&t, "clock", clock)?;
        t.commit()
    }
    /// Takes in what was found and tells what to write. `name` = this computer for the user.
    /// Has to follow `join`.
    pub fn merge(&mut self, found: Found, name: &str) -> Result<Step> {
        let now = self.now();
        let t = self.db.transaction()?;
        let me = state(&t, "me")?.ok_or(Error::QueryReturnedNoRows)?;
        let mut run = Run { clock: count(&t, "clock")?, t: &t, me: me.clone(), now, touched: Touched::default(), stirred: HashSet::new() };
        let mut step = Step { unread: found.missing, ..Step::default() };
        run.collect()?;
        let mut all: Vec<Row3> = Vec::new();
        for (file, data) in &found.files {
            let Some(n) = parse(file) else { continue };
            match read(n.device, data, now) {
                Ok((name, at, rows)) => {
                    all.extend(rows);
                    t.execute("INSERT OR IGNORE INTO seen (device, number, mark) VALUES (?1, ?2, ?3)", params![n.device, n.number, n.mark])?;
                    t.execute("INSERT INTO device (id, name, at) VALUES (?1, ?2, ?3) ON CONFLICT (id) DO UPDATE SET name = ?2, at = ?3 WHERE at < ?3", params![n.device, name, at])?;
                }
                Err(newer) => { step.unread += 1; step.newer |= newer }
            }
        }
        // Single days after their entries
        all.sort_by_key(|r| r.2.get("of").is_some_and(|o| !o.0[0].is_null()));
        for (kind, id, fields) in all { run.receive(&kind, &id, fields)? }
        run.align()?;
        // Held back by a version that did not know it
        let waiting: Vec<(String, String)> = t.prepare("SELECT kind, id FROM base WHERE held IS NOT NULL")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_>>()?;
        for (name, id) in waiting {
            if let Some(kind) = kind_of(&name) && let Some((fields, due, _)) = run.base(&name, &id)? { run.settle(Some(kind), &name, &id, &fields, due)? }
        }
        let (clock, touched) = (run.clock, run.touched);
        set_state(&t, "clock", clock)?;
        t.execute("DELETE FROM lost WHERE kept < ?1", [now - LOST * DAY])?;

        // The files of this computer: when one of them is missing, or there are many, one with everything takes their place
        let mine: Vec<(&String, Name)> = found.names.iter().filter_map(|n| Some((n, parse(n).filter(|p| p.device == me)?))).collect();
        let written: Vec<(i64, String)> = t.prepare("SELECT number, mark FROM seen WHERE device = ?1")?.query_map([&me], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_>>()?;
        let mut whole = mine.iter().filter(|m| m.1.whole).map(|m| m.1.number).max();
        let old = (now - count(&t, "whole")?).abs() > AGAIN * DAY && t.query_row("SELECT EXISTS (SELECT 1 FROM base WHERE due > 0)", [], |r| r.get(0))?;
        let all = old || whole.is_none_or(|w| mine.iter().filter(|m| m.1.number >= w).count() >= MOST) || written.is_empty() || written.iter().any(|w| !mine.iter().any(|m| (m.1.number, m.1.mark) == (w.0, &w.1)));
        let rows: Vec<Value> = t.prepare(if all { "SELECT kind, id, data FROM base ORDER BY kind, id" } else { "SELECT kind, id, data FROM base WHERE due > 0 ORDER BY kind, id" })?
            .query_map([], |r| Ok(json!([r.get::<_, String>(0)?, r.get::<_, String>(1)?, serde_json::from_str::<Value>(&r.get::<_, String>(2)?).unwrap_or_default()])))?.collect::<Result<_>>()?;
        if all || !rows.is_empty() {
            let number = count(&t, "number")?.max(mine.iter().map(|m| m.1.number).max().unwrap_or(0)) + 1;
            let mark: String = t.query_row("SELECT lower(hex(randomblob(4)))", [], |r| r.get(0))?;
            set_state(&t, "number", number)?;
            t.execute("INSERT INTO device (id, name, at) VALUES (?1, ?2, ?3) ON CONFLICT (id) DO UPDATE SET name = ?2, at = ?3", params![me, name, now])?;
            let body = json!({ "device": me, "name": name, "at": now, "rows": rows });
            step.put = Some((format!("{me}/{number:08}-{mark}.{}", if all { "all" } else { "log" }), format!("{HEAD}{body}").into_bytes()));
            if all { whole = Some(number); set_state(&t, "whole", now)? }
        }
        step.remove = mine.iter().filter(|m| whole.is_some_and(|w| m.1.number < w)).map(|m| m.0.clone()).collect();
        step.upto = clock;
        step.pictures = found.names.into_iter().filter(|n| is_picture(n)).collect();
        // A picture may come before the theme that has it. It is removed when it has been of no use for some days
        let themes: Vec<String> = t.prepare("SELECT value FROM theme WHERE deleted = 0")?.query_map([], |r| r.get(0))?.collect::<Result<_>>()?;
        let before: HashMap<String, i64> = state(&t, "unused")?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let unused: BTreeMap<&String, i64> = step.pictures.iter().filter(|n| !themes.iter().any(|v| v.contains(&n[PICTURES.len() + 1..]))).map(|n| (n, before.get(n).copied().unwrap_or(now))).collect();
        step.unused = unused.iter().filter(|(_, since)| now - **since > SPARE * DAY && step.unread == 0).map(|(n, _)| n.to_string()).collect();
        set_state(&t, "unused", json!(unused))?;
        t.commit()?;
        step.changed = !touched.0.is_empty();
        // Taking back an action would also take back what was changed elsewhere in the same place
        if self.undo.iter().chain(&self.redo).any(|c| touched.meets(c)) { self.undo.clear(); self.redo.clear() }
        Ok(step)
    }
    /// What `merge` gave was written.
    pub fn sent(&mut self, step: &Step) -> Result<()> {
        let Some(n) = step.put.as_ref().and_then(|p| parse(&p.0)) else { return Ok(()) };
        let t = self.db.transaction()?;
        t.execute("INSERT OR IGNORE INTO seen (device, number, mark) VALUES (?1, ?2, ?3)", params![n.device, n.number, n.mark])?;
        if n.whole { t.execute("DELETE FROM seen WHERE device = ?1 AND number < ?2", params![n.device, n.number])?; }
        t.execute("UPDATE base SET due = 0 WHERE due > 0 AND due <= ?1", [step.upto])?;
        t.commit()
    }
    /// For a file that takes the place of this one: what is known of other computers stays, and rows that it does not have are gone.
    pub(crate) fn hand_over(&self, to: &Connection) -> Result<()> {
        let path = self.path.to_str().ok_or(Error::InvalidPath(self.path.clone()))?;
        to.execute("ATTACH ?1 AS now", [path])?;
        let copy = || -> Result<()> {
            for t in ["base", "seen", "device", "lost", "sync"] { to.execute_batch(&format!("DELETE FROM main.{t}; INSERT INTO main.{t} SELECT * FROM now.{t};"))? }
            for k in KINDS { k.leave(to)? }
            set_state(to, "restored", self.now())?;
            Ok(())
        };
        let done = copy();
        to.execute("DETACH now", [])?;
        done
    }
}
