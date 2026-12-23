//! Windows besides the calendar, drawn with the same shapes: the search, the settings, the quick entry and small ones next to the calendar.
//! `A` is what a click means.
use crate::{find, layout::*, more::Sign, theme::{PALETTE, THEMES, Theme}};
use std::ops::Range;

/// Colours of these windows. They are light or dark like the calendar, but never transparent.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shade {
    pub back: u32, pub side: u32, pub ink: u32, pub sub: u32, pub line: u32, pub edge: u32,
    /// Behind something that can be clicked, that is chosen, or that is switched off.
    pub chip: u32, pub tint: u32, pub off: u32,
    pub accent: u32, pub on_accent: u32, pub red: u32, pub on_red: u32, /// Two entries close to each other.
    pub near: u32,
}
pub const DARK: Shade = Shade { back: 0x1d2430, side: 0x262d39, ink: 0xeef1f5, sub: 0xabb6c4, line: 0x2f3745, edge: 0x4a5567, chip: 0x2d3543, tint: 0x28494a, off: 0x6f7a8a, accent: 0x5fd0b4, on_accent: 0x06251f, red: 0xff8a7e, on_red: 0x2b0508, near: 0xf0b35f };
pub const LIGHT: Shade = Shade { back: 0xfbfaf7, side: 0xf0eee8, ink: 0x23272d, sub: 0x5f6873, line: 0xe5e2da, edge: 0xc6c1b6, chip: 0xefede6, tint: 0xd9ece5, off: 0x9a9ea3, accent: 0x17735c, on_accent: 0xffffff, red: 0xb3281a, on_red: 0xffffff, near: 0x94590f };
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
    /// A text with a button after it.
    Noted(String, (String, A)),
    /// The first asks for a confirmation that is given with the second.
    Confirm { no: (String, A), yes: (String, A) },
    Text(String),
    /// Colours, and a button that leaves the choice to the program.
    Colors(Vec<(u32, bool, A)>, Option<(String, bool, A)>),
    /// A value with its name, and the same button.
    Slider { range: Range3, now: u32, text: String, does: fn(u32) -> A, auto: Option<(String, bool, A)> },
    /// Pictures with their names, on this colour.
    Pictures(Vec<(String, bool, A)>, u32),
    /// Keys that are pressed together. `waits` = the next ones that are pressed are taken, and `off` leaves it without any.
    Key { name: String, taken: bool, waits: bool, does: A, off: A },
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
                        Value::Noted(text, (name, does)) => {
                            x = p.button(x, y, tall, name, Look::Other, Some(does.clone())) - p.px(10.0);
                            let tw = p.wide(text, SMALL, Weight::Regular);
                            x -= tw;
                            p.text(x, y, tall, text, SMALL, Weight::Regular, c.sub, tw + 0.5);
                        }
                        Value::Confirm { no, yes } => {
                            x = p.button(x, y, tall, &no.0, Look::Other, Some(no.1.clone())) - p.px(6.0);
                            x = p.button(x, y, tall, &yes.0, Look::Warning, Some(yes.1.clone()));
                        }
                        Value::Key { name, taken, waits, does, off } => {
                            x = p.button(x, y, tall, if *waits { "키 입력" } else { name }, if *waits { Look::Chosen } else { Look::Other }, Some(does.clone())) - p.px(8.0);
                            if *waits { x = p.button(x, y, tall, "끔", Look::Other, Some(off.clone())) - p.px(8.0) }
                            else if *taken { let tw = p.wide("사용 중", SMALL, Weight::Regular); x -= tw; p.text(x, y, tall, "사용 중", SMALL, Weight::Regular, c.red, tw + 0.5); }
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
    // What was scrolled out goes behind the header, or below the window
    p.hits.retain(|(r, _)| r.y + r.h / 2.0 > top && r.y < h);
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
pub fn search<A: Clone>(s: f32, m: &dyn Measure, c: &'static Shade, kinds: &[(&str, bool, A)], found: &[Found], open: impl Fn(usize) -> A, first: usize, chosen: usize, count: bool, veil: bool) -> (Panel<A>, f32) {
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
        if let Some((title, wide)) = fit(m, &f.title, BODY * s, Weight::Bold, most) {
            if veil { p.veil(x, rect.y, line, wide); p.hits.push((rect, open(i))); continue }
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

/// An entry in a small list.
#[derive(Clone, Debug)]
pub struct Entry { /// `10:00`, or the last day of one that goes on.
    pub when: String, pub title: String, pub color: u32, /// `Some` for a to-do.
    pub done: Option<bool>, /// At the right end.
    pub note: String }
impl<A: Clone> Pen<'_, A> {
    /// A bar in place of a title.
    fn veil(&mut self, x: f32, y: f32, h: f32, w: f32) { let k = self.px(8.0); self.out.push(Shape::Veil { rect: Rect { x: x.round(), y: y + ((h - k) / 2.0).round(), w: w.floor().max(1.0), h: k }, faded: false }) }
    fn entry(&mut self, e: &Entry, veil: bool, x: f32, y: f32, h: f32, right: f32) {
        let (c, mut x) = (self.c, x);
        match e.done {
            Some(done) => { let k = self.px(13.0); self.out.push(Shape::Check { rect: Rect { x, y: y + ((h - k) / 2.0).round(), w: k, h: k }, done, faded: false, on_bar: false }); x += k + self.px(7.0) }
            None => { let k = self.px(13.0); self.fill(Rect { x, y: y + ((h - k) / 2.0).round(), w: self.px(3.0), h: k }, e.color, 1.0); x += self.px(10.0) }
        }
        let mut right = right;
        if !e.note.is_empty() { let w = self.wide(&e.note, SMALL, Weight::SemiBold); right -= w; self.text(right, y, h, &e.note, SMALL, Weight::SemiBold, c.near, w + 0.5); right -= self.px(10.0) }
        let w = self.text(x, y, h, &e.when, SMALL, Weight::Regular, c.sub, right - x);
        if w > 0.0 { x += w + self.px(7.0) }
        let Some((text, w)) = fit(self.m, &e.title, BODY * self.s, Weight::Regular, right - x) else { return };
        if veil { return self.veil(x, y, h, w) }
        let done = e.done == Some(true);
        self.out.push(Shape::Text { rect: Rect { x, y, w, h }, text, px: BODY * self.s, weight: Weight::Regular, ink: Ink::Rgb(if done { c.sub } else { c.ink }), faded: false, strike: done });
    }
    /// Width that an entry needs to be read as a whole.
    fn needs(&self, e: &Entry) -> f32 {
        let when = if e.when.is_empty() { 0.0 } else { self.wide(&e.when, SMALL, Weight::Regular) + self.px(7.0) };
        self.px(20.0) + when + self.wide(&one_line(&e.title), BODY, Weight::Regular) + 1.0
    }
}

/// All of one day, next to it.
#[derive(Clone, Debug, Default)]
pub struct Day { pub number: String, /// `금` or `오늘`
    pub weekday: String, pub red: bool, pub holiday: String, /// Solar term and duty.
    pub words: String, pub lunar: String, pub entries: Vec<Entry> }
impl Shade {
    /// For shapes that take their colours from a theme.
    pub fn theme(&self) -> Theme { Theme { sheet: (self.back, 1.0), ink: self.ink, sub: self.sub, shadow: false, ..THEMES[0] } }
}
/// Entries that are shown there at most.
pub const PEEK: usize = 14;
/// Returns its size as well.
pub fn peek(s: f32, m: &dyn Measure, c: &'static Shade, d: &Day, veil: bool) -> (Vec<Shape>, (f32, f32)) {
    let mut p: Pen<()> = Pen { m, s, c, out: Vec::new(), hits: Vec::new(), slides: Vec::new() };
    let (pad, head, line) = (p.px(12.0), p.px(38.0), p.px(26.0));
    let shown = if d.entries.len() > PEEK { PEEK - 1 } else { d.entries.len() };
    // Everything in the first line, with the gaps between
    let words = [(&d.number, 16.0, Weight::Bold), (&d.weekday, SMALL, Weight::SemiBold), (&d.holiday, SMALL, Weight::SemiBold), (&d.words, SMALL, Weight::Regular), (&d.lunar, SMALL, Weight::Regular)];
    let first = words.iter().filter(|w| !w.0.is_empty()).map(|(t, px, k)| p.wide(t, *px, *k) + p.px(7.0)).sum::<f32>() + p.px(8.0);
    let widest = d.entries.iter().take(shown).map(|e| p.needs(e)).fold(first, f32::max);
    let w = (widest + pad * 2.0).clamp(p.px(170.0), p.px(360.0)).ceil();
    let rows = shown + usize::from(shown < d.entries.len());
    let h = head + line * rows as f32 + if rows > 0 { p.px(8.0) } else { 0.0 };
    p.fill(Rect { x: 0.0, y: 0.0, w, h }, c.back, 0.0);
    let ink = if d.red { c.red } else { c.ink };
    let mut right = w - pad;
    if !d.lunar.is_empty() { let k = p.wide(&d.lunar, SMALL, Weight::Regular); right -= k; p.text(right, 0.0, head, &d.lunar, SMALL, Weight::Regular, c.sub, k + 0.5); right -= p.px(8.0) }
    let mut x = pad;
    for ((text, px, weight), color) in words.into_iter().take(4).zip([ink, ink, c.red, c.sub]) {
        let k = p.text(x, 0.0, head, text, px, weight, color, right - x);
        if k > 0.0 { x += k + p.px(7.0) }
    }
    for (i, e) in d.entries.iter().take(shown).enumerate() { p.entry(e, veil, pad, head + line * i as f32, line, w - pad) }
    if rows > shown { p.text(pad, head + line * shown as f32, line, &format!("+{}", d.entries.len() - shown), SMALL, Weight::SemiBold, c.sub, w); }
    p.frame(Rect { x: 0.0, y: 0.0, w, h }, c.edge, 1.0);
    (p.out, (w, h))
}

/// What a click in the choice of a month means.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pick { /// Another year.
    Year(i32), Month(i32, u32) }
pub const MONTHS: (f32, f32) = (212.0, 162.0);
/// `shown` = the month in the calendar, `now` = the one of today.
pub fn months(s: f32, m: &dyn Measure, c: &'static Shade, year: i32, shown: (i32, u32), now: (i32, u32)) -> Panel<Pick> {
    let mut p = Pen { m, s, c, out: Vec::new(), hits: Vec::new(), slides: Vec::new() };
    let (w, h, head, pad) = (p.px(MONTHS.0), p.px(MONTHS.1), p.px(40.0), p.px(10.0));
    p.fill(Rect { x: 0.0, y: 0.0, w, h }, c.back, 0.0);
    let name = year.to_string();
    let nw = p.wide(&name, 15.0, Weight::Bold);
    p.text(((w - nw) / 2.0).round(), 0.0, head, &name, 15.0, Weight::Bold, c.ink, nw + 0.5);
    for (icon, x, to) in [(Icon::Prev, pad, year - 1), (Icon::Next, w - pad - p.px(30.0), year + 1)] {
        if !(1900..=2100).contains(&to) { continue }
        let rect = Rect { x, y: p.px(5.0), w: p.px(30.0), h: p.px(30.0) };
        p.out.push(Shape::Icon { rect, icon, ink: Ink::Rgb(c.sub) });
        p.hits.push((rect, Pick::Year(to)));
    }
    let gap = p.px(5.0);
    let (cw, ch) = (((w - pad * 2.0 - gap * 3.0) / 4.0).floor(), p.px(32.0));
    for i in 0..12u32 {
        let rect = Rect { x: pad + (cw + gap) * (i % 4) as f32, y: head + (ch + gap) * (i / 4) as f32, w: cw, h: ch };
        let this = (year, i + 1);
        p.chip(rect, &format!("{}월", i + 1), if this == shown { Look::Chosen } else { Look::Other }, Some(Pick::Month(year, i + 1)));
        if this == now && this != shown { p.frame(rect, c.edge, 1.0) }
    }
    p.frame(Rect { x: 0.0, y: 0.0, w, h }, c.edge, 1.0);
    Panel { shapes: p.out, hits: p.hits, slides: p.slides, field: None, most: 0.0 }
}

/// Width of the quick entry, and the height of its line.
pub const QUICK: (f32, f32) = (640.0, 50.0);
/// Entries of the day that are shown at most.
pub const QUICK_LINES: usize = 5;
/// The quick entry: one line, what was read in it, and the entries of that day. Returns its height as well.
pub fn quick(s: f32, m: &dyn Measure, c: &'static Shade, read: &[(Icon, String)], colors: &[(u32, bool)], entries: &[Entry], more: usize, veil: bool) -> (Panel<usize>, f32) {
    let mut p = Pen { m, s, c, out: Vec::new(), hits: Vec::new(), slides: Vec::new() };
    let (w, top, chips, line) = (p.px(QUICK.0), p.px(QUICK.1), p.px(41.0), p.px(26.0));
    let h = top + chips + if entries.is_empty() { 0.0 } else { line * entries.len() as f32 + p.px(10.0) };
    p.fill(Rect { x: 0.0, y: 0.0, w, h }, c.back, 0.0);
    p.out.push(Shape::Icon { rect: Rect { x: p.px(8.0), y: p.px(10.0), w: p.px(30.0), h: p.px(30.0) }, icon: Icon::Add, ink: Ink::Rgb(c.sub) });
    let field = Rect { x: p.px(42.0), y: p.px(14.0), w: w - p.px(58.0), h: p.px(23.0) };
    p.fill(Rect { x: 0.0, y: top, w, h: p.px(1.0).max(1.0) }, c.line, 0.0);
    // Colours at the right end
    let (k, step, around) = (p.px(15.0), p.px(22.0), p.px(3.0));
    let from = w - p.px(12.0) - step * colors.len() as f32;
    for (i, (color, on)) in colors.iter().enumerate() {
        let cell = Rect { x: from + step * i as f32, y: top, w: step, h: chips };
        let dot = Rect { x: cell.x + ((step - k) / 2.0).round(), y: top + ((chips - k) / 2.0).round(), w: k, h: k };
        if *on { p.frame(Rect { x: dot.x - around, y: dot.y - around, w: k + around * 2.0, h: k + around * 2.0 }, c.ink, 1.3) }
        p.fill(dot, *color, 3.0);
        p.hits.push((cell, i));
    }
    let (mut x, tall) = (p.px(12.0), p.px(24.0));
    let room = from - p.px(8.0) - x + p.px(6.0);
    let over = |all: &[f32]| all.iter().map(|w| w + p.px(6.0)).sum::<f32>() > room;
    let wide = |end: f32| read.iter().map(|(_, text)| (p.wide(text, SMALL, Weight::SemiBold) + p.px(28.0 + end)).ceil()).collect::<Vec<f32>>();
    let mut widths = wide(9.0);
    if over(&widths) { widths = wide(5.0) }
    // Rules and reminders are cut first, if need be to their pictures, then the longest of all
    for (all, least) in [(false, p.px(28.0)), (true, p.px(64.0))] {
        while over(&widths) && let Some(w) = widths.iter_mut().zip(read).filter(|(_, r)| all || matches!(r.0, Icon::Repeat | Icon::Bell)).map(|(w, _)| w).max_by(|a, b| a.total_cmp(b)).filter(|w| **w > least) { *w -= 1.0 }
    }
    for ((icon, text), wide) in read.iter().zip(widths) {
        let rect = Rect { x, y: top + ((chips - tall) / 2.0).round(), w: wide, h: tall };
        p.fill(rect, c.tint, 4.0);
        p.frame(rect, c.accent, 1.0);
        p.out.push(Shape::Icon { rect: Rect { x: rect.x + p.px(3.0), w: tall, ..rect }, icon: *icon, ink: Ink::Rgb(c.accent) });
        p.text(rect.x + p.px(28.0), rect.y, tall, text, SMALL, Weight::SemiBold, c.ink, wide - p.px(28.0));
        x += wide + p.px(6.0);
    }
    if !entries.is_empty() { p.fill(Rect { x: 0.0, y: top + chips, w, h: p.px(1.0).max(1.0) }, c.line, 0.0) }
    for (i, e) in entries.iter().enumerate() {
        let y = top + chips + p.px(5.0) + line * i as f32;
        let mut right = w - p.px(16.0);
        if more > 0 && i + 1 == entries.len() { let n = format!("+{more}"); let nw = p.wide(&n, SMALL, Weight::SemiBold); right -= nw; p.text(right, y, line, &n, SMALL, Weight::SemiBold, c.sub, nw + 0.5); right -= p.px(10.0) }
        p.entry(e, veil, p.px(16.0), y, line, right);
    }
    p.frame(Rect { x: 0.0, y: 0.0, w, h }, c.edge, 1.0);
    (Panel { shapes: p.out, hits: p.hits, slides: p.slides, field: Some(field), most: 0.0 }, h)
}

/// Height of the line below the small calendar of the taskbar.
pub const LINE: f32 = 40.0;
/// That line, at `y`: the day an entry goes to, and the text control next to it.
pub fn line(s: f32, m: &dyn Measure, c: &'static Shade, w: f32, y: f32, day: &str) -> (Vec<Shape>, Rect) {
    let mut p: Pen<()> = Pen { m, s, c, out: Vec::new(), hits: Vec::new(), slides: Vec::new() };
    let h = p.px(LINE);
    p.fill(Rect { x: 0.0, y, w, h }, c.back, 0.0);
    p.fill(Rect { x: 0.0, y, w, h: p.px(1.0).max(1.0) }, c.line, 0.0);
    p.out.push(Shape::Icon { rect: Rect { x: p.px(4.0), y: y + p.px(6.0), w: p.px(28.0), h: p.px(28.0) }, icon: Icon::Add, ink: Ink::Rgb(c.sub) });
    let x = p.px(35.0);
    let used = p.text(x, y, h, day, SMALL, Weight::Regular, c.sub, w * 0.45);
    let from = (x + used + p.px(9.0)).round();
    let field = Rect { x: from, y: y + p.px(11.0), w: w - from - p.px(10.0), h: p.px(19.0) };
    (p.out, field)
}

pub const DETAIL: f32 = 330.0;
/// The text controls of the details, by their position.
pub const TITLE: usize = 0;
pub const DAY: usize = 1;
pub const FROM: usize = 2;
pub const LAST: usize = 3;
pub const UNTIL: usize = 4;
pub const PLACE: usize = 5;
pub const LINK: usize = 6;
pub const MEMO: usize = 7;
/// What the details show besides the text controls.
#[derive(Clone, Debug, Default)]
pub struct Details {
    /// `Some` for a to-do.
    pub done: Option<bool>,
    /// It has a last day of its own.
    pub several: bool,
    pub remind: Vec<String>,
    /// Empty when it does not repeat.
    pub repeat: String,
    /// The link leads to a web page.
    pub opens: bool,
    pub sign: Option<Sign>, pub color: usize,
    /// Which days a change is for: name, whether it is chosen, whether it can be.
    pub scopes: Vec<(String, bool, bool)>,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part { Remove, Done, Remind, Repeat, Open, Sign(Sign), Color(u8), Scope(usize) }

/// The details of an entry. Returns where the text controls go, and its height.
pub fn detail(s: f32, m: &dyn Measure, c: &'static Shade, d: &Details) -> (Panel<Part>, [Option<Rect>; 8], f32) {
    let mut p = Pen { m, s, c, out: Vec::new(), hits: Vec::new(), slides: Vec::new() };
    let w = p.px(DETAIL);
    let (head, line, memo, foot) = (p.px(42.0), p.px(30.0), p.px(100.0), p.px(38.0));
    let (left, right) = (p.px(40.0), w - p.px(14.0));
    let scopes = if d.scopes.is_empty() { 0.0 } else { p.px(32.0) };
    let rows = 5.0 + if d.several { 1.0 } else { 0.0 };
    let h = head + p.px(6.0) + line * rows + p.px(6.0) + p.px(10.0) + memo + p.px(10.0) + scopes + foot;
    p.fill(Rect { x: 0.0, y: 0.0, w, h }, c.back, 0.0);
    let mut fields = [None; 8];
    let rule = |p: &mut Pen<Part>, y: f32| { let k = p.px(1.0).max(1.0); p.fill(Rect { x: 0.0, y, w, h: k }, c.line, 0.0) };

    // The title
    let mut x = p.px(14.0);
    if let Some(done) = d.done {
        let k = p.px(15.0);
        let rect = Rect { x, y: ((head - k) / 2.0).round(), w: k, h: k };
        p.out.push(Shape::Check { rect, done, faded: false, on_bar: false });
        p.hits.push((Rect { x: 0.0, y: 0.0, w: x + k + p.px(4.0), h: head }, Part::Done));
        x += k + p.px(9.0);
    }
    let bin = Rect { x: w - p.px(38.0), y: p.px(5.0), w: p.px(32.0), h: p.px(32.0) };
    fields[TITLE] = Some(Rect { x, y: p.px(11.0), w: bin.x - p.px(4.0) - x, h: p.px(21.0) });
    p.out.push(Shape::Icon { rect: bin, icon: Icon::Trash, ink: Ink::Rgb(c.sub) });
    p.hits.push((bin, Part::Remove));
    rule(&mut p, head);

    let mut y = head + p.px(6.0);
    let (tall, inset) = (p.px(24.0), p.px(7.0));
    let icon = |p: &mut Pen<Part>, y: f32, icon| p.out.push(Shape::Icon { rect: Rect { x: p.px(8.0), y, w: p.px(28.0), h: line }, icon, ink: Ink::Rgb(c.sub) });
    // A box with a text control in it. Returns where it ends.
    let mut box_ = |p: &mut Pen<Part>, n: usize, x: f32, y: f32, w: f32, h: f32| {
        p.fill(Rect { x, y, w, h }, c.chip, 4.0);
        let up = p.px(if n == MEMO { 6.0 } else { 3.0 });
        fields[n] = Some(Rect { x: x + inset, y: y + up, w: w - inset * if n == MEMO { 1.4 } else { 2.0 }, h: h - up * if n == MEMO { 2.0 } else { 1.0 } - if n == MEMO { 0.0 } else { p.px(2.0) } });
        x + w
    };
    // As wide as the longest day, so that nothing moves
    let (day, time) = ((p.wide("2028년 12월 30일 토", BODY, Weight::Regular) + inset * 2.0 + p.px(6.0)).ceil(), (p.wide("00:00", BODY, Weight::Regular) + inset * 2.0 + p.px(6.0)).ceil());
    icon(&mut p, y, Icon::Clock);
    let down = ((line - tall) / 2.0).round();
    let mut x = box_(&mut p, DAY, left, y + down, day, tall) + p.px(6.0);
    x = box_(&mut p, FROM, x, y + down, time, tall) + p.px(5.0);
    if d.several { y += line; x = box_(&mut p, LAST, left, y + down, day, tall) + p.px(6.0) } else {
        let k = p.px(8.0);
        p.fill(Rect { x, y: y + (line / 2.0).round(), w: k, h: p.px(1.0).max(1.0) }, c.sub, 0.0);
        x += k + p.px(5.0);
    }
    box_(&mut p, UNTIL, x, y + down, time, tall);
    y += line;

    icon(&mut p, y, Icon::Bell);
    let mut x = left;
    for name in &d.remind {
        let wide = (p.wide(name, SMALL, Weight::Regular) + inset * 2.0).ceil();
        if x + wide > right - p.px(26.0) { break }
        p.chip(Rect { x, y: y + down, w: wide, h: tall }, name, Look::Other, Some(Part::Remind));
        x += wide + p.px(5.0);
    }
    let add = Rect { x, y: y + down, w: p.px(24.0), h: tall };
    p.out.push(Shape::Icon { rect: add, icon: Icon::Add, ink: Ink::Rgb(c.sub) });
    p.hits.push((add, Part::Remind));
    y += line;

    icon(&mut p, y, Icon::Repeat);
    let (name, ink) = if d.repeat.is_empty() { ("반복 없음", c.sub) } else { (&*d.repeat, c.ink) };
    let wide = p.text(left, y, line, name, BODY, Weight::Regular, ink, right - left);
    p.hits.push((Rect { x: left, y, w: wide + p.px(6.0), h: line }, Part::Repeat));
    y += line;

    let k = p.px(16.0);
    p.out.push(Shape::Sign { rect: Rect { x: p.px(14.0), y: y + ((line - k) / 2.0).round(), w: k, h: k }, sign: Sign::Place, ink: Ink::Rgb(c.sub), faded: false });
    box_(&mut p, PLACE, left, y + down, right - left, tall);
    y += line;
    icon(&mut p, y, Icon::Link);
    let mut end = right;
    if d.opens {
        let wide = (p.wide("열기", SMALL, Weight::SemiBold) + p.px(9.0) * 2.0).ceil();
        p.chip(Rect { x: right - wide, y: y + down, w: wide, h: tall }, "열기", Look::Chosen, Some(Part::Open));
        end -= wide + p.px(6.0);
    }
    box_(&mut p, LINK, left, y + down, end - left, tall);
    y += line + p.px(6.0);

    rule(&mut p, y);
    y += p.px(10.0);
    let up = y - p.px(2.0);
    icon(&mut p, up, Icon::Memo);
    box_(&mut p, MEMO, left, y, right - left, memo);
    y += memo + p.px(10.0);

    if !d.scopes.is_empty() {
        rule(&mut p, y);
        let mut x = p.px(14.0);
        for (i, (name, on, usable)) in d.scopes.iter().enumerate() {
            let wide = (p.wide(name, SMALL, Weight::SemiBold) + p.px(9.0) * 2.0).ceil();
            p.chip(Rect { x, y: y + p.px(5.0), w: wide, h: p.px(23.0) }, name, if *on { Look::Chosen } else { Look::Other }, usable.then_some(Part::Scope(i)));
            x += wide + p.px(6.0);
        }
        y += scopes;
    }
    rule(&mut p, y);
    let k = p.px(26.0);
    for (i, sign) in Sign::ALL.into_iter().enumerate() {
        let rect = Rect { x: p.px(12.0) + (k + p.px(2.0)) * i as f32, y: y + ((foot - k) / 2.0).round(), w: k, h: k };
        let on = d.sign == Some(sign);
        if on { p.fill(rect, c.tint, 4.0); p.frame(rect, c.accent, 1.0) }
        let (g, inner) = (p.px(15.0), ((k - p.px(15.0)) / 2.0).round());
        p.out.push(Shape::Sign { rect: Rect { x: rect.x + inner, y: rect.y + inner, w: g, h: g }, sign, ink: Ink::Rgb(if on { c.accent } else { c.sub }), faded: false });
        p.hits.push((rect, Part::Sign(sign)));
    }
    let (dot, step) = (p.px(15.0), p.px(20.0));
    for (i, color) in PALETTE.iter().enumerate() {
        let cell = Rect { x: right + p.px(3.0) - step * (PALETTE.len() - i) as f32, y, w: step, h: foot };
        let at = Rect { x: cell.x + ((step - dot) / 2.0).round(), y: y + ((foot - dot) / 2.0).round(), w: dot, h: dot };
        let around = p.px(2.0);
        if i == d.color { p.frame(Rect { x: at.x - around, y: at.y - around, w: dot + around * 2.0, h: dot + around * 2.0 }, c.ink, 1.3) }
        p.fill(at, *color, 3.0);
        p.hits.push((cell, Part::Color(i as u8)));
    }
    p.frame(Rect { x: 0.0, y: 0.0, w, h }, c.edge, 1.0);
    (Panel { shapes: p.out, hits: p.hits, slides: p.slides, field: None, most: 0.0 }, fields, h)
}
