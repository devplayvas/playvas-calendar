//! A sheet of sticky paper next to the calendar: what is to be done, with a day or without one, and a memo.
use crate::{date::Date, layout::*, panel::{BODY, Entry, Panel, Pen, SMALL, Shade}, style::{Form, Style}};
use unicode_segmentation::UnicodeSegmentation;

/// Width and height at 100%: at first, and at least.
pub const SIZE: (f32, f32) = (300.0, 460.0);
pub const LEAST: (f32, f32) = (170.0, 120.0);
/// Height of the head, by which it is moved.
pub const HEAD: f32 = 32.0;
/// Rows of one entry.
pub const ROW: f32 = 26.0;
const PAD: f32 = 12.0;
/// Least height of the memo while it is written, where the sheet is that high.
const WRITING: f32 = 96.0;

#[allow(clippy::too_many_arguments)]
const fn paper(back: u32, side: u32, ink: u32, sub: u32, red: u32, chip: u32, accent: u32, edge: u32) -> Shade {
    Shade { back, side, ink, sub, line: side, edge, chip, tint: side, off: sub, raise: chip, accent, on_accent: back, red, on_red: back, near: red }
}
pub static PAPERS: [(&str, Shade); 6] = [
    ("노랑", paper(0xfff3b0, 0xf7e07e, 0x2e2a18, 0x655b2a, 0xb3281a, 0xfffbe3, 0x7a6410, 0xd9bf52)),
    ("분홍", paper(0xffd9e2, 0xf9bccb, 0x3a2028, 0x74404f, 0xa8232b, 0xfff1f4, 0x9c3553, 0xe395a9)),
    ("하늘", paper(0xd5ecfb, 0xb3dbf4, 0x1b2c38, 0x3d5a6d, 0xb3281a, 0xf0f9ff, 0x1f628c, 0x86bbdc)),
    ("연두", paper(0xdff2cf, 0xc4e4a8, 0x222e18, 0x4a5f36, 0xb3281a, 0xf4fbee, 0x3e6b1c, 0x9bc777)),
    ("보라", paper(0xe9e0fa, 0xd5c6f2, 0x2a2338, 0x5b4d78, 0xa8232b, 0xf7f3ff, 0x65479f, 0xb39ddd)),
    ("먹", paper(0x262b33, 0x1b1f26, 0xeef1f5, 0xabb6c4, 0xff8a7e, 0x343b46, 0x5fd0b4, 0x4a5567)),
];

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Task { pub title: String, pub done: bool, /// Only when one was chosen.
    pub color: Option<u8>, pub style: Style }
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Group { Late, Today, Week, Next }
impl Group { fn name(self) -> &'static str { match self { Group::Late => "지난 할 일", Group::Today => "오늘", Group::Week => "이번 주", Group::Next => "다음 주" } } }
/// Where something belongs that begins on `d` and is not over yet.
pub fn group(today: Date, week_start: u32, d: Date) -> Option<Group> {
    if d <= today { return Some(Group::Today) }
    match d.days_since(today.week_start(week_start)) { 0..7 => Some(Group::Week), 7..14 => Some(Group::Next), _ => None }
}
/// Something that is to be done on a day. `when` stands to its right.
#[derive(Clone, PartialEq, Debug)]
pub struct Dated { pub group: Group, pub title: String, pub done: bool, pub when: String, pub color: u8, pub style: Style }
/// What stands on it. `dated` is in the order of the groups.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Sheet { pub tasks: Vec<Task>, pub dated: Vec<Dated>, pub memo: String, /// Rows above the visible ones.
    pub skip: usize, /// The memo is being written.
    pub writes: bool }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Spot { Close, More, Add, Task(usize), TaskCheck(usize), Dated(usize), DatedCheck(usize), Memo }

enum Row { Task(usize), Add, Heading(&'static str, usize, bool), Dated(usize), Memo(String) }

/// Lines of a text that are not wider than `max`.
pub fn wrap(m: &dyn Measure, text: &str, px: f32, max: f32) -> Vec<String> {
    let mut out = Vec::new();
    // More letters than fit are not measured, as every length of a text is kept
    let most = (max / px * 8.0) as usize + 8;
    for line in text.lines() {
        let line: String = line.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        let mut rest = line.trim_end();
        loop {
            let ends: Vec<usize> = rest.grapheme_indices(true).take(most).map(|(i, g)| i + g.len()).collect();
            if ends.last().is_none_or(|e| *e == rest.len()) && m.width(rest, px, Weight::Regular) <= max { out.push(rest.to_string()); break }
            // At least one character, however narrow
            let fits = ends.partition_point(|&e| m.width(&rest[..e], px, Weight::Regular) <= max).max(1);
            let end = ends[fits - 1];
            // Between words where there are some
            let cut = if rest[end..].starts_with(' ') { end } else { rest[..end].rfind(' ').filter(|&i| i > 0 && !rest[..i].trim().is_empty()).unwrap_or(end) };
            out.push(rest[..cut].trim_end().to_string());
            rest = rest[cut..].trim_start();
            if rest.is_empty() { break }
        }
    }
    while out.last().is_some_and(|l| l.is_empty()) { out.pop(); }
    out
}

/// Draws the sheet. Returns the largest number of rows that can be above the visible ones as well.
pub fn compose(s: f32, m: &dyn Measure, c: &'static Shade, k: &Sheet, (w, h): (f32, f32), veil: bool) -> (Panel<Spot>, usize) {
    let mut p: Pen<Spot> = Pen::new(m, s, c);
    let (pad, head, line, tall) = (p.px(PAD), p.px(HEAD), p.px(ROW), p.px(21.0));
    let whole = Rect { x: 0.0, y: 0.0, w, h };
    p.fill(whole, c.back, 0.0);
    p.fill(Rect { h: head, ..whole }, c.side, 0.0);
    let fold = p.px(15.0);
    p.out.push(Shape::Fold { rect: Rect { x: w - fold, y: h - fold, w: fold, h: fold }, ink: Ink::Rgb(c.side) });
    let button = p.px(30.0);
    for (i, (icon, spot)) in [(Icon::Close, Spot::Close), (Icon::More, Spot::More)].into_iter().enumerate() {
        let r = Rect { x: w - p.px(3.0) - button * (i + 1) as f32, y: 0.0, w: button, h: head };
        p.out.push(Shape::Icon { rect: r, icon, ink: Ink::Rgb(c.ink) });
        p.hits.push((r, spot));
    }
    p.text(pad, 0.0, head, "할 일", BODY, Weight::Bold, c.ink, w - pad - button * 2.0 - p.px(6.0));

    let mut rows: Vec<Row> = (0..k.tasks.len()).map(Row::Task).collect();
    rows.push(Row::Add);
    for (i, d) in k.dated.iter().enumerate() {
        if i == 0 || k.dated[i - 1].group != d.group { rows.push(Row::Heading(d.group.name(), k.dated.iter().filter(|o| o.group == d.group && !o.done).count(), d.group == Group::Late)) }
        rows.push(Row::Dated(i));
    }
    rows.push(Row::Heading("메모", 0, false));
    let (left, right) = (pad, w - pad);
    rows.extend(wrap(m, &k.memo, BODY * s, right - left).into_iter().map(Row::Memo));
    let height = |r: &Row| match r { Row::Heading(..) => p.px(30.0), Row::Memo(_) => tall, _ => line };
    let (top, bottom) = (head + p.px(6.0), h - p.px(12.0));
    let mut room = bottom - top;
    // Room to click on below the heading, when nothing is written there yet
    if k.memo.trim().is_empty() { room -= tall }
    let mut last = rows.len();
    while last > 0 && room >= height(&rows[last - 1]) { room -= height(&rows[last - 1]); last -= 1 }
    let last = last.min(rows.len() - 1);
    let mut skip = k.skip.min(last);
    // While the memo is written it has some lines below its heading, and what stands above makes way for them
    if k.writes && let Some(head) = rows.iter().position(|r| matches!(r, Row::Heading("메모", ..))) {
        skip = skip.min(head);
        while skip < head && bottom - top - rows[skip..=head].iter().map(height).sum::<f32>() < p.px(WRITING) { skip += 1 }
    }
    let heights: Vec<f32> = rows.iter().map(height).collect();
    let mut y = top;
    let mut seen = 0;
    let mut memo = None;
    for (r, tall) in rows[skip..].iter().zip(&heights[skip..]) {
        if y + tall > bottom { break }
        let row = Rect { x: 0.0, y, w, h: *tall };
        y += tall;
        seen += 1;
        match r {
            Row::Heading(name, n, red) => {
                let (from, h) = (row.y + row.h - p.px(22.0), p.px(22.0));
                let ink = if *red { c.red } else { c.sub };
                let n = if *n > 0 { n.to_string() } else { String::new() };
                let wide = p.wide(&n, SMALL, Weight::SemiBold);
                p.text(right - wide, from, h, &n, SMALL, Weight::SemiBold, ink, wide + 0.5);
                p.text(left, from, h, name, SMALL, Weight::SemiBold, ink, right - left - wide - p.px(8.0));
                if *name == "메모" { memo = Some(Rect { x: left, y, w: right - left, h: (bottom - y).max(0.0) }); p.hits.push((Rect { x: 0.0, y: row.y, w, h: h.max(bottom - row.y) }, Spot::Memo)) }
            }
            Row::Memo(text) => {
                if row.y == top { memo = Some(Rect { x: left, y: top, w: right - left, h: bottom - top }); p.hits.push((Rect { x: 0.0, y: top, w, h: bottom - top }, Spot::Memo)) }
                if veil { if !text.trim().is_empty() { let wide = p.wide(text, BODY, Weight::Regular); p.veil(left, row.y, row.h, wide) } } else { p.text(left, row.y, row.h, text, BODY, Weight::Regular, c.ink, right - left + 0.6); }
            }
            Row::Add => {
                let k = p.px(20.0);
                p.out.push(Shape::Icon { rect: Rect { x: left - p.px(3.5), y: row.y + ((row.h - k) / 2.0).round(), w: k, h: k }, icon: Icon::Add, ink: Ink::Rgb(c.sub) });
                p.text(left + p.px(21.0), row.y, row.h, "할 일", BODY, Weight::Regular, c.sub, right - left - p.px(21.0));
                p.hits.push((row, Spot::Add));
            }
            Row::Task(_) | Row::Dated(_) => {
                let (title, done, when, color, style, own, whole, check) = match r {
                    // A colour that is seen in the title needs no dot
                    Row::Task(n) => { let t = &k.tasks[*n]; (&t.title, t.done, "", t.color.filter(|_| t.style.back.is_none()), t.style, t.color.unwrap_or(0), Spot::Task(*n), Spot::TaskCheck(*n)) }
                    Row::Dated(n) => { let d = &k.dated[*n]; (&d.title, d.done, &*d.when, None, d.style, d.color, Spot::Dated(*n), Spot::DatedCheck(*n)) }
                    _ => unreachable!(),
                };
                let q = p.px(14.0);
                p.hits.push((row, whole));
                p.hits.push((Rect { w: left + q + p.px(4.0), ..row }, check));
                p.out.push(Shape::Check { rect: Rect { x: left, y: row.y + ((row.h - q) / 2.0).round(), w: q, h: q }, done, faded: false, on: None });
                let mut x = left + p.px(21.0);
                let e = Entry { when: String::new(), title: title.clone(), color: own, style, done: Some(done), note: String::new() };
                if style.form == Form::Bar { let h = p.px(13.0); p.out.push(Shape::Fill { rect: Rect { x, y: row.y + ((row.h - h) / 2.0).round(), w: p.px(3.0), h }, ink: dot(&style, own), radius: s, faded: false }); x += p.px(8.0) }
                // The title comes before the time
                let wide = p.wide(when, SMALL, Weight::Regular);
                let mut end = right;
                if wide > 0.0 && right - x - wide > p.px(70.0) {
                    let late = matches!(r, Row::Dated(n) if k.dated[*n].group == Group::Late);
                    p.text(right - wide, row.y, row.h, when, SMALL, Weight::Regular, if late { c.red } else { c.sub }, wide + 0.5);
                    end -= wide + p.px(8.0);
                }
                if let Some(color) = color {
                    let k = p.px(7.0);
                    p.fill(Rect { x: right - k, y: row.y + ((row.h - k) / 2.0).round(), w: k, h: k }, c.theme().mark(color), 3.5);
                    end -= k + p.px(8.0);
                }
                p.title(&e, veil, x, end, row);
            }
        }
    }
    if last > 0 { p.bar(w, top, bottom, (bottom - top) * last as f32 / seen.max(1) as f32, (bottom - top) * skip as f32 / seen.max(1) as f32) }
    let mut p = p.done();
    p.field = memo;
    (p, last)
}
/// Where the text of an entry begins, after its box.
pub fn text_at(s: f32) -> f32 { ((PAD + 21.0) * s).round() }
