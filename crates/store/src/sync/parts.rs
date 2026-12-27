//! The parts that rows are made of. What only makes sense together is one part.
use super::*;
use playvas_calendar_core::note::{LONGEST, merged};
use std::sync::LazyLock;

/// A part with its value, when it was written and by which computer.
pub(super) type Fields = BTreeMap<String, (Value, i64, String)>;
/// Times are milliseconds with room for a count below them, so that the order holds although clocks differ.
pub(super) const SHIFTED: i64 = 16;

pub(super) struct Part { name: &'static str, columns: &'static [&'static str], /// What it is when nothing is said, as JSON.
    default: &'static str }
pub(super) struct Kind { pub name: &'static str, keys: &'static [&'static str], parts: &'static [Part] }
const fn part(name: &'static str, columns: &'static [&'static str], default: &'static str) -> Part { Part { name, columns, default } }

const ALIKE: Part = part("style", &["style"], "\"\"");
/// `changed` goes along with the others. Alone it says nothing.
const CHANGED: Part = part("changed", &["changed"], "0");
pub(super) const KINDS: &[Kind] = &[
    Kind { name: "entry", keys: &["id"], parts: &[
        part("when", &["day", "last", "repeat"], "[0,null,null]"), part("time", &["minute", "until"], "[null,null]"),
        part("title", &["title"], "\"\""), part("done", &["done"], "null"), part("color", &["color"], "4"), part("sort", &["sort"], "0"),
        part("remind", &["remind"], "\"\""), part("dday", &["dday"], "0"), part("place", &["place"], "\"\""), part("link", &["link"], "\"\""),
        part("memo", &["memo"], "\"\""), part("mark", &["mark"], "null"), part("off", &["off"], "0"), ALIKE,
        part("of", &["series", "origin"], "[null,null]"), part("state", &["deleted"], "0"), CHANGED] },
    Kind { name: "todo", keys: &["id"], parts: &[
        part("title", &["title"], "\"\""), part("done", &["done"], "null"), part("color", &["color"], "null"), part("sort", &["sort"], "0"), ALIKE,
        part("state", &["deleted"], "0"), CHANGED] },
    Kind { name: "decor", keys: &["every", "day"], parts: &[part("wash", &["color", "part"], "[null,0]"), part("sticker", &["sticker"], "\"\""), CHANGED] },
    Kind { name: "theme", keys: &["id"], parts: &[part("theme", &["name", "value", "deleted"], "[\"\",\"\",1]"), CHANGED] },
    // The note on the desk and the duty roster are settings, but not of one computer
    Kind { name: "setting", keys: &["key"], parts: &[part("value", &["value"], "\"\"")] },
];
const SETTINGS: &[(&str, &[&str])] = &[("memo", &["memo"]), ("duty", &["duty_order", "duty_colors"])];

/// Parts that are cleared with the trash.
pub(super) fn is_text(part: &str) -> bool { matches!(part, "title" | "place" | "link" | "memo" | "remind" | "style") }

fn from_cell(c: Cell) -> Value { match c { Cell::Integer(n) => json!(n), Cell::Text(s) => json!(s), _ => Value::Null } }
fn to_cell(v: &Value) -> Cell { match v { Value::Number(n) => n.as_i64().map_or(Cell::Null, Cell::Integer), Value::String(s) => Cell::Text(s.clone()), _ => Cell::Null } }

impl Part {
    fn of(&self, v: Vec<Value>) -> Value { if v.len() == 1 { v.into_iter().next().unwrap_or_default() } else { Value::Array(v) } }
}
/// What the parts of each kind are when nothing is said.
static PLAIN: LazyLock<Vec<Vec<(&'static str, Value)>>> = LazyLock::new(|| KINDS.iter().map(|k| k.parts.iter().map(|p| (p.name, serde_json::from_str(p.default).unwrap_or_default())).collect()).collect());
/// Stands for the computer of what a single day has from its repeating entry. Whatever becomes of that, the day follows it.
pub(super) const FOLLOWS: &str = "0000000000000000";
fn follows(value: Value) -> (Value, i64, String) { (value, 1, FOLLOWS.into()) }
/// What a day can have from its entry. The day itself, `when`, comes from the rule.
const FOLLOWED: &[&str] = &["time", "title", "done", "color", "sort", "remind", "dday", "place", "link", "memo", "mark", "off", "style"];
/// Who writes something down, and when. `since` = when a copy was restored, in milliseconds.
pub(super) struct Say { pub stamp: i64, pub since: i64, pub me: String }
/// What each computer had in its note when it came along. Such a text is added to the others until someone writes the note anew.
const FIRST: &str = "first:";
/// The note: the text that was written last with those that its writer did not know. The order in which they came does not matter.
fn note(fields: &Fields) -> String {
    let last = fields.get("value").and_then(|v| Some((v.0.get(0)?.as_str()?, v.0.get(1)?.as_array()?)));
    let mut text = last.map_or(String::new(), |l| l.0.to_string());
    for (name, v) in fields {
        let (Some(device), Some(first)) = (name.strip_prefix(FIRST), v.0.as_str()) else { continue };
        if last.is_some_and(|l| l.1.iter().any(|d| d.as_str() == Some(device))) { continue }
        text = if text.is_empty() { first.into() } else { merged("", first, &text) };
    }
    text
}
/// The values of the parts, in their order.
pub(super) type Parts = Vec<Value>;
type Base = (String, Option<String>);

impl Kind {
    pub(super) fn plain(&self) -> &'static [(&'static str, Value)] { KINDS.iter().position(|k| k.name == self.name).map_or(&[], |n| &PLAIN[n]) }
    /// The repeating entry, when the row is a single day of it.
    pub(super) fn series(&self, row: &Parts) -> Option<String> { row.get(self.at("of")?)?.get(0)?.as_str().map(String::from) }
    pub(super) fn has_title(&self) -> bool { self.at("title").is_some() }
    fn at(&self, name: &str) -> Option<usize> { self.parts.iter().position(|p| p.name == name) }
    fn columns(&self) -> Vec<&'static str> { self.parts.iter().flat_map(|p| p.columns.iter().copied()).collect() }
    fn gather(&self, mut next: impl FnMut() -> Result<Value>) -> Result<Parts> {
        self.parts.iter().map(|p| Ok(p.of(p.columns.iter().map(|_| next()).collect::<Result<_>>()?))).collect()
    }
    fn setting(t: &Connection, id: &str) -> Result<Option<Parts>> {
        let Some((_, keys)) = SETTINGS.iter().find(|s| s.0 == id) else { return Ok(None) };
        let all: Vec<Value> = keys.iter().map(|k| Ok(json!(t.prepare_cached("SELECT value FROM setting WHERE key = ?1")?.query_row([k], |r| r.get::<_, String>(0)).optional()?.unwrap_or_default()))).collect::<Result<_>>()?;
        Ok(Some(vec![if all.len() == 1 { all[0].clone() } else { Value::Array(all) }]))
    }
    /// Every row with what is known of it.
    pub(super) fn each(&self, t: &Connection, mut f: impl FnMut(String, Parts, Option<Base>) -> Result<()>) -> Result<()> {
        if self.name == "setting" {
            for (id, _) in SETTINGS {
                let base = t.query_row("SELECT data, held FROM base WHERE kind = 'setting' AND id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
                if let Some(row) = Kind::setting(t, id)? { f(id.to_string(), row, base)? }
            }
            return Ok(());
        }
        let key = self.keys.iter().map(|k| format!("r.{k}")).collect::<Vec<_>>().join(" || ':' || ");
        let columns = self.columns().iter().map(|c| format!("r.{c}")).collect::<Vec<_>>().join(", ");
        let mut q = t.prepare(&format!("SELECT {key}, b.data, b.held, {columns} FROM {} r LEFT JOIN base b ON b.kind = '{}' AND b.id = {key}", self.name, self.name))?;
        let mut rows = q.query([])?;
        while let Some(r) = rows.next()? {
            let mut n = 2;
            let parts = self.gather(|| { n += 1; Ok(from_cell(r.get(n)?)) })?;
            f(r.get(0)?, parts, r.get::<_, Option<String>>(1)?.map(|d| Ok::<_, Error>((d, r.get(2)?))).transpose()?)?;
        }
        Ok(())
    }
    /// The values of its keys, unless the id is not one of this kind.
    fn key(&self, id: &str) -> Option<Vec<Cell>> {
        if self.keys.len() == 1 { return Some(vec![Cell::Text(id.into())]) }
        let (every, day) = id.split_once(':')?;
        let (every, day): (i64, i64) = (every.parse().ok()?, day.parse().ok()?);
        let fits = match every { 0 => is_day(day), 1 => (1..=31).contains(&day), 2 => (1..=12).contains(&(day / 100)) && (1..=31).contains(&(day % 100)), _ => false };
        (fits && format!("{every}:{day}") == id).then(|| vec![Cell::Integer(every), Cell::Integer(day)])
    }
    pub(super) fn one(&self, t: &Connection, id: &str) -> Result<Option<Parts>> {
        if self.name == "setting" { return Kind::setting(t, id) }
        let Some(key) = self.key(id) else { return Ok(None) };
        let which = self.keys.iter().map(|k| format!("{k} = ?")).collect::<Vec<_>>().join(" AND ");
        t.prepare_cached(&format!("SELECT {} FROM {} WHERE {which}", self.columns().join(", "), self.name))?
            .query_row(rusqlite::params_from_iter(key), |r| { let mut n = 0; self.gather(|| { n += 1; Ok(from_cell(r.get(n - 1)?)) }) }).optional()
    }
    pub(super) fn write(&self, t: &Connection, id: &str, row: &Parts) -> Result<()> {
        let cells: Vec<Cell> = row.iter().zip(self.parts).flat_map(|(v, p)| match v { Value::Array(a) if p.columns.len() > 1 || self.name == "setting" => a.iter().map(to_cell).collect(), v => vec![to_cell(v)] }).collect();
        if self.name == "setting" {
            let keys = SETTINGS.iter().find(|s| s.0 == id).map_or(&[][..], |s| s.1);
            for (k, v) in keys.iter().zip(cells) { t.execute("INSERT INTO setting (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = ?2", params![k, v])?; }
            return Ok(());
        }
        let Some(mut all) = self.key(id) else { return Ok(()) };
        let mut names = self.keys.to_vec();
        names.extend(self.columns());
        all.extend(cells);
        if self.name == "decor" {
            // An empty one was taken away
            all.push(Cell::Integer((row[0][0].is_null() && row[1] == json!("")) as i64));
            names.push("deleted");
        }
        let marks = vec!["?"; all.len()].join(", ");
        let set = names[self.keys.len()..].iter().map(|n| format!("{n} = excluded.{n}")).collect::<Vec<_>>().join(", ");
        t.prepare_cached(&format!("INSERT INTO {} ({}) VALUES ({marks}) ON CONFLICT ({}) DO UPDATE SET {set}", self.name, names.join(", "), self.keys.join(", ")))?.execute(rusqlite::params_from_iter(all))?;
        Ok(())
    }

    /// Whether something else is seen. The time of the change is not.
    pub(super) fn looks_other(&self, a: &Parts, b: &Parts) -> bool { (0..a.len()).any(|n| self.parts[n].name != "changed" && a[n] != b[n]) }
    /// Whether it was removed and is there again.
    pub(super) fn is_back(&self, was: &Parts, now: &Parts) -> bool { self.has_title() && self.at("state").is_some_and(|s| was[s] != json!(0) && now[s] == json!(0)) }
    /// The value of a part as the row should have it.
    fn was(&self, n: usize, known: &Fields, held: &Option<Map<String, Value>>) -> Value {
        let p = &self.plain()[n];
        match held.as_ref().and_then(|h| h.get(p.0)).or(known.get(p.0).map(|f| &f.0)) { None => p.1.clone(), Some(Value::Null) if is_text(p.0) => json!(""), Some(v) => v.clone() }
    }
    /// What a row is together with its repeating entry, `of`, which has to be whole itself. Nothing of this is kept or sent:
    /// it is the same on all computers that know the same, in whatever order they heard of it.
    pub(super) fn joined(&self, mut own: Fields, of: Option<&Fields>) -> Fields {
        let Some(of) = of.filter(|_| self.name == "entry") else { return own };
        let value = |f: &Fields, p: &str| f.get(p).map_or(Value::Null, |f| f.0.clone());
        let (state, all) = (value(&own, "state"), value(of, "state"));
        let live = |v: &Value| *v == json!(0);
        let when = value(of, "when");
        // An entry that does not repeat any more has no days. One with something of its own is an entry like others now
        let single = when[2].is_null();
        if (live(&all) || single) && self.fits("when", &when) && let Some(origin) = value(&own, "of")[1].as_i64() {
            let (origin, start) = (Date::from_number(origin as i32), Date::from_number(when[0].as_i64().unwrap_or(0) as i32));
            let rule = when[2].as_str().and_then(Repeat::from_code).filter(|r| r.gives(start, origin));
            match rule {
                Some(rule) => if let Some(f) = own.get_mut("when") && f.2 == FOLLOWS { f.0 = day_of(&when, &rule, start, origin) },
                // Done or left out before the rule was changed: the day is not there any more. What was written there stays
                // So is the one that stands for the entry itself now
                None => if !written(&own) && let (Some(s), Some(w)) = (own.get_mut("state"), of.get("when")) && (w.1 > s.1 || (single && origin == start)) { s.0 = json!(3) },
            }
        }
        // All of them were removed, and are brought back together
        let known = !all.is_null();
        if live(&state) && !live(&all) && known && !single {
            if let Some(s) = own.get_mut("state") { s.0 = if all == json!(3) { all } else { json!(1) } }
            if let (Some(c), Some(all)) = (own.get_mut("changed"), of.get("changed")) { c.0 = all.0.clone() }
        }
        // Nothing to follow any more. Its text may be cleared on some computers and not on others
        if single && known { return own }
        // The text of a day that was cleared from the trash is not there again because of its entry, unless the day is
        let there = live(&value(&own, "state")) && own.get("title").is_some_and(|t| t.2 == FOLLOWS || !t.0.is_null());
        for p in FOLLOWED { if let Some(f) = own.get_mut(*p) && f.2 == FOLLOWS && let Some(v) = of.get(*p) && (there || !f.0.is_null()) { f.0 = v.0.clone() } }
        own
    }
    /// The same as it is shown.
    pub(super) fn whole(&self, own: Fields, of: Option<&Fields>) -> Fields {
        let mut f = self.joined(own, of);
        // It was done before it began to repeat elsewhere. That does not make all of its days done
        if self.name == "entry" && f.get("when").is_some_and(|w| !w.0[2].is_null()) && let Some(d) = f.get_mut("done") && d.0 == json!(1) { d.0 = json!(0) }
        // Without a title there is nothing to show
        let named = !self.has_title() || f.get("title").is_some_and(|t| !t.0.is_null());
        if !named && let Some(s) = f.get_mut("state") && s.0 == json!(0) { s.0 = json!(3) }
        f
    }
    /// What is known of a row after the user changed it. `None` = nothing was changed. `of` = the repeating entry that it is a day of, as it is shown.
    /// Rows know when they were changed, which may be long ago when the program was closed soon after.
    pub(super) fn differs(&self, id: &str, row: &Parts, mut known: Option<Fields>, held: Option<Map<String, Value>>, say: &Say, of: Option<&Fields>) -> Option<(Fields, Option<Map<String, Value>>)> {
        let me = &say.me;
        let now = say.stamp >> SHIFTED;
        if self.name == "setting" {
            let empty = |v: &Value| *v == json!("");
            let Some(mut fields) = known else {
                if row[0].as_array().map_or(empty(&row[0]), |a| a.iter().all(empty)) { return None }
                // Settings do not know when they were changed. The first computer that came along decides, but notes are put together
                let (name, at) = if id == "memo" { (format!("{FIRST}{me}"), 1) } else { ("value".into(), ((1 << 42) - now).max(1)) };
                return Some((Fields::from([(name, (row[0].clone(), at, me.clone()))]), None));
            };
            let new = if id == "memo" {
                if json!(note(&fields)) == row[0] { return None }
                json!([row[0], fields.keys().filter_map(|k| k.strip_prefix(FIRST)).collect::<Vec<_>>()])
            } else if self.was(0, &fields, &held) == row[0] { return None } else { row[0].clone() };
            let at = say.stamp.max(1 + fields.get("value").map_or(0, |f| f.1));
            fields.insert("value".into(), (new, at, me.clone()));
            return Some((fields, None));
        }
        let changed = |since: i64| row.last().and_then(Value::as_i64).unwrap_or(0).max(since).clamp(1, now) << SHIFTED;
        let write = |f: &mut Fields, n: usize, at: i64| { f.insert(self.parts[n].name.into(), (self.told(n, row), at, me.clone())); };
        let live = |v: &Value| *v == json!(0);
        let (state, title) = (self.at("state"), self.at("title"));
        let cleared = title.is_some() && state.is_some_and(|s| !live(&row[s])) && self.parts.iter().zip(row).all(|(p, v)| !is_text(p.name) || *v == json!(""));
        // The user went back to a copy: all is meant as it is there, whatever was changed or cleared elsewhere in the meantime
        let before = if say.since > 0 && self.name != "theme" { known.take() } else { None };
        let Some(mut fields) = known else {
            let (mut fields, at) = (Fields::new(), changed(say.since).max(1 + before.iter().flat_map(|b| b.values()).map(|f| f.1).max().unwrap_or(0)));
            for (n, p) in self.parts.iter().enumerate() {
                // What is empty on a day was not chosen to be. Another computer may have something there
                if (cleared && is_text(p.name)) || (self.name == "decor" && p.name != "changed" && row[n] == self.plain()[n].1) {
                    fields.insert(p.name.into(), (if cleared { Value::Null } else { row[n].clone() }, 1, me.clone()));
                } else { write(&mut fields, n, at) }
            }
            if let (Some(of), Some(state)) = (of, state) {
                // Removed together with its entry
                let all = of.get("state").map_or(&Value::Null, |s| &s.0);
                if !live(all) && !of["when"].0[2].is_null() && (row[state] == json!(1) || row[state] == *all) { fields.insert("state".into(), (json!(0), at, me.clone())); }
                let mut try_it = fields.clone();
                for (n, p) in self.parts.iter().enumerate() { if (FOLLOWED.contains(&p.name) || p.name == "when") && fields[p.name].1 > 1 { try_it.insert(p.name.into(), follows(row[n].clone())); } }
                let shown = self.joined(try_it.clone(), Some(of));
                for (n, p) in self.parts.iter().enumerate() { if shown[p.name].2 == FOLLOWS && shown[p.name].0 == row[n] { fields.insert(p.name.into(), try_it[p.name].clone()); } }
                // Nothing was changed after all, so it is no reason to have the day back
                if fields["state"].0 == json!(0) && fields.iter().all(|(p, f)| f.2 == FOLLOWS || matches!(p.as_str(), "of" | "state" | "changed")) { for p in ["state", "changed"] { if let Some(f) = fields.get_mut(p) { *f = follows(f.0.clone()) } } }
            }
            for (p, old) in before.into_iter().flatten() {
                let n = self.at(&p);
                // Not known to this version, or not shown by it
                let Some(n) = n.filter(|_| !held.as_ref().is_some_and(|h| h.contains_key(&p))) else { fields.insert(p, old); continue };
                let new = &fields[&p];
                if new.1 > old.1 { continue }
                if old.2 != FOLLOWS { write(&mut fields, n, at) } else if !old.0.is_null() { fields.insert(p, old); }
            }
            let held = held.unwrap_or_default();
            self.agree(&mut fields, row, of, &held, at, me);
            return Some((fields, (!held.is_empty()).then_some(held)));
        };
        let shown = self.whole(fields.clone(), of);
        // A text that was cleared and is empty now that the row is there again is empty, whoever still has it
        let back = title.is_some() && state.is_some_and(|s| live(&row[s]) && !live(&shown[self.parts[s].name].0));
        let empty = |p: &str| back && p != "title" && is_text(p) && fields.get(p).is_some_and(|f| f.0.is_null() && f.2 != FOLLOWS);
        let new: Vec<usize> = (0..row.len()).filter(|n| { let p = self.parts[*n].name; p != "changed" && !self.left(*n, &fields, &shown, row) && (self.was(*n, &shown, &held) != row[*n] || empty(p)) }).collect();
        if new.is_empty() { return None }
        let mut held = held.unwrap_or_default();
        // Later than what it takes the place of, also when a clock is slow
        let stamp = changed(say.since).max(1 + new.iter().map(|n| self.parts[*n].name).chain(["state", "changed"]).filter_map(|p| fields.get(p)).map(|f| f.1).max().unwrap_or(0));
        let text = |n: &usize| is_text(self.parts[*n].name);
        if cleared && new.iter().any(text) {
            // A day that was left out stays one, so only a time tells the others that it was cleared by the user
            let told = state.is_some_and(|s| row[s] == json!(2)) && row.last().and_then(Value::as_i64) > fields.get("changed").and_then(|f| f.0.as_i64());
            for (_, f) in fields.iter_mut().filter(|(p, _)| is_text(p)) { *f = if told { (Value::Null, stamp.max(f.1 + 1), me.clone()) } else { (Value::Null, f.1, f.2.clone()) } }
            if told { write(&mut fields, row.len() - 1, stamp) }
            held.retain(|name, _| !is_text(name));
            for n in new.into_iter().filter(|n| !text(n)) {
                // That is no later than the removal, so that it cannot undo that it was brought back elsewhere
                let at = fields.get("state").filter(|f| Some(n) == state && !live(&f.0)).map_or(stamp, |f| f.1 + 1);
                write(&mut fields, n, at);
                held.remove(self.parts[n].name);
            }
            return Some((fields, (!held.is_empty()).then_some(held)));
        }
        let only_order = new.iter().all(|n| self.parts[*n].name == "sort");
        // It is not a day of that entry any more, and has nothing to follow
        let alone = of.is_none() && new.iter().any(|n| self.parts[*n].name == "of");
        for n in 0..row.len() {
            let p = self.parts[n].name;
            // What is changed later than it was removed elsewhere is there again
            let along = !only_order && !held.contains_key(p) && (p == "changed" || (p == "state" && live(&row[n])));
            if new.contains(&n) || along || (alone && fields.get(p).is_some_and(|f| f.2 == FOLLOWS)) { write(&mut fields, n, stamp); held.remove(p); }
        }
        self.agree(&mut fields, row, of, &held, stamp, me);
        Some((fields, (!held.is_empty()).then_some(held)))
    }
    /// Whether a part belongs to a day that is not there and follows its entry. The row was not changed with the entry, which does not mean anything.
    /// Only a text that was cleared does.
    fn left(&self, n: usize, own: &Fields, shown: &Fields, row: &Parts) -> bool {
        let p = self.parts[n].name;
        p != "state" && !(is_text(p) && row[n] == json!("")) && own.get(p).is_some_and(|f| f.2 == FOLLOWS) && shown.get("state").is_some_and(|s| s.0 != json!(0)) && self.at("state").is_some_and(|s| row[s] != json!(0))
    }
    /// How the part of a row is written down. A title is never empty, only cleared.
    fn told(&self, n: usize, row: &Parts) -> Value { if self.has_title() && self.parts[n].name == "title" && row[n] == json!("") { Value::Null } else { row[n].clone() } }
    /// Whatever would still be shown differently from the row is written down as well. One part can depend on another.
    fn agree(&self, own: &mut Fields, row: &Parts, of: Option<&Fields>, held: &Map<String, Value>, at: i64, me: &str) {
        for _ in 0..3 {
            // A day that was left when the rule of its entry was changed is as new as the rule
            let rule = of.and_then(|o| o.get("when")).map_or(0, |w| w.1);
            let shown = self.whole(own.clone(), of);
            let other: Vec<usize> = (0..row.len()).filter(|n| { let p = self.parts[*n].name; p != "changed" && !held.contains_key(p) && !self.left(*n, own, &shown, row) && self.was(*n, &shown, &None) != row[*n] }).collect();
            if other.is_empty() { return }
            for n in other {
                let p = self.parts[n].name;
                let at = at.max(own.get(p).map_or(0, |f| f.1 + 1)).max(if p == "state" { rule } else { 0 });
                own.insert(p.into(), (self.told(n, row), at, me.into()));
            }
        }
        debug_assert!(false, "{own:?} {of:?} {row:?}");
    }

    /// The row as it should be, made of the whole fields, and what cannot be shown with what is there instead. `None` = there can be no row yet.
    pub(super) fn fitted(&self, id: &str, fields: &Fields, was: Option<&[Value]>) -> (Option<Parts>, Map<String, Value>) {
        let mut held = Map::new();
        if self.name == "setting" && !SETTINGS.iter().any(|s| s.0 == id) { return (None, held) }
        if id == "memo" && self.name == "setting" { return (Some(vec![json!(note(fields))]), held) }
        if self.key(id).is_none() || (was.is_none() && self.name == "entry" && !fields.get("when").is_some_and(|w| self.fits("when", &w.0))) { return (None, held) }
        let mut row = Vec::new();
        for (n, p) in self.parts.iter().enumerate() {
            let have = was.map_or_else(|| if p.name == "state" { json!(3) } else { self.plain()[n].1.clone() }, |w| w[n].clone());
            row.push(match fields.get(p.name).map(|f| &f.0) {
                Some(Value::Null) if is_text(p.name) => json!(""),
                Some(v) if self.fits(p.name, v) => v.clone(),
                Some(_) => { held.insert(p.name.into(), have.clone()); have }
                None => have,
            });
        }
        // Parts of a newer version are only passed on
        (Some(row), held)
    }
    /// Whether a value is one that this version can read. Files from elsewhere may hold anything.
    fn fits(&self, name: &str, v: &Value) -> bool {
        let within = |v: &Value, a: i64, b: i64| v.as_i64().is_some_and(|n| (a..=b).contains(&n));
        let or_none = |v: &Value, a, b| v.is_null() || within(v, a, b);
        let text = |v: &Value| v.as_str().is_some_and(|s| s.len() <= 1 << 20 && !s.contains('\0'));
        let list = |n: usize| v.as_array().filter(|a| a.len() == n);
        match (self.name, name) {
            ("entry", "when") => list(3).is_some_and(|a| {
                let Some(day) = a[0].as_i64().filter(|d| is_day(*d)) else { return false };
                or_none(&a[1], day, day + LONGEST as i64) && (a[2].is_null() || a[2].as_str().is_some_and(|c| Repeat::from_code(c).is_some()))
            }),
            ("entry", "time") => list(2).is_some_and(|a| a.iter().all(|t| or_none(t, 0, 1439))),
            ("entry", "of") => list(2).is_some_and(|a| (a[0].is_null() && a[1].is_null()) || (a[0].as_str().is_some_and(|s| s.len() <= 100) && a[1].as_i64().is_some_and(is_day))),
            ("entry", "remind") => v.as_str().is_some_and(|s| s.split(',').filter(|m| !m.is_empty()).all(|m| m.parse::<u16>().is_ok_and(|m| m <= REMIND_MOST))),
            ("todo", "done") => v.is_null() || v.as_i64().is_some_and(is_day),
            ("entry", "done") => or_none(v, 0, 1),
            ("entry", "dday" | "off") => within(v, 0, 1),
            ("entry", "color") => within(v, 0, 255),
            ("todo", "color") => or_none(v, 0, 255),
            // Only what would be written again just like that. Something newer is held back, and not lost with the next change
            ("entry", "mark") => v.is_null() || v.as_u64().is_some_and(|n| n < 256 && Sign::from_number(n as u8).is_some()),
            ("entry" | "todo", "style") => v.as_str().is_some_and(|s| Style::from_code(s).code() == s),
            ("entry" | "todo", "state") => within(v, 0, 3),
            ("entry" | "todo", "sort") => within(v, -(1 << 40), 1 << 40),
            ("decor", "wash") => list(2).is_some_and(|a| or_none(&a[0], 0, 0xffffff) && within(&a[1], 0, 100)),
            ("theme", "theme") => list(3).is_some_and(|a| text(&a[0]) && text(&a[1]) && within(&a[2], 0, 1)),
            ("setting", _) => text(v) || list(2).is_some_and(|a| a.iter().all(text)),
            (_, "changed") => within(v, 0, 1 << 46),
            _ => text(v),
        }
    }
    /// Marks rows as gone that only the other file, attached as `now`, has.
    pub(super) fn leave(&self, t: &Connection) -> Result<()> {
        let known = |key: &str| format!("EXISTS (SELECT 1 FROM base b WHERE b.kind = '{}' AND b.id = {key})", self.name);
        if self.name == "entry" {
            // The copy may be from a moment when a day had arrived and its entry had not
            let all: String = t.query_row("SELECT group_concat(name) FROM pragma_table_info('entry')", [], |r| r.get(0))?;
            t.execute(&format!("INSERT INTO entry ({all}) SELECT {all} FROM now.entry WHERE id NOT IN (SELECT id FROM main.entry) AND id IN (SELECT series FROM main.entry WHERE deleted = 0)"), [])?;
            t.execute("UPDATE entry SET deleted = o.deleted FROM (SELECT id, deleted FROM main.entry WHERE deleted <> 0 AND repeat IS NOT NULL) o WHERE entry.series = o.id AND entry.deleted = 0", [])?;
        }
        match self.name {
            "entry" => t.execute(&format!("INSERT INTO entry (id, day, last, repeat, minute, title, color, sort, deleted, series, origin, changed)
                SELECT id, day, last, repeat, minute, '', color, sort, 3, series, origin, changed FROM now.entry r WHERE id NOT IN (SELECT id FROM main.entry) AND {}", known("r.id")), [])?,
            "todo" => t.execute(&format!("INSERT INTO todo (id, title, color, sort, deleted, changed) SELECT id, '', color, sort, 3, changed FROM now.todo r WHERE id NOT IN (SELECT id FROM main.todo) AND {}", known("r.id")), [])?,
            "decor" => t.execute(&format!("INSERT INTO decor (every, day, color, part, sticker, deleted, changed) SELECT every, day, NULL, 0, '', 1, changed FROM now.decor r
                WHERE NOT EXISTS (SELECT 1 FROM main.decor d WHERE d.every = r.every AND d.day = r.day) AND {}", known("r.every || ':' || r.day")), [])?,
            _ => 0,
        };
        Ok(())
    }
}
/// Whether a single day has something of its own besides that it is done.
fn written(own: &Fields) -> bool { FOLLOWED.iter().any(|p| !matches!(*p, "done" | "color" | "sort") && own.get(*p).is_some_and(|f| f.2 != FOLLOWS)) }
/// The day that a repeating entry gives for `origin`, as a part.
fn day_of(when: &Value, rule: &Repeat, start: Date, origin: Date) -> Value {
    let shown = rule.days(start, origin, origin.add(SHIFT)).into_iter().find(|d| d.0 == origin).map_or(origin, |d| d.1).number() as i64;
    json!([shown, when[1].as_i64().map(|l| shown + l - start.number() as i64), null])
}
/// Days from the year 1 to 9999.
fn is_day(n: i64) -> bool { (-719_162..=2_932_896).contains(&n) }
