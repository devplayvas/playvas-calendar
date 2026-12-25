//! The window of a day: its entries, and below them one that is written or changed. The lists that open below a button are drawn in the same window.
use crate::{date::Date, form::*, holiday, layout::*, more::{self, Sign}, panel::{self, BODY, Entry, Look, Panel, Pen, SMALL, Shade}, repeat::{Holidays, On, Repeat, WORKDAYS}, style::{self, COLORS, Decor, Every, PARTS, STICKERS, Size, Style, Worn}, theme::{TEXT, Theme, contrast}};

pub const WIDTH: f32 = 360.0;
/// Entries that are visible at once.
pub const ROWS: usize = 6;
/// The text controls, by their position.
pub const TITLE: usize = 0;
pub const PLACE: usize = 1;
pub const LINK: usize = 2;
pub const MEMO: usize = 3;
/// Those of the open list.
pub const FIRST: usize = 4;
pub const SECOND: usize = 5;

/// What the window shows besides the entry that is written.
pub struct Around<'a> { pub head: &'a panel::Day, /// The entry that is changed, and the uppermost visible one.
    pub chosen: Option<usize>, pub first: usize, /// One that is moved to another place, and that place.
    pub moved: Option<(usize, usize)>, pub week_start: u32, /// What is on the day, while that is chosen.
    pub dressing: Option<&'a Dressing> }
/// `writes` = there is a text control for a sticker.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Dressing { pub decor: Decor, pub every: Every, pub writes: bool }
pub struct View { pub panel: Panel<Do>, pub fields: [Option<Rect>; 6], pub h: f32, /// Where the entries are, and the open list.
    pub rows: Rect, pub list: Option<Rect>, /// Its height without the list.
    plain: f32 }

impl View {
    /// The frame around the text control that is written into.
    pub fn around(&self, n: usize, s: f32, c: &Shade) -> Option<Shape> {
        let (r, px) = (self.fields[n]?, |v: f32| (v * s).round());
        // As `box_` and the title leave it inside
        let (dx, dy, w, h) = match n { TITLE => (px(9.0), px(7.0), px(18.0), px(34.0) - px(21.0)), MEMO => (px(8.0), px(6.0), px(8.0) * 1.4, px(6.0) * 2.0), _ => (px(8.0), px(3.0), px(8.0) * 2.0, px(3.0) + px(2.0)) };
        Some(Shape::Outline { rect: Rect { x: r.x - dx, y: r.y - dy, w: r.w + w, h: r.h + h }, ink: Ink::Rgb(c.accent), line: px(1.5).max(1.0), radius: 4.0 * s })
    }
}

const PAD: f32 = 12.0;
/// Where the buttons begin, after their names.
const LEFT: f32 = 66.0;
const LINE: f32 = 30.0;
pub const ROW: f32 = 27.0;

type P<'a> = Pen<'a, Do>;
/// Names next to each other, one of which is chosen. Returns where they end.
fn segments(p: &mut P, x: f32, y: f32, back: u32, all: &[(&str, bool, Do)]) -> f32 {
    let (h, inset, gap) = (p.px(25.0), p.px(2.0), p.px(11.0));
    let wide: Vec<f32> = all.iter().map(|a| (p.wide(a.0, SMALL, Weight::SemiBold) + gap * 2.0).ceil()).collect();
    p.fill(Rect { x, y, w: wide.iter().sum::<f32>() + inset * 2.0, h }, back, 4.0);
    let mut at = x + inset;
    for ((name, on, does), w) in all.iter().zip(wide) {
        let r = Rect { x: at, y: y + inset, w, h: h - inset * 2.0 };
        if *on { p.fill(r, p.c.accent, 3.0) }
        centred(p, r, name, SMALL, if *on { Weight::SemiBold } else { Weight::Regular }, if *on { p.c.on_accent } else { p.c.ink });
        p.hits.push((r, *does));
        at += w;
    }
    at + inset
}
fn centred(p: &mut P, r: Rect, text: &str, size: f32, weight: Weight, ink: u32) {
    let w = p.wide(text, size, weight);
    p.text(r.x + ((r.w - w) / 2.0).max(0.0), r.y, r.h, text, size, weight, ink, r.w);
}
/// A button as wide as its text. Returns where it ends.
#[allow(clippy::too_many_arguments)]
fn key(p: &mut P, x: f32, y: f32, back: u32, icon: Option<Icon>, name: &str, open: bool, does: Option<Do>, end: f32) -> f32 {
    let (h, inset, sign) = (p.px(23.0), p.px(9.0), if icon.is_some() { p.px(20.0) } else { 0.0 });
    let w = (p.wide(name, SMALL, Weight::Regular) + inset * 2.0 + sign).ceil().min(end - x);
    let r = Rect { x, y, w, h };
    p.fill(r, back, 4.0);
    if open { let line = p.c.accent; p.frame(r, line, 1.3) }
    let ink = if does.is_some() { p.c.ink } else { p.c.sub };
    if let Some(icon) = icon { p.out.push(Shape::Icon { rect: Rect { x: x + p.px(4.0), y, w: h, h }, icon, ink: Ink::Rgb(ink) }) }
    p.text(x + inset + sign, y, h, name, SMALL, Weight::Regular, ink, w - inset * 2.0 - sign + 0.6);
    if let Some(d) = does { p.hits.push((r, d)) }
    r.right()
}
/// A box for a text control, and where the control goes in it.
fn box_(p: &mut P, r: Rect, back: u32, lines: bool) -> Rect {
    p.fill(r, back, 4.0);
    let (dx, dy) = (p.px(8.0), p.px(if lines { 6.0 } else { 3.0 }));
    Rect { x: r.x + dx, y: r.y + dy, w: r.w - dx * if lines { 1.4 } else { 2.0 }, h: r.h - dy * if lines { 2.0 } else { 1.0 } - if lines { 0.0 } else { p.px(2.0) } }
}
fn small(p: &mut P, x: f32, y: f32, text: &str) { let (h, sub) = (p.px(23.0), p.c.sub); p.text(x, y, h, text, SMALL, Weight::Regular, sub, p.px(200.0)); }

/// `most` = the height of the screen. Fewer entries are visible on a low one, and a list lies higher.
pub fn compose(s: f32, m: &dyn Measure, c: &'static Shade, f: &Form, a: &Around, most: f32) -> View {
    let mut rows = ROWS;
    loop {
        let v = draw(s, m, c, f, a, most, rows);
        if v.plain <= most || rows == 1 { return v }
        rows -= 1;
    }
}
fn draw(s: f32, m: &dyn Measure, c: &'static Shade, f: &Form, a: &Around, most: f32, rows: usize) -> View {
    let mut p: P = Pen::new(m, s, c);
    let (w, pad, left) = (p.px(WIDTH), p.px(PAD), p.px(LEFT));
    let right = w - pad;
    let head = p.px(42.0);
    let line = p.px(LINE);
    let row = p.px(ROW);
    let entries = &a.head.entries;
    let shown = entries.len().min(rows);
    let top = head + row * shown as f32 + if shown > 0 { p.px(7.0) } else { 0.0 };
    // Filled at the end, when the height is known
    p.fill(Rect { x: 0.0, y: 0.0, w, h: top }, c.back, 0.0);
    p.fill(Rect { x: 0.0, y: top, w, h: 0.0 }, c.side, 0.0);
    let mut fields = [None; 6];

    // The day
    let d = a.head;
    let ink = if d.red { c.red } else { c.ink };
    let mut x = pad;
    let end = w - p.px(70.0);
    for (text, px, weight, color) in [(&d.number, 18.0, Weight::Bold, ink), (&d.weekday, SMALL, Weight::SemiBold, ink), (&d.holiday, SMALL, Weight::SemiBold, c.red), (&d.words, SMALL, Weight::Regular, c.sub), (&d.lunar, SMALL, Weight::Regular, c.sub)] {
        let k = p.text(x, 0.0, head, text, px, weight, color, end - x);
        if k > 0.0 { x += k + p.px(7.0) }
    }
    p.close(w, head, Do::Close);
    let r = Rect { x: w - p.px(68.0), y: 0.0, w: p.px(30.0), h: head };
    p.out.push(Shape::Icon { rect: r, icon: Icon::Palette, ink: Ink::Rgb(if a.dressing.is_some() { c.accent } else { c.sub }) });
    p.hits.push((r, Do::Decor));

    // Its entries
    let first = a.first.min(entries.len() - shown);
    let rows = Rect { x: 0.0, y: head, w, h: row * shown as f32 };
    for (i, e) in entries.iter().enumerate().skip(first).take(shown) { self::row(&mut p, e, i, Rect { x: 0.0, y: head + row * (i - first) as f32, w, h: row }, a.chosen == Some(i) || a.moved.is_some_and(|m| m.0 == i)) }
    if let Some((from, to)) = a.moved && (first..=first + shown).contains(&to) && to != from && to != from + 1 {
        let y = head + row * (to - first) as f32;
        p.fill(Rect { x: p.px(6.0), y: y - p.px(1.0), w: w - p.px(12.0), h: p.px(2.0) }, c.accent, 1.0);
    }
    p.bar(w, head, head + rows.h, row * (entries.len() - shown) as f32, row * first as f32);

    if let Some(k) = a.dressing {
        let h = dress(&mut p, k, &d.number, top, w, &mut fields);
        if let Shape::Fill { rect, .. } = &mut p.out[1] { rect.h = h - top }
        p.frame(Rect { x: 0.0, y: 0.0, w, h }, c.edge, 1.0);
        return View { panel: p.done(), fields, h, rows, list: None, plain: h };
    }

    // What kind it is, and its title
    let now = f.shown();
    let mut y = top + p.px(10.0);
    let kind = if now.line.dday { Sort::Dday } else if now.line.done.is_some() { Sort::Todo } else { Sort::Event };
    segments(&mut p, pad, y, c.raise, &Sort::ALL.map(|(k, name)| (name, k == kind, Do::Kind(k))));
    if let Some(on) = f.reads() { p.button(right, y, p.px(25.0), "자동 인식", if on { Look::Chosen } else { Look::Other }, Some(Do::Read)); }
    y += p.px(33.0);
    let title = Rect { x: pad, y, w: right - pad, h: p.px(34.0) };
    p.fill(title, title_colors(f, c).1, 4.0);
    p.frame(title, c.edge, 1.0);
    fields[TITLE] = Some(Rect { x: title.x + p.px(9.0), y: y + p.px(7.0), w: title.w - p.px(18.0), h: p.px(21.0) });
    y = title.bottom() + p.px(7.0);

    // Name and value of everything else
    let open = |l: List| f.list == Some(l);
    let down = ((line - p.px(23.0)) / 2.0).round();
    let mut below = 0.0;
    let mut name = |p: &mut P, y: f32, text: &str, l: Option<List>| { small(p, pad, y + down, text); if l.is_some() && l == f.list { below = y + down + p.px(26.0) } };
    name(&mut p, y, "날짜", f.list.filter(|l| matches!(l, List::Date | List::Last)));
    let named = more::named(now.date, f.today);
    let x = key(&mut p, left, y + down, c.raise, Some(Icon::Date), &named, open(List::Date), Some(Do::List(List::Date)), right);
    match now.line.span {
        Some((a, b)) => {
            let near = (a.ymd().0, a.month()) == (b.ymd().0, b.month());
            let name = if near { format!("{}일 {}", b.day(), WEEKDAYS[b.weekday() as usize]) } else { more::named(b, a) };
            let k = p.px(6.0);
            let used = p.text(x + k, y + down, p.px(23.0), "–", SMALL, Weight::Regular, c.sub, k * 4.0);
            key(&mut p, x + k * 2.0 + used, y + down, c.raise, None, &name, open(List::Last), Some(Do::List(List::Last)), right);
        }
        None => { let x = x + p.px(6.0); key(&mut p, x, y + down, c.side, None, "+ 종료일", open(List::Last), Some(Do::List(List::Last)), right); }
    }
    y += line;
    for (text, l, icon, value, usable) in [("시간", List::Time, Icon::Clock, f.time_name(), true), ("반복", List::Repeat, Icon::Repeat, f.rule_name(), !f.fixed()), ("알림", List::Remind, Icon::Bell, f.remind_name(), true)] {
        name(&mut p, y, text, Some(l));
        key(&mut p, left, y + down, c.raise, Some(icon), &value, open(l), usable.then_some(Do::List(l)), right);
        y += line;
    }
    name(&mut p, y, "모양", Some(List::Look));
    let (style, several) = (now.more.style, now.line.span.is_some());
    let text = if style == Style::default() { "기본" } else if several { "채움" } else { style::Form::ALL.iter().find(|a| a.0 == style.form).map_or("", |a| a.1) };
    let (tall, k) = (p.px(23.0), p.px(19.0));
    let wide = (p.wide(text, SMALL, Weight::Regular) + k + p.px(19.0)).ceil();
    let r = Rect { x: left, y: y + down, w: wide, h: tall };
    p.fill(r, c.raise, 4.0);
    if open(List::Look) { p.frame(r, c.accent, 1.3) }
    let inset = p.px(2.0);
    let sample = Rect { x: r.x + inset * 2.0, y: r.y + inset, w: k + p.px(3.0), h: k };
    swatch(&mut p, sample, "가", &style, now.color, now.line.done.is_none(), several);
    p.text(r.x + k + p.px(12.0), r.y, tall, text, SMALL, Weight::Regular, c.ink, r.w);
    p.hits.push((r, Do::List(List::Look)));
    y += line;

    if f.more {
        // The controls would lie above the list
        let covered = f.list.is_some();
        let tall = p.px(23.0);
        let m = f.more_text();
        for (text, n, value) in [("장소", PLACE, &m.place), ("링크", LINK, &m.link)] {
            name(&mut p, y, text, None);
            let mut end = right;
            if n == LINK && more::web(value).is_some() { end = p.button(right, y, line, "열기", Look::Chosen, Some(Do::Open)) - p.px(6.0) }
            let inner = box_(&mut p, Rect { x: left, y: y + down, w: end - left, h: tall }, c.raise, false);
            if covered { p.text(inner.x, y + down, tall, value, BODY, Weight::Regular, c.ink, inner.w); } else { fields[n] = Some(inner) }
            y += line;
        }
        name(&mut p, y, "그림", None);
        signs(&mut p, left, y, line, now.more.sign);
        y += line;
        name(&mut p, y, "메모", None);
        let area = Rect { x: left, y: y + down, w: right - left, h: p.px(66.0) };
        let inner = box_(&mut p, area, c.raise, true);
        if covered { for (i, l) in crate::sticker::wrap(p.m, &m.memo, BODY * s, inner.w).iter().take(3).enumerate() { let h = p.px(18.0); p.text(inner.x, inner.y + h * i as f32, h, l, BODY, Weight::Regular, c.ink, inner.w); } } else { fields[MEMO] = Some(inner) }
        y += p.px(73.0);
    }
    if let Some((chosen, usable)) = f.scope() {
        name(&mut p, y, "적용", None);
        let mut x = left;
        for (i, name) in SCOPES.iter().enumerate() {
            let wide = (p.wide(name, SMALL, Weight::SemiBold) + p.px(9.0) * 2.0).ceil();
            let r = Rect { x, y: y + down, w: wide, h: p.px(23.0) };
            if i == chosen || !usable[i] { p.chip(r, name, Look::Chosen, usable[i].then_some(Do::Scope(i))) } else { p.fill(r, c.raise, 4.0); centred(&mut p, r, name, SMALL, Weight::Regular, c.ink); p.hits.push((r, Do::Scope(i))) }
            x += wide + p.px(6.0);
        }
        y += line;
    }

    // The open list, and the buttons below everything
    let foot = p.px(44.0);
    let plain = y + foot;
    let mut list = None;
    if let Some(l) = f.list {
        // The colours need the whole width
        let from = if l == List::Look { p.px(4.0) } else { left };
        let mut r = Rect { x: from, y: below, w: w - from - p.px(4.0), h: 0.0 };
        let (back, hit) = (p.out.len(), p.hits.len());
        // Drawn again when it has to lie higher
        loop {
            p.out.truncate(back);
            p.hits.truncate(hit);
            p.fill(r, c.back, 4.0);
            // Nothing below it can be clicked
            p.hits.push((r, Do::Nothing));
            r.h = match l { List::Date | List::Last => days(&mut p, r, f, a.week_start), List::Time => times(&mut p, r, f, &mut fields), List::Repeat => rules(&mut p, r, f, &mut fields), List::Remind => reminders(&mut p, r, f, &mut fields), List::Look => { let d = f.shown(); look(&mut p, r, &Looks { style: d.more.style, color: d.color, event: d.line.done.is_none(), several: d.line.span.is_some(), recent: &f.recent }) } };
            let highest = (most - foot - p.px(2.0) - r.h).floor().max(0.0);
            if r.y <= highest { break }
            r.y = highest;
        }
        if let Shape::Fill { rect, .. } = &mut p.out[back] { *rect = r }
        p.hits[hit].0 = r;
        p.frame(r, c.edge, 1.0);
        if fields[TITLE].is_some_and(|t| t.bottom() > r.y) { fields[TITLE] = None }
        list = Some(r);
        y = y.max(r.bottom() + p.px(2.0));
    }
    let big = |p: &mut P, right: f32, name: &str, look: Look, does: Option<Do>| {
        let wide = (p.wide(name, SMALL, Weight::SemiBold) + p.px(14.0) * 2.0).ceil();
        let r = Rect { x: right - wide, y: y + p.px(8.0), w: wide, h: p.px(27.0) };
        let (back, ink) = match look { _ if does.is_none() => (c.raise, c.off), Look::Chosen => (c.accent, c.on_accent), Look::Other => (c.raise, c.ink), Look::Warning => (c.red, c.on_red) };
        p.fill(r, back, 4.0);
        centred(p, r, name, SMALL, if look == Look::Other { Weight::Regular } else { Weight::SemiBold }, ink);
        if let Some(d) = does { p.hits.push((r, d)) }
        r.x - p.px(6.0)
    };
    if f.removing {
        let mut x = right;
        for i in (0..3).rev() { x = big(&mut p, x, SCOPES[i], Look::Warning, Some(Do::RemoveScope(i))) }
        big(&mut p, x, "취소", Look::Other, Some(Do::Cancel));
        p.text(pad, y + p.px(8.0), p.px(27.0), "삭제", SMALL, Weight::SemiBold, c.red, left);
    } else {
        let text = if f.more { "접기" } else { "더 보기" };
        let used = p.text(pad, y + p.px(8.0), p.px(27.0), text, SMALL, Weight::Regular, c.sub, left * 2.0);
        p.hits.push((Rect { x: 0.0, y: y + p.px(8.0), w: pad + used + p.px(8.0), h: p.px(27.0) }, Do::More));
        if f.was.is_some() {
            let x = big(&mut p, right, "저장", Look::Chosen, Some(Do::Save).filter(|_| f.changed()));
            let x = big(&mut p, x, "취소", Look::Other, Some(Do::Cancel));
            big(&mut p, x, "삭제", Look::Other, Some(Do::Remove));
        } else { big(&mut p, right, "추가", Look::Chosen, Some(Do::Save).filter(|_| f.result().is_some())); }
    }
    let h = y + foot;
    if let Shape::Fill { rect, .. } = &mut p.out[1] { rect.h = h - top }
    p.frame(Rect { x: 0.0, y: 0.0, w, h }, c.edge, 1.0);
    View { panel: p.done(), fields, h, rows, list, plain }
}
pub const SCOPES: [&str; 3] = ["이 일정", "이후 모두", "전체"];

fn row(p: &mut P, e: &Entry, n: usize, r: Rect, on: bool) {
    let (c, pad) = (p.c, p.px(PAD));
    if on { p.fill(Rect { x: p.px(5.0), w: r.w - p.px(10.0), ..r }, c.tint, 4.0) }
    p.hits.push((r, Do::Row(n)));
    if e.done.is_some() { p.hits.push((Rect { w: pad + p.px(17.0), ..r }, Do::Check(n))) }
    let x = p.mark(e, pad, r.y, r.h);
    let wide = p.wide(&e.when, SMALL, Weight::Regular);
    let end = r.w - pad - wide;
    p.text(end, r.y, r.h, &e.when, SMALL, Weight::Regular, c.sub, wide + 0.5);
    p.title(e, false, x, end - if wide > 0.0 { p.px(8.0) } else { 0.0 }, r);
}
/// Text and background of the title while it is written.
pub fn title_colors(f: &Form, c: &Shade) -> (u32, u32) {
    let d = f.shown();
    match d.more.style.worn(d.color) {
        _ if d.line.span.is_some() && d.more.style != Style::default() => { let (back, ink) = d.more.style.solid(d.color); (ink, back) }
        Worn::Marker(back, ink) | Worn::Full(back, ink) => (ink, back),
        _ => (d.more.style.ink.map_or(c.ink, |i| Theme { sheet: (c.raise, 1.0), ..c.theme() }.seen(i, None, TEXT)), c.raise),
    }
}
/// A few letters as a title would look like. `event` = it has a bar in the usual look, `several` = it goes over several days.
fn swatch(p: &mut P, r: Rect, text: &str, style: &Style, color: u8, event: bool, several: bool) {
    let worn = if several { let (a, b) = style.solid(color); Worn::Full(a, b) } else { style.worn(color) };
    let (bar, weight) = (p.px(3.0), style.weight(Weight::SemiBold));
    let w = p.wide(text, SMALL, weight);
    let barred = worn == Worn::Bar || (worn == Worn::Usual && event);
    let x = (r.x + (r.w - w - if barred { bar * 2.0 } else { 0.0 }) / 2.0).round();
    let ink = match worn {
        Worn::Marker(back, ink) | Worn::Full(back, ink) => {
            let side = p.px(5.0).min(((r.w - w) / 2.0).floor());
            p.out.push(Shape::Paper { rect: Rect { x: x - side, w: (w + side * 2.0).ceil(), ..r }, color: back, faded: false, whole: matches!(worn, Worn::Full(..)) });
            Ink::Rgb(ink)
        }
        _ => style.ink.map_or(Ink::Rgb(p.c.ink), |c| Ink::Free(c, None)),
    };
    if barred { let inset = p.px(3.0); p.out.push(Shape::Fill { rect: Rect { x, y: r.y + inset, w: bar, h: r.h - inset * 2.0 }, ink: dot(style, color), radius: p.s, faded: false }) }
    p.out.push(Shape::Text { rect: Rect { x: x + if barred { bar * 2.0 } else { 0.0 }, w: w + 0.1, ..r }, text: text.into(), px: SMALL * p.s, weight, ink, faded: false, strike: style.strike });
}
/// All colours in two rows. Returns their height.
fn colors(p: &mut P, x: f32, y: f32, on: Option<u32>, does: impl Fn(u32) -> Do) -> f32 {
    let c = p.c;
    let (dot, step, around) = (p.px(18.0), p.px(25.0), p.px(3.0));
    let inset = ((step - dot) / 2.0).round();
    for (i, rgb) in COLORS.into_iter().enumerate() {
        let cell = Rect { x: x + step * (i % 12) as f32, y: y + step * (i / 12) as f32, w: step, h: step };
        let at = Rect { x: cell.x + inset, y: cell.y + inset, w: dot, h: dot };
        if on == Some(rgb) { p.frame(Rect { x: at.x - around, y: at.y - around, w: dot + around * 2.0, h: dot + around * 2.0 }, c.ink, 1.3) }
        p.fill(at, rgb, 4.0);
        // One like the window would not be seen
        if contrast(rgb, c.back) < 1.3 || contrast(rgb, c.side) < 1.3 { p.frame(at, c.edge, 1.0) }
        p.hits.push((cell, does(rgb)));
    }
    step * 2.0
}
/// A heading with buttons at its right end.
fn heading(p: &mut P, x: f32, right: f32, y: f32, text: &str, buttons: &[(&str, bool, Do)]) -> f32 {
    let (h, ink) = (p.px(29.0), p.c.sub);
    p.text(x, y, h, text, SMALL, Weight::SemiBold, ink, right - x);
    let mut end = right;
    for (name, on, does) in buttons.iter().rev() { end = p.button(end, y, h, name, if *on { Look::Chosen } else { Look::Other }, Some(*does)) - p.px(6.0) }
    h
}
/// What the list for a look depends on. `event` = it has a bar in the usual look, `several` = it goes over several days.
pub struct Looks<'a> { pub style: Style, pub color: u8, pub event: bool, pub several: bool, pub recent: &'a [Style] }
/// Width of that list in a window of its own.
pub const LOOK_WIDTH: f32 = 326.0;
/// The list as a window of its own, and its height.
pub fn looks(s: f32, m: &dyn Measure, c: &'static Shade, f: &Looks) -> (Panel<Do>, f32) {
    let mut p: P = Pen::new(m, s, c);
    let w = p.px(LOOK_WIDTH);
    p.fill(Rect { x: 0.0, y: 0.0, w, h: 0.0 }, c.back, 0.0);
    let h = look(&mut p, Rect { x: 0.0, y: 0.0, w, h: 0.0 }, f).ceil();
    if let Shape::Fill { rect, .. } = &mut p.out[0] { rect.h = h }
    p.frame(Rect { x: 0.0, y: 0.0, w, h }, c.edge, 1.0);
    (p.done(), h)
}
/// How the title looks.
fn look(p: &mut P, r: Rect, f: &Looks) -> f32 {
    let c = p.c;
    let (now, several) = (f.style, f.several);
    let pad = p.px(12.0);
    let (left, right) = (r.x + pad, r.right() - pad);
    let mut y = r.y + p.px(8.0);
    // Over several days it is always filled
    if !several {
        let (gap, h) = (p.px(6.0), p.px(50.0));
        let wide = ((right - left - gap * 4.0) / 5.0).floor();
        for (i, (form, name)) in style::Form::ALL.into_iter().enumerate() {
            let card = Rect { x: left + (wide + gap) * i as f32, y, w: wide, h };
            let on = now.form == form;
            p.fill(card, c.chip, 4.0);
            if on { p.frame(card, c.accent, 1.5) }
            swatch(p, Rect { x: card.x, y: y + p.px(7.0), w: wide, h: p.px(19.0) }, "가나다", &now.formed(form), f.color, f.event, false);
            let ink = if on { c.ink } else { c.sub };
            centred(p, Rect { y: y + p.px(28.0), h: p.px(18.0), ..card }, name, 11.0, Weight::Regular, ink);
            p.hits.push((card, Do::Form(form)));
        }
        y += h + p.px(4.0);
    }
    let own = |c: Option<u32>| c.is_some_and(|c| !COLORS.contains(&c));
    let back = if several || now.form != style::Form::Bar { "배경색" } else { "막대색" };
    for (name, on, pick, does) in [("글자색", now.ink, false, (|c| Do::Ink(Some(c))) as fn(u32) -> Do), (back, now.back, true, |c| Do::Back(Some(c)))] {
        y += heading(p, left, right, y, name, &[("자동", on.is_none(), if pick { Do::Back(None) } else { Do::Ink(None) }), ("직접", own(on), Do::Pick(pick))]);
        y += colors(p, left - p.px(3.0), y, on, does) + p.px(2.0);
    }
    y += p.px(5.0);
    rule_line(p, r, y);
    y += p.px(8.0);
    let (tall, k) = (p.px(23.0), p.px(27.0));
    let mut x = left;
    for (on, does, style) in [(now.bold, Do::Bold, Style { bold: true, ..Style::default() }), (now.strike, Do::Strike, Style { strike: true, ..Style::default() })] {
        let r = Rect { x, y, w: k, h: tall };
        p.fill(r, if on { c.accent } else { c.chip }, 4.0);
        let weight = if style.bold { Weight::Bold } else { Weight::Regular };
        let w = p.wide("가", SMALL, weight);
        p.out.push(Shape::Text { rect: Rect { x: x + ((k - w) / 2.0).round(), w: w + 0.1, ..r }, text: "가".into(), px: SMALL * p.s, weight, ink: Ink::Rgb(if on { c.on_accent } else { c.ink }), faded: false, strike: style.strike });
        p.hits.push((r, does));
        x += k + p.px(6.0);
    }
    segments(p, x + p.px(6.0), y - p.px(1.0), c.chip, &Size::ALL.map(|(s, name)| (name, now.size == s, Do::Size(s))));
    y += p.px(31.0);
    if !f.recent.is_empty() {
        small(p, left, y, "최근");
        let mut x = left + p.px(34.0);
        for (i, s) in f.recent.iter().take(style::RECENT).enumerate() {
            let r = Rect { x, y, w: p.px(30.0), h: tall };
            if *s == now { p.frame(r, c.accent, 1.3) }
            let inset = p.px(2.0);
            swatch(p, Rect { x: x + inset, y: y + inset, w: r.w - inset * 2.0, h: tall - inset * 2.0 }, "가", s, f.color, f.event, several);
            p.hits.push((r, Do::Recent(i)));
            x += r.w + p.px(6.0);
        }
        y += p.px(30.0);
    }
    y + p.px(2.0) - r.y
}
/// Colour and sticker of the day. Returns where it ends.
fn dress(p: &mut P, k: &Dressing, number: &str, top: f32, w: f32, fields: &mut [Option<Rect>; 6]) -> f32 {
    let c = p.c;
    let (pad, left, line, tall) = (p.px(PAD), p.px(LEFT), p.px(LINE), p.px(23.0));
    let right = w - pad;
    let mut y = top + p.px(6.0);
    let wash = k.decor.wash;
    let color = wash.map(|w| w.color);
    y += heading(p, pad, right, y, "칸 배경", &[("없음", wash.is_none(), Do::Wash(None)), ("직접", color.is_some_and(|c| !COLORS.contains(&c)), Do::PickWash)]);
    y += colors(p, pad - p.px(3.0), y, color, |c| Do::Wash(Some(c))) + p.px(6.0);
    small(p, pad, y, "진하기");
    let part = wash.map_or(style::PART, |w| w.part);
    p.slide(Rect { x: left, y, w: p.px(170.0), h: tall }, PARTS, part as u32, wash.map(|_| (|n| Do::Part(n as u8)) as fn(u32) -> Do));
    if wash.is_some() { p.text(left + p.px(184.0), y, tall, &format!("{part}%"), SMALL, Weight::Regular, c.ink, right); }
    y += line;
    small(p, pad, y, "적용");
    segments(p, left, y - p.px(1.0), c.raise, &[("이 날", Every::Once), (&*format!("매월 {number}일"), Every::Month), ("매년", Every::Year)].map(|(n, e)| (n, k.every == e, Do::Every(e))));
    y += line + p.px(2.0);
    let sticker = &*k.decor.sticker;
    let own = !sticker.is_empty() && !STICKERS.contains(&sticker);
    let h = heading(p, pad, right, y, "스티커", &[("없음", sticker.is_empty(), Do::Sticker(None)), ("직접", own || k.writes, Do::Emoji)]);
    let at = Rect { x: left, y: y + p.px(3.0), w: p.px(23.0), h: tall };
    if own { p.out.push(Shape::Sticker { rect: at, text: sticker.into(), faint: false }) }
    if k.writes { fields[FIRST] = Some(box_(p, Rect { x: at.right() + p.px(6.0), w: p.px(54.0), ..at }, c.raise, false)) }
    y += h + p.px(2.0);
    let (from, step, tall, size) = (p.px(9.0), ((w - p.px(9.0) * 2.0) / 8.0).floor(), p.px(36.0), p.px(28.0));
    for (i, text) in STICKERS.into_iter().enumerate() {
        let cell = Rect { x: from + step * (i % 8) as f32, y: y + tall * (i / 8) as f32, w: step, h: tall };
        if text == sticker { let g = p.px(1.0); let r = Rect { x: cell.x + g, y: cell.y + g, w: step - g * 2.0, h: tall - g * 2.0 }; p.fill(r, c.raise, 4.0); p.frame(r, c.accent, 1.5) }
        p.out.push(Shape::Sticker { rect: Rect { x: cell.x + ((step - size) / 2.0).round(), y: cell.y + ((tall - size) / 2.0).round(), w: size, h: size }, text: text.into(), faint: false });
        p.hits.push((cell, Do::Sticker(Some(i))));
    }
    y += tall * 3.0 + p.px(8.0);
    let wide = (p.wide("완료", SMALL, Weight::SemiBold) + p.px(14.0) * 2.0).ceil();
    let r = Rect { x: right - wide, y, w: wide, h: p.px(27.0) };
    p.fill(r, c.accent, 4.0);
    centred(p, r, "완료", SMALL, Weight::SemiBold, c.on_accent);
    p.hits.push((r, Do::Save));
    y + p.px(36.0)
}
/// Small pictures in one line.
fn signs(p: &mut P, x: f32, y: f32, h: f32, sign: Option<Sign>) {
    let c = p.c;
    let k = p.px(25.0);
    for (i, one) in Sign::ALL.into_iter().enumerate() {
        let r = Rect { x: x + p.px(29.0) * i as f32, y: y + ((h - k) / 2.0).round(), w: k, h: k };
        let on = sign == Some(one);
        p.fill(r, if on { c.tint } else { c.raise }, 4.0);
        if on { p.frame(r, c.accent, 1.0) }
        let g = p.px(15.0);
        let inner = ((k - g) / 2.0).round();
        p.out.push(Shape::Sign { rect: Rect { x: r.x + inner, y: r.y + inner, w: g, h: g }, sign: one, ink: Ink::Rgb(if on { c.accent } else { c.sub }), faded: false });
        p.hits.push((r, Do::Sign(one)));
    }
}

fn rule_line(p: &mut P, r: Rect, y: f32) { let (h, c) = (p.px(1.0).max(1.0), p.c.line); p.fill(Rect { x: r.x + 1.0, y, w: r.w - 2.0, h }, c, 0.0) }
/// A month to choose days in. Its height never changes.
fn days(p: &mut P, r: Rect, f: &Form, week_start: u32) -> f32 {
    let c = p.c;
    let (pad, head, names, h, foot) = (p.px(10.0), p.px(36.0), p.px(20.0), p.px(28.0), p.px(32.0));
    let (year, month) = f.month;
    p.text(r.x + pad, r.y, head, &format!("{year}년 {month}월"), BODY, Weight::Bold, c.ink, r.w);
    let k = p.px(28.0);
    for (i, (icon, by)) in [(Icon::Next, 1), (Icon::Prev, -1)].into_iter().enumerate() {
        let b = Rect { x: r.right() - p.px(6.0) - k * (i + 1) as f32, y: r.y + ((head - k) / 2.0).round(), w: k, h: k };
        p.out.push(Shape::Icon { rect: b, icon, ink: Ink::Rgb(c.ink) });
        p.hits.push((b, Do::Turn(by)));
    }
    let Some(begin) = Date::new(year, month, 1).map(|d| d.week_start(week_start)) else { return head };
    let col = |i: usize| (r.x + pad + (r.w - pad * 2.0) * i as f32 / 7.0).round();
    for i in 0..7 {
        let d = begin.add(i as i32);
        centred(p, Rect { x: col(i), y: r.y + head, w: col(i + 1) - col(i), h: names }, WEEKDAYS[d.weekday() as usize], 11.0, Weight::Regular, if d.is_weekend() { c.red } else { c.sub });
    }
    let (a, b, _) = f.span();
    let top = r.y + head + names;
    for n in 0..42 {
        let d = begin.add(n as i32);
        let cell = Rect { x: col(n % 7), y: top + h * (n / 7) as f32, w: col(n % 7 + 1) - col(n % 7), h };
        let back = Rect { y: cell.y + p.px(1.0), h: h - p.px(2.0), ..cell };
        let end = d == a || d == b;
        if end { p.fill(back, c.accent, 4.0) } else if a < d && d < b { p.fill(back, c.tint, 0.0) } else if d == f.today { p.frame(back, c.edge, 1.0) }
        let red = d.is_weekend() || holiday::name_of(d).is_some();
        let usable = f.list != Some(List::Last) || f.can_be_last(d);
        let text = d.day().to_string();
        let weight = if end { Weight::Bold } else { Weight::Regular };
        let w = p.wide(&text, SMALL, weight);
        p.out.push(Shape::Text { rect: Rect { x: cell.x + ((cell.w - w) / 2.0).max(0.0), w: w + 0.1, ..cell }, text, px: SMALL * p.s, weight, ink: Ink::Rgb(if end { c.on_accent } else if red { c.red } else { c.ink }), faded: !end && (d.month() != month || !usable), strike: false });
        if usable { p.hits.push((cell, Do::Day(d))) }
    }
    let y = top + h * 6.0 + p.px(3.0);
    rule_line(p, r, y);
    let n = format!("{}일", b.days_since(a) + 1);
    let nw = p.wide(&n, SMALL, Weight::SemiBold);
    let text = if a == b { more::named(a, f.today) } else { format!("{} – {}", more::named(a, f.today), more::named(b, a)) };
    p.text(r.x + pad, y, foot, &text, SMALL, Weight::Regular, c.sub, r.w - pad * 3.0 - nw);
    p.text(r.right() - pad - nw, y, foot, &n, SMALL, Weight::SemiBold, c.ink, nw + 0.5);
    y + foot - r.y
}
fn times(p: &mut P, r: Rect, f: &Form, fields: &mut [Option<Rect>; 6]) -> f32 {
    let c = p.c;
    let now = f.shown();
    let (pad, from, line, tall) = (p.px(10.0), r.x + p.px(56.0), p.px(LINE), p.px(23.0));
    let left = r.x + pad;
    let mut y = r.y + p.px(8.0);
    small(p, left, y + p.px(1.0), "시작");
    segments(p, from, y, c.chip, &[("하루 종일", now.line.time.is_none(), Do::AllDay(true)), ("시각", now.line.time.is_some(), Do::AllDay(false))]);
    y += p.px(32.0);
    let gap = p.px(5.0);
    let wide = ((r.w - pad * 2.0 - gap * 3.0) / 4.0).floor();
    for (i, t) in TIMES.into_iter().enumerate() {
        let b = Rect { x: left + (wide + gap) * (i % 4) as f32, y: y + (tall + gap) * (i / 4) as f32, w: wide, h: tall };
        let on = now.line.time == Some(t);
        p.fill(b, if on { c.accent } else { c.chip }, 4.0);
        centred(p, b, &format!("{:02}:{:02}", t.0, t.1), SMALL, if on { Weight::SemiBold } else { Weight::Regular }, if on { c.on_accent } else { c.ink });
        p.hits.push((b, Do::Time(t)));
    }
    y += (tall + gap) * 3.0 + p.px(2.0);
    if now.line.time.is_some() {
        small(p, left, y, "직접");
        let w = p.px(58.0);
        fields[FIRST] = Some(box_(p, Rect { x: from, y, w, h: tall }, c.chip, false));
        let k = p.px(6.0);
        let used = p.text(from + w + k, y, tall, "–", SMALL, Weight::Regular, c.sub, k * 4.0);
        fields[SECOND] = Some(box_(p, Rect { x: from + w + k * 2.0 + used, y, w, h: tall }, c.chip, false));
        y += line;
        // The end is on the last day of several
        if now.line.span.is_none() {
            small(p, left, y, "길이");
            let mut x = from;
            for (n, name) in LENGTHS {
                let w = (p.wide(name, SMALL, Weight::SemiBold) + p.px(7.0) * 2.0).ceil();
                p.chip(Rect { x, y, w, h: tall }, name, if n == f.length() { Look::Chosen } else { Look::Other }, Some(Do::Length(n)));
                x += w + p.px(4.0);
            }
            y += line;
        }
    }
    y + p.px(4.0) - r.y
}
fn mark(p: &mut P, x: f32, y: f32, h: f32, on: bool, round: bool) {
    let c = p.c;
    let k = p.px(13.0);
    let r = Rect { x, y: y + ((h - k) / 2.0).round(), w: k, h: k };
    if !round { return p.out.push(Shape::Check { rect: r, done: on, faded: false, on: None }) }
    p.out.push(Shape::Outline { rect: r, ink: Ink::Rgb(if on { c.accent } else { c.sub }), line: (1.3 * p.s).max(1.0), radius: k / 2.0 });
    let i = p.px(3.5);
    if on { p.out.push(Shape::Fill { rect: Rect { x: r.x + i, y: r.y + i, w: k - i * 2.0, h: k - i * 2.0 }, ink: Ink::Rgb(c.accent), radius: k / 2.0, faded: false }) }
}
/// A line of a list that is chosen as a whole.
#[allow(clippy::too_many_arguments)]
fn choice(p: &mut P, r: Rect, y: f32, on: bool, round: bool, name: &str, value: &str, does: Option<Do>) {
    let c = p.c;
    let (h, pad) = (p.px(25.0), p.px(10.0));
    let line = Rect { x: r.x + 1.0, y, w: r.w - 2.0, h };
    if on { p.fill(line, c.tint, 0.0) }
    mark(p, r.x + pad, y, h, on, round);
    let wide = p.wide(value, SMALL, Weight::Regular);
    p.text(r.right() - pad - wide, y, h, value, SMALL, Weight::Regular, c.sub, wide + 0.5);
    p.text(r.x + pad + p.px(21.0), y, h, name, SMALL, if on { Weight::SemiBold } else { Weight::Regular }, if does.is_some() { c.ink } else { c.off }, r.w - wide - p.px(48.0));
    if let Some(d) = does { p.hits.push((line, d)) }
}
fn rules(p: &mut P, r: Rect, f: &Form, fields: &mut [Option<Rect>; 6]) -> f32 {
    let c = p.c;
    let (pad, from, line, tall, h) = (p.px(10.0), r.x + p.px(56.0), p.px(LINE), p.px(23.0), p.px(25.0));
    let left = r.x + pad;
    let now = f.shown().line.repeat;
    let chosen = f.rule();
    let mut y = r.y + p.px(4.0);
    choice(p, r, y, now.is_none(), true, "안 함", "", Some(Do::Rule(0)));
    y += h;
    for (i, one) in f.rules().iter().enumerate() {
        let on = chosen == Some(i);
        // With the days of the week it has now
        let (name, value) = rule(&match &now { Some(n) if on && one.on != On::Week(WORKDAYS) => Repeat { every: 1, until: None, ..n.clone() }, _ => one.clone() });
        choice(p, r, y, on, true, &name, &value, Some(Do::Rule(i + 1)));
        y += h;
    }
    let Some(now) = now else { return y + p.px(4.0) - r.y };
    y += p.px(3.0);
    rule_line(p, r, y);
    y += p.px(7.0);
    let workdays = now.on == On::Week(WORKDAYS) && now.holidays == Holidays::Skip;
    if let On::Week(days) = now.on && !workdays {
        small(p, left, y, "요일");
        let step = p.px(29.0);
        for i in 0..7u32 {
            let w = (i + 1) % 7;
            p.chip(Rect { x: from + step * i as f32, y, w: p.px(25.0), h: tall }, WEEKDAYS[w as usize], if days >> w & 1 == 1 { Look::Chosen } else { Look::Other }, Some(Do::Weekday(w)));
        }
        y += line;
    }
    small(p, left, y, "간격");
    let wide = p.px(38.0);
    fields[FIRST] = Some(box_(p, Rect { x: from, y, w: wide, h: tall }, c.chip, false));
    p.text(from + wide + p.px(6.0), y, tall, match now.on { On::Day => "일마다", On::Week(_) => "주마다", On::Month(_) | On::Weekday(..) => "개월마다", _ => "년마다" }, SMALL, Weight::Regular, c.ink, r.w);
    y += line;
    small(p, left, y, "종료");
    let all = [("계속", f.ends() == Ends::Never, Do::Ends(Ends::Never)), ("날짜", f.ends() == Ends::Day, Do::Ends(Ends::Day)), ("횟수", f.ends() == Ends::Count, Do::Ends(Ends::Count))];
    let x = segments(p, from, y - p.px(1.0), c.chip, if f.counts() { &all } else { &all[..2] }) + p.px(6.0);
    if f.ends() != Ends::Never {
        // A day with its year needs a line of its own
        let day = f.ends() == Ends::Day;
        let at = if day { y += line; Rect { x: from, y, w: p.px(150.0), h: tall } } else { Rect { x, y, w: p.px(44.0), h: tall } };
        fields[SECOND] = Some(box_(p, at, c.chip, false));
    }
    y += line;
    small(p, left, y, "공휴일");
    segments(p, from, y - p.px(1.0), c.chip, &[("포함", Holidays::Keep), ("제외", Holidays::Skip), ("다음 평일", Holidays::Next)].map(|(n, h)| (n, now.holidays == h, Do::Holidays(h))));
    y + line + p.px(2.0) - r.y
}
fn reminders(p: &mut P, r: Rect, f: &Form, fields: &mut [Option<Rect>; 6]) -> f32 {
    let c = p.c;
    let (pad, from, line, tall, h) = (p.px(10.0), r.x + p.px(56.0), p.px(LINE), p.px(23.0), p.px(25.0));
    let l = f.shown().line;
    let timed = l.time.is_some();
    let mut y = r.y + p.px(4.0);
    for m in f.reminders() {
        let on = l.remind.contains(&m);
        choice(p, r, y, on, false, &reminder(m, timed), "", (on || l.remind.len() < crate::note::REMINDERS).then_some(Do::Remind(m)));
        y += h;
    }
    y += p.px(3.0);
    rule_line(p, r, y);
    y += p.px(7.0);
    small(p, r.x + pad, y, "직접");
    let wide = p.px(40.0);
    fields[FIRST] = Some(box_(p, Rect { x: from, y, w: wide, h: tall }, c.chip, false));
    let mut x = from + wide + p.px(6.0);
    if timed { x = segments(p, x, y - p.px(1.0), c.chip, &[("분", Unit::Minutes), ("시간", Unit::Hours), ("일", Unit::Days)].map(|(n, u)| (n, f.unit() == u, Do::Unit(u)))) + p.px(6.0) }
    x += p.text(x, y, tall, if timed { "전" } else { "일 전" }, SMALL, Weight::Regular, c.ink, r.w) + p.px(6.0);
    if !timed { let w = p.px(54.0); fields[SECOND] = Some(box_(p, Rect { x, y, w, h: tall }, c.chip, false)); }
    p.button(r.right() - pad, y, tall, "추가", Look::Other, f.new_reminder().map(|_| Do::AddRemind));
    y + line + p.px(2.0) - r.y
}
