//! Gregorian dates counted as days since 1970-01-01.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Date(i32);

impl Date {
    /// `None` for dates that do not exist, such as February 30.
    pub fn new(y: i32, m: u32, d: u32) -> Option<Date> {
        if !(1..=12).contains(&m) || d == 0 || d > days_in_month(y, m) {
            return None;
        }
        let y2 = if m <= 2 { y - 1 } else { y };
        let era = y2.div_euclid(400);
        let yoe = y2.rem_euclid(400);
        let doy = (153 * ((m as i32 + 9) % 12) + 2) / 5 + d as i32 - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        Some(Date(era * 146_097 + doe - 719_468))
    }

    pub fn ymd(self) -> (i32, u32, u32) {
        let z = self.0 + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        (yoe + era * 400 + i32::from(m <= 2), m, d)
    }

    /// Days since 1970-01-01, for storage.
    pub fn number(self) -> i32 {
        self.0
    }
    pub fn from_number(days: i32) -> Date {
        Date(days)
    }
    pub fn add(self, days: i32) -> Date {
        Date(self.0 + days)
    }
    pub fn days_since(self, other: Date) -> i32 {
        self.0 - other.0
    }
    /// 0 = Sunday … 6 = Saturday
    pub fn weekday(self) -> u32 {
        (self.0 + 4).rem_euclid(7) as u32
    }
    pub fn is_weekend(self) -> bool {
        matches!(self.weekday(), 0 | 6)
    }
    pub fn day(self) -> u32 {
        self.ymd().2
    }
    pub fn month(self) -> u32 {
        self.ymd().1
    }
    /// First day of the week that holds this date. `start` is the first weekday.
    pub fn week_start(self, start: u32) -> Date {
        self.add(-(((self.weekday() + 7 - start % 7) % 7) as i32))
    }
    /// Number of the week that begins on this date, by ISO 8601: the week belongs to the year of its Thursday.
    pub fn week_number(self) -> u32 {
        let thursday = self.add(((4 + 7 - self.weekday()) % 7) as i32);
        let first = Date::new(thursday.ymd().0, 1, 1).expect("valid date");
        thursday.days_since(first) as u32 / 7 + 1
    }
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Number of weeks needed to show the whole month (4 to 6).
pub fn weeks_in_month(y: i32, m: u32, start: u32) -> u32 {
    let first = Date::new(y, m, 1).expect("the 1st exists");
    let lead = first.days_since(first.week_start(start)) as u32;
    (lead + days_in_month(y, m)).div_ceil(7)
}
