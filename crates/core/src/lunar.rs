//! Korean lunar dates and the 24 solar terms.
use crate::{date::Date, lunar_table::*};
use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Lunar { pub year: i32, pub month: u32, pub day: u32, /// The second of two months with the same number.
    pub leap: bool }
impl fmt::Display for Lunar {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "{}{}.{}", if self.leap { "윤" } else { "" }, self.month, self.day) }
}

/// First day and months of a lunar year: (month, leap, days).
fn year(y: i32) -> Option<(Date, impl Iterator<Item = (u32, bool, i32)>)> {
    let bits = *LUNAR.get(usize::try_from(y - LUNAR_FROM).ok()?)?;
    let leap = bits >> 13 & 15;
    let months = (0..if leap > 0 { 13 } else { 12 }).map(move |i| {
        let after = leap > 0 && i >= leap;
        (if after { i } else { i + 1 }, leap > 0 && i == leap, 29 + (bits >> i & 1) as i32)
    });
    Some((Date::new(y, 1, 1)?.add((bits >> 17 & 63) as i32), months))
}

/// `None` outside the lunar years 1912 to 2050.
pub fn of(date: Date) -> Option<Lunar> {
    let y = date.ymd().0;
    let (y, (first, months)) = [y, y - 1].into_iter().filter_map(|y| Some((y, year(y)?))).find(|(_, l)| l.0 <= date)?;
    let mut left = date.days_since(first);
    for (month, leap, days) in months {
        if left < days { return Some(Lunar { year: y, month, day: left as u32 + 1, leap }) }
        left -= days;
    }
    None
}

/// Date of a day in an ordinary (not leap) lunar month.
pub fn date(y: i32, month: u32, day: u32) -> Option<Date> {
    let (mut first, months) = year(y)?;
    for (m, leap, days) in months {
        if m == month && !leap { return (1..=days as u32).contains(&day).then(|| first.add(day as i32 - 1)) }
        first = first.add(days);
    }
    None
}

pub const TERM_NAMES: [&str; 24] = ["소한", "대한", "입춘", "우수", "경칩", "춘분", "청명", "곡우", "입하", "소만", "망종", "하지", "소서", "대서", "입추", "처서", "백로", "추분", "한로", "상강", "입동", "소설", "대설", "동지"];
/// Solar term that begins on that day, from 1962 to 2050.
pub fn term(date: Date) -> Option<&'static str> {
    let (y, m, d) = date.ymd();
    let bits = *TERMS.get(usize::try_from(y - TERMS_FROM).ok()?)?;
    let first = 2 * (m as usize - 1);
    (first..first + 2).find(|&k| TERM_FIRST[k].1 + (bits >> (2 * k) & 3) as u32 == d).map(|k| TERM_NAMES[k])
}
