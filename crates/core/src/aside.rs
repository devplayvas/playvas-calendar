//! The column to the right of the days: what is to be done without a day, what was left undone, and a memo.
use crate::{date::Date, layout::*, theme::PALETTE};
use unicode_segmentation::UnicodeSegmentation;

/// Width at 100%.
pub const WIDTH: f32 = 250.0;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Task { pub title: String, pub done: bool, /// Only when one was chosen.
    pub color: Option<u8> }
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Side { pub tasks: Vec<Task>, /// To-dos of days that are over.
    pub late: Vec<(Date, String)>, pub memo: String,
    /// Rows above the visible ones.
    pub skip: usize,
    /// A row for a new one after the others.
    pub adding: bool }

/// A part of the column.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Spot { Add, /// The row for a new one.
    New, Task(usize), TaskCheck(usize), Late(usize), LateCheck(usize), Memo }

/// Size of its letters at 100%. `text` = that of the calendar, 1 = usual.
pub fn letters(text: f32) -> f32 { size(12.5, text) }
fn size(v: f32, text: f32) -> f32 { ((v * text.clamp(0.85, 1.3) * 2.0).round() / 2.0).max(MIN_FONT) }

enum Row { Task(usize), New, Heading(&'static str), Late(usize), Memo(String) }

/// Lines of a text that are not wider than `max`.
pub fn wrap(m: &dyn Measure, text: &str, px: f32, max: f32) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line: String = line.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        let mut rest = line.trim_end();
        loop {
            if m.width(rest, px, Weight::Regular) <= max { out.push(rest.to_string()); break }
            let ends: Vec<usize> = rest.grapheme_indices(true).map(|(i, g)| i + g.len()).collect();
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

/// Draws the column. Returns the largest number of rows that can be above the visible ones.
pub(crate) fn place(pen: &mut Pen, side: &Side, area: Rect, head: f32, s: f32, text: f32) -> usize {
    let (body, small) = (letters(text) * s, size(11.0, text) * s);
    let pad = (14.0 * s).round();
    let (line, tall) = ((body * 1.95).round(), (body * 1.6).round());
    let head = head.max((body * 2.4).round());
    pen.out.push(Shape::Tint { rect: area, tone: Tone::Outside });
    pen.out.push(Shape::Rule { rect: Rect { w: s.floor().max(1.0), ..area } });
    let (left, right) = (area.x + pad, area.right() - pad);
    let w = pen.text(left, 0.0, head, "할 일", body, Weight::Bold, Ink::Normal, false);
    let open = side.tasks.iter().filter(|t| !t.done).count();
    if open > 0 { pen.text(left + w + 7.0 * s, 0.0, head, &open.to_string(), body, Weight::Regular, Ink::Sub, false); }
    let k = (24.0 * s).round();
    let add = Rect { x: (right - k + 5.0 * s).round(), y: ((head - k) / 2.0).round(), w: k, h: k };
    pen.out.push(Shape::Icon { rect: add, icon: Icon::Add, ink: Ink::Normal });
    pen.hits.push((add, Hit::Side(Spot::Add)));

    let mut rows: Vec<Row> = (0..side.tasks.len()).map(Row::Task).collect();
    if side.adding { rows.push(Row::New) }
    if !side.late.is_empty() { rows.push(Row::Heading("지난 할 일")); rows.extend((0..side.late.len()).map(Row::Late)); }
    rows.push(Row::Heading("메모"));
    let memo = wrap(pen.m, &side.memo, body, right - left);
    rows.extend(memo.into_iter().map(Row::Memo));
    // A heading keeps away from what is above it
    let height = |r: &Row| match r { Row::Heading(_) => line + (10.0 * s).round(), Row::Memo(_) => tall, _ => line };
    let bottom = area.bottom() - (8.0 * s).round();
    let mut room = bottom - head;
    let mut last = rows.len();
    // Room to click on below the heading, when nothing is written there yet
    if side.memo.trim().is_empty() { room -= tall }
    while last > 0 && room >= height(&rows[last - 1]) { room -= height(&rows[last - 1]); last -= 1 }
    let last = last.min(rows.len() - 1);
    let skip = side.skip.min(last);
    let mut y = head;
    for r in &rows[skip..] {
        let h = height(r);
        if y + h > bottom { break }
        let row = Rect { x: left, y, w: right - left, h };
        y += h;
        match r {
            Row::Heading(name) => {
                pen.text(left, row.y + h - line, line, name, small, Weight::SemiBold, Ink::Sub, false);
                if *name == "메모" {
                    // Where it is written comes first
                    pen.hits.push((Rect { x: area.x, y, w: area.w, h: area.bottom() - y }, Hit::Side(Spot::Memo)));
                    pen.hits.push((Rect { x: area.x, w: area.w, ..row }, Hit::Side(Spot::Memo)));
                }
            }
            Row::Memo(text) => {
                if y - h == head { pen.hits.push((Rect { x: area.x, y: head, w: area.w, h: area.bottom() - head }, Hit::Side(Spot::Memo))) }
                if text.is_empty() { continue }
                if pen.veil { let w = pen.m.width(text, body, Weight::Regular); pen.hide(left, row.y, h, w, body, false) } else { pen.text(left, row.y, h, text, body, Weight::Regular, Ink::Normal, false); }
            }
            Row::New => pen.hits.push((row, Hit::Side(Spot::New))),
            Row::Task(_) | Row::Late(_) => {
                let (title, done, whole, check) = match r {
                    Row::Task(n) => (&side.tasks[*n].title, side.tasks[*n].done, Spot::Task(*n), Spot::TaskCheck(*n)),
                    Row::Late(n) => (&side.late[*n].1, false, Spot::Late(*n), Spot::LateCheck(*n)),
                    _ => unreachable!(),
                };
                let k = (body * 0.98).round();
                pen.hits.push((Rect { x: area.x, w: area.w, ..row }, Hit::Side(whole)));
                pen.hits.push((Rect { x: area.x, w: pad + k + 4.0 * s, ..row }, Hit::Side(check)));
                pen.out.push(Shape::Check { rect: Rect { x: left, y: row.y + ((h - k) / 2.0).round(), w: k, h: k }, done, faded: false, on_bar: false });
                let x = left + k + (7.0 * s).round();
                let mut end = right;
                if let Row::Late(n) = r {
                    let d = side.late[*n].0;
                    let day = format!("{}.{}", d.month(), d.day());
                    let w = pen.m.width(&day, small, Weight::Regular);
                    pen.text(right - w, row.y, h, &day, small, Weight::Regular, Ink::Sub, false);
                    end -= w + 8.0 * s;
                }
                if let Row::Task(n) = r && let Some(c) = side.tasks[*n].color {
                    let dot = (7.0 * s).round();
                    pen.out.push(Shape::Fill { rect: Rect { x: right - dot, y: row.y + ((h - dot) / 2.0).round(), w: dot, h: dot }, ink: Ink::Mark(c % PALETTE.len() as u8), radius: dot / 2.0, faded: false });
                    end -= dot + 8.0 * s;
                }
                if let Some((text, w)) = fit(pen.m, title, body, Weight::Regular, end - x) {
                    if pen.veil { pen.hide(x, row.y, h, w, body, false) } else { pen.out.push(Shape::Text { rect: Rect { x, w, ..row }, text, px: body, weight: Weight::Regular, ink: if done { Ink::Sub } else { Ink::Normal }, faded: false, strike: done }) }
                }
            }
        }
    }
    last
}
