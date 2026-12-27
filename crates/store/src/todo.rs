//! What is to be done without a day.
use crate::*;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Todo {
    pub id: String,
    pub title: String,
    /// The day it was done on.
    pub done: Option<Date>,
    /// `None` = none was chosen.
    pub color: Option<u8>,
    pub style: Style,
    pub(crate) sort: i64,
    pub(crate) state: State,
}

const COLUMNS: &str = "id, title, done, color, sort, deleted, style";
fn read(r: &Found) -> Result<Todo> {
    Ok(Todo {
        id: r.get(0)?, title: r.get(1)?, done: r.get::<_, Option<i32>>(2)?.map(Date::from_number), color: r.get(3)?, sort: r.get(4)?, style: Style::from_code(&r.get::<_, String>(6)?),
        state: match r.get(5)? { 0 => State::Live, 3 => State::Gone, _ => State::Deleted },
    })
}
pub(crate) fn write(t: &Transaction, r: &Todo, now: i64) -> Result<()> {
    t.prepare_cached("INSERT INTO todo (id, title, done, color, sort, deleted, changed, style) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
        ON CONFLICT (id) DO UPDATE SET title = ?2, done = ?3, color = ?4, sort = ?5, deleted = ?6, changed = ?7, style = ?8")?
        .execute(params![r.id, r.title, r.done.map(Date::number), r.color, r.sort, r.state as i32, now, r.style.code()])?;
    Ok(())
}

impl change::Work<'_> {
    /// Changes the one of now, so that what was changed elsewhere stays.
    pub(crate) fn todo(&mut self, id: &str, f: impl FnOnce(&mut Todo)) -> Result<()> {
        let Some(before) = self.store.todo(id)? else { return Ok(()) };
        let mut after = before.clone();
        f(&mut after);
        self.todos.push((Some(before), after));
        Ok(())
    }
}

impl Store {
    pub(crate) fn todos_where(&self, which: &str, values: impl rusqlite::Params) -> Result<Vec<Todo>> {
        self.db.prepare_cached(&format!("SELECT {COLUMNS} FROM todo WHERE {which}"))?.query_map(values, read)?.collect()
    }
    pub(crate) fn todo(&self, id: &str) -> Result<Option<Todo>> { Ok(self.todos_where("id = ?1", [id])?.pop()) }
    /// In the order they were written. Those that were done today come last, and older ones are not listed any more.
    pub fn todos(&self, today: Date) -> Result<Vec<Todo>> {
        self.todos_where("deleted = 0 AND (done IS NULL OR done >= ?1) ORDER BY done IS NOT NULL, sort, id", [today.number()])
    }
    pub fn add_todo(&mut self, title: &str, color: Option<u8>) -> Result<bool> {
        let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
        if title.is_empty() { return Ok(false) }
        let sort = self.db.query_row("SELECT ifnull(max(sort), 0) + 1 FROM todo", [], |r| r.get(0))?;
        let new = Todo { id: self.new_id()?, title, done: None, color, style: Style::default(), sort, state: State::Live };
        self.act(None, |w| { w.todos.push((None, new)); Ok(()) })
    }
    /// It is still to be done or was, but it was not removed.
    pub fn has_todo(&self, id: &str) -> Result<bool> { Ok(self.todo(id)?.is_some_and(|t| t.state == State::Live)) }
    pub fn rename_todo(&mut self, id: &str, title: &str) -> Result<bool> {
        let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
        if title.is_empty() { return self.remove_todo(id) }
        self.act(None, |w| w.todo(id, |t| t.title = title))
    }
    /// `done` = today, or `None` when it is not done after all.
    pub fn check_todo(&mut self, id: &str, done: Option<Date>) -> Result<bool> { self.act(None, |w| w.todo(id, |t| t.done = done)) }
    /// The colour takes the place of one that was chosen for the look.
    pub fn paint_todo(&mut self, id: &str, color: Option<u8>) -> Result<bool> { self.act(None, |w| w.todo(id, |t| { t.color = color; t.style.back = None })) }
    pub fn style_todo(&mut self, id: &str, style: Style) -> Result<bool> { self.act(None, |w| w.todo(id, |t| t.style = style)) }
    pub fn remove_todo(&mut self, id: &str) -> Result<bool> { self.act(None, |w| w.todo(id, |t| t.state = State::Deleted)) }
    /// Gives it a day.
    pub fn plan(&mut self, id: &str, date: Date) -> Result<bool> {
        let Some(t) = self.todo(id)?.filter(|t| t.state == State::Live) else { return Ok(false) };
        let end = self.range(date, date)?.iter().filter(|o| o.origin.is_none() && o.line.span.is_none()).map(|o| o.sort + 1).max().unwrap_or(0);
        self.act((date, date), |w| {
            let line = Line { title: t.title, done: Some(t.done.is_some()), ..Line::default() };
            let new = w.id_of(&["plan", id])?;
            w.put(Row { id: new, date, line, more: More { style: t.style, ..More::default() }, color: t.color.unwrap_or(w.store.color), sort: end, state: State::Live, of: None })?;
            w.todo(id, |t| t.state = State::Gone)
        })
    }
    /// What was to be done before today and is not, the oldest first.
    /// Of a repeating entry only the last day counts, and only until the next one has come.
    pub fn late(&self, today: Date) -> Result<Vec<Entry>> {
        let mut out: Vec<Entry> = self.rows("done = 0 AND repeat IS NULL AND deleted = 0 AND ifnull(last, day) < ?1 AND NOT EXISTS (SELECT 1 FROM entry s WHERE s.id = entry.series AND s.repeat IS NOT NULL)", [today.number()])?.into_iter().map(Row::single).collect();
        for s in self.series()?.values().filter(|s| s.line.done.is_some()) {
            let Some(rule) = &s.line.repeat else { continue };
            // A later one may have been moved to a day before today
            let moved = self.rows("series = ?1 AND deleted = 0 AND ifnull(last, day) < ?2 AND origin > ?2", params![s.id, today.number()])?.into_iter().filter_map(|r| Some(r.of?.1));
            let Some(origin) = rule.days(s.date, today.add(-400), today).into_iter().map(|d| d.0).chain(moved).max() else { continue };
            if let Some(e) = self.find(&(s.id.clone(), Some(origin)))? && e.line.done == Some(false) && e.last() < today { out.push(e) }
        }
        out.sort_by(|a, b| (a.last(), a.line.time, &a.id).cmp(&(b.last(), b.line.time, &b.id)));
        Ok(out)
    }
}
