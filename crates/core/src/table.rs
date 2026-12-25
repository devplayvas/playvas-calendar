//! Tables of entries (`.csv`), as spreadsheets and other calendars write them.
use crate::{style::Style, date::Date, ics::*, more::{self, Clock, More}, note::{self, Line}};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Column { Title, Date, Time, Last, Until, Whole, Memo, Place, Link, Done }
const NAMES: [(Column, &[&str]); 10] = [
    (Column::Title, &["제목", "일정", "일정명", "일정 이름", "subject", "title", "summary", "name", "event"]),
    (Column::Date, &["시작 날짜", "시작일", "시작 일자", "날짜", "일자", "start date", "date", "start day"]),
    (Column::Time, &["시작 시간", "시작 시각", "시간", "시각", "start time", "time"]),
    (Column::Last, &["종료 날짜", "종료일", "종료 일자", "끝 날짜", "끝나는 날짜", "end date"]),
    (Column::Until, &["종료 시간", "종료 시각", "끝 시간", "끝나는 시간", "end time"]),
    (Column::Whole, &["종일", "하루 종일", "종일 이벤트", "all day event", "all day"]),
    (Column::Memo, &["메모", "내용", "설명", "비고", "description", "notes", "body"]),
    (Column::Place, &["장소", "위치", "location", "place"]),
    (Column::Link, &["링크", "주소", "url", "link"]),
    (Column::Done, &["할 일", "완료", "완료 여부", "done", "completed"]),
];

/// Rows of fields. Fields in quotation marks may hold anything.
fn rows(text: &str) -> Vec<Vec<String>> {
    let text = text.trim_start_matches('\u{feff}');
    let head = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let cut = [',', ';', '\t'].into_iter().max_by_key(|c| (head.matches(*c).count(), *c == ',')).unwrap_or(',');
    let (mut all, mut row, mut field, mut quoted) = (Vec::new(), Vec::new(), String::new(), false);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => { chars.next(); field.push('"') }
            '"' if quoted => quoted = false,
            '"' if field.trim().is_empty() => { quoted = true; field.clear() }
            c if quoted => field.push(c),
            c if c == cut => row.push(std::mem::take(&mut field)),
            '\r' => {}
            '\n' => { row.push(std::mem::take(&mut field)); all.push(std::mem::take(&mut row)) }
            c => field.push(c),
        }
    }
    row.push(field);
    all.push(row);
    all.retain(|r| r.iter().any(|f| !f.trim().is_empty()));
    all
}

/// Up to three numbers of a date in the order they are written.
fn numbers(s: &str) -> Option<(u32, u32, u32)> {
    // A time may follow
    let s = s.trim().split(['T', '(']).next()?.trim();
    let mut n = s.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).map(|p| p.parse::<u32>());
    if s.len() == 8 && s.bytes().all(|b| b.is_ascii_digit()) { return Some((s[..4].parse().ok()?, s[4..6].parse().ok()?, s[6..].parse().ok()?)) }
    if !s.starts_with(|c: char| c.is_ascii_digit()) { return None }
    Some((n.next()?.ok()?, n.next()?.ok()?, n.next()?.ok()?))
}
/// The time that follows a date in the same field, if there is something like one.
fn after(s: &str) -> &str {
    let s = s.trim();
    let whole = s.len() >= 8 && s.bytes().take(8).all(|b| b.is_ascii_digit());
    let (mut n, mut inside) = (0, false);
    let end = if whole { 8 } else { s.char_indices().find(|(_, c)| { let digit = c.is_ascii_digit(); let left = inside && !digit; if digit && !inside { n += 1 } inside = digit; left && n == 3 }).map_or(s.len(), |c| c.0) };
    let rest = s[end..].trim_start_matches(['.', '일', ' ', 'T', ',']);
    let rest = if rest.starts_with('(') { rest.split_once(')').map_or("", |r| r.1) } else { rest }.trim();
    if rest.contains(|c: char| c.is_ascii_digit()) { rest } else { "" }
}
/// How a file writes its dates.
#[derive(Clone, Copy)]
struct Way { /// `24/12/2026`
    day_first: bool, /// `26/12/24` for 2026. `None` = it could be either.
    short: Option<bool> }
fn short(s: &str) -> Option<(u32, u32, u32)> { numbers(s).filter(|(a, _, c)| *a <= 31 && *c < 100 && s.contains('/')) }
fn way(dates: &[String], korean: bool) -> Way {
    let days = || dates.iter().filter_map(|d| numbers(d));
    let day_first = days().any(|d| d.0 > 12 && d.0 <= 31 && d.1 <= 12) && !days().any(|d| d.1 > 12);
    let is = |y: u32, m: u32, d: u32| Date::new(y as i32 + 2000, m, d).is_some();
    let all: Vec<[bool; 3]> = dates.iter().filter_map(|d| short(d)).map(|(a, b, c)| [is(a, b, c), is(c, a, b), is(c, b, a)]).filter(|w| w.contains(&true)).collect();
    let [year, month, day] = [0, 1, 2].map(|k| all.iter().all(|w| w[k]));
    let recent = dates.iter().filter_map(|d| short(d)).all(|d| d.0 >= 20);
    // Korean programs begin with the year
    let short = if korean && year && (recent || !month) { Some(true) } else if month || day && !year { Some(false) } else if year && !day { Some(true) } else { None };
    Way { day_first, short }
}
fn date(s: &str, Way { day_first, short: year_first }: Way) -> Option<Date> {
    let (a, b, c) = numbers(s)?;
    let year = |y: u32| if y < 100 { y + 2000 } else { y } as i32;
    if short(s).is_some() && year_first? { return Date::new(year(a), b, c).filter(|d| in_range(*d)) }
    if a > 31 { Date::new(a as i32, b, c) } else if c > 31 || c < 100 && s.contains('/') { if day_first { Date::new(year(c), b, a) } else { Date::new(year(c), a, b) } } else { Date::new(year(a), b, c) }.filter(|d| in_range(*d))
}
/// `None` when something is written that is no time.
fn time(s: &str) -> Option<Option<Clock>> {
    let s = s.trim();
    if s.is_empty() { return Some(None) }
    let lower = s.to_ascii_lowercase();
    let (body, half) = if let Some(b) = lower.strip_suffix("am") { (b, Some(0)) } else if let Some(b) = lower.strip_suffix("pm") { (b, Some(12)) } else { (lower.as_str(), None) };
    // Seconds are left out
    let body = body.trim();
    let body = if body.matches(':').count() == 2 { body.rsplit_once(':')?.0 } else { body };
    match half {
        Some(add) => { let (h, m) = body.split_once(':').unwrap_or((body, "0")); let (h, m): (u8, u8) = (h.trim().parse().ok()?, m.trim().parse().ok()?); ((1..=12).contains(&h) && m < 60).then_some(Some((h % 12 + add, m))) }
        None => note::time(body).map(Some),
    }
}
fn yes(s: &str) -> bool { ["true", "yes", "y", "1", "예", "o", "참", "완료"].contains(&s.trim().to_ascii_lowercase().as_str()) }
/// Programs for tables take what begins like this for a formula, so it is written with a mark in front.
fn formula(s: &str) -> bool { s.starts_with(['=', '+', '-', '@']) }

/// Reads a table whose first row names its columns. `None` when there is no title or no day in it.
pub fn read(text: &str) -> Option<Read> {
    let rows = rows(text);
    let (head, rows) = rows.split_first()?;
    let mut at: HashMap<Column, usize> = HashMap::new();
    for (n, h) in head.iter().enumerate() {
        let h = h.trim().to_lowercase();
        if let Some((c, _)) = NAMES.iter().find(|(_, names)| names.contains(&h.as_str())) { at.entry(*c).or_insert(n); }
    }
    if !at.contains_key(&Column::Title) || !at.contains_key(&Column::Date) { return None }
    let whole = |r: &[String], c: Column| at.get(&c).and_then(|n| r.get(*n)).map_or(String::new(), |f| f.strip_prefix('\'').filter(|r| formula(r)).unwrap_or(f).to_string());
    let get = |r: &[String], c: Column| { let f = whole(r, c); let f = f.trim(); f.strip_prefix('\'').filter(|r| formula(r)).unwrap_or(f).to_string() };
    // The whole file is written in one way
    let dates: Vec<String> = rows.iter().flat_map(|r| [Column::Date, Column::Last].map(|c| get(r, c))).collect();
    let day_first = way(&dates, head.iter().any(|h| h.contains(|c| ('가'..='힣').contains(&c))));
    let mut all = Read::default();
    let mut seen: HashMap<Vec<String>, usize> = HashMap::new();
    for r in rows {
        let title = titled(&get(r, Column::Title));
        // The same line twice is two entries, also when the file is read again
        let n = { let n = seen.entry(r.clone()).or_default(); *n += 1; n.to_string() };
        let mut parts = vec!["table", n.as_str()];
        parts.extend(r.iter().map(|f| f.trim()));
        let id = id(&parts);
        let done = Some(get(r, Column::Done)).filter(|d| !d.is_empty()).map(|d| yes(&d));
        if get(r, Column::Date).is_empty() && let Some(done) = done { all.loose.push(Loose { id, title, done, color: None, style: Style::default() }); continue }
        let read = (|| {
            let begin = date(&get(r, Column::Date), day_first).ok_or(Why::Day)?;
            let whole = yes(&get(r, Column::Whole));
            // In a field of its own, or behind the date
            let clock = |c, day| { let (t, d) = (get(r, c), get(r, day)); if t.is_empty() { time(after(&d)).map(|t| (t, true)) } else { time(&t).map(|t| (t, false)) }.ok_or(Why::Day) };
            let (from, until) = (clock(Column::Time, Column::Date)?, clock(Column::Until, Column::Last)?);
            // Spreadsheets write a date alone as midnight
            let bare = from == (Some((0, 0)), true) && matches!(until, (None | Some((0, 0)), true));
            let (from, until) = if bare { (None, None) } else { (from.0.filter(|_| !whole), until.0) };
            let last = match get(r, Column::Last).as_str() { "" => None, d => Some(date(d, day_first).ok_or(Why::Day)?) };
            // Some programs end a whole day at the beginning of the next one
            let last = last.map(|d| if from.is_none() && whole && until == Some((0, 0)) && d > begin { d.add(-1) } else { d });
            let until = until.filter(|_| from.is_some());
            let (span, until) = between(begin, from, Some((last.unwrap_or(if from.zip(until).is_some_and(|(a, b)| b <= a) { begin.add(1) } else { begin }), until)).filter(|_| last.is_some() || until.is_some()), false)?;
            Ok((begin, from, span, until))
        })();
        match read {
            Ok((begin, from, span, until)) => {
                let (memo, cut) = memo(&whole(r, Column::Memo));
                if cut { all.altered.push(Left { title: title.clone(), date: Some(begin), why: Why::Memo }) }
                let more = More { until, place: words(&get(r, Column::Place), 200), link: words(&get(r, Column::Link), LINK), memo, ..More::default() };
                all.entries.push(Found { id, date: begin, line: Line { done, time: from, title, span, ..Line::default() }, more, color: None, days: Vec::new(), ours: false });
            }
            Err(why) => all.left.push(Left { title, date: date(&get(r, Column::Date), day_first), why }),
        }
    }
    Some(all)
}

/// Writes a table with one row for every day an entry begins on.
pub fn write(entries: &[(Date, Line, More)], loose: &[Loose]) -> String {
    let field = |s: &str| {
        let s = if formula(s) { format!("'{s}") } else { s.into() };
        if s.contains(['"', ',', '\n', '\r', ';', '\t']) || s.starts_with(' ') { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
    };
    let day = |d: Date| { let (y, m, d) = d.ymd(); format!("{y:04}-{m:02}-{d:02}") };
    let clock = |t: Option<Clock>| t.map_or(String::new(), |(h, m)| format!("{h:02}:{m:02}"));
    let done = |d: Option<bool>| match d { None => "", Some(true) => "완료", Some(false) => "미완료" }.to_string();
    let mut out = String::from("\u{feff}제목,시작 날짜,시작 시간,종료 날짜,종료 시간,종일,장소,메모,링크,할 일\r\n");
    let mut row = |f: [String; 10]| { out += &f.map(|f| field(&f)).join(","); out += "\r\n" };
    for (d, l, m) in entries {
        let night = l.span.is_none() && l.time.zip(m.until).is_some_and(|(a, b)| b <= a);
        let last = l.span.map_or(if night { d.add(1) } else { *d }, |s| s.1);
        row([l.title.clone(), day(*d), clock(l.time), day(last), clock(m.until), if l.time.is_none() { "예" } else { "" }.into(), m.place.clone(), m.memo.clone(), more::web(&m.link).unwrap_or_else(|| m.link.clone()), done(l.done)]);
    }
    for t in loose { row([t.title.clone(), String::new(), String::new(), String::new(), String::new(), String::new(), String::new(), String::new(), String::new(), done(Some(t.done))]) }
    out
}
