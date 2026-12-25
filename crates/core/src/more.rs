//! What an entry can say besides its line.
use crate::{date::Date, layout::WEEKDAYS, note::{self, Near}, style::Style};

/// Letters that can be written in a memo.
pub const MEMO: usize = 2000;
pub type Clock = (u8, u8);

/// A small picture in front of a title.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sign { Gift = 1, Plane = 2, Heart = 3, Place = 4, Flag = 5 }
impl Sign {
    pub const ALL: [Sign; 5] = [Sign::Gift, Sign::Plane, Sign::Heart, Sign::Place, Sign::Flag];
    pub fn from_number(n: u8) -> Option<Sign> { Sign::ALL.into_iter().find(|s| *s as u8 == n) }
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct More {
    /// When it ends. Not later than its beginning means on the next day.
    /// Of an entry over several days it is a time of the last one.
    pub until: Option<Clock>,
    pub place: String,
    pub link: String,
    pub memo: String,
    pub sign: Option<Sign>,
    pub style: Style,
}
impl More {
    /// What is written below the title: the place, or else the first line of the memo.
    pub fn note(&self) -> &str {
        let place = self.place.trim();
        if place.is_empty() { self.memo.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("") } else { place }
    }
    /// The same after the beginning was changed: it lasts as long as before. Without a beginning there is no end.
    pub fn moved(&self, from: Option<Clock>, to: Option<Clock>) -> More {
        let minutes = |t: Clock| t.0 as i32 * 60 + t.1 as i32;
        let until = match (from, to) {
            (_, None) => None,
            (Some(a), Some(b)) => self.until.map(|u| { let n = (minutes(u) + minutes(b) - minutes(a)).rem_euclid(1440); ((n / 60) as u8, (n % 60) as u8) }),
            (None, Some(_)) => self.until,
        };
        More { until, ..self.clone() }
    }
}

/// The address a link opens, only of web pages. `None` for anything else.
pub fn web(link: &str) -> Option<String> {
    let l = link.trim();
    let lower = l.to_ascii_lowercase();
    let known = ["https://", "http://"].iter().find(|s| lower.starts_with(**s));
    let rest = known.map_or(l, |s| &l[s.len()..]);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let plain = !l.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '<' | '>' | '\\' | '|' | '^' | '`'));
    // Without a scheme it has to look like the name of a site
    let named = known.is_some() && !host.is_empty() || host.contains('.') && !host.contains('@') && !host.starts_with('.') && !host.ends_with('.') && host.rsplit(':').next_back().is_some_and(|h| h.contains('.'));
    (plain && named).then(|| if known.is_some() { l.to_string() } else { format!("https://{l}") })
}
/// A link as it is shown: without what every address begins with.
pub fn short(link: &str) -> &str {
    let l = link.trim();
    let l = ["https://", "http://"].iter().find_map(|s| l.get(..s.len()).filter(|p| p.eq_ignore_ascii_case(s)).map(|_| &l[s.len()..])).unwrap_or(l);
    l.strip_suffix('/').unwrap_or(l)
}

/// A time in a field of its own, where `9`, `930` and `17:30` are enough. An empty field has none.
pub fn clock(text: &str) -> Option<Option<Clock>> {
    let t = text.trim();
    if t.is_empty() { return Some(None) }
    if t.len() <= 4 && t.bytes().all(|b| b.is_ascii_digit()) {
        let n: u16 = t.parse().ok()?;
        let (h, m) = if t.len() <= 2 { (n, 0) } else { (n / 100, n % 100) };
        return (h < 24 && m < 60).then_some(Some((h as u8, m as u8)));
    }
    if let Some(t) = note::time(t) { return Some(Some(t)) }
    // Nothing else can stand here, so the hour needs no `오전` before it
    let (h, rest) = t.split_once('시')?;
    let m = match rest.trim() { "" => 0, "반" => 30, m => m.strip_suffix('분')?.trim().parse().ok()? };
    let h: u8 = h.trim().parse().ok()?;
    (h < 24 && m < 60).then_some(Some((h, m)))
}

/// A day as it stands in a field, with the year only when it is another one than that of `today`.
pub fn named(d: Date, today: Date) -> String {
    let (y, m, k) = d.ymd();
    format!("{}{m}월 {k}일 {}", if y == today.ymd().0 { String::new() } else { format!("{y}년 ") }, WEEKDAYS[d.weekday() as usize])
}
/// A day in a field of its own. Without a year it is the one closest to `from`, a number alone is a day of its month.
/// Words such as `내일` count from `today`.
pub fn day(text: &str, from: Date, today: Date) -> Option<Date> {
    let mut t = text.trim();
    // The name of the weekday follows from the day
    let bare = |t: &str| t.trim_end_matches(')').trim_end_matches("요일").to_string();
    let last = bare(t.rsplit([' ', '(']).next()?);
    if t.starts_with(|c: char| c.is_ascii_digit()) && WEEKDAYS.contains(&last.as_str()) { t = t[..t.rfind([' ', '('])?].trim_end() }
    let digits = t.chars().all(|c| c.is_ascii_digit() || c.is_whitespace() || "년월일./-".contains(c));
    let n: Vec<i32> = t.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).map(|p| p.parse().ok()).collect::<Option<_>>()?;
    if digits {
        let (y, m, _) = from.ymd();
        return match n[..] {
            [k] if !t.contains(['년', '월']) => Date::new(y, m, k as u32),
            [m, k] if !t.contains('년') => (y - 1..=y + 1).filter_map(|y| Date::new(y, m as u32, k as u32)).min_by_key(|d| d.days_since(from).abs()),
            [y, m, k] => Date::new(if y < 100 { y + 2000 } else { y }, m as u32, k as u32),
            _ => None,
        }.filter(|d| (1900..=2100).contains(&d.ymd().0));
    }
    let q = note::quick(&format!("{t} ."), today, Near { today });
    q.date.filter(|_| q.line == note::Line { title: ".".into(), ..Default::default() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_end_moves_with_the_beginning() {
        let m = More { until: Some((17, 30)), ..Default::default() };
        let to = |from, to| m.moved(from, to).until;
        assert_eq!(to(Some((17, 0)), Some((18, 10))), Some((18, 40)));
        assert_eq!(to(Some((17, 0)), Some((23, 45))), Some((0, 15)));
        assert_eq!(to(Some((17, 0)), Some((0, 0))), Some((0, 30)));
        assert_eq!((to(Some((17, 0)), None), to(None, Some((9, 0)))), (None, Some((17, 30))));
    }
    #[test]
    fn only_web_pages_are_opened() {
        for (l, to) in [("https://a.kr/b?c=1", "https://a.kr/b?c=1"), (" HTTP://a.kr ", "HTTP://a.kr"), ("www.naver.com", "https://www.naver.com"), ("smartstore.example/0412", "https://smartstore.example/0412"), ("a.kr:8080/x", "https://a.kr:8080/x"), ("https://한글.kr", "https://한글.kr"), ("http://localhost:3000", "http://localhost:3000")] {
            assert_eq!(web(l).as_deref(), Some(to), "{l}");
        }
        for l in ["", "file:///c:/windows/system32/calc.exe", "C:\\a.exe", "calc.exe foo", "javascript:alert(1)", "mailto:a@b.kr", "a@b.kr", "ms-settings:display", "https://", "\\\\server\\a.lnk", "https://a.kr\" --x", "메모", "file:a.b"] {
            assert_eq!(web(l), None, "{l}");
        }
        assert_eq!([short("https://a.kr/"), short("HTTP://a.kr/b"), short("a.kr")], ["a.kr", "a.kr/b", "a.kr"]);
    }
    #[test]
    fn times_are_read_from_a_field() {
        for (t, to) in [("9시 반", Some(Some((9, 30)))), ("9시 5분", Some(Some((9, 5)))), ("9시 70분", None), ("시", None), ("9시 회의", None), ("내일 9시", None), ("매일 9시", None), ("", Some(None)), ("9", Some(Some((9, 0)))), ("930", Some(Some((9, 30)))), ("1730", Some(Some((17, 30)))), ("17:30", Some(Some((17, 30)))), ("오후 5시 반", Some(Some((17, 30)))), ("7시", Some(Some((7, 0)))), ("24", None), ("1260", None), ("25:00", None), ("곧", None), ("17:00 회의", None)] {
            assert_eq!(clock(t), to, "{t}");
        }
    }
    #[test]
    fn days_are_read_from_a_field() {
        let d = |y, m, k| Date::new(y, m, k).unwrap();
        let (from, today) = (d(2026, 12, 3), d(2026, 12, 23));
        for (t, to) in [("12월 24일 목", Some(d(2026, 12, 24))), ("12월 1일 화", Some(d(2026, 12, 1))), ("1월 5일", Some(d(2027, 1, 5))), ("8/1", Some(d(2026, 8, 1))), ("9", Some(d(2026, 12, 9))), ("9일", Some(d(2026, 12, 9))), ("2025년 1월 3일 금", Some(d(2025, 1, 3))),
            ("2027-02-03", Some(d(2027, 2, 3))), ("27.2.3", Some(d(2027, 2, 3))), ("12/24(목)", Some(d(2026, 12, 24))), ("12월 24일 목요일", Some(d(2026, 12, 24))), ("내일", Some(d(2026, 12, 24))), ("", None), ("13/1", None), ("2/30", None), ("99999999999", None), ("모레 점심", None), ("12월", None), ("가", None)] {
            assert_eq!(day(t, from, today), to, "{t}");
        }
        // What is shown is read as the same day
        for n in 0..400 { let k = today.add(n - 200); assert_eq!(day(&named(k, today), k, today), Some(k)) }
    }
    #[test]
    fn the_place_comes_before_the_memo() {
        let m = |place: &str, memo: &str| More { place: place.into(), memo: memo.into(), ..Default::default() }.note().to_string();
        assert_eq!([m(" 성수동 ", "a"), m("", "\n  예약 번호\n둘"), m("", " \n")], ["성수동", "예약 번호", ""]);
    }
}
