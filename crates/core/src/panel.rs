//! Windows besides the calendar, drawn with the same shapes: the search and the settings.
//! `A` is what a click means.
use crate::{find, layout::*};
use std::ops::Range;

/// Colours of these windows. They are light or dark like the calendar, but never transparent.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shade {
    pub back: u32, pub side: u32, pub ink: u32, pub sub: u32, pub line: u32, pub edge: u32,
    /// Behind something that can be clicked, that is chosen, or that is switched off.
    pub chip: u32, pub tint: u32, pub off: u32,
    pub accent: u32, pub on_accent: u32, pub red: u32, pub on_red: u32,
}
pub const DARK: Shade = Shade { back: 0x1d2430, side: 0x262d39, ink: 0xeef1f5, sub: 0xabb6c4, line: 0x2f3745, edge: 0x4a5567, chip: 0x2d3543, tint: 0x28494a, off: 0x6f7a8a, accent: 0x5fd0b4, on_accent: 0x06251f, red: 0xff8a7e, on_red: 0x2b0508 };
pub const LIGHT: Shade = Shade { back: 0xfbfaf7, side: 0xf0eee8, ink: 0x23272d, sub: 0x5f6873, line: 0xe5e2da, edge: 0xc6c1b6, chip: 0xefede6, tint: 0xd9ece5, off: 0x9a9ea3, accent: 0x17735c, on_accent: 0xffffff, red: 0xb3281a, on_red: 0xffffff };
pub fn shade(dark: bool) -> &'static Shade { if dark { &DARK } else { &LIGHT } }

/// Text sizes at 100%.
const BODY: f32 = 13.0;
const SMALL: f32 = 12.0;

#[derive(Clone, Debug)]
pub struct Panel<A> {
    pub shapes: Vec<Shape>,
    hits: Vec<(Rect, A)>,
    slides: Vec<Slide<A>>,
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
    pub fn slides(&self) -> &[Slide<A>] { &self.slides }
    /// The slider at a place, by its position.
    pub fn slide(&self, x: f32, y: f32) -> Option<usize> { self.slides.iter().position(|s| x >= s.room.x && x < s.room.right() && y >= s.room.y && y < s.room.bottom()) }
}
/// A value that is chosen by dragging.
#[derive(Clone, Debug)]
pub struct Slide<A> { /// Where it can be taken, and the line it moves on.
    pub room: Rect, pub track: Rect, pub range: Range3, does: fn(u32) -> A }
/// The lowest and highest value, and the step between two.
pub type Range3 = (u32, u32, u32);
impl<A> Slide<A> {
    /// What the mouse at `x` means, also beside the line.
    pub fn at(&self, x: f32) -> A {
        let (min, max, step) = self.range;
        let part = ((x - self.track.x) / self.track.w).clamp(0.0, 1.0);
        (self.does)((min + (part * (max - min) as f32 / step as f32).round() as u32 * step).min(max))
    }
}

struct Pen<'a, A> { m: &'a dyn Measure, s: f32, c: &'static Shade, out: Vec<Shape>, hits: Vec<(Rect, A)>, slides: Vec<Slide<A>> }
impl<A: Clone> Pen<'_, A> {
    fn px(&self, v: f32) -> f32 { (v * self.s).round() }
    fn fill(&mut self, rect: Rect, color: u32, radius: f32) { self.out.push(Shape::Fill { rect, ink: Ink::Rgb(color), radius: radius * self.s, faded: false }) }
    fn frame(&mut self, rect: Rect, color: u32, line: f32) { self.out.push(Shape::Outline { rect, ink: Ink::Rgb(color), line: (line * self.s).round().max(1.0), radius: 4.0 * self.s }) }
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
        let c = self.c;
        let (back, line, ink, weight) = match look {
            _ if does.is_none() => (c.back, Some(c.line), c.off, Weight::Regular),
            Look::Chosen => (c.tint, Some(c.accent), c.ink, Weight::SemiBold),
            Look::Other => (c.chip, None, c.ink, Weight::Regular),
            Look::Warning => (c.red, None, c.on_red, Weight::SemiBold),
        };
        self.fill(rect, back, 4.0);
        if let Some(line) = line { self.frame(rect, line, 1.0) }
        let w = self.wide(name, SMALL, weight);
        self.text(rect.x + ((rect.w - w) / 2.0).max(0.0), rect.y, rect.h, name, SMALL, weight, ink, rect.w);
        if let Some(a) = does { self.hits.push((rect, a)) }
    }
    /// Without an action it cannot be used now.
    fn switch(&mut self, right: f32, y: f32, h: f32, on: bool, does: Option<A>) {
        let c = self.c;
        let (back, knob) = match (&does, on) { (None, _) => (c.line, c.off), (_, true) => (c.accent, c.on_accent), _ => (c.off, c.back) };
        let (w, tall) = (self.px(32.0), self.px(18.0));
        let rect = Rect { x: right - w, y: y + ((h - tall) / 2.0).round(), w, h: tall };
        self.fill(rect, back, 9.0);
        let k = self.px(12.0);
        let gap = (tall - k) / 2.0;
        self.fill(Rect { x: if on { rect.right() - gap - k } else { rect.x + gap }, y: rect.y + gap, w: k, h: k }, knob, 6.0);
        if let Some(does) = does { self.hits.push((Rect { x: rect.x - self.px(4.0), y, w: w + self.px(8.0), h }, does)) }
    }
    fn close(&mut self, w: f32, head: f32, does: A) {
        let wide = self.px(38.0);
        let rect = Rect { x: w - wide, y: 0.0, w: wide, h: head };
        self.out.push(Shape::Icon { rect, icon: Icon::Close, ink: Ink::Rgb(self.c.sub) });
        self.hits.push((rect, does));
    }
    /// Bar that shows how far the content between `top` and `bottom` is scrolled.
    fn bar(&mut self, right: f32, top: f32, bottom: f32, most: f32, at: f32) {
        if most <= 0.0 { return }
        let room = bottom - top;
        let h = (room * room / (room + most)).max(self.px(24.0)).round();
        let w = self.px(4.0);
        self.fill(Rect { x: right - w - self.px(3.0), y: top + ((room - h) * at / most).round(), w, h }, self.c.edge, 2.0);
    }
}
#[derive(Clone, Copy, PartialEq)]
pub enum Look { Chosen, Other, Warning }

/// What stands to the right of a name in the settings.
#[derive(Clone, Debug)]
pub enum Value<A> {
    /// Without an action it has no effect now.
    Switch(bool, Option<A>),
    /// Name, whether it is chosen, and what it does.
    Choice(Vec<(String, bool, A)>),
    /// Buttons. Without an action a button cannot be used.
    Buttons(Vec<(String, Option<A>)>),
    /// The first asks for a confirmation that is given with the second.
    Confirm { no: (String, A), yes: (String, A) },
    Text(String),
    /// Colours, and a button that leaves the choice to the program.
    Colors(Vec<(u32, bool, A)>, Option<(String, bool, A)>),
    /// A value with its name, and the same button.
    Slider { range: Range3, now: u32, text: String, does: fn(u32) -> A, auto: Option<(String, bool, A)> },
    /// Pictures with their names, on this colour.
    Pictures(Vec<(String, bool, A)>, u32),
    /// The text control, as wide as the name leaves room.
    Field,
    /// Small buttons over the whole width, in as many lines as needed.
    Days(Vec<(String, bool, A)>),
}
#[derive(Clone, Debug)]
pub struct Row<A> { pub name: String, pub value: Value<A> }
#[derive(Clone, Debug)]
pub struct Group<A> { pub name: String, pub rows: Vec<Row<A>> }

pub const SETTINGS: (f32, f32) = (732.0, 560.0);
/// Height of the part that moves the window.
pub const TOP: f32 = 42.0;
/// Size of a picture with the desktop around it, and how much of the desktop is visible.
pub const PICTURE: (f32, f32, f32) = (172.0, 106.0, 7.0);

/// The settings: pages on the left, the groups of the chosen one on the right. `at` = pixels scrolled.
#[allow(clippy::too_many_arguments)]
pub fn settings<A: Clone>(h: f32, s: f32, m: &dyn Measure, c: &'static Shade, pages: &[(&str, Icon)], page: usize, go: impl Fn(usize) -> A, close: A, groups: &[Group<A>], at: f32) -> Panel<A> {
    let mut p = Pen { m, s, c, out: Vec::new(), hits: Vec::new(), slides: Vec::new() };
    let w = p.px(SETTINGS.0);
    let (top, side) = (p.px(TOP), p.px(150.0));
    p.fill(Rect { x: 0.0, y: 0.0, w, h }, c.back, 0.0);
    let (left, right) = (side + p.px(20.0), w - p.px(20.0));
    let (tall, pad) = (p.px(33.0), p.px(10.0));
    let mut field = None;
    // Measured first, then drawn as far as it is visible
    let mut most = 0.0;
    for draw in [false, true] {
        let mut y = top + if draw { -at.clamp(0.0, most) } else { 0.0 };
        for (n, g) in groups.iter().enumerate() {
            if n > 0 { y += p.px(12.0) }
            let title = if g.name.is_empty() { 0.0 } else { p.px(26.0) };
            let seen = |y: f32, tall: f32| draw && y + tall > top && y < h;
            if seen(y, title) { p.text(left, y, title, &g.name, SMALL, Weight::Bold, c.sub, right - left); }
            y += title;
            for r in &g.rows {
                let lines = if let Value::Days(all) = &r.value { flow(&p, all.iter().map(|d| &*d.0), right - left) } else { Vec::new() };
                let step = p.px(28.0);
                let (pw, ph, name_h) = (p.px(PICTURE.0), p.px(PICTURE.1), p.px(25.0));
                let tall = match &r.value {
                    Value::Days(_) => lines.last().map_or(tall, |l| (l.1 + 1.0) * step + p.px(8.0)),
                    Value::Pictures(all, _) => (ph + name_h + p.px(4.0)) * all.len().div_ceil(3) as f32,
                    _ => tall,
                };
                if seen(y, tall) {
                    let mut x = right;
                    // The button that leaves the choice to the program
                    let auto = |p: &mut Pen<A>, x: f32, auto: &Option<(String, bool, A)>| match auto {
                        Some((name, on, does)) => p.button(x, y, tall, name, if *on { Look::Chosen } else { Look::Other }, Some(does.clone())) - p.px(8.0),
                        None => x,
                    };
                    match &r.value {
                        Value::Switch(on, does) => { p.switch(right, y, tall, *on, does.clone()); x -= p.px(40.0) }
                        Value::Choice(all) => for (i, (name, on, does)) in all.iter().enumerate().rev() { x = p.button(x, y, tall, name, if *on { Look::Chosen } else { Look::Other }, Some(does.clone())) - if i > 0 { p.px(6.0) } else { 0.0 } },
                        Value::Buttons(all) => for (i, (name, does)) in all.iter().enumerate().rev() { x = p.button(x, y, tall, name, Look::Other, does.clone()) - if i > 0 { p.px(6.0) } else { 0.0 } },
                        Value::Confirm { no, yes } => {
                            x = p.button(x, y, tall, &no.0, Look::Other, Some(no.1.clone())) - p.px(6.0);
                            x = p.button(x, y, tall, &yes.0, Look::Warning, Some(yes.1.clone()));
                        }
                        Value::Text(t) => { let tw = p.wide(t, BODY, Weight::Regular).min((right - left) * 0.7); x -= tw; p.text(x, y, tall, t, BODY, Weight::Regular, c.sub, tw + 0.5); }
                        Value::Colors(all, by_itself) => {
                            x = auto(&mut p, x, by_itself);
                            let (k, step) = (p.px(16.0), p.px(24.0));
                            x -= step * all.len() as f32;
                            for (i, (color, on, does)) in all.iter().enumerate() {
                                let cell = Rect { x: x + step * i as f32, y, w: step, h: tall };
                                let dot = Rect { x: cell.x + (step - k) / 2.0, y: y + ((tall - k) / 2.0).round(), w: k, h: k };
                                let around = p.px(3.0);
                                if *on { p.frame(Rect { x: dot.x - around, y: dot.y - around, w: k + around * 2.0, h: k + around * 2.0 }, c.ink, 1.3) }
                                p.fill(dot, *color, 3.0);
                                p.hits.push((cell, does.clone()));
                            }
                        }
                        Value::Slider { range, now, text, does, auto: by_itself } => {
                            // As wide as the longest value, so that the line stays where it is
                            let tw = p.wide(text, BODY, Weight::Regular);
                            p.text(right - tw, y, tall, text, BODY, Weight::Regular, c.ink, tw + 0.5);
                            let (line, k) = (p.px(4.0), p.px(12.0));
                            let track = Rect { x: right - p.px(46.0) - p.px(150.0), y: y + ((tall - line) / 2.0).round(), w: p.px(150.0), h: line };
                            let part = (now.clamp(&range.0, &range.1) - range.0) as f32 / (range.1 - range.0).max(1) as f32;
                            p.fill(track, c.edge, 2.0);
                            let to = (track.w * part).round();
                            if to > 0.0 { p.fill(Rect { w: to, ..track }, c.accent, 2.0) }
                            p.fill(Rect { x: track.x + to - k / 2.0, y: track.y + (line - k) / 2.0, w: k, h: k }, if c == &DARK { 0xffffff } else { c.accent }, 6.0);
                            let beside = p.px(9.0);
                            p.slides.push(Slide { room: Rect { x: track.x - beside, y, w: track.w + beside * 2.0, h: tall }, track, range: *range, does: *does });
                            let before = track.x - p.px(16.0);
                            x = auto(&mut p, before, by_itself);
                        }
                        Value::Pictures(all, back) => {
                            let gap = (right - left - pw * 3.0) / 2.0;
                            let inner = p.px(PICTURE.2);
                            for (i, (name, on, does)) in all.iter().enumerate() {
                                let rect = Rect { x: (left + (pw + gap) * (i % 3) as f32).round(), y: y + (ph + name_h + p.px(4.0)) * (i / 3) as f32, w: pw, h: ph };
                                p.fill(rect, *back, 6.0);
                                p.out.push(Shape::Picture { rect: Rect { x: rect.x + inner, y: rect.y + inner, w: rect.w - inner * 2.0, h: rect.h - inner * 2.0 }, n: i });
                                if *on { p.out.push(Shape::Outline { rect, ink: Ink::Rgb(c.accent), line: p.px(2.0), radius: 6.0 * s }) }
                                let weight = if *on { Weight::SemiBold } else { Weight::Regular };
                                let nw = p.wide(name, SMALL, weight);
                                p.text(rect.x + ((pw - nw) / 2.0).round(), rect.bottom(), name_h, name, SMALL, weight, c.ink, nw + 0.5);
                                p.hits.push((Rect { h: ph + name_h, ..rect }, does.clone()));
                            }
                        }
                        Value::Field => {
                            let from = left + p.px(92.0);
                            let box_ = Rect { x: from, y: y + p.px(2.0), w: right - from, h: tall - p.px(4.0) };
                            x = from;
                            p.frame(box_, c.edge, 1.0);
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
                    if !r.name.is_empty() { p.text(left, y, tall, &r.name, BODY, Weight::Regular, c.ink, x - left - p.px(8.0)); }
                }
                y += tall;
            }
        }
        if !draw { most = (y + pad - h).max(0.0).ceil() }
    }
    p.bar(w, top, h, most, at.clamp(0.0, most));
    // What was scrolled out goes behind the header
    p.hits.retain(|(r, _)| r.y + r.h / 2.0 > top);
    p.slides.retain(|s| s.room.y + s.room.h / 2.0 > top);
    p.fill(Rect { x: 0.0, y: 0.0, w, h: top }, c.back, 0.0);
    p.fill(Rect { x: 0.0, y: 0.0, w: side, h }, c.side, 0.0);
    p.text(p.px(17.0), 0.0, top, "설정", BODY, Weight::Bold, c.ink, side);
    p.close(w, top, close);
    for (i, (name, icon)) in pages.iter().enumerate() {
        let rect = Rect { x: p.px(8.0), y: top + p.px(1.0) + p.px(30.0) * i as f32, w: side - p.px(16.0), h: p.px(29.0) };
        let on = i == page;
        if on { p.fill(rect, c.tint, 4.0) }
        p.out.push(Shape::Icon { rect: Rect { x: rect.x + p.px(4.0), y: rect.y, w: p.px(27.0), h: rect.h }, icon: *icon, ink: Ink::Rgb(if on { c.accent } else { c.sub }) });
        p.text(rect.x + p.px(34.0), rect.y, rect.h, name, BODY, if on { Weight::SemiBold } else { Weight::Regular }, c.ink, rect.w - p.px(40.0));
        p.hits.push((rect, go(i)));
    }
    p.frame(Rect { x: 0.0, y: 0.0, w, h }, c.edge, 1.0);
    Panel { shapes: p.out, hits: p.hits, slides: p.slides, field, most }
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
pub fn search<A: Clone>(s: f32, m: &dyn Measure, c: &'static Shade, kinds: &[(&str, bool, A)], found: &[Found], open: impl Fn(usize) -> A, first: usize, chosen: usize, count: bool) -> (Panel<A>, f32) {
    let mut p = Pen { m, s, c, out: Vec::new(), hits: Vec::new(), slides: Vec::new() };
    let w = p.px(SEARCH);
    let top = p.px(82.0);
    let line = p.px(LINE_H);
    let shown = found.len().min(LINES);
    let h = top + line * shown as f32 + if shown > 0 { p.px(6.0) } else { 0.0 };
    p.fill(Rect { x: 0.0, y: 0.0, w, h }, c.back, 0.0);
    let box_ = Rect { x: p.px(10.0), y: p.px(10.0), w: w - p.px(20.0), h: p.px(31.0) };
    p.frame(box_, c.accent, 1.5);
    p.out.push(Shape::Icon { rect: Rect { x: box_.x + p.px(3.0), y: box_.y + p.px(2.0), w: p.px(27.0), h: p.px(27.0) }, icon: Icon::Search, ink: Ink::Rgb(c.sub) });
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
        p.text(w - p.px(13.0) - nw, cy, ch, &n, SMALL, Weight::Regular, c.sub, nw + 0.5);
    }
    let first = first.min(found.len() - shown);
    for (i, f) in found.iter().enumerate().skip(first).take(shown) {
        let rect = Rect { x: 1.0, y: top + line * (i - first) as f32, w: w - 2.0, h: line };
        if i == chosen { p.fill(rect, c.tint, 0.0) } else { p.fill(Rect { x: p.px(10.0), h: 1.0, w: w - p.px(20.0), ..rect }, c.line, 0.0) }
        let mut x = p.px(12.0);
        p.text(x, rect.y, line, &f.date, SMALL, Weight::Regular, c.sub, p.px(84.0));
        x += p.px(86.0);
        p.fill(Rect { x, y: rect.y + ((line - p.px(13.0)) / 2.0).round(), w: p.px(3.0), h: p.px(13.0) }, f.color, 1.0);
        x += p.px(9.0);
        let rw = p.wide(&f.right, SMALL, Weight::Regular);
        let end = w - p.px(14.0) - rw;
        p.text(end, rect.y, line, &f.right, SMALL, Weight::Regular, c.sub, rw + 0.5);
        let most = end - x - if rw > 0.0 { p.px(8.0) } else { 0.0 };
        // Measured in bold, so that it fits with every part of it in bold
        if let Some((title, _)) = fit(m, &f.title, BODY * s, Weight::Bold, most) {
            for (text, bold) in find::parts(&title, &f.at) {
                // As it is, with the spaces at its ends
                let weight = if bold { Weight::Bold } else { Weight::Regular };
                let wide = p.wide(&text, BODY, weight);
                p.out.push(Shape::Text { rect: Rect { x, w: wide, ..rect }, text, px: BODY * s, weight, ink: Ink::Rgb(if bold { c.accent } else { c.ink }), faded: false, strike: false });
                x += wide;
            }
        }
        p.hits.push((rect, open(i)));
    }
    let most = (found.len() - shown) as f32;
    p.bar(w, top, h - p.px(6.0), most * line, first as f32 * line);
    p.frame(Rect { x: 0.0, y: 0.0, w, h }, c.edge, 1.0);
    (Panel { shapes: p.out, hits: p.hits, slides: p.slides, field: Some(field), most }, h)
}
