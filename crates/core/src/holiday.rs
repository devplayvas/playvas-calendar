//! Public holidays of South Korea, after the Regulations on Holidays of Public Offices (Presidential Decree No. 36290, 2026).
//! Lunar holidays and substitute holidays are given for 2025 to 2040; other years only have the holidays with a fixed date.
use crate::{date::Date, lunar};

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Holiday {
    pub date: Date,
    pub name: &'static str,
}

/// Years with lunar and substitute holidays.
const KNOWN: std::ops::RangeInclusive<i32> = 2025..=2040;

/// Days set year by year, such as elections and temporary holidays.
const EXTRA: &[(i32, u32, u32, &str)] = &[(2025, 1, 27, "임시공휴일"), (2025, 6, 3, "대통령선거"), (2026, 6, 3, "지방선거"), (2028, 4, 12, "국회의원선거")];

pub const SUBSTITUTE: &str = "대체공휴일";

#[derive(Clone, Copy, PartialEq)]
enum Rule {
    /// No substitute: New Year's Day, Memorial Day, election days.
    None,
    /// Substitute when it falls on a Saturday, a Sunday or another holiday.
    Weekend,
    /// Seollal and Chuseok: substitute after the holidays when a day falls on a Sunday or another holiday.
    Sunday,
}

/// Whether every holiday of the year is known.
pub fn known(year: i32) -> bool {
    KNOWN.contains(&year)
}

pub fn holidays(year: i32) -> Vec<Holiday> {
    let day = |m, d| Date::new(year, m, d).expect("dates in the table exist");
    // One group = (first day, names, rule). The three days of Seollal and Chuseok form one group.
    let mut groups: Vec<(Date, Vec<&'static str>, Rule)> = vec![
        (day(1, 1), vec!["신정"], Rule::None),
        (day(3, 1), vec!["삼일절"], Rule::Weekend),
        (day(5, 5), vec!["어린이날"], Rule::Weekend),
        (day(6, 6), vec!["현충일"], Rule::None),
        (day(8, 15), vec!["광복절"], Rule::Weekend),
        (day(10, 3), vec!["개천절"], Rule::Weekend),
        (day(10, 9), vec!["한글날"], Rule::Weekend),
        (day(12, 25), vec!["성탄절"], Rule::Weekend),
    ];
    if year >= 2026 {
        groups.push((day(5, 1), vec!["노동절"], Rule::Weekend));
        groups.push((day(7, 17), vec!["제헌절"], Rule::Weekend));
    }
    if known(year) {
        let lunar = |m, d| lunar::date(year, m, d).expect("the lunar table covers these years");
        groups.push((lunar(1, 1).add(-1), vec!["설날 연휴", "설날", "설날 연휴"], Rule::Sunday));
        groups.push((lunar(4, 8), vec!["부처님오신날"], Rule::Weekend));
        groups.push((lunar(8, 15).add(-1), vec!["추석 연휴", "추석", "추석 연휴"], Rule::Sunday));
    }
    for &(_, m, d, name) in EXTRA.iter().filter(|e| e.0 == year) {
        groups.push((day(m, d), vec![name], Rule::None));
    }
    groups.sort_by_key(|g| g.0);

    let mut out: Vec<Holiday> = Vec::new();
    for (first, names, _) in &groups {
        for (i, name) in names.iter().enumerate() {
            out.push(Holiday { date: first.add(i as i32), name });
        }
    }
    let base = out.clone();
    if !known(year) {
        return out;
    }
    let mut handled: Vec<Date> = Vec::new();
    for (first, names, rule) in &groups {
        let last = first.add(names.len() as i32 - 1);
        for i in 0..names.len() as i32 {
            let day = first.add(i);
            let shared = base.iter().filter(|h| h.date == day).count() > 1;
            let hit = match rule {
                Rule::None => false,
                Rule::Weekend => day.is_weekend() || shared,
                Rule::Sunday => day.weekday() == 0 || shared,
            };
            // Two holidays on the same day give one substitute.
            if !hit || handled.contains(&day) { continue }
            handled.push(day);
            let mut d = last.add(1);
            while d.is_weekend() || out.iter().any(|h| h.date == d) {
                d = d.add(1);
            }
            out.push(Holiday { date: d, name: SUBSTITUTE });
        }
    }
    out.sort_by_key(|h| h.date);
    out
}

/// Name of the holiday on that day. Two holidays on the same day are joined.
pub fn name_of(date: Date) -> Option<String> {
    let names: Vec<_> = holidays(date.ymd().0).iter().filter(|h| h.date == date).map(|h| h.name).collect();
    (!names.is_empty()).then(|| names.join("·"))
}
