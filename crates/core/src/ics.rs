//! Files of other calendars: iCalendar (`.ics`) and tables (`.csv`, in `table`).
//!
//! Nothing is guessed silently. What cannot be read as it was meant is listed in `Read::left`,
//! and what was taken over a little differently in `Read::altered`.
use crate::{date::Date, style::Style, more::{self, Clock, More, Sign}, note::{GUARD, LONGEST, Line, MORNING, REMIND_MOST, REMINDERS}, repeat::{Holidays, On, Repeat}};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

/// An entry in a file.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Found {
    /// Always the same for the same entry, so that a file can be read twice.
    pub id: String,
    pub date: Date,
    pub line: Line,
    pub more: More,
    pub color: Option<u8>,
    /// Days of a repeating entry that differ from its rule, by the day the rule gives. `None` = left out.
    pub days: Vec<(Date, Option<Own>)>,
    /// Written by this program, so that the order in the file is the one the user gave the day.
    pub ours: bool,
}
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Own { pub date: Date, pub line: Line, pub more: More }
/// Something to do without a day.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Loose { pub id: String, pub title: String, pub done: bool, pub color: Option<u8>, pub style: Style }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why {
    /// A way of repeating that this calendar does not have.
    Rule,
    /// No day, or one that cannot be read.
    Day,
    /// A time zone that is not known, or a repeating entry whose time changes with it.
    Zone,
    /// Longer than a year.
    Long,
    /// The file ends in the middle of it.
    Broken,
    /// Repeats on a day that not every month has. It is taken to the last day of those months.
    LastDay,
    /// The memo is longer than can be written.
    Memo,
}
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Left { pub title: String, pub date: Option<Date>, pub why: Why }
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Read { pub entries: Vec<Found>, pub loose: Vec<Loose>, pub left: Vec<Left>, pub altered: Vec<Left> }
impl Read {
    pub fn is_empty(&self) -> bool { self.entries.is_empty() && self.loose.is_empty() && self.left.is_empty() }
    /// First and last day that something begins on.
    pub fn range(&self) -> Option<(Date, Date)> { Some((self.entries.iter().map(|e| e.date).min()?, self.entries.iter().map(|e| e.date).max()?)) }
}
/// Local time of a minute since 1970 in UTC, both as minutes.
pub type Local<'a> = &'a dyn Fn(i64) -> i64;

const NAME: &str = "@playvas-calendar";
const UNTITLED: &str = "제목 없음";
const PLACE: usize = 200;
pub(crate) const LINK: usize = 2000;

/// 32 hexadecimal digits that stand for a text (FNV-1a).
pub fn id(parts: &[&str]) -> String {
    let mut h: u128 = 0x6c62272e07bb014262b821756295c58d;
    for p in parts { for b in p.bytes().chain([0x1f]) { h = (h ^ b as u128).wrapping_mul(0x0000000001000000000000000000013b) } }
    format!("{h:032x}")
}
/// A title or place on one line.
pub(crate) fn words(s: &str, most: usize) -> String { s.replace(GUARD, "").split(|c: char| c.is_control() || c.is_whitespace()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ").chars().take(most).collect::<String>().trim_end().into() }
pub(crate) fn titled(s: &str) -> String { let t = words(s, 500); if t.is_empty() { UNTITLED.into() } else { t } }
/// A memo, and whether it had to be shortened.
pub(crate) fn memo(s: &str) -> (String, bool) {
    let s: String = s.replace("\r\n", "\n").replace('\r', "\n").chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect();
    let s = s.trim_start_matches('\n').trim_end();
    (s.chars().take(more::MEMO).collect::<String>().trim_end().into(), s.chars().nth(more::MEMO).is_some())
}
pub(crate) fn in_range(d: Date) -> bool { (1900..=2100).contains(&d.ymd().0) }
pub(crate) fn split(minutes: i64) -> (Date, Clock) { let m = minutes.rem_euclid(1440); (Date::from_number(minutes.div_euclid(1440) as i32), ((m / 60) as u8, (m % 60) as u8)) }
pub(crate) fn joined(d: Date, t: Clock) -> i64 { d.number() as i64 * 1440 + t.0 as i64 * 60 + t.1 as i64 }

/// Days and times of an entry from its beginning and end. An end that is not later than the beginning, less than a day after it, stays on one day,
/// and one at midnight does not touch the day that begins then. `exact` = the last day counts as it is written.
pub(crate) fn between(date: Date, time: Option<Clock>, end: Option<(Date, Option<Clock>)>, exact: bool) -> Result<(Option<(Date, Date)>, Option<Clock>), Why> {
    let Some((mut last, mut until)) = end.filter(|e| (e.0, e.1) > (date, time)) else { return Ok((None, None)) };
    let night = !exact && last == date.add(1) && time.zip(until).is_some_and(|(a, b)| b <= a);
    if !exact && !night && last > date && until == Some((0, 0)) { (last, until) = (last.add(-1), None) }
    if last.days_since(date) >= LONGEST { return Err(Why::Long) }
    Ok(((last != date && !night).then_some((date, last)), until.filter(|_| time.is_some())))
}

struct Prop { name: String, params: Vec<(String, String)>, value: String }
impl Prop {
    fn param(&self, name: &str) -> Option<&str> { self.params.iter().find(|p| p.0 == name).map(|p| p.1.as_str()) }
    /// `BEGIN;TZID="A:B":value`
    fn read(line: &str) -> Option<Prop> {
        let (mut quoted, mut cuts, mut end) = (false, Vec::new(), None);
        for (i, c) in line.char_indices() {
            match c { '"' => quoted = !quoted, ';' if !quoted => cuts.push(i), ':' if !quoted => { end = Some(i); break } _ => {} }
        }
        let end = end?;
        cuts.push(end);
        let params = cuts.windows(2).filter_map(|w| line[w[0] + 1..w[1]].split_once('=')).map(|(k, v)| (k.to_ascii_uppercase(), v.trim_matches('"').to_string())).collect();
        // Some programs write a group in front: `item1.URL`
        let name = line[..cuts[0]].rsplit('.').next()?.trim().to_ascii_uppercase();
        Some(Prop { name, params, value: line[end + 1..].into() })
    }
}
#[derive(Default)]
struct Part { kind: String, props: Vec<Prop>, parts: Vec<Part>, open: bool }
impl Part {
    fn prop(&self, name: &str) -> Option<&Prop> { self.props.iter().find(|p| p.name == name) }
    fn value(&self, name: &str) -> &str { self.prop(name).map_or("", |p| p.value.trim()) }
    fn text(&self, name: &str) -> String { self.prop(name).map_or(String::new(), |p| plain(&p.value)) }
    fn own(&self, name: &str) -> Option<&str> { self.prop(name).map(|p| p.value.trim()) }
    fn title(&self) -> String { titled(&self.text("SUMMARY")) }
}
fn plain(s: &str) -> String {
    let (mut out, mut chars) = (String::new(), s.chars());
    while let Some(c) = chars.next() {
        match c { '\\' => match chars.next() { Some('n' | 'N') => out.push('\n'), Some(c) => out.push(c), None => {} }, c => out.push(c) }
    }
    out
}
/// Parts within parts. A reminder of an entry of a calendar is the third.
const DEEPEST: usize = 8;
/// What is read. The rest is not kept.
const READ: [&str; 23] = ["BEGIN", "END", "UID", "DTSTART", "DTEND", "DUE", "DURATION", "SUMMARY", "LOCATION", "DESCRIPTION", "URL", "STATUS", "COMPLETED", "RRULE", "RDATE", "EXRULE", "EXDATE", "RECURRENCE-ID", "ACTION", "TRIGGER", "TZID", "TZOFFSETFROM", "TZOFFSETTO"];
const WHOLE: &str = "X-MICROSOFT-CDO-ALLDAYEVENT";
fn parts(text: &str) -> Vec<Part> {
    // Long lines are folded: the next one begins with a space
    let mut lines = text.trim_start_matches('\u{feff}').split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).peekable();
    let props = std::iter::from_fn(|| {
        let mut l = lines.next()?.to_string();
        while let Some(rest) = lines.peek().and_then(|l| l.strip_prefix([' ', '\t'])) { l.push_str(rest); lines.next(); }
        Some(Prop::read(&l))
    });
    let mut open = vec![Part::default()];
    let close = |open: &mut Vec<Part>, broken: bool| if open.len() > 1 && let Some(mut p) = open.pop() { p.open = broken; open.last_mut().expect("the file itself").parts.push(p) };
    for p in props.flatten().filter(|p| READ.contains(&p.name.as_str()) || p.name == WHOLE || p.name.starts_with("X-PLAYVAS-")) {
        let kind = p.value.trim().to_ascii_uppercase();
        match p.name.as_str() {
            "BEGIN" => if open.len() < DEEPEST { open.push(Part { kind, ..Part::default() }) },
            "END" => if let Some(at) = open.iter().rposition(|o| o.kind == kind).filter(|at| *at > 0) {
                while open.len() > at + 1 { close(&mut open, true) }
                close(&mut open, false);
            },
            _ => open.last_mut().expect("the file itself").props.push(p),
        }
    }
    while open.len() > 1 { close(&mut open, true) }
    open.remove(0).parts
}

fn day(s: &str) -> Option<Date> {
    if s.len() != 8 || !s.bytes().all(|b| b.is_ascii_digit()) { return None }
    Date::new(s[..4].parse().ok()?, s[4..6].parse().ok()?, s[6..].parse().ok()?).filter(|d| in_range(*d))
}
fn time(s: &str) -> Option<Clock> {
    if !(4..=6).contains(&s.len()) || !s.bytes().all(|b| b.is_ascii_digit()) { return None }
    let (h, m): (u8, u8) = (s[..2].parse().ok()?, s[2..4].parse().ok()?);
    (h < 24 && m < 60).then_some((h, m))
}
/// `-0500` in minutes
fn offset(s: &str) -> Option<i64> {
    let (sign, rest) = match s.trim().split_at_checked(1)? { ("+", r) => (1, r), ("-", r) => (-1, r), _ => return None };
    let n = |r: std::ops::Range<usize>| rest.get(r)?.parse::<i64>().ok();
    Some(sign * (n(0..2)? * 60 + n(2..4)?))
}
/// `P1DT2H30M` in minutes
fn duration(s: &str) -> Option<i64> {
    let (sign, rest) = match s.trim().strip_prefix('-') { Some(r) => (-1, r), None => (1, s.trim().trim_start_matches('+')) };
    let (mut n, mut all) = (String::new(), 0);
    for c in rest.strip_prefix('P')?.chars() {
        if c.is_ascii_digit() && n.len() < 7 { n.push(c); continue }
        if c == 'T' { continue }
        let v: i64 = std::mem::take(&mut n).parse().ok()?;
        all += v * match c { 'W' => 10_080, 'D' => 1440, 'H' => 60, 'M' => 1, 'S' => 0, _ => return None };
    }
    n.is_empty().then_some(sign * all)
}

/// When a zone changes to another offset, in its own time before the change.
struct Turn { from: i64, before: i64, to: i64, yearly: Option<(u32, i32, u32)>, last: Option<i32> }
struct Zone(Vec<Turn>);
impl Zone {
    fn read(p: &Part) -> Option<Zone> {
        // Some list every change instead of a rule
        let listed = |p: &Part| p.props.iter().filter(|r| r.name == "RDATE").flat_map(|r| r.value.split(',').map(str::to_string)).collect::<Vec<_>>();
        let all = p.parts.iter().filter(|p| matches!(p.kind.as_str(), "STANDARD" | "DAYLIGHT")).flat_map(|p| listed(p).into_iter().map(move |d| (p, Some(d))).chain([(p, None)]));
        let turns = all.map(|(p, also)| {
            let (d, t) = also.as_deref().unwrap_or(p.value("DTSTART")).trim().split_once('T')?;
            // Some begin in 1601
            let d = Date::new(d.get(..4)?.parse().ok()?, d.get(4..6)?.parse().ok()?, d.get(6..8)?.parse().ok()?)?;
            let rule: HashMap<&str, &str> = if also.is_some() { "" } else { p.value("RRULE") }.split(';').filter_map(|r| r.split_once('=')).collect();
            let yearly = match rule.get("FREQ") {
                None => None,
                Some(&"YEARLY") => { let by = rule.get("BYDAY")?; let (n, w) = by.split_at_checked(by.len().checked_sub(2)?)?; Some((rule.get("BYMONTH").map_or(Some(d.month()), |m| m.parse().ok())?, n.parse().ok()?, weekday(w)?)) }
                Some(_) => return None,
            };
            Some(Turn { from: joined(d, time(t.trim_end_matches('Z'))?), before: offset(p.value("TZOFFSETFROM"))?, to: offset(p.value("TZOFFSETTO"))?, yearly, last: rule.get("UNTIL").and_then(|u| u.get(..4)?.parse().ok()) })
        }).collect::<Option<Vec<_>>>()?;
        (!turns.is_empty()).then_some(Zone(turns))
    }
    /// Minutes that this zone is ahead of UTC at a time in it.
    fn at(&self, wall: i64) -> i64 {
        let latest = |t: &Turn| {
            let Some((m, n, w)) = t.yearly else { return Some(t.from).filter(|f| *f <= wall) };
            let year = split(wall).0.ymd().0;
            (year - 1..=year).rev().map(|y| y.min(t.last.unwrap_or(y))).find_map(|y| {
                let all: Vec<Date> = (1..=31).filter_map(|k| Date::new(y, m, k)).filter(|d| d.weekday() == w).collect();
                let d = if n < 0 { all.iter().rev().nth((-n - 1) as usize) } else { all.get((n.max(1) - 1) as usize) }?;
                Some(joined(*d, split(t.from).1)).filter(|f| *f <= wall && *f >= t.from)
            })
        };
        match self.0.iter().filter_map(|t| Some((latest(t)?, t.to))).max_by_key(|t| t.0) { Some(t) => t.1, None => self.0.iter().min_by_key(|t| t.from).map_or(0, |t| t.before) }
    }
}
/// Zones that need no description, as they never change.
fn known(name: &str) -> Option<i64> {
    let name = name.to_ascii_lowercase();
    if ["asia/seoul", "korea standard time", "asia/tokyo", "tokyo standard time", "asia/pyongyang", "gmt+09:00", "gmt+0900"].iter().any(|k| name.ends_with(k)) { return Some(540) }
    if ["utc", "gmt", "etc/utc", "etc/gmt", "z"].contains(&name.as_str()) { return Some(0) }
    if ["asia/shanghai", "china standard time", "asia/hong_kong", "asia/singapore", "singapore standard time", "asia/taipei", "taipei standard time", "asia/manila"].iter().any(|k| name.ends_with(k)) { return Some(480) }
    if ["asia/bangkok", "asia/ho_chi_minh", "asia/jakarta", "se asia standard time"].iter().any(|k| name.ends_with(k)) { return Some(420) }
    None
}
fn weekday(code: &str) -> Option<u32> { ["SU", "MO", "TU", "WE", "TH", "FR", "SA"].iter().position(|k| *k == code).map(|n| n as u32) }

struct File<'a> { zones: HashMap<String, Zone>, local: Local<'a> }
/// A day, with its time, both local. `steady` = the difference to the time in the file is the same all year and does not change the day.
#[derive(Clone, Copy)]
struct At { date: Date, time: Option<Clock>, steady: bool }
impl File<'_> {
    fn at(&self, p: &Prop, value: &str) -> Result<At, Why> {
        let value = value.trim();
        let Some((d, t)) = value.split_once(['T', 't']) else { return Ok(At { date: day(value).ok_or(Why::Day)?, time: None, steady: true }) };
        let (d, wall) = (day(d).ok_or(Why::Day)?, time(t.trim_end_matches(['Z', 'z'])).ok_or(Why::Day)?);
        let wall = joined(d, wall);
        let ahead: Box<dyn Fn(i64) -> i64 + '_> = if t.ends_with(['Z', 'z']) { Box::new(|_| 0) } else {
            match p.param("TZID") {
                None => return Ok(At { date: d, time: Some(split(wall).1), steady: true }),
                Some(z) => match (self.zones.get(z), known(z)) { (Some(z), _) => Box::new(|w| z.at(w)), (None, Some(n)) => Box::new(move |_| n), _ => return Err(Why::Zone) },
            }
        };
        let shift = |w: i64| (self.local)(w - ahead(w)) - w;
        let (date, time) = split(wall + shift(wall));
        if !in_range(date) { return Err(Why::Day) }
        Ok(At { date, time: Some(time), steady: date == d && (1..4).all(|n| shift(wall + n * 91 * 1440) == shift(wall)) })
    }
    fn prop(&self, p: &Prop) -> Result<At, Why> { self.at(p, &p.value) }

    /// The rule of an entry that begins at `start`, and whether it means something else in short months.
    fn rule(&self, value: &str, start: At) -> Result<(Repeat, bool), Why> {
        if !start.steady { return Err(Why::Zone) }
        let mut keys: HashMap<String, String> = HashMap::new();
        for part in value.split(';').filter(|p| !p.trim().is_empty()) { let (k, v) = part.split_once('=').ok_or(Why::Rule)?; keys.insert(k.trim().to_ascii_uppercase(), v.trim().to_ascii_uppercase()); }
        let mut take = |k: &str| keys.remove(k);
        let number = |v: Option<String>| v.map(|v| v.parse::<i32>().map_err(|_| Why::Rule)).transpose();
        let (freq, days, dates, month) = (take("FREQ").ok_or(Why::Rule)?, take("BYDAY"), take("BYMONTHDAY"), number(take("BYMONTH"))?);
        let (every, nth, count, until, week) = (number(take("INTERVAL"))?.unwrap_or(1), number(take("BYSETPOS"))?, number(take("COUNT"))?, take("UNTIL"), take("WKST"));
        // Hours, numbers of weeks and the like
        if !keys.is_empty() || every < 1 { return Err(Why::Rule) }
        let (_, m, k) = start.date.ymd();
        let list = days.as_ref().map(|d| d.split(',').map(|c| { let (n, w) = c.trim().split_at_checked(c.trim().len().checked_sub(2)?)?; Some((if n.is_empty() { 0 } else { n.parse::<i32>().ok()? }, weekday(w)?)) }).collect::<Option<Vec<_>>>().ok_or(Why::Rule)).transpose()?;
        let weekly = |l: &[(i32, u32)]| if l.iter().all(|d| d.0 == 0) { Ok(On::Week(l.iter().fold(0, |all, d| all | 1 << d.1))) } else { Err(Why::Rule) };
        let one = |l: &[(i32, u32)]| {
            let (n, w) = match (l, nth) { ([(n, w)], None) => (*n, *w), ([(0, w)], Some(n)) => (n, *w), _ => return Err(Why::Rule) };
            match n { 1..=4 => Ok(On::Weekday(n as u32, w)), -1 => Ok(On::Weekday(5, w)), _ => Err(Why::Rule) }
        };
        let (mut short, mut every) = (false, every);
        let date = |v: &str| match v {
            "-1" if nth.is_none() => Ok(31),
            // The last of these days, as some programs write it
            "28,29" if nth == Some(-1) => Ok(29),
            "28,29,30" if nth == Some(-1) => Ok(30),
            _ if nth.is_some() => Err(Why::Rule),
            v => v.parse::<u32>().ok().filter(|n| (1..=31).contains(n)).ok_or(Why::Rule),
        };
        let own = |m: Option<i32>| m.is_none_or(|x| x == start.date.month() as i32);
        let on = match (freq.as_str(), &list, &dates) {
            ("DAILY", None, None) if month.is_none() && nth.is_none() => On::Day,
            ("DAILY", Some(l), None) if every == 1 && month.is_none() && nth.is_none() => weekly(l)?,
            ("WEEKLY", None, None) if month.is_none() && nth.is_none() => On::Week(1 << start.date.weekday()),
            ("WEEKLY", Some(l), None) if month.is_none() && nth.is_none() => {
                // Every other week, a week that begins on Sunday groups the days differently
                if every > 1 && l.len() > 1 && l.iter().any(|d| d.1 == 0) && week.is_some_and(|w| w != "MO") { return Err(Why::Rule) }
                weekly(l)?
            }
            ("MONTHLY", None, None) if month.is_none() && nth.is_none() => { short = k > 28; On::Month(k) }
            ("MONTHLY", None, Some(v)) if month.is_none() => { let n = date(v)?; short = n > 28 && v.parse() == Ok(n); On::Month(n) }
            ("MONTHLY", Some(l), None) if month.is_none() => one(l)?,
            ("YEARLY", None, None) if own(month) && nth.is_none() => { short = (m, k) == (2, 29); On::Year(m, k) }
            ("YEARLY", None, Some(v)) if own(month) && (month.is_some() || v.parse() == Ok(k)) && nth.is_none() => match date(v)? {
                31 if v == "-1" && m == 2 => On::Year(2, 29),
                31 if v == "-1" => On::Year(m, crate::date::days_in_month(2026, m)),
                n if v.parse() == Ok(n) => { short = (m, n) == (2, 29); On::Year(m, n) }
                _ => return Err(Why::Rule),
            },
            // The second Sunday of May
            ("YEARLY", Some(l), None) if month.is_some() && own(month) => { every *= 12; one(l)? }
            _ => return Err(Why::Rule),
        };
        let mut r = Repeat { every: u16::try_from(every).ok().filter(|n| *n <= crate::repeat::EVERY).ok_or(Why::Rule)?, ..Repeat::new(on) };
        // The first day would be one more, next to those of the rule
        if !r.matches(start.date) { return Err(Why::Rule) }
        if let Some(u) = until {
            let none = Prop { name: String::new(), params: Vec::new(), value: String::new() };
            let at = self.at(&none, &u).map_err(|_| Why::Rule)?;
            // A day whose time is after the end is not part of it
            let before = at.time.zip(start.time).is_some_and(|(u, t)| u < t);
            r.until = Some(if before { at.date.add(-1) } else { at.date });
        } else if let Some(n) = count {
            r.until = Some((0..36_600).map(|i| start.date.add(i)).filter(|d| r.gives(start.date, *d)).nth(usize::try_from(n - 1).map_err(|_| Why::Rule)?).ok_or(Why::Rule)?);
        }
        if r.until.is_some_and(|u| u < start.date) { return Err(Why::Rule) }
        Ok((r, short))
    }

    /// What an entry says without its rule. `begin` = `DTSTART`, or `DUE` of something to do.
    fn entry(&self, p: &Part, altered: &mut Vec<Left>) -> Result<(At, Line, More), Why> {
        let begin = p.prop("DTSTART").or_else(|| p.prop("DUE")).ok_or(Why::Day)?;
        let mut at = self.prop(begin)?;
        let title = p.title();
        let ours = named(p.value("UID")).is_some();
        let end = match (p.prop("DTEND").or_else(|| p.prop("DUE").filter(|_| p.kind == "VTODO")), p.prop("DURATION").and_then(|d| duration(&d.value))) {
            (Some(e), _) => { let e = self.prop(e)?; Some((e.date, e.time)) }
            (None, Some(n)) => Some(match at.time { Some(t) => { let (d, t) = split(joined(at.date, t) + n); (d, Some(t)) } None => (at.date.add((n / 1440) as i32), None) }),
            _ => None,
        };
        // Some write whole days from midnight to midnight
        let midnight = |t: Option<Clock>| t == Some((0, 0));
        let whole = p.value(WHOLE).eq_ignore_ascii_case("TRUE") && midnight(at.time) && end.is_none_or(|e| midnight(e.1));
        let end = if whole { at.time = None; end.map(|e| (e.0, None)) } else { end };
        // Without times the end is the day after the last one
        let end = match (at.time, end) { (None, Some((d, None))) if p.kind != "VTODO" => Some((d.add(-1), None)), (_, e) => e };
        let open = p.own("X-PLAYVAS-OPEN").is_some();
        let (span, until) = between(at.date, at.time, end, open || p.own("X-PLAYVAS-SPAN").is_some())?;
        let done = match (p.kind.as_str(), p.own("X-PLAYVAS-DONE")) {
            ("VTODO", _) => Some(p.value("STATUS").eq_ignore_ascii_case("COMPLETED") || p.prop("COMPLETED").is_some()),
            (_, Some(n)) => Some(n == "1"),
            _ => None,
        };
        let mut remind: Vec<u16> = p.parts.iter().filter(|a| a.kind == "VALARM" && !a.value("ACTION").eq_ignore_ascii_case("NONE")).filter_map(|a| a.prop("TRIGGER")).filter(|t| t.param("RELATED") != Some("END"))
            .filter_map(|t| duration(&t.value)).map(|n| -n + if at.time.is_none() { MORNING as i64 } else { 0 }).filter(|n| (0..=REMIND_MOST as i64).contains(n)).map(|n| n as u16).collect();
        remind.sort(); remind.dedup(); remind.truncate(REMINDERS);
        let (memo, cut) = memo(&if ours { p.text("DESCRIPTION") } else { readable(&p.text("DESCRIPTION")) });
        if cut { altered.push(Left { title: title.clone(), date: Some(at.date), why: Why::Memo }) }
        // As it was written, unless another program changed the address since
        let (url, link) = (p.value("URL"), words(&p.text("X-PLAYVAS-LINK"), LINK));
        let link = if ours && !link.is_empty() && more::web(&link).as_deref().unwrap_or("") == url { link } else { [url, &link].into_iter().find_map(more::web).unwrap_or_default() };
        let more = More { until: until.filter(|_| !open), place: words(&p.text("LOCATION"), PLACE), link, memo, sign: p.own("X-PLAYVAS-SIGN").and_then(|n| Sign::from_number(n.parse().ok()?)), style: style(p) };
        Ok((at, Line { done, time: at.time, title, span, repeat: None, remind, dday: p.own("X-PLAYVAS-DDAY") == Some("1") }, more))
    }
}

/// Text of a description that was written as a web page.
fn readable(s: &str) -> String {
    let lower = s.to_ascii_lowercase();
    if !["<br", "<p>", "<p ", "<a ", "<b>", "<span", "<html", "<ul", "<ol", "<div", "<i>", "<u>"].iter().any(|t| lower.contains(t)) { return s.into() }
    let (mut out, mut rest) = (String::new(), s);
    while let Some(at) = rest.find('<') {
        out += &rest[..at];
        let Some(end) = rest[at..].find('>') else { break };
        let tag = rest[at + 1..at + end].to_ascii_lowercase();
        if tag.starts_with(|c: char| c.is_ascii_alphabetic() || c == '/' || c == '!') {
            let name = tag.trim_start_matches('/').split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or("");
            if matches!((name, tag.starts_with('/')), ("br", _) | ("p" | "div" | "li" | "tr" | "ul" | "ol", true)) && !out.ends_with('\n') || name == "br" { out.push('\n') }
        } else { out += &rest[at..=at + end] }
        rest = &rest[at + end + 1..];
    }
    out += rest;
    [("&nbsp;", " "), ("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&#39;", "'"), ("&amp;", "&")].iter().fold(out, |t, (a, b)| t.replace(a, b))
}

/// The id of an entry that was written by this program.
fn named(uid: &str) -> Option<String> { uid.strip_suffix(NAME).filter(|n| (1..=64).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_alphanumeric())).map(Into::into) }
fn color(p: &Part) -> Option<u8> { p.own("X-PLAYVAS-COLOR").and_then(|n| n.parse().ok()).filter(|c| *c < 7) }
fn style(p: &Part) -> Style { p.own("X-PLAYVAS-STYLE").map_or(Style::default(), Style::from_code) }
fn put(line: &mut Line, date: Date) { if let Some((a, b)) = &mut line.span { *b = date.add(b.days_since(*a)); *a = date } }

impl File<'_> {
    fn found(&self, p: &Part, altered: &mut Vec<Left>) -> Result<Found, Why> {
        let (at, mut line, more) = self.entry(p, altered)?;
        let uid = p.value("UID");
        let id = named(uid).unwrap_or_else(|| if uid.is_empty() { id(&["none", &line.title, p.value("DTSTART"), p.value("DTEND")]) } else { id(&["uid", uid]) });
        let mut date = at.date;
        let rules = p.props.iter().filter(|r| r.name == "RRULE").count();
        if let Some(code) = p.own("X-PLAYVAS-REPEAT") {
            let rule = Repeat::from_code(code).ok_or(Why::Rule)?;
            if let Some(d) = p.own("X-PLAYVAS-START") { date = day(d).ok_or(Why::Day)?; put(&mut line, date) }
            if !rule.matches(date) { return Err(Why::Rule) }
            line.repeat = Some(rule);
        } else if rules > 1 || p.prop("RDATE").is_some() || p.prop("EXRULE").is_some() { return Err(Why::Rule) }
        else if let Some(r) = p.prop("RRULE") {
            let (rule, short) = self.rule(&r.value, at)?;
            if short { altered.push(Left { title: line.title.clone(), date: Some(date), why: Why::LastDay }) }
            line.repeat = Some(rule);
        }
        let mut days: Vec<(Date, Option<Own>)> = Vec::new();
        if line.repeat.is_some() {
            line.done = line.done.map(|_| false);
            for x in p.props.iter().filter(|x| x.name == "EXDATE") {
                for v in x.value.split(',').filter(|v| !v.trim().is_empty()) {
                    let d = match origin(x) { Some(d) => d, None => self.at(x, v)?.date };
                    if !days.iter().any(|o| o.0 == d) { days.push((d, None)) }
                }
            }
        }
        Ok(Found { id, date, line, more, color: color(p), days, ours: named(uid).is_some() })
    }
}
/// The day that the rule gives, where it is not the day that is shown.
fn origin(p: &Prop) -> Option<Date> { p.param("X-PLAYVAS-ORIGIN").and_then(day) }

/// Reads an iCalendar file. `None` when it is something else.
pub fn read(text: &str, local: Local) -> Option<Read> {
    let calendars: Vec<Part> = parts(text).into_iter().filter(|p| p.kind == "VCALENDAR").collect();
    if calendars.is_empty() { return None }
    let mut all = Read::default();
    // Where the entry with a UID is, so that its single days find it. `None` = it could not be read.
    let mut places: HashMap<String, Option<usize>> = HashMap::new();
    let mut ids: HashSet<String> = HashSet::new();
    for c in &calendars {
        let file = File { zones: c.parts.iter().filter(|p| p.kind == "VTIMEZONE").filter_map(|p| Some((p.value("TZID").to_string(), Zone::read(p)?))).collect(), local };
        let (days, whole): (Vec<&Part>, Vec<&Part>) = c.parts.iter().filter(|p| matches!(p.kind.as_str(), "VEVENT" | "VTODO")).partition(|p| p.prop("RECURRENCE-ID").is_some());
        let gone = |p: &Part| p.value("STATUS").eq_ignore_ascii_case("CANCELLED");
        let begin = |p: &Part| p.prop("DTSTART").or_else(|| p.prop("DUE")).and_then(|d| file.prop(d).ok()).map(|a| a.date);
        for p in whole {
            let uid = p.value("UID");
            if gone(p) && !p.open { places.entry(uid.into()).or_insert(None); continue }
            if p.kind == "VTODO" && !p.open && p.prop("DTSTART").is_none() && p.prop("DUE").is_none() {
                let title = p.title();
                let id = named(uid).unwrap_or_else(|| id(&["todo", uid, &title]));
                if ids.insert(id.clone()) { all.loose.push(Loose { id, title, done: p.value("STATUS").eq_ignore_ascii_case("COMPLETED") || p.prop("COMPLETED").is_some(), color: color(p), style: style(p) }) }
                continue;
            }
            match if p.open { Err(Why::Broken) } else { file.found(p, &mut all.altered) } {
                Ok(mut e) => {
                    // Files that use one UID for several entries
                    if ids.contains(&e.id) { e.id = id(&["again", uid, &e.line.title, p.value("DTSTART")]) }
                    if !ids.insert(e.id.clone()) { continue }
                    places.entry(uid.into()).or_insert(Some(all.entries.len()));
                    all.entries.push(e);
                }
                Err(why) => { places.entry(uid.into()).or_insert(None); all.left.push(Left { title: p.title(), date: begin(p), why }) }
            }
        }
        for p in days {
            let (uid, at) = (p.value("UID"), p.prop("RECURRENCE-ID").expect("a single day"));
            let place = places.get(uid).copied();
            // Counted with its entry
            if place == Some(None) { continue }
            let read = (|| {
                if p.open { return Err(Why::Broken) }
                // For all later days as well
                if at.param("RANGE").is_some() { return Err(Why::Rule) }
                let origin = match origin(at) { Some(d) => d, None => file.prop(at)?.date };
                Ok((origin, if gone(p) { None } else { Some(file.entry(p, &mut all.altered)?) }))
            })();
            match (read, place.flatten().filter(|n| all.entries[*n].line.repeat.is_some())) {
                (Err(why), _) => all.left.push(Left { title: p.title(), date: begin(p), why }),
                (Ok((origin, own)), Some(n)) => {
                    let e = &mut all.entries[n];
                    let own = own.map(|(at, line, more)| Own { date: at.date, line: Line { done: e.line.done.map(|_| line.done == Some(true)), ..line }, more });
                    e.days.retain(|d| d.0 != origin);
                    e.days.push((origin, own));
                }
                // An invitation to one day of an entry that is not in the file
                (Ok((_, Some((date, line, more)))), None) => {
                    let id = id(&["day", uid, &at.value]);
                    if ids.insert(id.clone()) { all.entries.push(Found { id, date: date.date, line, more, color: color(p), days: Vec::new(), ours: false }) }
                }
                _ => {}
            }
        }
    }
    for e in &mut all.entries { e.days.sort_by_key(|d| d.0) }
    Some(all)
}

/// Lines of a file, folded where they are too long.
struct Out(String);
impl Out {
    fn line(&mut self, l: &str) {
        let mut room = 75;
        for c in l.chars() {
            if c.len_utf8() > room { self.0 += "\r\n "; room = 74 }
            self.0.push(c);
            room -= c.len_utf8();
        }
        self.0 += "\r\n";
    }
    fn text(&mut self, name: &str, v: &str) {
        if !v.is_empty() { self.line(&format!("{name}:{}", v.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace('\n', "\\n"))) }
    }
    fn at(&mut self, name: &str, d: Date, t: Option<Clock>) {
        match t { Some(t) => self.line(&format!("{name}:{}", stamp(d, t))), None => self.line(&format!("{name};VALUE=DATE:{}", digits(d))) }
    }
    fn style(&mut self, s: &Style) { if *s != Style::default() { self.line(&format!("X-PLAYVAS-STYLE:{}", s.code())) } }
    #[allow(clippy::too_many_arguments)]
    fn entry(&mut self, id: &str, now: &str, date: Date, line: &Line, more: &More, color: Option<u8>, extra: impl FnOnce(&mut Out)) {
        self.line("BEGIN:VEVENT");
        self.line(&format!("UID:{id}{NAME}"));
        self.line(&format!("DTSTAMP:{now}"));
        extra(self);
        self.at("DTSTART", date, line.time);
        let last = line.span.map_or(date, |s| date.add(s.1.days_since(s.0)));
        match (line.time, more.until) {
            (None, _) => self.at("DTEND", last.add(1), None),
            (Some(t), Some(u)) => {
                self.at("DTEND", if line.span.is_none() && u <= t { last.add(1) } else { last }, Some(u));
                // Would be read as one night, or as the end of the day before
                if line.span.is_some() && (u <= t && last == date.add(1) || u == (0, 0)) { self.line("X-PLAYVAS-SPAN:1") }
            }
            (Some(t), None) if line.span.is_some() => { self.at("DTEND", last, Some(t)); self.line("X-PLAYVAS-OPEN:1") }
            _ => {}
        }
        self.text("SUMMARY", &line.title);
        self.text("LOCATION", &more.place);
        self.text("DESCRIPTION", &more.memo);
        let web = more::web(&more.link);
        if let Some(l) = &web { self.line(&format!("URL:{l}")) }
        if web.as_deref() != Some(&more.link) { self.text("X-PLAYVAS-LINK", &more.link) }
        if let Some(d) = line.done { self.line(&format!("X-PLAYVAS-DONE:{}", d as u8)) }
        if line.dday { self.line("X-PLAYVAS-DDAY:1") }
        if let Some(c) = color { self.line(&format!("X-PLAYVAS-COLOR:{c}")) }
        self.style(&more.style);
        if let Some(s) = more.sign { self.line(&format!("X-PLAYVAS-SIGN:{}", s as u8)) }
        for m in &line.remind {
            let n = *m as i32 - if line.time.is_none() { MORNING as i32 } else { 0 };
            self.line("BEGIN:VALARM"); self.line("ACTION:DISPLAY"); self.text("DESCRIPTION", &line.title);
            self.line(&format!("TRIGGER:{}PT{}M", if n > 0 { "-" } else { "" }, n.abs()));
            self.line("END:VALARM");
        }
        self.line("END:VEVENT");
    }
}
fn digits(d: Date) -> String { let (y, m, d) = d.ymd(); format!("{y:04}{m:02}{d:02}") }
fn stamp(d: Date, t: Clock) -> String { format!("{}T{:02}{:02}00", digits(d), t.0, t.1) }
/// The rule as other programs know it. `None` for lunar days and those that depend on holidays.
fn standard(r: &Repeat, time: bool) -> Option<String> {
    if r.holidays != Holidays::Keep { return None }
    let mut out = match r.on {
        On::Lunar(..) => return None,
        On::Month(31) => "FREQ=MONTHLY;BYMONTHDAY=-1".into(),
        On::Year(2, 29) => "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=-1".into(),
        on => Repeat::new(on).code(),
    };
    if r.every > 1 { let _ = write!(out, ";INTERVAL={}", r.every); }
    if let Some(u) = r.until { let _ = write!(out, ";UNTIL={}", if time { stamp(u, (23, 59)) } else { digits(u) }); }
    Some(out)
}

/// Writes an iCalendar file. `now` = the time in UTC as `20261223T090000Z`.
pub fn write(entries: &[Found], loose: &[Loose], now: &str) -> String {
    let mut o = Out(String::new());
    for l in ["BEGIN:VCALENDAR", "VERSION:2.0", "PRODID:-//Playvas//Playvas Calendar//KO", "CALSCALE:GREGORIAN"] { o.line(l) }
    for e in entries {
        let time = e.line.time;
        let Some(r) = &e.line.repeat else { o.entry(&e.id, now, e.date, &e.line, &e.more, e.color, |_| {}); continue };
        // Days are listed one by one where other programs have no such rule
        let rule = standard(r, time.is_some());
        let far = if let On::Lunar(..) = r.on { 20 } else { 5 };
        let listed = if rule.is_some() { Vec::new() } else { r.days(e.date, e.date, e.date.add(far * 366)) };
        let shown = |d: Date| listed.iter().find(|l| l.0 == d).map_or(d, |l| l.1);
        let first = listed.first().map_or(e.date, |l| l.1);
        // The day other programs know it by, and the one of the rule
        let named = |name: &str, d: Date| {
            let own = if rule.is_none() { format!(";X-PLAYVAS-ORIGIN={}", digits(d)) } else { String::new() };
            match time { Some(t) => format!("{name}{own}:{}", stamp(shown(d), t)), None => format!("{name};VALUE=DATE{own}:{}", digits(shown(d))) }
        };
        o.entry(&e.id, now, first, &e.line, &e.more, e.color, |o| {
            match &rule {
                Some(rule) => {
                    o.line(&format!("RRULE:{rule}"));
                    // Others leave out months without this day. The standard has a way to say it, but not every program reads it.
                    if let On::Month(29 | 30) = r.on { o.line(&format!("X-PLAYVAS-REPEAT:{}", r.code())) }
                }
                None => {
                    // With the first day, which some programs would leave out otherwise
                    let all: Vec<String> = listed.iter().map(|l| time.map_or_else(|| digits(l.1), |t| stamp(l.1, t))).collect();
                    if !all.is_empty() { o.line(&format!("RDATE{}:{}", if time.is_none() { ";VALUE=DATE" } else { "" }, all.join(","))) }
                    o.line(&format!("X-PLAYVAS-REPEAT:{}", r.code()));
                    if first != e.date { o.line(&format!("X-PLAYVAS-START:{}", digits(e.date))) }
                }
            }
            for (d, _) in e.days.iter().filter(|d| d.1.is_none()) { o.line(&named("EXDATE", *d)) }
        });
        for (d, own) in &e.days { if let Some(own) = own { o.entry(&e.id, now, own.date, &own.line, &own.more, None, |o| o.line(&named("RECURRENCE-ID", *d))) } }
    }
    for t in loose {
        o.line("BEGIN:VTODO");
        o.line(&format!("UID:{}{NAME}", t.id));
        o.line(&format!("DTSTAMP:{now}"));
        o.text("SUMMARY", &t.title);
        o.line(if t.done { "STATUS:COMPLETED" } else { "STATUS:NEEDS-ACTION" });
        if let Some(c) = t.color { o.line(&format!("X-PLAYVAS-COLOR:{c}")) }
        o.style(&t.style);
        o.line("END:VTODO");
    }
    o.line("END:VCALENDAR");
    o.0
}
