//! Rules for entries that repeat.
use crate::{date::{Date, days_in_month}, holiday, lunar};
use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum On {
    Day,
    /// Days of the week, bit 0 = Sunday.
    Week(u8),
    /// Day of the month. In shorter months the last day.
    Month(u32),
    /// Weekday of the month: (1 to 4, or 5 for the last one; weekday).
    Weekday(u32, u32),
    /// (month, day). February 29 becomes February 28 in other years.
    Year(u32, u32),
    /// Day of an ordinary lunar month. The 30th becomes the 29th in a short month.
    Lunar(u32, u32),
}
/// What happens on public holidays.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Holidays {
    #[default]
    Keep,
    Skip,
    /// Moves on to the next day that is neither a weekend nor a holiday.
    Next,
}
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Repeat {
    /// Every so many days, weeks, months or years, counted from the first day.
    pub every: u16,
    pub on: On,
    /// Last day the rule applies to.
    pub until: Option<Date>,
    pub holidays: Holidays,
}

pub const WORKDAYS: u8 = 0b0111110;
pub const WEEKEND: u8 = 0b1000001;
pub const EVERY: u16 = 99;
/// More than the longest row of holidays and weekends.
const SHIFT: i32 = 20;
const NAMES: [&str; 7] = crate::layout::WEEKDAYS;
const CODES: [&str; 7] = ["SU", "MO", "TU", "WE", "TH", "FR", "SA"];
pub(crate) const ORDER: [&str; 5] = ["첫째", "둘째", "셋째", "넷째", "마지막"];

fn months(d: Date) -> i32 { let (y, m, _) = d.ymd(); y * 12 + m as i32 - 1 }
fn free(d: Date) -> bool { !d.is_weekend() && holiday::name_of(d).is_none() }

impl Repeat {
    pub fn new(on: On) -> Repeat { Repeat { every: 1, on, until: None, holidays: Holidays::Keep } }
    pub fn workdays() -> Repeat { Repeat { holidays: Holidays::Skip, ..Repeat::new(On::Week(WORKDAYS)) } }

    /// Whether the day fits the pattern, without regard to `every`, `until` and holidays.
    pub fn matches(&self, d: Date) -> bool {
        let (y, m, day) = d.ymd();
        match self.on {
            On::Day => true,
            On::Week(days) => days >> d.weekday() & 1 == 1,
            On::Month(k) => day == k.min(days_in_month(y, m)),
            On::Weekday(n, w) => d.weekday() == w && if n == 5 { day + 7 > days_in_month(y, m) } else { (day - 1) / 7 + 1 == n },
            On::Year(mm, k) => m == mm && day == k.min(days_in_month(y, m)),
            On::Lunar(mm, k) => lunar::of(d).is_some_and(|l| !l.leap && l.month == mm && (l.day == k || (k == 30 && l.day == 29 && lunar::of(d.add(1)).is_none_or(|n| n.day == 1)))),
        }
    }
    fn in_turn(&self, start: Date, d: Date) -> bool {
        let n = match self.on {
            On::Day => d.days_since(start),
            // Weeks begin on Monday, so that a weekend stays together
            On::Week(_) => d.week_start(1).days_since(start.week_start(1)) / 7,
            On::Month(_) | On::Weekday(..) => months(d) - months(start),
            On::Year(..) => d.ymd().0 - start.ymd().0,
            On::Lunar(..) => match (lunar::of(d), lunar::of(start)) { (Some(a), Some(b)) => a.year - b.year, _ => return false },
        };
        n % self.every.max(1) as i32 == 0
    }
    /// Whether the rule gives this day, before holidays are considered.
    pub fn gives(&self, start: Date, d: Date) -> bool {
        d >= start && self.until.is_none_or(|u| d <= u) && self.matches(d) && self.in_turn(start, d)
    }
    /// Days shown from `from` to `to` as (day given by the rule, day shown). Days moved to the same day are joined.
    pub fn days(&self, start: Date, from: Date, to: Date) -> Vec<(Date, Date)> {
        let first = start.max(if self.holidays == Holidays::Next { from.add(-SHIFT) } else { from });
        let last = self.until.map_or(to, |u| u.min(to));
        let mut out: Vec<(Date, Date)> = Vec::new();
        for i in 0..=last.days_since(first) {
            let d = first.add(i);
            if !self.matches(d) || !self.in_turn(start, d) { continue }
            let shown = match self.holidays {
                Holidays::Keep => d,
                Holidays::Skip => if holiday::name_of(d).is_some() { continue } else { d },
                Holidays::Next => (0..SHIFT).map(|n| d.add(n)).find(|d| free(*d)).unwrap_or(d),
            };
            if shown >= from && shown <= to && out.last().is_none_or(|o| o.1 != shown) { out.push((d, shown)) }
        }
        out
    }
    /// First day shown from `from` on whose own day is accepted, as (day given by the rule, day shown).
    pub fn next(&self, start: Date, from: Date, ok: impl Fn(Date) -> bool) -> Option<(Date, Date)> {
        // Two turns, in case a holiday takes the first one
        let years = if matches!(self.on, On::Year(..) | On::Lunar(..)) { self.every as i32 * 2 + 2 } else { 10 };
        (0..years.max(10)).map(|n| from.max(start.add(-SHIFT)).add(n * 400)).take_while(|a| self.until.is_none_or(|u| *a <= u.add(SHIFT)))
            .find_map(|a| self.days(start, a, a.add(399)).into_iter().find(|d| ok(d.0)))
    }
    /// The latest days shown before `to`, at most `most` of them from the five years before, or the last ones when there are none.
    pub fn past(&self, start: Date, to: Date, most: usize, ok: impl Fn(Date) -> bool) -> Vec<(Date, Date)> {
        let mut out = Vec::new();
        let to = self.until.map_or(to, |u| to.min(u.add(SHIFT + 1)));
        for n in 0.. {
            let end = to.add(-1 - n * 366);
            if end < start || out.len() >= most || (n >= 5 && !out.is_empty()) { break }
            out.extend(self.days(start, end.add(-365), end).into_iter().rev().filter(|d| ok(d.0)));
        }
        out.truncate(most);
        out
    }
    /// First day from `day` on that fits the pattern.
    pub fn first(&self, day: Date) -> Option<Date> { (0..400).map(|n| day.add(n)).find(|d| self.matches(*d)) }
    /// New first day of an entry whose rule was changed: the day itself if it fits, otherwise the first one
    /// in the same week, month or year, but after `after`.
    pub fn restart(&self, day: Date, after: Option<Date>) -> Option<Date> {
        if self.matches(day) { return Some(day) }
        let (y, m, _) = day.ymd();
        let open = match self.on {
            On::Day => day,
            On::Week(_) => day.week_start(1),
            On::Month(_) | On::Weekday(..) => Date::new(y, m, 1)?,
            On::Year(..) => Date::new(y, 1, 1)?,
            On::Lunar(..) => lunar::of(day).and_then(|l| lunar::date(l.year, 1, 1)).unwrap_or(day),
        };
        self.first(after.map_or(open, |a| open.max(a.add(1))))
    }
    /// Whether at least one day is ever shown. A rule such as every December 25 without holidays gives none.
    pub fn shows(&self, start: Date) -> bool {
        if self.until.is_none() && self.holidays != Holidays::Skip { return true }
        let unit = match self.on { On::Day => 1, On::Week(_) => 7, On::Month(_) | On::Weekday(..) => 31, On::Year(..) | On::Lunar(..) => 385 };
        !self.days(start, start, start.add((unit * self.every as i32 * 3).max(60) + SHIFT)).is_empty()
    }

    /// Rules that give this day, for a menu.
    pub fn choices(d: Date) -> Vec<Repeat> {
        let (y, m, k) = d.ymd();
        let w = d.weekday();
        let mut all = vec![Repeat::new(On::Day), Repeat::workdays(), Repeat::new(On::Week(1 << w)), Repeat { every: 2, ..Repeat::new(On::Week(1 << w)) }, Repeat::new(On::Month(k))];
        if k == days_in_month(y, m) && k < 31 { all.push(Repeat::new(On::Month(31))) }
        if k <= 28 { all.push(Repeat::new(On::Weekday((k - 1) / 7 + 1, w))) }
        if k + 7 > days_in_month(y, m) { all.push(Repeat::new(On::Weekday(5, w))) }
        all.push(Repeat::new(On::Year(m, k)));
        if let Some(l) = lunar::of(d).filter(|l| !l.leap) { all.push(Repeat::new(On::Lunar(l.month, l.day))) }
        all.retain(|r| r.matches(d) || *r == Repeat::workdays());
        all
    }
    /// The same kind of rule for another day: one for the weekday, the day of the month or the date of `from` is then for that of `to`.
    pub fn along(&self, from: Date, to: Date) -> Repeat {
        let one = |on: &On| !matches!(on, On::Week(days) if days.count_ones() != 1);
        let kind = |r: &Repeat| (std::mem::discriminant(&r.on), matches!(r.on, On::Weekday(5, _)));
        let fits = |d: Date| Repeat::choices(d).into_iter().filter(|r| one(&r.on)).collect::<Vec<_>>();
        if !fits(from).iter().any(|r| r.on == self.on) { return self.clone() }
        let there = fits(to);
        // The last one of a month may be only the third or fourth on the other day
        let on = there.iter().find(|r| kind(r) == kind(self)).or_else(|| there.iter().find(|r| kind(r).0 == kind(self).0)).map_or(self.on, |r| r.on);
        Repeat { on, ..self.clone() }
    }

    /// Stored form, close to the RRULE of iCalendar.
    pub fn code(&self) -> String {
        let week = |days: u8| (0..7).filter(|w| days >> w & 1 == 1).map(|w| CODES[w]).collect::<Vec<_>>().join(",");
        let mut out = match self.on {
            On::Day => "FREQ=DAILY".into(),
            On::Week(days) => format!("FREQ=WEEKLY;BYDAY={}", week(days)),
            On::Month(k) => format!("FREQ=MONTHLY;BYMONTHDAY={k}"),
            On::Weekday(n, w) => format!("FREQ=MONTHLY;BYDAY={}{}", if n == 5 { -1 } else { n as i32 }, CODES[w as usize]),
            On::Year(m, k) => format!("FREQ=YEARLY;BYMONTH={m};BYMONTHDAY={k}"),
            On::Lunar(m, k) => format!("FREQ=YEARLY;CALENDAR=LUNAR;BYMONTH={m};BYMONTHDAY={k}"),
        };
        if self.every > 1 { out += &format!(";INTERVAL={}", self.every) }
        if let Some(u) = self.until { let (y, m, d) = u.ymd(); out += &format!(";UNTIL={y:04}{m:02}{d:02}") }
        out += match self.holidays { Holidays::Keep => "", Holidays::Skip => ";HOLIDAY=SKIP", Holidays::Next => ";HOLIDAY=NEXT" };
        out
    }
    /// `None` for anything this version does not know.
    pub fn from_code(code: &str) -> Option<Repeat> {
        let (mut freq, mut by_day, mut month, mut day, mut lunar) = ("", "", None, None, false);
        let mut r = Repeat::new(On::Day);
        for part in code.split(';') {
            let (key, v) = part.split_once('=')?;
            match key {
                "FREQ" => freq = v,
                "BYDAY" => by_day = v,
                "BYMONTH" => month = Some(v.parse().ok().filter(|m| (1..=12).contains(m))?),
                "BYMONTHDAY" => day = Some(v.parse().ok().filter(|d| (1..=31).contains(d))?),
                "CALENDAR" if v == "LUNAR" => lunar = true,
                "INTERVAL" => r.every = v.parse().ok().filter(|n| (1..=EVERY).contains(n))?,
                "UNTIL" if v.len() == 8 && v.is_ascii() => r.until = Some(Date::new(v[..4].parse().ok()?, v[4..6].parse().ok()?, v[6..].parse().ok()?)?),
                "HOLIDAY" => r.holidays = match v { "SKIP" => Holidays::Skip, "NEXT" => Holidays::Next, _ => return None },
                _ => return None,
            }
        }
        let weekday = |c: &str| CODES.iter().position(|k| *k == c);
        r.on = match (freq, by_day, month, day) {
            ("DAILY", "", None, None) => On::Day,
            ("WEEKLY", list, None, None) => On::Week(list.split(',').try_fold(0, |all, c| Some(all | 1 << weekday(c)?))?),
            ("MONTHLY", "", None, Some(k)) => On::Month(k),
            ("MONTHLY", list, None, None) => {
                let at = list.len().checked_sub(2).filter(|_| list.is_ascii())?;
                On::Weekday(match list[..at].parse::<i32>().ok()? { -1 => 5, n @ 1..=4 => n as u32, _ => return None }, weekday(&list[at..])? as u32)
            }
            ("YEARLY", "", Some(m), Some(k)) if lunar => On::Lunar(m, k),
            ("YEARLY", "", Some(m), Some(k)) => On::Year(m, k),
            _ => return None,
        };
        (lunar == matches!(r.on, On::Lunar(..))).then_some(r)
    }
}

/// The rule as it is written in an entry, without its last day.
impl fmt::Display for Repeat {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let n = self.every;
        let turn = |one: &str, two: &str, unit: &str| match n { 1 => one.to_string(), 2 if !two.is_empty() => two.to_string(), _ => format!("{n}{unit}마다") };
        let week = |days: u8| (1..=7).map(|w| w % 7).filter(|w| days >> w & 1 == 1).map(|w| NAMES[w]).collect::<String>();
        if *self == (Repeat { until: self.until, ..Repeat::workdays() }) { return f.write_str("평일마다") }
        match self.on {
            On::Day => f.write_str(&turn("매일", "", "일"))?,
            On::Week(days) => write!(f, "{} {}", turn("매주", "격주", "주"), week(days))?,
            On::Month(31) => write!(f, "{} 말일", turn("매월", "격월", "개월"))?,
            On::Month(k) => write!(f, "{} {k}일", turn("매월", "격월", "개월"))?,
            On::Weekday(k, w) => write!(f, "{} {} {}", turn("매월", "격월", "개월"), ORDER[k as usize - 1], NAMES[w as usize])?,
            On::Year(m, k) => write!(f, "{} {m}/{k}", turn("매년", "", "년"))?,
            On::Lunar(m, k) => write!(f, "{} 음력 {m}/{k}", turn("매년", "", "년"))?,
        }
        f.write_str(match self.holidays { Holidays::Keep => "", Holidays::Skip => " 공휴일 제외", Holidays::Next => " 다음 평일" })
    }
}
