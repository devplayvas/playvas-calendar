//! Searching in titles. A single consonant stands for every syllable that begins with it: `ㅎㅅ` finds `헬스`.
use std::ops::Range;

const FIRST: [char; 19] = ['ㄱ', 'ㄲ', 'ㄴ', 'ㄷ', 'ㄸ', 'ㄹ', 'ㅁ', 'ㅂ', 'ㅃ', 'ㅅ', 'ㅆ', 'ㅇ', 'ㅈ', 'ㅉ', 'ㅊ', 'ㅋ', 'ㅌ', 'ㅍ', 'ㅎ'];

fn small(c: char) -> char { c.to_lowercase().next().unwrap_or(c) }
fn same(wanted: char, c: char) -> bool {
    small(wanted) == small(c) || (('가'..='힣').contains(&c) && FIRST[(c as usize - '가' as usize) / 588] == wanted)
}
/// Where the words of a search are in a title, counted in characters. `None` when one of them is missing.
pub fn find(title: &str, search: &str) -> Option<Vec<Range<usize>>> {
    let title: Vec<char> = title.chars().collect();
    search.split_whitespace().map(|w| {
        let w: Vec<char> = w.chars().collect();
        title.windows(w.len()).position(|t| w.iter().zip(t).all(|(a, b)| same(*a, *b))).map(|at| at..at + w.len())
    }).collect()
}

/// A title, which may have been shortened, cut into parts that were found (`true`) and the text between them.
pub fn parts(title: &str, at: &[Range<usize>]) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    for (i, c) in title.chars().enumerate() {
        let hit = c != '…' && at.iter().any(|r| r.contains(&i));
        match out.last_mut() { Some((t, h)) if *h == hit => t.push(c), _ => out.push((c.to_string(), hit)) }
    }
    out
}
