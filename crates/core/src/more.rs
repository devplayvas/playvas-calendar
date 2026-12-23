//! What an entry can say besides its line.
use crate::note;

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
    if let Some(h) = t.strip_suffix('시').and_then(|h| h.trim().parse::<u8>().ok()) { return (h < 24).then_some(Some((h, 0))) }
    note::time(t).map(Some)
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
        for (t, to) in [("", Some(None)), ("9", Some(Some((9, 0)))), ("930", Some(Some((9, 30)))), ("1730", Some(Some((17, 30)))), ("17:30", Some(Some((17, 30)))), ("오후 5시 반", Some(Some((17, 30)))), ("7시", Some(Some((7, 0)))), ("24", None), ("1260", None), ("25:00", None), ("곧", None), ("17:00 회의", None)] {
            assert_eq!(clock(t), to, "{t}");
        }
    }
    #[test]
    fn the_place_comes_before_the_memo() {
        let m = |place: &str, memo: &str| More { place: place.into(), memo: memo.into(), ..Default::default() }.note().to_string();
        assert_eq!([m(" 성수동 ", "a"), m("", "\n  예약 번호\n둘"), m("", " \n")], ["성수동", "예약 번호", ""]);
    }
}
