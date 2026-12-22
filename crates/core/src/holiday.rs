//! Public holidays of South Korea, after the Regulations on Holidays of Public Offices (Presidential Decree No. 36290, 2026).
//! Lunar holidays and substitute holidays are given for the years in the table (2025 to 2040); other years only have the holidays with a fixed date.
use crate::date::Date;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Holiday {
    pub date: Date,
    pub name: &'static str,
}

/// (year, Seollal, Buddha's Birthday, Chuseok) as Gregorian dates.
/// Two independent sources agree on every row: a table based on Korea Astronomy and Space Science Institute data and the Korean calendar of ICU.
const LUNAR: &[(i32, (u32, u32), (u32, u32), (u32, u32))] = &[
    (2025, (1, 29), (5, 5), (10, 6)),
    (2026, (2, 17), (5, 24), (9, 25)),
    (2027, (2, 7), (5, 13), (9, 15)),
    (2028, (1, 27), (5, 2), (10, 3)),
    (2029, (2, 13), (5, 20), (9, 22)),
    (2030, (2, 3), (5, 9), (9, 12)),
    (2031, (1, 23), (5, 28), (10, 1)),
    (2032, (2, 11), (5, 16), (9, 19)),
    (2033, (1, 31), (5, 6), (9, 8)),
    (2034, (2, 19), (5, 25), (9, 27)),
    (2035, (2, 8), (5, 15), (9, 16)),
    (2036, (1, 28), (5, 3), (10, 4)),
    (2037, (2, 15), (5, 22), (9, 24)),
    (2038, (2, 4), (5, 11), (9, 13)),
    (2039, (1, 24), (4, 30), (10, 2)),
    (2040, (2, 12), (5, 18), (9, 21)),
];

/// Days set year by year, such as elections and temporary holidays.
const EXTRA: &[(i32, u32, u32, &str)] = &[(2025, 1, 27, "임시공휴일"), (2025, 6, 3, "대통령선거"), (2026, 6, 3, "지방선거")];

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
    LUNAR.iter().any(|l| l.0 == year)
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
    if let Some(&(_, seol, buddha, chuseok)) = LUNAR.iter().find(|l| l.0 == year) {
        groups.push((day(seol.0, seol.1).add(-1), vec!["설날 연휴", "설날", "설날 연휴"], Rule::Sunday));
        groups.push((day(buddha.0, buddha.1), vec!["부처님오신날"], Rule::Weekend));
        groups.push((day(chuseok.0, chuseok.1).add(-1), vec!["추석 연휴", "추석", "추석 연휴"], Rule::Sunday));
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
