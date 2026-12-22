//! One line of a day as the user types it: `☐ 15:30 title`.
//!
//! Only unambiguous times are recognised. An hour without its half of the day stays text.

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Line {
    /// `Some` for a to-do.
    pub done: Option<bool>,
    pub time: Option<(u8, u8)>,
    pub title: String,
}

const OPEN: char = '☐';
const DONE: char = '☑';

/// `None` for a line without content.
pub fn parse(line: &str) -> Option<Line> {
    let clean = line.split(|c: char| c.is_control() || c.is_whitespace()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    let (done, rest) = check_box(&clean);
    let rest = rest.trim_start();
    if rest.is_empty() { return None }
    // A time without a title is a title
    let (time, title) = match clock(rest) {
        Some((time, title)) if !title.is_empty() => (Some(time), title),
        _ => (None, rest),
    };
    Some(Line { done, time, title: title.to_string() })
}

pub fn format(line: &Line) -> String {
    let mut out = String::new();
    if let Some(done) = line.done { out.extend([if done { DONE } else { OPEN }, ' ']) }
    if let Some((h, m)) = line.time { out += &format!("{h:02}:{m:02} ") }
    out + &line.title
}

/// The same line with its check box added or removed.
pub fn toggle_box(line: &str) -> String {
    match check_box(line.trim_start()) {
        (Some(_), rest) => rest.trim_start().to_string(),
        (None, rest) => format!("{OPEN} {rest}"),
    }
}

fn check_box(s: &str) -> (Option<bool>, &str) {
    for (mark, done) in [("☐", false), ("☑", true), ("[ ]", false), ("[]", false), ("[x]", true), ("[X]", true)] {
        if let Some(rest) = s.strip_prefix(mark) { return (Some(done), rest) }
    }
    (None, s)
}

/// Leading time and the text after it.
fn clock(s: &str) -> Option<((u8, u8), &str)> {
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
        if let Some(rest) = next.strip_prefix('반') { (30, rest) }
        else if let Some((minute, rest)) = number(next).and_then(|(m, r)| Some((m, r.strip_prefix('분')?))) { (minute, rest) }
        else { (0, rest) }
    };
    if !(rest.is_empty() || rest.starts_with(' ')) || minute > 59 { return None }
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
    (hour < 24).then(|| ((hour, minute), rest.trim_start()))
}

/// One or two digits.
fn number(s: &str) -> Option<(u8, &str)> {
    let n = s.bytes().take_while(u8::is_ascii_digit).count();
    if n == 0 || n > 2 { return None }
    Some((s[..n].parse().ok()?, &s[n..]))
}
