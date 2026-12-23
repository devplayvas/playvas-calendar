//! Looks through all entries: days counted down to, and searching.
use crate::*;
use playvas_calendar_core::find::find;
use std::ops::Range;

/// Past days of a repeating entry that a search lists.
const PAST: usize = 10;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Kind {
    #[default]
    All,
    Events,
    Todos,
    Ddays,
}
/// An entry with the places in its title that were searched for, counted in characters.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Match { pub entry: Entry, pub at: Vec<Range<usize>> }

impl Store {
    pub(crate) fn series(&self) -> Result<HashMap<String, Row>> { Ok(self.rows("repeat IS NOT NULL AND deleted = 0", [])?.into_iter().map(|r| (r.id.clone(), r)).collect()) }
    /// Days of repeating entries that have a row of their own.
    fn replaced(&self) -> Result<HashSet<(String, i32)>> {
        self.db.prepare_cached("SELECT series, origin FROM entry WHERE series IS NOT NULL AND deleted IN (0, 2)")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()
    }

    /// Entries that are counted down to, and the days left: the nearest first, then those that have passed (below 0).
    /// Of a repeating entry the next day is given, and nothing once it has ended.
    pub fn ddays(&self, today: Date) -> Result<Vec<(Entry, i32)>> {
        let series = self.series()?;
        let left = |e: &Entry| if e.date <= today && today <= e.last() { 0 } else { e.date.days_since(today) };
        let mut out: Vec<(Entry, i32)> = Vec::new();
        for r in self.rows("dday = 1 AND repeat IS NULL AND deleted = 0", [])? {
            let e = shown(r, &series);
            if e.line.done != Some(true) && (e.origin.is_none() || e.last() >= today) { let n = left(&e); out.push((e, n)) }
        }
        let mut own = None;
        for s in series.values().filter(|s| s.line.dday) {
            let own = match &own { Some(o) => o, None => own.insert(self.replaced()?) };
            let next = s.line.repeat.as_ref().and_then(|r| r.next(s.date, today.add(-s.length()), |d| !own.contains(&(s.id.clone(), d.number()))));
            if let Some((origin, day)) = next { let e = s.day(origin, day); let n = left(&e); out.push((e, n)) }
        }
        out.sort_by(|(a, n), (b, k)| (*n < 0, n.abs(), a.date, &a.line.title, &a.id).cmp(&(*k < 0, k.abs(), b.date, &b.line.title, &b.id)));
        // One day of each repeating entry
        let mut seen = HashSet::new();
        out.retain(|(e, _)| e.origin.is_none() || seen.insert(e.id.clone()));
        Ok(out)
    }

    /// Entries with all words of the text in their title, the latest day first.
    /// Of a repeating entry the next day and the last few are listed.
    pub fn search(&self, text: &str, kind: Kind, today: Date) -> Result<Vec<Match>> {
        let fits = |l: &Line| match kind { Kind::All => true, Kind::Events => l.done.is_none(), Kind::Todos => l.done.is_some(), Kind::Ddays => l.dday };
        let series = self.series()?;
        let mut out = Vec::new();
        for r in self.rows("repeat IS NULL AND deleted = 0", [])? {
            if fits(&r.line) && let Some(at) = find(&r.line.title, text) { out.push(Match { entry: shown(r, &series), at }) }
        }
        let own = self.replaced()?;
        for s in series.values().filter(|s| fits(&s.line)) {
            let (Some(at), Some(rule)) = (find(&s.line.title, text), &s.line.repeat) else { continue };
            let free = |d: Date| !own.contains(&(s.id.clone(), d.number()));
            let mut days = rule.past(s.date, today, PAST, free);
            days.extend(rule.next(s.date, today, free));
            out.extend(days.into_iter().map(|(origin, day)| Match { entry: s.day(origin, day), at: at.clone() }));
        }
        out.sort_by(|a, b| (b.entry.date, a.entry.line.time, a.entry.sort, &a.entry.id).cmp(&(a.entry.date, b.entry.line.time, b.entry.sort, &b.entry.id)));
        Ok(out)
    }
}
