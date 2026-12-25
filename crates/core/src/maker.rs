//! The window in which a theme is made. The calendar shows every change at once.
use crate::{layout::*, own::*, panel::{BODY, Look as Way, Panel, Pen, SMALL, Shade, segments}};

pub const WIDTH: f32 = 492.0;
const PAD: f32 = 16.0;
/// Where the values begin, after their names.
const LEFT: f32 = 92.0;
const LINE: f32 = 34.0;
const TOP: f32 = 46.0;

#[derive(Clone, PartialEq, Debug)]
pub enum Make {
    /// Takes the values of a beginning, or one value.
    Start(usize), Set(Own), Radius(u32), Opacity(u32),
    /// Asks for a colour: one of the two of the sheet, the text, the accent.
    MixSheet(usize), MixInk, MixAccent,
    /// Asks for a picture.
    Photo,
    Export, Save, /// Leaves the changes, and asks first when there are some.
    Cancel, Leave, Stay,
}
pub struct View { pub panel: Panel<Make>, /// Where the text control for the name goes.
    pub name: Rect, pub h: f32 }

/// What the window shows besides the theme.
#[derive(Clone, Copy, Debug)]
pub struct Around { /// It is not a new one.
    pub editing: bool, /// The beginning that it is still the same as.
    pub start: Option<usize>, /// Opacity in percent, as it is.
    pub dense: u32, /// It asks whether the changes are left.
    pub asks: bool }

type P<'a> = Pen<'a, Make>;
fn choice<T: Copy + PartialEq>(p: &mut P, y: f32, all: &[(T, &str, &str)], now: T, set: impl Fn(T) -> Own) -> f32 {
    let (x, back) = (p.px(LEFT), p.c.chip);
    let all: Vec<(&str, bool, Make)> = all.iter().map(|a| (a.2, a.0 == now, Make::Set(set(a.0)))).collect();
    segments(p, x, y, back, &all)
}
/// Squares in colours. Returns where they end.
fn colors(p: &mut P, x: f32, y: f32, all: &[(u32, bool, Make)]) -> f32 {
    let (tall, k, step, around) = (p.px(25.0), p.px(17.0), p.px(25.0), p.px(3.0));
    for (i, (color, on, does)) in all.iter().enumerate() {
        let cell = Rect { x: x + step * i as f32, y, w: step, h: tall };
        let dot = Rect { x: cell.x + around, y: y + ((tall - k) / 2.0).round(), w: k, h: k };
        if *on { let ink = p.c.ink; p.frame(Rect { x: dot.x - around, y: dot.y - around, w: k + around * 2.0, h: k + around * 2.0 }, ink, 1.3) }
        p.fill(dot, *color, 3.0);
        let edge = p.c.edge;
        p.frame(dot, edge, 1.0);
        p.hits.push((cell, does.clone()));
    }
    x + step * all.len() as f32
}
/// A button that begins at `x`. Returns where it ends.
fn key(p: &mut P, x: f32, y: f32, name: &str, look: Way, does: Make) -> f32 {
    let w = (p.wide(name, SMALL, Weight::SemiBold) + p.px(9.0) * 2.0).ceil();
    let r = Rect { x, y: y + p.px(1.0), w, h: p.px(23.0) };
    p.chip(r, name, look, Some(does));
    r.right()
}

pub fn compose(s: f32, m: &dyn Measure, c: &'static Shade, o: &Own, a: Around) -> View {
    let mut p: P = Pen::new(m, s, c);
    let (w, pad, left, line, top) = (p.px(WIDTH), p.px(PAD), p.px(LEFT), p.px(LINE), p.px(TOP));
    let rows = if a.editing { 9 } else { 10 };
    let foot = top + p.px(8.0) + line * rows as f32 + p.px(4.0);
    let h = foot + p.px(48.0);
    p.fill(Rect { x: 0.0, y: 0.0, w, h }, c.back, 0.0);
    // The name
    let title = if a.editing { "테마 편집" } else { "새 테마" };
    p.text(pad, 0.0, top, title, BODY, Weight::Bold, c.ink, left);
    let field = Rect { x: left, y: p.px(9.0), w: w - left - p.px(48.0), h: p.px(28.0) };
    p.frame(field, c.edge, 1.0);
    let name = Rect { x: field.x + p.px(9.0), y: field.y + p.px(6.0), w: field.w - p.px(18.0), h: field.h - p.px(10.0) };
    p.close(w, top, Make::Cancel);
    p.fill(Rect { x: 0.0, y: top, w, h: s.floor().max(1.0) }, c.line, 0.0);

    let mut y = top + p.px(8.0);
    let mut row = |p: &mut P, name: &str| { let at = y; p.text(pad, at, p.px(25.0), name, BODY, Weight::Regular, c.sub, left - pad); y += line; at };
    let set = |f: &dyn Fn(&mut Own)| { let mut n = o.clone(); f(&mut n); n };
    if !a.editing {
        let y = row(&mut p, "시작");
        let all: Vec<_> = STARTS.iter().enumerate().map(|(i, n)| (*n, a.start == Some(i), Make::Start(i))).collect();
        segments(&mut p, left, y, c.chip, &all);
    }
    let y = row(&mut p, "바탕");
    let all: Vec<_> = BASES.iter().map(|b| (b.2, b.0 == o.base, if b.0 == Base::Photo && o.photo.is_none() { Make::Photo } else { Make::Set(set(&|n| n.base = b.0)) })).collect();
    let x = segments(&mut p, left, y, c.chip, &all) + p.px(14.0);
    match o.base {
        Base::Photo => { key(&mut p, x, y, "사진 선택", Way::Other, Make::Photo); }
        b => { let all: Vec<_> = (0..if b == Base::Two { 2 } else { 1 }).map(|i| (o.colors[i], false, Make::MixSheet(i))).collect(); colors(&mut p, x, y, &all); }
    }
    let y = row(&mut p, "무늬");
    choice(&mut p, y, &PATTERNS, o.pattern, |v| set(&|n| n.pattern = v));
    let y = row(&mut p, "칸 모양");
    choice(&mut p, y, &CELLS, o.cells, |v| set(&|n| n.cells = v));
    let slider = |p: &mut P, y: f32, range, now: u32, text: String, does: fn(u32) -> Make| {
        let track = Rect { x: left + p.px(6.0), y, w: p.px(190.0), h: p.px(25.0) };
        p.slide(track, range, now, Some(does));
        let wide = p.px(40.0);
        p.text(track.right() + p.px(16.0), y, track.h, &text, BODY, Weight::Regular, c.ink, wide);
        track.right() + p.px(16.0) + wide + p.px(8.0)
    };
    let y = row(&mut p, "모서리");
    slider(&mut p, y, (0, ROUND, 1), o.radius, o.radius.to_string(), Make::Radius);
    let y = row(&mut p, "불투명도");
    let x = slider(&mut p, y, (o.least(), 100, 1), a.dense, format!("{}%", a.dense), Make::Opacity);
    key(&mut p, x, y, "자동", if o.opacity == 0 { Way::Chosen } else { Way::Other }, Make::Opacity(0));
    let y = row(&mut p, "글자색");
    let mut all: Vec<_> = INKS.iter().map(|i| (*i, o.ink == Some(*i), Make::Set(set(&|n| n.ink = Some(*i))))).collect();
    if let Some(i) = o.ink.filter(|i| !INKS.contains(i)) { all.push((i, true, Make::MixInk)) }
    let x = colors(&mut p, left, y, &all) + p.px(8.0);
    let x = key(&mut p, x, y, "직접", Way::Other, Make::MixInk) + p.px(6.0);
    key(&mut p, x, y, "자동", if o.ink.is_none() { Way::Chosen } else { Way::Other }, Make::Set(set(&|n| n.ink = None)));
    let y = row(&mut p, "강조색");
    let mut all: Vec<_> = ACCENTS.iter().map(|i| (*i, o.accent == *i, Make::Set(set(&|n| n.accent = *i)))).collect();
    if !ACCENTS.contains(&o.accent) { all.push((o.accent, true, Make::MixAccent)) }
    let x = colors(&mut p, left, y, &all) + p.px(8.0);
    key(&mut p, x, y, "직접", Way::Other, Make::MixAccent);
    let y = row(&mut p, "오늘 표시");
    choice(&mut p, y, &MARKED, o.today, |v| set(&|n| n.today = v));
    let y = row(&mut p, "장식");
    choice(&mut p, y, &DECORS, o.decor, |v| set(&|n| n.decor = v));

    p.fill(Rect { x: 0.0, y: foot, w, h: s.floor().max(1.0) }, c.line, 0.0);
    let (tall, right) = (h - foot, w - pad);
    if a.asks {
        let x = p.button(right, foot, tall, "버리기", Way::Warning, Some(Make::Leave));
        p.button(x - p.px(6.0), foot, tall, "계속 편집", Way::Other, Some(Make::Stay));
    } else {
        let x = p.button(right, foot, tall, "저장", Way::Main, Some(Make::Save));
        p.button(x - p.px(6.0), foot, tall, "취소", Way::Other, Some(Make::Cancel));
        let w = p.wide("내보내기", SMALL, Weight::SemiBold).ceil() + p.px(9.0) * 2.0;
        p.button(pad + w, foot, tall, "내보내기", Way::Other, Some(Make::Export));
    }
    p.frame(Rect { x: 0.0, y: 0.0, w, h }, c.edge, 1.0);
    View { panel: p.done(), name, h }
}
