//! What the user does to entries.
use crate::*;

/// How much of a repeating entry a change is meant for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Scope {
    /// Only the day in question.
    #[default]
    This,
    /// That day and all later ones.
    Later,
    All,
}
impl Scope {
    /// Whether edited lines change or remove a day of a repeating entry, so that a scope is needed.
    /// `Some(true)` = only rules, which cannot be changed for one day only. Checking off does not count.
    pub fn needed(old: &[Entry], lines: &[Line], marks: &[Mark]) -> Option<bool> {
        let from = match_lines(old, lines, marks);
        let changed = |k: usize| match from.iter().position(|f| *f == Some(k)) {
            None => Some(false),
            Some(i) => {
                let (a, b) = (&old[k].line, &lines[i]);
                let done = a.done.is_some() == b.done.is_some();
                if a.repeat != b.repeat { Some(true) } else { (!done || Line { done: a.done, ..b.clone() } != *a).then_some(false) }
            }
        };
        (0..old.len()).filter(|k| old[*k].origin.is_some()).filter_map(changed).min()
    }
}

/// Rows that one action changes.
pub(crate) struct Work<'a> { pub(crate) store: &'a Store, pub(crate) rows: Vec<(Option<Row>, Row)>, keys: Vec<(Key, Key)>, pub(crate) todos: Vec<(Option<Todo>, Todo)>, pub(crate) decor: Vec<(Option<Day>, Day)>,
    /// New rows that go straight to the trash.
    trash: Vec<String> }
/// Takes over what differs between `was` and `now`, as far as it is still the same as in `like`.
fn revise(m: &mut More, was: &More, now: &More, like: Option<&More>) {
    if now.place != was.place && like.is_none_or(|k| m.place == k.place) { m.place = now.place.clone() }
    if now.link != was.link && like.is_none_or(|k| m.link == k.link) { m.link = now.link.clone() }
    if now.memo != was.memo && like.is_none_or(|k| m.memo == k.memo) { m.memo = now.memo.clone() }
    if now.sign != was.sign && like.is_none_or(|k| m.sign == k.sign) { m.sign = now.sign }
    if now.style != was.style && like.is_none_or(|k| m.style == k.style) { m.style = now.style }
}
type Clocks = (Option<(u8, u8)>, Option<(u8, u8)>);
/// The same for the time, given as beginning and end. They belong together: a day that begins as the others do but ends at another time
/// is moved with them and lasts as long as before, and one that begins at another time stays there.
fn retime(r: &mut Row, was: Clocks, now: Clocks, like: Option<&Row>) {
    let from = r.line.time;
    let alike = like.is_none_or(|k| r.more.until == k.more.until);
    if now.0 != was.0 {
        if like.is_some_and(|k| from != k.line.time) { return }
        r.line.time = now.0;
        if !alike || now.0.is_none() { r.more = r.more.moved(from, now.0); return }
        if now.1 != was.1 { r.more.until = now.1 }
    } else if now.1 != was.1 && alike {
        let night = |a: Option<(u8, u8)>| a.zip(now.1).is_some_and(|(a, b)| b <= a);
        // An end that would be on another day than meant keeps its distance instead
        r.more.until = if from.is_none() { None } else if night(from) == night(was.0) { now.1 } else { More { until: now.1, ..More::default() }.moved(was.0, from).until };
    }
}
/// The first day from `origin` on that the rule of an entry gives, also when `origin` is not one of them.
fn turn(series: &Row, origin: Date) -> Date {
    series.line.repeat.as_ref().and_then(|r| (0..400 * r.every as i32).map(|n| origin.add(n)).find(|d| r.gives(series.date, *d))).unwrap_or(origin)
}
/// Ends a repeating entry before a day, unless it has ended already.
fn end_before(r: &mut Row, d: Date) {
    if let Some(rule) = &mut r.line.repeat { rule.until = Some(rule.until.map_or(d.add(-1), |u| u.min(d.add(-1)))) }
}
impl Work<'_> {
    pub(crate) fn get(&self, id: &str) -> Result<Option<Row>> {
        match self.rows.iter().find(|r| r.1.id == id) { Some(r) => Ok(Some(r.1.clone())), None => self.store.get(id) }
    }
    /// The same on every computer when the same is done there, so that two of them do not make two.
    pub(crate) fn id_of(&self, of: &[&str]) -> Result<String> {
        let id = playvas_calendar_core::ics::id(of);
        if self.get(&id)?.is_some_and(|r| r.state != State::Gone) { self.store.new_id() } else { Ok(id) }
    }
    fn live(&self, id: &str) -> Result<Option<Row>> { Ok(self.get(id)?.filter(|r| r.state == State::Live)) }
    pub(crate) fn put(&mut self, row: Row) -> Result<()> {
        match self.rows.iter_mut().find(|r| r.1.id == row.id) { Some(r) => r.1 = row, None => { let before = self.store.get(&row.id)?; self.rows.push((before, row)) } }
        Ok(())
    }
    /// The rows of single days of a repeating entry.
    fn own(&self, series: &str) -> Result<Vec<Row>> {
        let mut all = self.store.rows("series = ?1", [series])?;
        for (_, r) in &self.rows { all.retain(|a| a.id != r.id); all.push(r.clone()) }
        all.retain(|r| matches!(r.state, State::Live | State::Skipped) && r.of.as_ref().is_some_and(|o| o.0 == series));
        Ok(all)
    }
    /// The row of the day `e`, made from the entry when it has none yet.
    fn one(&self, series: &Row, origin: Date, shown: Date) -> Result<Row> {
        if let Some(r) = self.own(&series.id)?.into_iter().find(|r| r.of.as_ref().is_some_and(|o| o.1 == origin)) { return Ok(r) }
        // The same on every computer, so that two of them do not make two. One that went to another entry stays there
        let mut id = playvas_calendar_core::ics::id(&["day", &series.id, &origin.number().to_string()]);
        if self.get(&id)?.is_some_and(|r| r.state != State::Gone && r.of.as_ref().is_none_or(|o| o.0 != series.id)) { id = self.store.new_id()? }
        let mut r = Row { id, of: Some((series.id.clone(), origin)), ..series.clone() };
        r.line.repeat = None;
        r.put(shown);
        Ok(r)
    }

    /// Turns a row into a repeating entry that begins on its day or the next one that fits.
    /// Returns the row when the rule never shows a day, so that nothing written disappears.
    fn begin(&mut self, mut r: Row, rule: &Repeat) -> Result<Option<Row>> {
        let Some(start) = rule.first(r.date).filter(|s| rule.shows(*s)) else { return Ok(Some(r)) };
        r.put(start);
        let done = r.line.done;
        r.line.done = done.map(|_| false);
        r.line.repeat = Some(rule.clone());
        r.of = None;
        self.put(r.clone())?;
        let first = rule.days(start, start, start.add(400)).first().copied().unwrap_or((start, start));
        self.keys.push(((r.id.clone(), None), (r.id.clone(), Some(first.0))));
        if done == Some(true) { let mut one = self.one(&r, first.0, first.1)?; one.line.done = done; self.put(one)? }
        Ok(None)
    }
    /// Days that were moved from before `origin` become entries of their own, when the entry itself begins there.
    fn release(&mut self, series: &str, origin: Date) -> Result<()> {
        for mut r in self.own(series)? {
            if r.of.as_ref().is_some_and(|o| o.1 < origin) { if r.state == State::Skipped { r.state = State::Gone } else { r.of = None } self.put(r)? }
        }
        Ok(())
    }

    /// Puts an entry on the day `there`: with a time before the first later one, otherwise at the end.
    fn settle(&mut self, mut r: Row, there: Vec<Entry>) -> Result<()> {
        if r.line.span.is_some() { return self.put(r) }
        let there: Vec<Entry> = there.into_iter().filter(|o| o.origin.is_none() && o.line.span.is_none() && o.id != r.id).collect();
        let at = place(&there, &r.clone().single());
        let mut last = at.checked_sub(1).map_or(0, |i| there[i].sort + 1);
        r.sort = last;
        self.put(r)?;
        // Entries after it make room as far as needed
        for o in &there[at..] {
            if o.sort > last { break }
            last += 1;
            if let Some(mut o) = self.get(&o.id)? { o.sort = last; self.put(o)? }
        }
        Ok(())
    }

    fn paint(&mut self, id: &str, color: u8) -> Result<()> {
        let Some(r) = self.live(id)? else { return Ok(()) };
        for mut r in self.own(id)?.into_iter().chain([r]) { r.color = color; self.put(r)? }
        Ok(())
    }

    fn remove(&mut self, e: &Entry, scope: Scope) -> Result<()> {
        let Some(mut r) = self.live(&e.id)? else { return Ok(()) };
        let Some(origin) = e.origin else { r.state = State::Deleted; return self.put(r) };
        if scope == Scope::This {
            let mut one = self.one(&r, origin, e.date)?;
            one.state = State::Skipped;
            return self.put(one);
        }
        let all = scope == Scope::All || origin <= r.date;
        if all && scope == Scope::Later { self.release(&r.id, origin)? }
        // The days from here on go to the trash as an entry of their own
        let mut gone = r.clone();
        if !all {
            gone.id = self.store.new_id()?;
            gone.put(turn(&r, origin));
            self.trash.push(gone.id.clone());
            end_before(&mut r, origin);
            self.put(r.clone())?;
        }
        for mut own in self.own(&r.id)? {
            let Some(at) = own.of.as_ref().map(|o| o.1).filter(|o| all || *o >= origin) else { continue };
            own.of = Some((gone.id.clone(), at));
            // Days that were left out before stay left out
            if own.state == State::Live { own.state = State::Deleted }
            self.put(own)?;
        }
        gone.state = State::Deleted;
        self.put(gone)
    }

    /// Applies an edited line and what belongs to it to a day of a repeating entry. `day` = where the line was written.
    #[allow(clippy::too_many_arguments)]
    fn edit(&mut self, series: Row, e: &Entry, origin: Date, line: &Line, more: &More, scope: Scope, day: Date) -> Result<()> {
        let (was, old) = (&e.line, series.line.clone());
        let new_rule = was.repeat != line.repeat;
        let checked = was.done.is_some() && line.done.is_some() && Line { done: was.done, ..line.clone() } == *was && *more == e.more;
        let scope = if checked { Scope::This } else { scope };
        // What is the same in both stays as it is stored
        let edit = |r: &mut Row, like: Option<&Row>| {
            retime(r, (was.time, e.more.until), (line.time, more.until), like);
            revise(&mut r.more, &e.more, more, like.map(|k| &k.more));
            let (l, like) = (&mut r.line, like.map(|k| &k.line));
            if line.title != was.title && like.is_none_or(|k| l.title == k.title) { l.title = line.title.clone() }
            if line.remind != was.remind && like.is_none_or(|k| l.remind == k.remind) { l.remind = line.remind.clone() }
            if line.dday != was.dday && like.is_none_or(|k| l.dday == k.dday) { l.dday = line.dday }
        };
        if scope == Scope::This && !new_rule {
            let mut one = self.one(&series, origin, e.date)?;
            edit(&mut one, None);
            if line.done != was.done { one.line.done = line.done }
            let begin = line.span.map_or(day, |s| s.0);
            if line.span != was.span || begin != e.date { one.line.span = line.span; one.date = begin }
            return self.put(one);
        }
        let length = |l: &Line| l.span.map(|(a, b)| b.days_since(a));
        let stretch = |r: &mut Row| if length(line) != length(was) { r.line.span = length(line).map(|n| (r.date, r.date.add(n))) };

        // From this day on it is an entry of its own
        let split = scope != Scope::All && origin > series.date;
        let mut target = series.clone();
        let mut before = None;
        if split {
            if let Some(rule) = &old.repeat { before = Some(rule.days(series.date, origin.add(-400), origin.add(-1)).iter().map(|d| d.0).filter(|d| *d < origin).max().unwrap_or(series.date)) }
            let mut ended = series.clone();
            end_before(&mut ended, origin);
            self.put(ended)?;
            target.id = self.id_of(&["later", &series.id, &origin.number().to_string()])?;
            // A rule that stays keeps its turn, also when it does not give this day
            target.put(if new_rule { origin } else { turn(&series, origin) });
        }
        edit(&mut target, None);
        let kind = |d: &mut Option<bool>| if line.done.is_some() != was.done.is_some() { *d = line.done.map(|_| false) };
        kind(&mut target.line.done);
        stretch(&mut target);
        if !split && scope != Scope::All { self.release(&series.id, origin)? }
        let mut own = self.own(&series.id)?;
        if split { own.retain(|r| r.of.as_ref().is_some_and(|o| o.1 >= origin)) }

        // Nothing was written there but what all days have
        let same = |r: &Row| r.more == series.more && r.line.remind == old.remind && r.line.dday == old.dday && r.line.title == old.title && r.line.time == old.time && length(&r.line) == length(&old);
        let mut rule = line.repeat.clone();
        if new_rule && let Some(r) = &rule {
            match r.restart(target.date, before).filter(|s| r.shows(*s)) { Some(start) => target.put(start), None => rule = None }
        }
        let Some(rule) = rule else {
            // It no longer repeats: this day stays as it is written
            target.line = Line { repeat: None, ..line.clone() };
            target.more = more.clone();
            target.date = line.span.map_or(day, |s| s.0);
            self.keys.push((e.key(), (target.id.clone(), None)));
            // A day that something else was written on goes to the trash, where it can be found again
            for mut r in own {
                let kept = r.state == State::Live && !same(&r) && r.of.as_ref().is_some_and(|o| o.1 != origin);
                if kept { r.of = None; r.state = State::Deleted } else { r.state = State::Gone }
                self.put(r)?;
            }
            return self.put(target);
        };
        for mut r in own {
            let Some(at) = r.of.as_ref().map(|o| o.1) else { continue };
            r.of = Some((target.id.clone(), at));
            self.keys.push(((series.id.clone(), Some(at)), (target.id.clone(), Some(at))));
            // Days the new rule does not give, unless something was written there
            if new_rule && !rule.gives(target.date, at) && (r.state == State::Skipped || same(&r)) { r.state = State::Gone }
            let this = at == origin;
            edit(&mut r, (!this).then_some(&series));
            kind(&mut r.line.done);
            if this || length(&r.line) == length(&old) { stretch(&mut r) }
            self.put(r)?;
        }
        if new_rule { target.line.repeat = Some(rule.clone()) }
        self.put(target.clone())?;
        self.keys.push((e.key(), (target.id.clone(), Some(origin))));
        // What is only for this day
        let begin = line.span.map_or(day, |s| s.0);
        let done = line.done.is_some() && line.done != was.done.or(Some(false));
        let here = rule.gives(target.date, origin) || self.own(&target.id)?.iter().any(|r| r.of.as_ref().is_some_and(|o| o.1 == origin));
        if here && (done || (begin != e.date && !new_rule)) {
            let mut one = self.one(&target, origin, e.date)?;
            if done { one.line.done = line.done }
            if begin != e.date && !new_rule { one.line.span = line.span; one.date = begin }
            self.put(one)?;
        }
        Ok(())
    }
}

fn first(all: &[Entry]) -> Option<(Date, Date)> { all.iter().map(|e| e.date).min().map(|d| (d, d)) }

impl Store {
    /// Runs one action. `days` = the day to look at after undo and after redo.
    pub(crate) fn act(&mut self, days: impl Into<Option<(Date, Date)>>, f: impl FnOnce(&mut Work) -> Result<()>) -> Result<bool> {
        let mut work = Work { store: self, rows: Vec::new(), keys: Vec::new(), todos: Vec::new(), decor: Vec::new(), trash: Vec::new() };
        f(&mut work)?;
        let Work { mut rows, mut keys, mut todos, mut decor, trash, .. } = work;
        keys.retain(|(a, b)| a != b);
        rows.retain(|(before, after)| before.as_ref() != Some(after) && !(before.is_none() && matches!(after.state, State::Deleted | State::Gone) && !trash.contains(&after.id)));
        todos.retain(|(before, after)| before.as_ref() != Some(after));
        decor.retain(|(before, after)| before.as_ref() != Some(after) && !(before.is_none() && after.decor.is_empty()));
        self.apply(Change { rows, todos, decor, days: days.into(), keys })
    }

    /// Applies the edited text of a day. `base` = the entries as they were when editing began.
    /// Only what the user changed is written, so changes made elsewhere in the meantime are kept.
    /// Lines that stay keep their identity, and their colour unless `marks` has another one. `scope` is for the days of repeating entries.
    pub fn set_day(&mut self, date: Date, base: &[Entry], lines: &[Line], marks: &[Mark], scope: Scope) -> Result<bool> {
        let now = self.range(date, date)?;
        let from = match_lines(base, lines, marks);
        self.act((date, date), |w| {
            // Single entries of the day in their order
            let mut day: Vec<(bool, Row)> = Vec::new();
            for (n, (line, k)) in lines.iter().zip(&from).enumerate() {
                let was = k.map(|k| &base[k]);
                let color = marks.get(n).and_then(|m| m.color);
                let blank = |id| Row { id, date, line: Line::default(), more: More::default(), color: color.unwrap_or(w.store.color), sort: n as i64, state: State::Live, of: None };
                let (new, mut r) = match was {
                    Some(was) if was.origin.is_some() => {
                        if let Some(c) = color { w.paint(&was.id, c)? }
                        if *line == was.line { continue }
                        match w.live(&was.id)?.zip(was.origin) {
                            Some((series, origin)) if series.line.repeat.is_some() => { w.edit(series, was, origin, line, &was.more.moved(was.line.time, line.time), scope, date)?; continue }
                            // The entry is gone, but the line was edited
                            _ => (true, Row { color: color.unwrap_or(was.color), more: was.more.clone(), ..blank(w.store.new_id()?) }),
                        }
                    }
                    Some(was) => match w.get(&was.id)? {
                        Some(r) if r.state != State::Live && was.line == *line => continue, // removed elsewhere and not touched here
                        // Became a repeating entry elsewhere
                        Some(r) if r.state == State::Live && r.line.repeat.is_some() => { if was.line == *line { continue } (true, blank(w.store.new_id()?)) }
                        Some(r) => (false, r),
                        None => (true, blank(was.id.clone())),
                    },
                    None => (true, blank(w.store.new_id()?)),
                };
                let nothing = Line::default();
                let old = if new { &nothing } else { was.map_or(&nothing, |w| &w.line) };
                r.state = State::Live;
                if let Some(c) = color { r.color = c }
                if line.title != old.title { r.line.title = line.title.clone() }
                if line.time != old.time { r.more = r.more.moved(old.time, line.time); r.line.time = line.time }
                if line.done != old.done { r.line.done = line.done }
                if line.remind != old.remind { r.line.remind = line.remind.clone() }
                if line.dday != old.dday { r.line.dday = line.dday }
                if line.span != old.span { r.line.span = line.span; r.date = line.span.map_or(date, |s| s.0) }
                if let Some(rule) = &line.repeat { match w.begin(r, rule)? { Some(left) => r = left, None => continue } }
                if r.line.span.is_some() || r.date != date { w.put(r)?; continue }
                day.push((new, r));
            }
            let plain = |e: &Entry| e.origin.is_none() && e.line.span.is_none();
            for e in now.iter().filter(|e| plain(e) && !base.iter().any(|b| b.key() == e.key())) {
                if let Some(r) = w.get(&e.id)? && !day.iter().any(|d| d.1.id == r.id) { day.push((false, r)) }
            }
            // Positions stay as they are while they are in order
            let mut sort: Vec<i64> = Vec::new();
            for (new, r) in &day {
                let next = sort.last().map_or(0, |s| s + 1);
                sort.push(if *new { next } else { r.sort });
            }
            if !sort.is_sorted_by(|a, b| a < b) { sort = (0..day.len() as i64).collect() }
            for ((_, mut r), s) in day.into_iter().zip(sort) { r.sort = s; w.put(r)? }
            for (k, e) in base.iter().enumerate() {
                if !from.contains(&Some(k)) && now.iter().any(|n| n.key() == e.key()) { w.remove(e, scope)? }
            }
            Ok(())
        })
    }

    pub fn set_done(&mut self, e: &Entry, done: bool) -> Result<bool> {
        self.act((e.date, e.date), |w| {
            let Some(mut r) = w.live(&e.id)? else { return Ok(()) };
            if let Some(origin) = e.origin { r = w.one(&r, origin, e.date)? }
            if r.line.done.is_none() || r.state != State::Live { return Ok(()) }
            r.line.done = Some(done);
            w.put(r)
        })
    }
    /// All days of a repeating entry have one colour. It takes the place of one that was chosen for the look.
    pub fn set_color(&mut self, e: &Entry, color: u8) -> Result<bool> { self.color_all(std::slice::from_ref(e), color) }
    /// The same for several entries, as one action.
    pub fn color_all(&mut self, all: &[Entry], color: u8) -> Result<bool> {
        self.act(first(all), |w| {
            for e in all {
                w.paint(&e.id, color)?;
                if let Some(r) = w.live(&e.id)? { for mut r in w.own(&e.id)?.into_iter().chain([r]) { r.more.style.back = None; w.put(r)? } }
            }
            Ok(())
        })
    }
    /// Changes the look of entries. Of a repeating one all days that look alike change with it.
    pub fn style_all(&mut self, all: &[Entry], f: impl Fn(&Entry) -> Style) -> Result<bool> {
        self.act(first(all), |w| {
            for e in all {
                let (was, now) = (e.more.style, f(e));
                let Some(r) = w.live(&e.id)? else { continue };
                for mut r in w.own(&e.id)?.into_iter().chain([r]) {
                    // A day that was removed stays as it is in the trash
                    if r.state != State::Live { continue }
                    if r.more.style == was || r.of.as_ref().map(|o| o.1) == e.origin { r.more.style = now; w.put(r)? }
                }
            }
            Ok(())
        })
    }
    pub fn remove_all(&mut self, all: &[Entry]) -> Result<bool> {
        self.act(first(all), |w| { for e in all { w.remove(e, Scope::This)? } Ok(()) })
    }
    /// Counts down to an entry, or no longer. This is for all days of a repeating entry.
    pub fn set_dday(&mut self, e: &Entry, on: bool) -> Result<bool> {
        self.act((e.date, e.date), |w| {
            let Some(r) = w.live(&e.id)? else { return Ok(()) };
            for mut r in w.own(&e.id)?.into_iter().chain([r]) { r.line.dday = on; w.put(r)? }
            Ok(())
        })
    }
    pub fn remove(&mut self, e: &Entry, scope: Scope) -> Result<bool> { self.act((e.date, e.date), |w| w.remove(e, scope)) }

    /// Adds one entry: with a time before the first later one, otherwise to the end.
    pub fn add(&mut self, date: Date, line: Line, color: Option<u8>) -> Result<bool> { let color = color.unwrap_or(self.color); self.add_all(date, line, More::default(), color) }
    /// The same with everything an entry can say.
    pub fn add_all(&mut self, date: Date, line: Line, more: More, color: u8) -> Result<bool> {
        let begin = line.span.map_or(date, |s| s.0);
        let there = self.range(begin, begin)?;
        self.act((begin, begin), |w| {
            let rule = line.repeat.clone();
            let mut r = Row { id: w.store.new_id()?, date: begin, line: Line { repeat: None, ..line }, more, color, sort: there.len() as i64, state: State::Live, of: None };
            if let Some(rule) = &rule { match w.begin(r, rule)? { Some(left) => r = left, None => return Ok(()) } }
            w.settle(r, there)
        })
    }
    /// Puts an entry of one day at another place in the order of its day, counted among those that do not repeat.
    pub fn put_at(&mut self, e: &Entry, at: usize) -> Result<bool> {
        let mut day: Vec<Entry> = self.range(e.date, e.date)?.into_iter().filter(|o| o.origin.is_none() && o.line.span.is_none()).collect();
        let Some(from) = day.iter().position(|o| o.id == e.id) else { return Ok(false) };
        let mut sort: Vec<i64> = day.iter().map(|o| o.sort).collect();
        if !sort.is_sorted_by(|a, b| a < b) { sort = (0..day.len() as i64).collect() }
        let one = day.remove(from);
        day.insert(at.min(day.len()), one);
        self.act((e.date, e.date), |w| {
            for (o, sort) in day.iter().zip(sort) { if let Some(mut r) = w.live(&o.id)? { r.sort = sort; w.put(r)? } }
            Ok(())
        })
    }
    /// Moves an entry by a number of days: with a time before the first later one, otherwise to the end.
    /// Of a repeating entry only the day in question is moved.
    pub fn move_by(&mut self, e: &Entry, days: i32) -> Result<bool> {
        let Some(now) = self.find(&e.key())?.filter(|_| days != 0) else { return Ok(false) };
        let to = now.date.add(days);
        let there = self.range(to, to)?;
        self.act((now.date, to), |w| {
            let Some(mut r) = w.live(&e.id)? else { return Ok(()) };
            if let Some(origin) = e.origin { let mut one = w.one(&r, origin, now.date)?; one.put(to); return w.put(one) }
            r.put(to);
            w.settle(r, there)
        })
    }
    /// The same with a copy. Of a repeating entry only the day in question is copied, and what is done is not done there.
    pub fn copy_by(&mut self, e: &Entry, days: i32) -> Result<bool> {
        let Some(now) = self.find(&e.key())? else { return Ok(false) };
        let to = now.date.add(days);
        let there = self.range(to, to)?;
        self.act((to, to), |w| {
            let mut r = Row { id: w.store.new_id()?, date: now.date, line: Line { repeat: None, done: now.line.done.map(|_| false), ..now.line }, more: now.more, color: now.color, sort: 0, state: State::Live, of: None };
            r.put(to);
            w.settle(r, there)
        })
    }
    /// Writes an entry whose line, day and more were edited together. `e` = as it was when editing began. Only what differs is written.
    /// Another day is for this day only, also when it repeats.
    pub fn revise(&mut self, e: &Entry, date: Date, line: &Line, more: &More, color: u8, scope: Scope) -> Result<bool> {
        let begin = line.span.map_or(date, |s| s.0);
        let there = self.range(begin, begin)?;
        self.act((e.date, begin), |w| {
            if color != e.color { w.paint(&e.id, color)? }
            let Some(mut r) = w.live(&e.id)? else { return Ok(()) };
            if *line == e.line && *more == e.more && begin == e.date { return Ok(()) }
            if let Some(origin) = e.origin { return w.edit(r, e, origin, line, more, scope, date) }
            let was = &e.line;
            if line.title != was.title { r.line.title = line.title.clone() }
            if line.done != was.done { r.line.done = line.done }
            if line.remind != was.remind { r.line.remind = line.remind.clone() }
            if line.dday != was.dday { r.line.dday = line.dday }
            let time = line.time != was.time;
            if time { r.line.time = line.time }
            if more.until != e.more.until { r.more.until = more.until }
            revise(&mut r.more, &e.more, more, None);
            let moved = line.span != was.span || begin != e.date;
            if moved { r.line.span = line.span; r.date = begin }
            if let Some(rule) = &line.repeat { match w.begin(r, rule)? { Some(left) => r = left, None => return Ok(()) } }
            // Another time alone does not change the order the user gave the day
            if moved { w.settle(r, there) } else { w.put(r) }
        })
    }
    /// Changes the days an entry covers. The same day twice makes it an entry of one day.
    pub fn set_span(&mut self, e: &Entry, from: Date, to: Date) -> Result<bool> {
        let (from, to) = (from.min(to), from.max(to));
        if to.days_since(from) >= playvas_calendar_core::note::LONGEST { return Ok(false) }
        let end = self.range(from, from)?.iter().filter(|o| o.origin.is_none() && o.line.span.is_none()).map(|o| o.sort + 1).max().unwrap_or(0);
        self.act((e.date, from), |w| {
            let Some(mut r) = w.live(&e.id)? else { return Ok(()) };
            if let Some(origin) = e.origin { r = w.one(&r, origin, e.date)? }
            if r.line.span.is_some() && from == to { r.sort = end }
            r.line.span = (from != to).then_some((from, to));
            r.date = from;
            w.put(r)
        })
    }
}
