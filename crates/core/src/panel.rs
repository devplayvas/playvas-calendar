//! Windows besides the calendar, drawn with the same shapes: the search and the settings.
//! `A` is what a click means.
use crate::{find, layout::*};
use std::ops::Range;

pub const INK: u32 = 0x1c2430;
pub const SUB: u32 = 0x64707f;
pub const ACCENT: u32 = 0x0b7a63;
pub const TINT: u32 = 0xe0f3ee;
pub const HEAD: u32 = 0xeef1f5;
pub const LINE: u32 = 0xe3e7ec;
pub const RED: u32 = 0xc0301f;
const WHITE: u32 = 0xffffff;
const EDGE: u32 = 0xc3cad3;
const OFF: u32 = 0xa4adb8;

/// Text sizes at 100%.
const BODY: f32 = 13.0;
const SMALL: f32 = 12.0;

#[derive(Clone, Debug)]
pub struct Panel<A> {
    pub shapes: Vec<Shape>,
    hits: Vec<(Rect, A)>,
    /// Where the text control goes, if it is visible.
    pub field: Option<Rect>,
    /// How far the content can be scrolled, in pixels.
    pub most: f32,
}
impl<A: Clone> Panel<A> {
    pub fn hit(&self, x: f32, y: f32) -> Option<A> {
        self.hits.iter().rev().find(|(r, _)| x >= r.x && x < r.right() && y >= r.y && y < r.bottom()).map(|h| h.1.clone())
    }
    pub fn hits(&self) -> &[(Rect, A)] { &self.hits }
}

struct Pen<'a, A> { m: &'a dyn Measure, s: f32, out: Vec<Shape>, hits: Vec<(Rect, A)> }
impl<A: Clone> Pen<'_, A> {
    fn px(&self, v: f32) -> f32 { (v * self.s).round() }
    fn fill(&mut self, rect: Rect, color: u32, radius: f32) { self.out.push(Shape::Fill { rect, ink: Ink::Rgb(color), radius: radius * self.s, faded: false }) }
    fn frame(&mut self, rect: Rect, color: u32, line: f32) { self.out.push(Shape::Outline { rect, ink: Ink::Rgb(color), line: (line * self.s).round().max(1.0), radius: Some(4.0 * self.s) }) }
    fn wide(&self, text: &str, size: f32, weight: Weight) -> f32 { self.m.width(text, size * self.s, weight) }
    /// Text from the left, shortened to `max`. Returns its width.
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, x: f32, y: f32, h: f32, text: &str, size: f32, weight: Weight, color: u32, max: f32) -> f32 {
        let px = size * self.s;
        if text.is_empty() { return 0.0 }
        let Some((text, w)) = fit(self.m, text, px, weight, max) else { return 0.0 };
        self.out.push(Shape::Text { rect: Rect { x, y, w, h }, text, px, weight, ink: Ink::Rgb(color), faded: false, strike: false });
        w
    }
    /// A button as wide as its text. `chosen` = `None` for one that does something, otherwise one of several.
    /// Ends at `right` and returns where it begins.
    #[allow(clippy::too_many_arguments)]
    fn button(&mut self, right: f32, y: f32, h: f32, name: &str, look: Look, does: Option<A>) -> f32 {
        let tall = self.px(23.0);
        let w = (self.wide(name, SMALL, Weight::Regular).max(self.wide(name, SMALL, Weight::SemiBold)) + self.px(9.0) * 2.0).ceil();
        let rect = Rect { x: right - w, y: y + ((h - tall) / 2.0).round(), w, h: tall };
        self.chip(rect, name, look, does);
        rect.x
    }
    fn chip(&mut self, rect: Rect, name: &str, look: Look, does: Option<A>) {
        let (back, line, ink, weight) = match look {
            _ if does.is_none() => (WHITE, LINE, OFF, Weight::Regular),
            Look::Chosen => (TINT, ACCENT, ACCENT, Weight::SemiBold),
            Look::Other => (WHITE, EDGE, INK, Weight::Regular),
            Look::Warning => (RED, RED, WHITE, Weight::SemiBold),
        };
        self.fill(rect, back, 4.0);
        self.frame(rect, line, 1.0);
        let w = self.wide(name, SMALL, weight);
        self.text(rect.x + ((rect.w - w) / 2.0).max(0.0), rect.y, rect.h, name, SMALL, weight, ink, rect.w);
        if let Some(a) = does { self.hits.push((rect, a)) }
    }
    fn switch(&mut self, right: f32, y: f32, h: f32, on: bool, does: A) {
        let (w, tall) = (self.px(32.0), self.px(18.0));
        let rect = Rect { x: right - w, y: y + ((h - tall) / 2.0).round(), w, h: tall };
        self.fill(rect, if on { ACCENT } else { OFF }, 9.0);
        let k = self.px(12.0);
        let gap = (tall - k) / 2.0;
        self.fill(Rect { x: if on { rect.right() - gap - k } else { rect.x + gap }, y: rect.y + gap, w: k, h: k }, WHITE, 6.0);
        self.hits.push((Rect { x: rect.x - self.px(4.0), y, w: w + self.px(8.0), h }, does));
    }
    fn close(&mut self, w: f32, head: f32, does: A) {
        let wide = self.px(38.0);
        let rect = Rect { x: w - wide, y: 0.0, w: wide, h: head };
        self.out.push(Shape::Icon { rect, icon: Icon::Close, ink: Ink::Rgb(SUB) });
        self.hits.push((rect, does));
    }
    /// Bar that shows how far the content between `top` and `bottom` is scrolled.
    fn bar(&mut self, right: f32, top: f32, bottom: f32, most: f32, at: f32) {
        if most <= 0.0 { return }
        let room = bottom - top;
        let h = (room * room / (room + most)).max(self.px(24.0)).round();
        let w = self.px(4.0);
        self.fill(Rect { x: right - w - self.px(3.0), y: top + ((room - h) * at / most).round(), w, h }, EDGE, 2.0);
    }
}
#[derive(Clone, Copy, PartialEq)]
pub enum Look { Chosen, Other, Warning }

/// What stands to the right of a name in the settings.
#[derive(Clone, Debug)]
pub enum Value<A> {
    Switch(bool, A),
    /// Name, whether it is chosen, and what it does.
    Choice(Vec<(String, bool, A)>),
    /// Buttons. Without an action a button cannot be used.
    Buttons(Vec<(String, Option<A>)>),
    /// The first asks for a confirmation that is given with the second.
    Confirm { no: (String, A), yes: (String, A) },
    Text(String),
    /// Colours of the palette.
    Colors(u8, [u32; 7], fn(u8, &A) -> A, A),
    /// The text control, as wide as the name leaves room.
    Field,
    /// Small buttons over the whole width, in as many lines as needed.
    Days(Vec<(String, bool, A)>),
}
#[derive(Clone, Debug)]
pub struct Row<A> { pub name: String, pub value: Value<A> }
#[derive(Clone, Debug)]
pub struct Group<A> { pub name: String, pub rows: Vec<Row<A>> }

pub const SETTINGS: (f32, f32) = (700.0, 500.0);
const TOP: f32 = 32.0;

/// The settings: pages on the left, the groups of the chosen one on the right. `at` = pixels scrolled.
#[allow(clippy::too_many_arguments)]
pub fn settings<A: Clone>(s: f32, m: &dyn Measure, pages: &[&str], page: usize, go: impl Fn(usize) -> A, close: A, groups: &[Group<A>], at: f32) -> Panel<A> {
    let mut p = Pen { m, s, out: Vec::new(), hits: Vec::new() };
    let (w, h) = (p.px(SETTINGS.0), p.px(SETTINGS.1));
    let (top, side) = (p.px(TOP), p.px(132.0));
    p.fill(Rect { x: 0.0, y: 0.0, w, h }, WHITE, 0.0);
    let (left, right) = (side + p.px(20.0), w - p.px(20.0));
    let (tall, pad) = (p.px(35.0), p.px(12.0));
    let mut field = None;
    // Measured first, then drawn as far as it is visible
    let mut most = 0.0;
    for draw in [false, true] {
        let mut y = top + pad - if draw { at.clamp(0.0, most) } else { 0.0 };
        for (n, g) in groups.iter().enumerate() {
            if n > 0 { y += p.px(12.0) }
            let title = p.px(24.0);
            let seen = |y: f32, tall: f32| draw && y + tall > top && y < h;
            if seen(y, title) { p.text(left, y, title, &g.name, SMALL, Weight::Bold, ACCENT, right - left); }
            y += title;
            for r in &g.rows {
                let lines = if let Value::Days(all) = &r.value { flow(&p, all.iter().map(|d| &*d.0), right - left) } else { Vec::new() };
                let step = p.px(28.0);
                let tall = match lines.last() { Some(l) => (l.1 + 1.0) * step + p.px(8.0), None => tall };
                if seen(y, tall) {
                    p.fill(Rect { x: left, y: y + tall - 1.0, w: right - left, h: 1.0 }, LINE, 0.0);
                    let mut x = right;
                    match &r.value {
                        Value::Switch(on, does) => { p.switch(right, y, tall, *on, does.clone()); x -= p.px(40.0) }
                        Value::Choice(all) => for (i, (name, on, does)) in all.iter().enumerate().rev() { x = p.button(x, y, tall, name, if *on { Look::Chosen } else { Look::Other }, Some(does.clone())) - if i > 0 { p.px(5.0) } else { 0.0 } },
                        Value::Buttons(all) => for (i, (name, does)) in all.iter().enumerate().rev() { x = p.button(x, y, tall, name, Look::Other, does.clone()) - if i > 0 { p.px(5.0) } else { 0.0 } },
                        Value::Confirm { no, yes } => {
                            x = p.button(x, y, tall, &no.0, Look::Other, Some(no.1.clone())) - p.px(5.0);
                            x = p.button(x, y, tall, &yes.0, Look::Warning, Some(yes.1.clone()));
                        }
                        Value::Text(t) => { let tw = p.wide(t, BODY, Weight::Regular).min((right - left) * 0.7); x -= tw; p.text(x, y, tall, t, BODY, Weight::Regular, SUB, tw + 0.5); }
                        Value::Colors(chosen, palette, make, base) => {
                            let (k, step) = (p.px(14.0), p.px(24.0));
                            x -= step * 7.0;
                            for i in 0..7u8 {
                                let cell = Rect { x: x + step * i as f32, y, w: step, h: tall };
                                let dot = Rect { x: cell.x + (step - k) / 2.0, y: y + ((tall - k) / 2.0).round(), w: k, h: k };
                                let around = p.px(3.0);
                                if i == *chosen { p.frame(Rect { x: dot.x - around, y: dot.y - around, w: k + around * 2.0, h: k + around * 2.0 }, INK, 1.3) }
                                p.fill(dot, palette[i as usize], 3.0);
                                p.hits.push((cell, make(i, base)));
                            }
                        }
                        Value::Field => {
                            let from = left + p.px(92.0);
                            let box_ = Rect { x: from, y: y + p.px(3.0), w: right - from, h: tall - p.px(7.0) };
                            x = from;
                            p.frame(box_, EDGE, 1.0);
                            let (dx, dy) = (p.px(9.0), p.px(4.0));
                            let inner = Rect { x: box_.x + dx, y: box_.y + dy, w: box_.w - dx * 2.0, h: box_.h - dy * 2.0 };
                            // The control cannot be cut at the edge
                            if inner.y >= top && inner.bottom() <= h { field = Some(inner) }
                        }
                        Value::Days(all) => for ((name, on, does), (x, line, wide)) in all.iter().zip(&lines) {
                            let rect = Rect { x: left + x, y: y + p.px(4.0) + line * step, w: *wide, h: p.px(23.0) };
                            p.chip(rect, name, if *on { Look::Chosen } else { Look::Other }, Some(does.clone()));
                        },
                    }
                    if !r.name.is_empty() { p.text(left, y, tall, &r.name, BODY, Weight::Regular, INK, x - left - p.px(8.0)); }
                }
                y += tall;
            }
        }
        if !draw { most = (y + pad - h).max(0.0).ceil() }
    }
    p.bar(w, top, h, most, at.clamp(0.0, most));
    // What was scrolled out goes behind the header
    p.hits.retain(|(r, _)| r.y + r.h / 2.0 > top);
    p.fill(Rect { x: 0.0, y: top, w: side, h: h - top }, 0xf4f6f8, 0.0);
    p.fill(Rect { x: 0.0, y: 0.0, w, h: top }, HEAD, 0.0);
    p.text(p.px(12.0), 0.0, top, "설정", BODY, Weight::Bold, INK, side);
    p.close(w, top, close);
    for (i, name) in pages.iter().enumerate() {
        let rect = Rect { x: p.px(6.0), y: top + p.px(8.0) + p.px(29.0) * i as f32, w: side - p.px(12.0), h: p.px(28.0) };
        let on = i == page;
        if on { p.fill(rect, ACCENT, 4.0) }
        p.text(rect.x + p.px(10.0), rect.y, rect.h, name, BODY, if on { Weight::SemiBold } else { Weight::Regular }, if on { WHITE } else { INK }, rect.w - p.px(20.0));
        p.hits.push((rect, go(i)));
    }
    p.frame(Rect { x: 0.0, y: 0.0, w, h }, EDGE, 1.0);
    Panel { shapes: p.out, hits: p.hits, field, most }
}
/// Place, line and width of chips that are set in lines.
fn flow<'a, A: Clone>(p: &Pen<A>, names: impl Iterator<Item = &'a str>, room: f32) -> Vec<(f32, f32, f32)> {
    let (mut x, mut line) = (0.0, 0.0);
    names.map(|n| {
        let w = (p.wide(n, SMALL, Weight::SemiBold) + p.px(9.0) * 2.0).ceil();
        if x > 0.0 && x + w > room { x = 0.0; line += 1.0 }
        let at = (x, line, w);
        x += w + p.px(5.0);
        at
    }).collect()
}

/// A line of the search.
#[derive(Clone, Debug)]
pub struct Found { pub date: String, pub title: String, pub at: Vec<Range<usize>>, pub right: String, pub color: u32 }
pub const SEARCH: f32 = 392.0;
/// Lines that are visible at once.
pub const LINES: usize = 12;
const LINE_H: f32 = 28.0;

/// The search. Its height follows from the number of lines. `first` = the uppermost line, `chosen` = the one that Enter opens.
#[allow(clippy::too_many_arguments)]
pub fn search<A: Clone>(s: f32, m: &dyn Measure, kinds: &[(&str, bool, A)], found: &[Found], open: impl Fn(usize) -> A, first: usize, chosen: usize, count: bool) -> (Panel<A>, f32) {
    let mut p = Pen { m, s, out: Vec::new(), hits: Vec::new() };
    let w = p.px(SEARCH);
    let top = p.px(82.0);
    let line = p.px(LINE_H);
    let shown = found.len().min(LINES);
    let h = top + line * shown as f32 + if shown > 0 { p.px(6.0) } else { 0.0 };
    p.fill(Rect { x: 0.0, y: 0.0, w, h }, WHITE, 0.0);
    let box_ = Rect { x: p.px(10.0), y: p.px(10.0), w: w - p.px(20.0), h: p.px(31.0) };
    p.frame(box_, ACCENT, 1.5);
    p.out.push(Shape::Icon { rect: Rect { x: box_.x + p.px(3.0), y: box_.y + p.px(2.0), w: p.px(27.0), h: p.px(27.0) }, icon: Icon::Search, ink: Ink::Rgb(SUB) });
    let field = Rect { x: box_.x + p.px(33.0), y: box_.y + p.px(6.0), w: box_.w - p.px(41.0), h: p.px(19.0) };
    let mut x = p.px(11.0);
    let (cy, ch) = (p.px(49.0), p.px(23.0));
    for (name, on, does) in kinds {
        let wide = (p.wide(name, SMALL, Weight::SemiBold) + p.px(9.0) * 2.0).ceil();
        p.chip(Rect { x, y: cy, w: wide, h: ch }, name, if *on { Look::Chosen } else { Look::Other }, Some(does.clone()));
        x += wide + p.px(5.0);
    }
    if count {
        let n = found.len().to_string();
        let nw = p.wide(&n, SMALL, Weight::Regular);
        p.text(w - p.px(13.0) - nw, cy, ch, &n, SMALL, Weight::Regular, SUB, nw + 0.5);
    }
    let first = first.min(found.len() - shown);
    for (i, f) in found.iter().enumerate().skip(first).take(shown) {
        let rect = Rect { x: 1.0, y: top + line * (i - first) as f32, w: w - 2.0, h: line };
        if i == chosen { p.fill(rect, TINT, 0.0) } else { p.fill(Rect { x: p.px(10.0), h: 1.0, w: w - p.px(20.0), ..rect }, LINE, 0.0) }
        let mut x = p.px(12.0);
        p.text(x, rect.y, line, &f.date, SMALL, Weight::Regular, SUB, p.px(84.0));
        x += p.px(86.0);
        p.fill(Rect { x, y: rect.y + ((line - p.px(13.0)) / 2.0).round(), w: p.px(3.0), h: p.px(13.0) }, f.color, 1.0);
        x += p.px(9.0);
        let rw = p.wide(&f.right, SMALL, Weight::Regular);
        let end = w - p.px(14.0) - rw;
        p.text(end, rect.y, line, &f.right, SMALL, Weight::Regular, SUB, rw + 0.5);
        let most = end - x - if rw > 0.0 { p.px(8.0) } else { 0.0 };
        // Measured in bold, so that it fits with every part of it in bold
        if let Some((title, _)) = fit(m, &f.title, BODY * s, Weight::Bold, most) {
            for (text, bold) in find::parts(&title, &f.at) {
                // As it is, with the spaces at its ends
                let weight = if bold { Weight::Bold } else { Weight::Regular };
                let wide = p.wide(&text, BODY, weight);
                p.out.push(Shape::Text { rect: Rect { x, w: wide, ..rect }, text, px: BODY * s, weight, ink: Ink::Rgb(if bold { ACCENT } else { INK }), faded: false, strike: false });
                x += wide;
            }
        }
        p.hits.push((rect, open(i)));
    }
    let most = (found.len() - shown) as f32;
    p.bar(w, top, h - p.px(6.0), most * line, first as f32 * line);
    p.frame(Rect { x: 0.0, y: 0.0, w, h }, EDGE, 1.0);
    (Panel { shapes: p.out, hits: p.hits, field: Some(field), most }, h)
}
