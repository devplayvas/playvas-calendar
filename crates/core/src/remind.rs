//! What a reminder says.
use crate::{date::Date, layout::WEEKDAYS, note::Line};

/// `오후 8:00`
pub fn clock((h, m): (u8, u8)) -> String { format!("{} {}:{m:02}", if h < 12 { "오전" } else { "오후" }, if h % 12 == 0 { 12 } else { h % 12 }) }

/// When an entry begins, seen from a minute since 1970 in local time: `오후 8:00 · 18분 후`, `내일 오후 3:00`.
pub fn when(line: &Line, date: Date, now: i64) -> String {
    let short = |d: Date| { let (_, m, k) = d.ymd(); format!("{m}/{k}") };
    let days = date.number() as i64 - now.div_euclid(1440);
    let day = match (line.span, days) {
        (Some((a, b)), _) => format!("{}~{}", short(a), short(b)),
        (_, 0) if line.time.is_some() => String::new(),
        (_, 0) => "오늘".into(),
        (_, 1) => "내일".into(),
        (_, -1) => "어제".into(),
        _ => format!("{} {}", short(date), WEEKDAYS[date.weekday() as usize]),
    };
    let left = line.time.map(|(h, m)| date.number() as i64 * 1440 + h as i64 * 60 + m as i64 - now);
    let after = match left {
        Some(1..60) => format!("{}분 후", left.unwrap_or(0)),
        Some(n @ 60..1440) if days == 0 || n < 720 => if n % 60 == 0 { format!("{}시간 후", n / 60) } else { format!("{}시간 {}분 후", n / 60, n % 60) },
        _ if days > 1 => format!("{days}일 후"),
        _ => String::new(),
    };
    let start = [day, line.time.map(clock).unwrap_or_default()].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
    [start, after].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ")
}
