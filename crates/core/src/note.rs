//! One line of a day as the user types it: `☐ 12/28~12/31 매주 수 15:30 title 30분 전 알림`.
//!
//! Only unambiguous parts are recognised. An hour without its half of the day stays text.
//! Everything after a `GUARD` is the title as it is, up to a second one.
use crate::{date::Date, lunar, repeat::*};

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Line {
    /// `Some` for a to-do.
    pub done: Option<bool>,
    pub time: Option<(u8, u8)>,
    pub title: String,
    /// First and last day of an entry that covers several days.
    pub span: Option<(Date, Date)>,
    pub repeat: Option<Repeat>,
    /// Reminders in minutes before the entry, the shortest first. Without a time they count from `MORNING`.
    pub remind: Vec<u16>,
    /// Counted down to in the header.
    pub dday: bool,
}
/// Minute of the day that reminders of entries without a time count from.
pub const MORNING: u16 = 9 * 60;
/// Four weeks
pub const REMIND_MOST: u16 = 40_320;
pub const REMINDERS: usize = 5;
/// Longest entry in days.
pub const LONGEST: i32 = 366;

const OPEN: char = '☐';
const DONE: char = '☑';
/// An invisible character (word joiner).
pub const GUARD: char = '\u{2060}';

/// `None` for a line without content. `day` = the day the line is written on.
pub fn parse(line: &str, day: Date) -> Option<Line> {
    let clean = tidy(line);
    let read = read(&clean, day, None).0;
    if !read.title.is_empty() { return Some(read) }
    if let Some((h, m)) = read.time && (read.dday || read.span.is_some() || read.repeat.is_some() || !read.remind.is_empty()) { return Some(Line { title: format!("{h:02}:{m:02}"), ..read }) }
    // A time without a title is a title
    let title = check_box(&clean).1.replace(GUARD, "").trim().to_string();
    (!title.is_empty()).then_some(Line { done: read.done, title, ..Default::default() })
}

/// A line that is written without choosing a day first, and the day it says.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Quick { pub date: Option<Date>, /// The title is empty as long as only a day or a time is written.
    pub line: Line }
/// Reads such a line: `목요일 오후 5시 치과`. `day` = the day it is for when it says none.
/// Days that can be read in more than one way stay in the title.
pub fn quick(line: &str, day: Date, near: Near) -> Quick {
    let (line, date) = read(&tidy(line), day, Some(near));
    Quick { date: line.span.map(|s| s.0).or(date), line }
}

pub fn format(line: &Line, day: Date) -> String { write(line, day).0 }

/// Changes what a line says besides its title, which may be missing. Returns the line and the position after the title.
pub fn edit(line: &str, day: Date, change: impl FnOnce(&mut Line)) -> (String, usize) {
    let mut l = read(&tidy(line), day, None).0;
    change(&mut l);
    write(&l, day)
}

/// The same line with nothing recognised in it but the check box.
pub fn as_text(line: &str) -> String {
    let (done, rest) = check_box(line.trim_start());
    let rest = rest.trim_start().replace(GUARD, "");
    mark(done) + &GUARD.to_string() + &rest
}

/// The same line with its check box added or removed.
pub fn toggle_box(line: &str) -> String {
    match check_box(line.trim_start()) {
        (Some(_), rest) => rest.trim_start().to_string(),
        (None, rest) => format!("{OPEN} {rest}"),
    }
}

/// Which line of a text each line of the edited text was: lines above and below the change stay,
/// the ones in it are taken in their order.
pub fn follow(old: &[String], new: &[String]) -> Vec<Option<usize>> {
    let most = old.len().min(new.len());
    let above = (0..most).take_while(|i| old[*i] == new[*i]).count();
    let below = (0..most - above).take_while(|i| old[old.len() - 1 - i] == new[new.len() - 1 - i]).count();
    (0..new.len()).map(|i| {
        if i + below >= new.len() { Some(old.len() - (new.len() - i)) } else { Some(i).filter(|i| i + below < old.len()) }
    }).collect()
}

/// `30분 전`, `1일 전`; `at` stands for no time before.
pub fn before(minutes: u16, at: &str) -> String {
    match minutes {
        0 => at.into(),
        m if m % 10_080 == 0 => format!("{}주 전", m / 10_080),
        m if m % 1440 == 0 => format!("{}일 전", m / 1440),
        m if m % 60 == 0 => format!("{}시간 전", m / 60),
        m => format!("{m}분 전"),
    }
}

fn mark(done: Option<bool>) -> String { done.map_or(String::new(), |d| format!("{} ", if d { DONE } else { OPEN })) }

/// The shortest way to write a line that is read back as the same.
fn write(l: &Line, day: Date) -> (String, usize) {
    let mut last = (String::new(), 0);
    for (years, guard) in [(false, false), (true, false), (false, true), (true, true)] {
        let name = |d: Date| { let (y, m, d) = d.ymd(); if years { format!("{y}/{m}/{d}") } else { format!("{m}/{d}") } };
        let mut out = mark(l.done);
        if l.dday { out += "D-day " }
        if let Some((a, b)) = l.span { out += &format!("{}~{} ", name(a), name(b)) }
        if let Some(r) = &l.repeat {
            out += &format!("{r} ");
            if let Some(u) = r.until { out += &format!("{}까지 ", name(u)) }
        }
        if let Some((h, m)) = l.time { out += &format!("{h:02}:{m:02} ") }
        if guard { out.push(GUARD) }
        out += &l.title;
        let end = out.len();
        if !l.remind.is_empty() {
            if guard { out.push(GUARD) }
            let at = if l.time.is_some() { "정각" } else { "당일" };
            let list: Vec<_> = l.remind.iter().map(|m| before(*m, at)).collect();
            out += &format!(" {} 알림", list.join(", "));
        }
        last = (out, end);
        if read(&tidy(&last.0), day, None).0 == *l { break }
    }
    last
}

fn tidy(line: &str) -> String {
    line.split(|c: char| c.is_control() || c.is_whitespace()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// The title may be empty. Days are only looked for with `near`.
fn read(clean: &str, day: Date, near: Option<Near>) -> (Line, Option<Date>) {
    let (done, rest) = check_box(clean);
    let mut l = Line { done, ..Default::default() };
    let (head, title, tail) = match rest.split_once(GUARD) {
        None => (rest, None, rest),
        Some((head, rest)) => { let (title, tail) = rest.split_once(GUARD).unwrap_or((rest, "")); (head, Some(title), tail) }
    };
    let (cut, remind) = reminders(tail).unwrap_or((tail, Vec::new()));
    l.remind = remind;
    let mut s = if title.is_none() { cut } else { head };
    // Without its own day a rule follows the day of the entry
    let mut open = None;
    let mut date = None;
    // The day was written as an end, and the time is one after midnight
    let (mut last, mut late) = (false, false);
    loop {
        s = s.trim_start();
        let day = date.unwrap_or(day);
        if !l.dday && let Some(rest) = dday(s) { l.dday = true; s = rest; continue }
        // After a day only an end belongs to it: `내일 1/5~1/8 휴가 신청` is about other days
        if l.span.is_none() && (date.is_none() || tilde(s).is_some()) && let Some((span, rest)) = range(s, day, l.repeat.is_none() && open.is_none(), near) { l.span = Some(span); s = rest; continue }
        if l.repeat.is_none() && open.is_none() && let Some((rule, unit, rest)) = rule(s, day, near.is_some()) { (l.repeat, open, s) = (rule, unit, rest); continue }
        if l.time.is_none() && let Some((time, rest)) = clock(s, near.is_some()) { late = near.is_some() && s.starts_with('밤') && time.0 < 6; l.time = Some(time); s = rest; continue }
        if date.is_none() && l.span.is_none() && let Some((d, end, rest)) = near.and_then(|n| n.read(s))
            // A rule that has its days already takes no other weekday
            && (end || l.repeat.is_none() || weekday(s, false).is_none()) { (date, last) = (Some(d), end); s = rest; continue }
        // Also after the day: `내일 [] 우유`
        if near.is_some() && l.done.is_none() && let (Some(done), rest) = check_box(s) { l.done = Some(done); s = rest; continue }
        break;
    }
    // `금요일까지 매일 운동` begins today
    if last && l.span.is_none() && let Some(r) = l.repeat.as_mut().filter(|r| r.until.is_none()) && r.first(day).is_some_and(|f| Some(f) <= date) { r.until = date.take() }
    if let Some((unit, mut r)) = open { r.on = unit.on(l.span.map_or(date.unwrap_or(day), |s| s.0)); l.repeat = Some(r) }
    // The night goes on after midnight
    if late && l.span.is_none() && l.repeat.is_none() { date = Some(date.unwrap_or(day).add(1)) }
    l.title = match title { None => s.into(), Some(t) => format!("{s}{t}{cut}") }.replace(GUARD, "");
    l.title = tidy(&l.title);
    (l, date)
}

/// The text without its check box.
pub fn unmarked(line: &str) -> &str { check_box(line.trim()).1.trim() }

fn check_box(s: &str) -> (Option<bool>, &str) {
    for (mark, done) in [("☐", false), ("☑", true), ("[ ]", false), ("[]", false), ("[x]", true), ("[X]", true)] {
        if let Some(rest) = s.strip_prefix(mark) { return (Some(done), rest) }
    }
    (None, s)
}

/// The rest after a word, which has to end here.
fn after(s: &str) -> Option<&str> { (s.is_empty() || s.starts_with(' ')).then(|| s.trim_start()) }

/// The rest after `D-day` or `디데이`.
fn dday(s: &str) -> Option<&str> {
    let rest = s.strip_prefix("디데이").or_else(|| s.get(..5).filter(|w| w.eq_ignore_ascii_case("d-day")).map(|_| &s[5..]))?;
    after(rest)
}
/// Leading time and the text after it. `spoken` = it can be followed by `에`.
fn clock(s: &str, spoken: bool) -> Option<((u8, u8), &str)> {
    let after = |s| if spoken { ended(s, &["에"]) } else { after(s) };
    let half = ["오전", "새벽", "아침", "오후", "저녁", "밤"].iter().find_map(|w| Some((*w, s.strip_prefix(w)?.trim_start())));
    let rest = half.map_or(s, |h| h.1);
    let (hour, rest) = number(rest)?;
    let (minute, rest) = if let Some(rest) = rest.strip_prefix(':') {
        let (minute, after) = number(rest)?;
        if rest.len() - after.len() != 2 { return None }
        (minute, after)
    } else {
        half?;
        let rest = rest.strip_prefix('시')?;
        let next = rest.trim_start();
        if let Some(rest) = next.strip_prefix('반').filter(|r| after(r).is_some()) { (30, rest) }
        else if let Some((minute, rest)) = number(next).and_then(|(m, r)| Some((m, r.strip_prefix('분').filter(|r| after(r).is_some())?))) { (minute, rest) }
        else { (0, rest) }
    };
    let rest = after(rest)?;
    if minute > 59 { return None }
    let hour = match half {
        None => hour,
        // Hours that do not fit the word stay text, such as noon in the evening
        Some((half, _)) => match (half, hour) {
            ("오전", 1..=12) | ("새벽", 1..=6 | 12) => hour % 12,
            ("아침", 5..=11) => hour,
            ("오후", 1..=12) => hour % 12 + 12,
            ("저녁", 5..=11) | ("밤", 6..=11) => hour + 12,
            // After midnight
            ("밤", 12 | 1..=5) => hour % 12,
            _ => return None,
        },
    };
    (hour < 24).then_some(((hour, minute), rest))
}

/// A time that stands alone.
pub fn time(s: &str) -> Option<(u8, u8)> { clock(s, true).filter(|t| t.1.is_empty()).map(|t| t.0) }

/// One or two digits.
fn number(s: &str) -> Option<(u8, &str)> { let (n, len, rest) = digits(s)?; (len <= 2).then_some((n as u8, rest)) }
/// Up to four digits: value, number of digits, rest.
fn digits(s: &str) -> Option<(u32, usize, &str)> {
    let n = s.bytes().take_while(u8::is_ascii_digit).count();
    if n == 0 || n > 4 { return None }
    Some((s[..n].parse().ok()?, n, &s[n..]))
}

/// A day without its year that passed at most this many days ago is that one, otherwise the next one.
const RECENT: i32 = 31;
/// Longest entry over the end of a year that is written without years.
const ACROSS: i32 = 60;

/// A date as it is written, with or without its year and month.
#[derive(Clone, Copy)]
enum Written { Full(Date), Month(u32, u32), Day(u32) }
impl Written {
    fn read(s: &str) -> Option<(Written, &str)> {
        let (first, len, rest) = digits(s)?;
        if len == 4 {
            for sep in ['/', '-', '.'] {
                let Some(rest) = rest.strip_prefix(sep) else { continue };
                let (m, rest) = number(rest)?;
                let (d, rest) = number(rest.strip_prefix(sep)?)?;
                return Some((Written::Full(Date::new(first as i32, m as u32, d as u32)?), rest));
            }
            let (m, rest) = number(rest.strip_prefix('년')?.trim_start())?;
            let (d, rest) = number(rest.strip_prefix('월')?.trim_start())?;
            return Some((Written::Full(Date::new(first as i32, m as u32, d as u32)?), rest.strip_prefix('일')?));
        }
        if len > 2 { return None }
        if let Some((m, d, rest)) = month_day(s) { return Some((Written::Month(m, d), rest)) }
        Some((Written::Day((1..=31).contains(&first).then_some(first)?), rest.strip_prefix('일')?))
    }
    /// First day it can mean from `day` on.
    fn next(self, day: Date) -> Option<Date> {
        let (y, m, _) = day.ymd();
        match self {
            Written::Full(d) => Some(d),
            Written::Month(m, d) => (y..=y + 1).filter_map(|y| Date::new(y, m, d)).find(|d| *d >= day),
            Written::Day(d) => (0..3).filter_map(|n| { let k = y * 12 + m as i32 - 1 + n; Date::new(k.div_euclid(12), k.rem_euclid(12) as u32 + 1, d) }).find(|d| *d >= day),
        }
    }
    /// Days it can mean around `day`, the earliest first.
    fn around(self, day: Date) -> Vec<Date> {
        let (y, m, _) = day.ymd();
        match self {
            Written::Full(d) => vec![d],
            Written::Month(m, d) => (y - 1..=y + 4).filter_map(|y| Date::new(y, m, d)).collect(),
            Written::Day(d) => Date::new(y, m, d).into_iter().collect(),
        }
    }
    /// The day it means as an end: one that has just passed, or the next one.
    fn end(self, day: Date) -> Option<Date> { self.around(day).into_iter().find(|d| d.days_since(day) >= -RECENT).or_else(|| self.next(day)) }
}
/// `12/28` or `12월 28일`
fn month_day(s: &str) -> Option<(u32, u32, &str)> {
    let (m, rest) = number(s)?;
    let (d, rest) = match rest.strip_prefix('/') {
        Some(rest) => number(rest)?,
        None => { let (d, rest) = number(rest.strip_prefix('월')?.trim_start())?; (d, rest.strip_prefix('일')?) }
    };
    ((1..=12).contains(&m) && (1..=crate::date::days_in_month(2000, m as u32)).contains(&(d as u32))).then_some((m as u32, d as u32, rest))
}
fn tilde(s: &str) -> Option<&str> { s.trim_start().strip_prefix(['~', '～', '〜']).map(str::trim_start) }

/// `12/28~12/31`, `28일~31일`; `~12/31` begins on `day` if `short` is allowed.
fn range(s: &str, day: Date, short: bool, near: Option<Near>) -> Option<((Date, Date), &str)> {
    let (from, rest) = match tilde(s) {
        Some(rest) => (Written::Full(short.then_some(day)?), rest),
        None => { let (from, rest) = Written::read(s)?; (from, tilde(rest)?) }
    };
    let (to, rest) = Written::read(rest)?;
    // Without a year, days in the wrong order are no entry of almost a year
    let most = |a: Date, b: Date| if matches!(to, Written::Full(_)) || a.ymd().0 == b.ymd().0 { LONGEST - 1 } else { ACROSS };
    // The one it is written in, one that has just passed, or the next one
    let begins = match (from, near) {
        // One that is not over yet
        (Written::Day(d), Some(n)) => (0..3).filter_map(|k| { let (y, m, _) = months(n.today, k)?.ymd(); Date::new(y, m, d) }).collect(),
        _ => from.around(day),
    };
    let span = begins.into_iter().filter_map(|a| Some((a, to.next(a)?))).filter(|(a, b)| (1..=most(*a, *b)).contains(&b.days_since(*a)))
        .find(|(_, b)| match (from, near) { (Written::Day(_), Some(n)) => *b >= n.today, (Written::Month(..), _) => b.days_since(day) >= -RECENT, _ => true })?;
    Some((span, after(rest)?))
}

/// What words for days count from.
#[derive(Clone, Copy, Debug)]
pub struct Near { pub today: Date }
/// The rest after a word that may have one of these endings.
fn ended<'a>(s: &'a str, endings: &[&str]) -> Option<&'a str> { after(s).or_else(|| endings.iter().find_map(|e| after(s.strip_prefix(e)?))) }
/// The same day so many months later, or the last one of a shorter month.
fn months(d: Date, n: i32) -> Option<Date> {
    let (y, m, k) = d.ymd();
    let n = y * 12 + m as i32 - 1 + n;
    let (y, m) = (n.div_euclid(12), n.rem_euclid(12) as u32 + 1);
    Date::new(y, m, k.min(crate::date::days_in_month(y, m)))
}
/// `목요일`, or `목` if `short`. A single `일` is an ordinary word as well.
fn weekday(s: &str, short: bool) -> Option<(u32, &str)> {
    crate::layout::WEEKDAYS.iter().enumerate().find_map(|(i, w)| {
        let rest = s.strip_prefix(w)?;
        match rest.strip_prefix("요일") { Some(rest) => Some((i as u32, rest)), None => (short && i > 0).then_some((i as u32, rest)) }
    })
}
/// Whether the text after `3일` makes it a length of time: `3일 동안`, `5일 전까지`, `2일 이상`, `1일 3회`.
fn lasts(s: &str) -> bool {
    let word = s.split(' ').next().unwrap_or("");
    let is = |w: &str| ["동안", "연속", "내내", "안", "이내", "전", "치", "이상", "이하", "미만", "초과", "정도", "만", "간격", "간", "차", "째", "쯤", "가량"].contains(&w);
    let count = word.trim_start_matches(|c: char| c.is_ascii_digit());
    is(word) || ["에", "까지", "으로", "의", "은", "이"].iter().any(|e| word.strip_suffix(e).is_some_and(is))
        || ["남은", "남음", "남았", "남기", "넘게", "넘은", "넘음", "걸리", "걸려", "걸림"].iter().any(|w| word.starts_with(w))
        || (count.len() < word.len() && ["회", "번", "잔", "알", "정", "개", "시간"].iter().any(|w| count.strip_prefix(w).is_some_and(|r| r.is_empty() || r == "씩")))
}
impl Near {
    /// Leading day, whether it is written as an end, and the text after it.
    fn read(self, s: &str) -> Option<(Date, bool, &str)> {
        let (d, rest) = self.words(s).or_else(|| self.later(s)).or_else(|| self.week(s)).or_else(|| self.month(s)).or_else(|| self.written(s))?;
        Some((d, rest.starts_with("까지"), ended(rest, &["에", "까지"])?)).filter(|d| (1900..=2100).contains(&d.0.ymd().0))
    }
    fn words(self, s: &str) -> Option<(Date, &str)> {
        [("오늘", 0), ("내일모레", 2), ("내일 모레", 2), ("내일", 1), ("모레", 2), ("글피", 3)].iter().find_map(|(w, n)| Some((self.today.add(*n), s.strip_prefix(w)?)))
    }
    /// `3일 뒤`, `2주 후`, `한 달 뒤`
    fn later(self, s: &str) -> Option<(Date, &str)> {
        let word = [("하루", (1, 0)), ("이틀", (2, 0)), ("사흘", (3, 0)), ("나흘", (4, 0)), ("일주일", (7, 0)), ("한 달", (0, 1)), ("한달", (0, 1)), ("두 달", (0, 2))].iter().find_map(|(w, n)| Some((*n, s.strip_prefix(w)?)));
        let ((days, more), rest) = word.or_else(|| {
            let (n, _, rest) = digits(s)?;
            let n = i32::try_from(n).ok().filter(|n| (1..=999).contains(n))?;
            [("일", (n, 0)), ("주일", (n * 7, 0)), ("주", (n * 7, 0)), ("개월", (0, n)), ("달", (0, n))].iter().find_map(|(w, n)| Some((*n, rest.strip_prefix(w)?)))
        })?;
        let rest = rest.trim_start().strip_prefix(['뒤', '후'])?;
        Some((months(self.today.add(days), more)?, rest))
    }
    /// `목요일`, `이번 주 금`, `다음 주 월요일`. Spoken weeks end with Sunday, whatever the calendar shows first.
    fn week(self, s: &str) -> Option<(Date, &str)> {
        let named = [("이번 주", 0), ("이번주", 0), ("다음 주", 1), ("다음주", 1), ("다다음 주", 2), ("다다음주", 2)].iter().find_map(|(w, n)| Some((*n, s.strip_prefix(w)?.strip_prefix(' ')?)));
        match named {
            Some((weeks, rest)) => {
                let (w, rest) = weekday(rest, true)?;
                Some((self.today.week_start(1).add(weeks * 7 + ((w + 6) % 7) as i32), rest))
            }
            // The day of today is the one in a week, as one would say today
            None => { let (w, rest) = weekday(s, false)?; Some((self.today.add(((w + 6 - self.today.weekday()) % 7) as i32 + 1), rest)) }
        }
    }
    /// `말일`, `다음 달 5일`, `내년 1월 5일`
    fn month(self, s: &str) -> Option<(Date, &str)> {
        let last = |y, m| Date::new(y, m, crate::date::days_in_month(y, m));
        let (y, m, _) = self.today.ymd();
        if let Some(rest) = s.strip_prefix("말일") { return Some((last(y, m)?, rest)) }
        if let Some((n, rest)) = [("이번 달", 0), ("이번달", 0), ("다음 달", 1), ("다음달", 1)].iter().find_map(|(w, n)| Some((*n, s.strip_prefix(w)?.strip_prefix(' ')?))) {
            let (y, m, _) = months(Date::new(y, m, 1)?, n)?.ymd();
            if let Some(rest) = rest.strip_prefix("말일") { return Some((last(y, m)?, rest)) }
            let (d, rest) = number(rest)?;
            return Some((Date::new(y, m, d as u32)?, rest.strip_prefix('일')?));
        }
        let (n, rest) = [("올해", 0), ("내년", 1)].iter().find_map(|(w, n)| Some((*n, s.strip_prefix(w)?.strip_prefix(' ')?)))?;
        let (m, d, rest) = month_day(rest)?;
        Some((Date::new(y + n, m, d)?, rest))
    }
    /// `1/5`, `1월 5일 화요일`, `5일`
    fn written(self, s: &str) -> Option<(Date, &str)> {
        let (w, rest) = Written::read(s)?;
        let d = match w {
            Written::Day(_) => {
                // How long something takes is no day
                if lasts(rest.trim_start()) { return None }
                w.next(self.today)?
            }
            _ => w.end(self.today)?,
        };
        // The weekday belongs to it only if it is the right one
        let next = rest.trim_start();
        let named = next.strip_prefix('(').and_then(|s| { let (w, s) = weekday(s, true).or_else(|| Some((0, s.strip_prefix('일')?)))?; Some((w, s.strip_prefix(')')?)) }).or_else(|| weekday(next, false));
        Some((d, named.filter(|(w, _)| *w == d.weekday()).map_or(rest, |n| n.1)))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Unit { Day, Week, Month, Year, Lunar }
impl Unit {
    /// The rule that gives this day.
    fn on(self, d: Date) -> On {
        let (_, m, k) = d.ymd();
        match self {
            Unit::Day => On::Day,
            Unit::Week => On::Week(1 << d.weekday()),
            Unit::Month => On::Month(k),
            Unit::Year => On::Year(m, k),
            Unit::Lunar => lunar::of(d).map_or(On::Year(m, k), |l| On::Lunar(l.month, l.day)),
        }
    }
}

type Rule<'a> = (Option<Repeat>, Option<(Unit, Repeat)>, &'a str);
/// Leading rule. When it does not say on which day, the unit is returned for the day of the entry.
/// `spoken` = days and times can be followed by `에`.
fn rule(s: &str, day: Date, spoken: bool) -> Option<Rule<'_>> {
    let mut r = Repeat::new(On::Day);
    let word = |words: &[&str]| words.iter().find_map(|w| s.strip_prefix(w));
    let mut open = None;
    let mut rest = if let Some(rest) = word(&["평일마다", "매 평일", "매주 평일"]) { r = Repeat::workdays(); after(rest)? }
    // Alone it is an ordinary word
    else if let Some(rest) = word(&["평일"]) { r = Repeat::workdays(); after(rest).filter(|s| clock(s, spoken).is_some() || until(s, day).is_some())? }
    else if let Some(rest) = word(&["매일", "날마다"]) { after(rest)? }
    else if let Some(rest) = word(&["주말마다", "매주말"]) { r.on = On::Week(WEEKEND); after(rest)? }
    else {
        let (unit, every, rest) = if let Some(rest) = word(&["매주"]) { (Unit::Week, 1, rest) }
        else if let Some(rest) = word(&["격주"]) { (Unit::Week, 2, rest) }
        else if let Some(rest) = word(&["매월", "매달"]) { (Unit::Month, 1, rest) }
        else if let Some(rest) = word(&["격월"]) { (Unit::Month, 2, rest) }
        else if let Some(rest) = word(&["매년", "해마다"]) { (Unit::Year, 1, rest) }
        else {
            let (n, rest) = number(s)?;
            let (unit, rest) = [("일마다", Unit::Day), ("주마다", Unit::Week), ("개월마다", Unit::Month), ("달마다", Unit::Month), ("년마다", Unit::Year)].iter().find_map(|(w, u)| Some((*u, rest.strip_prefix(w)?)))?;
            (unit, (1..=EVERY).contains(&(n as u16)).then_some(n as u16)?, rest)
        };
        r.every = every;
        let next = rest.trim_start();
        // A range that follows says the day itself
        let ranged = range(next, day, false, None).is_some();
        let on = match unit {
            _ if ranged => None,
            Unit::Week => weekdays(next, spoken).map(|(d, rest)| (On::Week(d), rest)),
            Unit::Month => month_rule(next, spoken),
            Unit::Year => match next.strip_prefix("음력").map(str::trim_start) {
                Some(rest) => lunar_day(rest).map(|(m, d, rest)| (On::Lunar(m, d), rest)),
                None => month_day(next).map(|(m, d, rest)| (On::Year(m, d), rest)),
            },
            _ => None,
        }.and_then(|(on, rest)| Some((on, if spoken { ended(rest, &["에"])? } else { after(rest)? })));
        match on {
            // More days than one rule can have
            Some((on, rest)) => { if rest.starts_with(',') || (rest.starts_with('~') && until(rest, day).is_none()) || (unit == Unit::Month && names_day(unit, rest)) { return None } r.on = on; rest }
            None if !ranged && names_day(unit, next) => return None,
            None => {
                let rest = after(rest)?;
                let moon = (unit == Unit::Year).then(|| rest.strip_prefix("음력").and_then(after)).flatten();
                open = Some(if moon.is_some() { Unit::Lunar } else { unit });
                moon.unwrap_or(rest)
            }
        }
    };
    loop {
        if r.until.is_none() && let Some((d, left)) = until(rest, day) { r.until = Some(d); rest = left; continue }
        if r.holidays == Holidays::Keep {
            let left = [("공휴일 제외", Holidays::Skip), ("공휴일 다음 평일", Holidays::Next), ("다음 평일", Holidays::Next)].iter().find_map(|(w, h)| Some((*h, after(rest.strip_prefix(w)?)?)));
            if let Some((h, left)) = left { r.holidays = h; rest = left; continue }
        }
        break;
    }
    Some(match open { Some(unit) => (None, Some((unit, r)), rest), None => (Some(r), None, rest) })
}
/// Whether the text begins with days of this unit, which were not understood when this is asked.
fn names_day(unit: Unit, s: &str) -> bool {
    let counted = |sign: char| number(s).is_some_and(|(_, rest)| rest.trim_start().starts_with(sign));
    match unit {
        Unit::Week => { let w = s.split([' ', ',', '~', '·', '/']).next().unwrap_or(""); let w = w.strip_suffix("요일").unwrap_or(w); crate::layout::WEEKDAYS.contains(&w) }
        Unit::Month => counted('일') || ORDER.iter().any(|o| s.starts_with(o)),
        Unit::Year => counted('월') || s.strip_prefix("음력").is_some_and(|s| s.trim_start().starts_with(|c: char| c.is_ascii_digit())),
        _ => false,
    }
}
/// `6/30까지` or `~6/30`
fn until(s: &str, day: Date) -> Option<(Date, &str)> {
    let short = tilde(s);
    let (d, rest) = Written::read(short.unwrap_or(s))?;
    let rest = match rest.trim_start().strip_prefix("까지") { Some(rest) => rest, None => { short?; rest } };
    Some((d.end(day)?, after(rest)?))
}
/// `월수금`, `월·수·금`, `월, 수, 금`, `월 수 금`, `월요일 수요일`, `월~금`, `주말`
fn weekdays(s: &str, spoken: bool) -> Option<(u8, &str)> {
    let (mut all, mut rest, mut more) = (0u8, s, true);
    loop {
        let whole = rest.split(' ').next().unwrap_or("");
        let word = if spoken { whole.strip_suffix('에').unwrap_or(whole) } else { whole };
        let one = |s: &str| { let s = s.strip_suffix("요일").unwrap_or(s); crate::layout::WEEKDAYS.iter().position(|k| *k == s) };
        let days = if word == "주말" { Some(WEEKEND) }
        else if let Some((a, b)) = word.trim_end_matches(',').split_once('~') { one(a).zip(one(b)).filter(|(a, b)| a != b).map(|(a, b)| (0..=(b + 7 - a) % 7).fold(0, |all, n| all | 1 << ((a + n) % 7))) }
        else {
            let letters = word.replace("요일", "").replace([',', '·', '/'], "");
            let mut days = 0u8;
            let ok = !letters.is_empty() && letters.chars().all(|c| {
                let w = crate::layout::WEEKDAYS.iter().position(|k| k.starts_with(c));
                w.is_some_and(|w| { let new = days >> w & 1 == 0; days |= 1 << w; new })
            });
            ok.then_some(days)
        };
        match days.filter(|d| (more || word.contains("요일") || one(word).is_some()) && all & d == 0) { Some(d) => all |= d, None => break }
        more = word.ends_with(',');
        rest = rest[whole.len()..].trim_start();
        if whole != word { break }
    }
    (all > 0).then(|| (all, if rest.is_empty() { "" } else { &s[s.len() - rest.len() - 1..] }))
}
/// `25일`, `말일`, `셋째 수`, `마지막 주 금요일`
fn month_rule(s: &str, spoken: bool) -> Option<(On, &str)> {
    if let Some(rest) = ["말일", "마지막 날", "말"].iter().find_map(|w| s.strip_prefix(w).filter(|r| after(r).is_some())) { return Some((On::Month(31), rest)) }
    if let Some((n, rest)) = number(s) { return (1..=31).contains(&n).then_some((On::Month(n as u32), rest.strip_prefix('일')?)) }
    let (n, rest) = ORDER.iter().enumerate().find_map(|(i, w)| Some((i as u32 + 1, s.strip_prefix(w)?.trim_start())))?;
    let rest = rest.strip_prefix("주 ").unwrap_or(rest);
    let word = rest.split(' ').next()?;
    let (days, _) = weekdays(word, spoken)?;
    (days.count_ones() == 1).then_some((On::Weekday(n, days.trailing_zeros()), &rest[word.len()..]))
}
/// `8/15`, `8.15`, `8월 15일`
fn lunar_day(s: &str) -> Option<(u32, u32, &str)> {
    let (m, rest) = number(s)?;
    let (d, rest) = match rest.strip_prefix(['/', '.']) {
        Some(rest) => number(rest)?,
        None => { let (d, rest) = number(rest.strip_prefix('월')?.trim_start())?; (d, rest.strip_prefix('일')?) }
    };
    ((1..=12).contains(&m) && (1..=30).contains(&d)).then_some((m as u32, d as u32, rest))
}

/// `30분 전, 1일 전 알림` at the end: the text before it and the minutes.
fn reminders(s: &str) -> Option<(&str, Vec<u16>)> {
    let mut left = s.trim_end().strip_suffix("알림")?;
    let mut all = Vec::new();
    while let Some((rest, m)) = reminder(left.trim_end()) {
        all.push(m);
        left = rest;
        // A comma belongs to the title unless another reminder stands before it
        match rest.trim_end().strip_suffix(',') { Some(more) if reminder(more.trim_end()).is_some() => left = more, _ => break }
    }
    all.sort();
    all.dedup();
    (!all.is_empty() && all.len() <= REMINDERS).then(|| (left.trim_end(), all))
}
fn reminder(s: &str) -> Option<(&str, u16)> {
    let (rest, minutes) = if let Some(rest) = s.strip_suffix("정각").or(s.strip_suffix("당일")) { (rest, 0) } else {
        let s = s.strip_suffix("전에").or(s.strip_suffix('전'))?.trim_end();
        let word = [("하루", 1440), ("이틀", 2880), ("일주일", 10_080), ("한 시간", 60)].iter().find_map(|(w, m)| Some((s.strip_suffix(w)?, *m)));
        match word {
            Some(found) => found,
            None => {
                let (rest, unit) = [("시간", 60), ("분", 1), ("일", 1440), ("주", 10_080)].iter().find_map(|(w, m)| Some((s.strip_suffix(w)?, *m)))?;
                let n = rest.bytes().rev().take_while(u8::is_ascii_digit).count();
                let (rest, n) = rest.split_at(rest.len() - n);
                let minutes = n.parse::<u32>().ok().filter(|n| *n < 10_000)? * unit;
                (rest, (1..=REMIND_MOST as u32).contains(&minutes).then_some(minutes)?)
            }
        }
    };
    (rest.is_empty() || rest.ends_with([' ', ','])).then_some((rest, minutes as u16))
}
