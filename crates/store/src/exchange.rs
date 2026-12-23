//! Entries from files of other calendars, and for them.
use crate::*;
use playvas_calendar_core::ics::{self, Found as Read, Loose, Own};

/// What a file would add.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Count { pub new: usize, /// They were taken before.
    pub known: usize }

impl Store {
    fn is_live(&self, table: &str, id: &str) -> Result<bool> {
        self.db.prepare_cached(&format!("SELECT EXISTS (SELECT 1 FROM {table} WHERE id = ?1 AND deleted = 0)"))?.query_row([id], |r| r.get(0))
    }
    /// How many of these are not here yet.
    pub fn count_new(&self, entries: &[Read], loose: &[Loose]) -> Result<Count> {
        let mut c = Count::default();
        let both = entries.iter().map(|e| ("entry", &e.id)).chain(loose.iter().map(|l| ("todo", &l.id)));
        for (table, id) in both { if self.is_live(table, id)? { c.known += 1 } else { c.new += 1 } }
        Ok(c)
    }
    /// Adds all that is not here yet as one action. What is here stays as it is, also when it was changed since.
    pub fn take_in(&mut self, entries: &[Read], loose: &[Loose]) -> Result<bool> {
        let mut new: Vec<&Read> = Vec::new();
        for e in entries { if !self.is_live("entry", &e.id)? { new.push(e) } }
        // By time, so that they find their place among each other
        new.sort_by_key(|e| (e.date, e.line.time.is_none(), e.line.time));
        let first = new.first().map(|e| e.date);
        let mut rows: Vec<(Option<Row>, Row)> = Vec::new();
        let live = |r: Row| Row { state: State::Live, ..r };
        for day in new.chunk_by(|a, b| a.date == b.date) {
            let date = day[0].date;
            // The order of the single entries of the day
            let mut order: Vec<(Option<String>, Entry)> = self.range(date, date)?.into_iter().filter(|e| e.origin.is_none() && e.line.span.is_none()).map(|e| (None, e)).collect();
            for e in day {
                let color = e.color.unwrap_or(self.color);
                let row = live(Row { id: e.id.clone(), date, line: e.line.clone(), more: e.more.clone(), color, sort: 0, state: State::Live, of: None });
                if e.line.repeat.is_none() && e.line.span.is_none() {
                    let all: Vec<Entry> = order.iter().map(|o| o.1.clone()).collect();
                    let entry = row.clone().single();
                    order.insert(place(&all, &entry), (Some(e.id.clone()), entry));
                }
                let before = self.get(&e.id)?;
                if before.is_some() {
                    // Days that were left from the time it was removed
                    for r in self.rows("series = ?1 AND deleted IN (0, 2)", [&e.id])? { rows.push((Some(r.clone()), Row { state: State::Gone, ..r })) }
                }
                rows.push((before, row));
                if e.line.repeat.is_none() { continue }
                for (origin, own) in &e.days {
                    let id = ics::id(&["day", &e.id, &origin.number().to_string()]);
                    // Without a title it is not listed in the trash: nobody removed it here
                    let gone = Row { id: id.clone(), date: *origin, line: Line { done: e.line.done, ..Line::default() }, more: More::default(), color, sort: 0, state: State::Skipped, of: Some((e.id.clone(), *origin)) };
                    let after = match own { None => gone, Some(Own { date, line, more }) => Row { date: *date, line: line.clone(), more: more.clone(), state: State::Live, ..gone } };
                    let before = self.get(&id)?;
                    // It may be among those above
                    rows.retain(|r| r.1.id != id);
                    rows.push((before, after));
                }
            }
            let mut last = None;
            for (new, e) in order {
                let sort = if new.is_none() && last.is_none_or(|l| e.sort > l) { e.sort } else { last.map_or(0, |l| l + 1) };
                last = Some(sort);
                match new {
                    Some(id) => if let Some(r) = rows.iter_mut().rev().find(|r| r.1.id == id) { r.1.sort = sort },
                    None => if sort != e.sort && let Some(r) = self.get(&e.id)? { rows.push((Some(r.clone()), Row { sort, ..r })) }
                }
            }
        }
        let mut todos: Vec<(Option<Todo>, Todo)> = Vec::new();
        let mut sort: i64 = self.db.query_row("SELECT ifnull(max(sort), 0) FROM todo", [], |r| r.get(0))?;
        for l in loose {
            if self.is_live("todo", &l.id)? { continue }
            sort += 1;
            // Done on a day that is not known, so not one of today
            todos.push((self.todo(&l.id)?, Todo { id: l.id.clone(), title: l.title.clone(), done: l.done.then(|| Date::from_number(0)), color: l.color, sort, state: State::Live }));
        }
        self.apply(Change { rows, todos, days: first.map(|d| (d, d)), keys: Vec::new() })
    }

    /// Entries with at least one day from `from` to `to`, and what is to be done without a day. Repeating ones are given as a whole.
    pub fn give_out(&self, from: Date, to: Date) -> Result<(Vec<Read>, Vec<Loose>)> {
        let mut ids = HashSet::new();
        let mut out = Vec::new();
        for e in self.range(from, to)? {
            if !ids.insert(e.id.clone()) { continue }
            let Some(r) = self.get(&e.id)? else { continue };
            let mut days = Vec::new();
            if r.line.repeat.is_some() {
                for own in self.rows("series = ?1 AND deleted IN (0, 2) ORDER BY origin", [&e.id])? {
                    let Some((_, origin)) = own.of else { continue };
                    days.push((origin, (own.state == State::Live).then_some(Own { date: own.date, line: own.line, more: own.more })));
                }
            }
            out.push(Read { id: r.id, date: r.date, line: r.line, more: r.more, color: Some(r.color), days });
        }
        let loose = self.todos_where("deleted = 0 ORDER BY sort, id", [])?.into_iter().map(|t| Loose { id: t.id, title: t.title, done: t.done.is_some(), color: t.color }).collect();
        Ok((out, loose))
    }
    /// The first and the last day with an entry. Of a repeating entry without an end only the first day counts.
    pub fn extent(&self) -> Result<Option<(Date, Date)>> {
        let (a, b): (Option<i32>, Option<i32>) = self.db.query_row("SELECT min(day), max(ifnull(last, day)) FROM entry WHERE deleted = 0", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(a.zip(b).map(|(a, b)| (Date::from_number(a), Date::from_number(b))))
    }
}
