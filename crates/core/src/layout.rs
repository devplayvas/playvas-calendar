//! Decides what is drawn where, and at which text size, for any window size.
//!
//! Principles
//! - Text is never stretched. Every window size gets a fresh layout with real font sizes.
//! - When space runs out the least important detail goes first: lunar date, solar term, time, title (colour dots).
//! - Red dates (Saturdays, Sundays, holidays) stay at the smallest size.
//! - Text is measured and only placed where it fits. No line is cut in half.
use crate::{date::{Date, weeks_in_month}, duty::Duty};
use std::collections::{HashMap, HashSet};
use unicode_segmentation::UnicodeSegmentation;

pub const MIN_WIDTH: f32 = 180.0;
pub const MIN_HEIGHT: f32 = 140.0;
/// Smallest text on screen, in pixels at 100% scale.
pub const MIN_FONT: f32 = 10.0;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Weight { Regular, SemiBold, Bold }

pub trait Measure {
    fn width(&self, text: &str, px: f32, weight: Weight) -> f32;
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
impl Rect {
    pub fn right(&self) -> f32 { self.x + self.w }
    pub fn bottom(&self) -> f32 { self.y + self.h }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ink { Normal, Sub, Red, Blue, Accent, OnAccent, OnRed, White, Palette(u8), /// Mark of a duty, in a colour of the palette.
    Duty(u8), /// The same in every theme.
    Rgb(u32) }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tone { Header, Cell, OtherMonth, Holiday }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon { Prev, Next, Search, Sync, Lock, Unlock, Settings, More, Close }

#[derive(Clone, PartialEq, Debug)]
pub enum Shape {
    Panel { rect: Rect, tone: Tone },
    Fill { rect: Rect, ink: Ink, radius: f32, faded: bool },
    Text { rect: Rect, text: String, px: f32, weight: Weight, ink: Ink, faded: bool, strike: bool },
    /// `on_bar` = on the colour of an entry over several days.
    Check { rect: Rect, done: bool, faded: bool, on_bar: bool },
    Icon { rect: Rect, icon: Icon, ink: Ink },
    /// `radius` = `None` for the corners of a day.
    Outline { rect: Rect, ink: Ink, line: f32, radius: Option<f32> },
}

#[derive(Clone, Debug, Default)]
pub struct DayInfo { pub holiday: Option<String>, pub term: Option<String>, pub lunar: Option<String>, pub duty: Option<Duty> }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Event, Todo { done: bool } }
#[derive(Clone, Debug)]
pub struct Item { pub title: String, /// (hour, minute)
    pub time: Option<(u8, u8)>, pub kind: Kind, pub color: u8 }
/// An entry that covers several days.
#[derive(Clone, Debug)]
pub struct Span { pub title: String, pub(crate) from: Date, pub(crate) to: Date, pub time: Option<(u8, u8)>, pub kind: Kind, pub color: u8 }
impl Span {
    /// Start and end may be given in either order.
    pub fn new(title: &str, a: Date, b: Date, color: u8) -> Span { Span { title: title.into(), from: a.min(b), to: a.max(b), time: None, kind: Kind::Event, color } }
    pub fn covers(&self, d: Date) -> bool { self.from <= d && d <= self.to }
}

#[derive(Clone, Debug)]
pub struct Content {
    pub year: i32,
    pub month: u32,
    pub today: Date,
    pub info: HashMap<Date, DayInfo>,
    pub items: HashMap<Date, Vec<Item>>,
    pub spans: Vec<Span>,
    /// Names and days left, in the order they are shown.
    pub ddays: Vec<(String, i32)>,
}

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    /// Physical pixels.
    pub w: i32,
    pub h: i32,
    /// Windows display scale. 1.0 = 100%.
    pub scale: f32,
    /// Text size chosen by the user. 1.0 = normal.
    pub text: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub week_start: u32,
    /// Number of weeks shown. `None` = automatic.
    pub weeks: Option<u32>,
    pub lunar: bool,
    /// Blue Saturdays. Red like Sundays by default.
    pub saturday_blue: bool,
    /// Buttons at the right end of the header. The last one stays when there is no room for all.
    pub icons: &'static [Icon],
    /// First visible week of the month when not all weeks fit. `None` = the week of today.
    pub skip: Option<u32>,
}
impl Default for Options {
    fn default() -> Self { Options { week_start: 0, weeks: None, lunar: true, saturday_blue: false, icons: &[Icon::Search, Icon::Sync, Icon::Lock, Icon::Settings], skip: None } }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Detail {
    /// Dates and colour dots.
    Dots,
    /// Dates and titles.
    Titles,
    /// Dates, times and titles.
    Full,
}
/// What a click means.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hit {
    Icon(Icon),
    Today,
    /// Position in `Content::ddays`
    Dday(usize),
    Day(Date),
    /// Entry by its position in `Content::items` of that day.
    Item(Date, usize),
    Check(Date, usize),
    /// Entry over several days by its position in `Content::spans`, and the day under the mouse.
    Span(Date, usize),
    SpanCheck(Date, usize),
    /// First (`false`) or last (`true`) end of such an entry.
    End(usize, bool),
}
#[derive(Clone, Debug)]
pub struct Placed { pub date: Date, pub rect: Rect, pub shown: usize, pub hidden: usize }
#[derive(Clone, Debug)]
pub struct Layout { pub shapes: Vec<Shape>, pub detail: Detail, pub weeks: u32, pub list: bool, pub days: Vec<Placed>, /// Days placed in the list below the grid.
    pub agenda: Vec<Placed>, pub body_px: f32,
    /// First visible week of the month, and the largest value it can take.
    pub skip: u32, pub last_skip: u32,
    /// Whether days show their lunar date.
    pub lunar: bool,
    /// Height of the header.
    pub head: f32,
    hits: Vec<(Rect, Hit)> }
impl Layout {
    pub fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        let within = |r: &Rect| x >= r.x && x < r.right() && y >= r.y && y < r.bottom();
        self.hits.iter().rev().find(|h| within(&h.0)).map(|h| h.1)
            .or_else(|| self.day_at(x, y, 0.0).map(|d| Hit::Day(d.date)))
    }
    /// The day at a point, or at most `near` pixels away from it.
    pub fn day_at(&self, x: f32, y: f32, near: f32) -> Option<&Placed> {
        self.days.iter().chain(&self.agenda).find(|d| { let r = &d.rect; x >= r.x - near && x < r.right() + near && y >= r.y - near && y < r.bottom() + near })
    }
    /// Frames a day.
    pub fn mark(&mut self, d: Date, scale: f32) {
        for p in self.days.iter().chain(&self.agenda).filter(|p| p.date == d) { self.shapes.push(outline(p.rect, scale)) }
    }
    /// Adds an entry that is being dragged: a label next to the mouse and a frame around the days it would cover.
    pub fn carry(&mut self, f: Frame, m: &dyn Measure, title: &str, color: u8, at: (f32, f32), to: Option<(Date, Date)>) {
        let s = f.scale;
        if let Some((from, to)) = to {
            for d in self.days.iter().chain(&self.agenda).filter(|d| d.date >= from && d.date <= to) { self.shapes.push(outline(d.rect, s)) }
        }
        let (w, h) = ((f.w as f32).max(MIN_WIDTH * s), (f.h as f32).max(MIN_HEIGHT * s));
        let (px, inset, tall) = (self.body_px, (7.0 * s).round(), (self.body_px * 1.7).round());
        let Some((text, tw)) = fit(m, title, px, Weight::SemiBold, (px * 14.0).min(w * 0.8) - inset * 2.0) else { return };
        let wide = (tw + inset * 2.0).ceil();
        // Below the mouse, or above it at the lower edge of the window
        let below = at.1 + 14.0 * s;
        let y = if below + tall <= h { below } else { at.1 - tall - 4.0 * s };
        let rect = Rect { x: (at.0 + 8.0 * s).clamp(0.0, w - wide).round(), y: y.clamp(0.0, h - tall).round(), w: wide, h: tall };
        self.shapes.push(Shape::Fill { rect, ink: Ink::Palette(color), radius: 3.0 * s, faded: false });
        self.shapes.push(Shape::Text { rect: Rect { x: rect.x + inset, w: tw, ..rect }, text, px, weight: Weight::SemiBold, ink: Ink::White, faded: false, strike: false });
    }
}

fn outline(rect: Rect, s: f32) -> Shape { Shape::Outline { rect, ink: Ink::Accent, line: (2.0 * s).round(), radius: None } }

/// `D-10`, `D-DAY`, `D+3`
pub fn days_left(n: i32) -> String { match n { 0 => "D-DAY".into(), n if n > 0 => format!("D-{n}"), n => format!("D+{}", -n) } }
/// One line: line breaks and tabs become spaces, an empty title gets a name.
pub(crate) fn one_line(text: &str) -> String {
    let t = text.split(|c: char| c.is_control() || c.is_whitespace()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
    if t.is_empty() { "제목 없음".into() } else { t }
}

/// Text shortened to a width. `None` when not even one character and … fit.
pub(crate) fn fit(m: &dyn Measure, text: &str, px: f32, weight: Weight, max: f32) -> Option<(String, f32)> {
    let text = &one_line(text);
    let whole = m.width(text, px, weight);
    if whole <= max { return Some((text.to_string(), whole)); }
    // Cut between visible characters so that an emoji is never split.
    let chars: Vec<&str> = text.graphemes(true).collect();
    let cut = |n: usize| chars[..n].concat().trim_end().to_string() + "…";
    let (mut lo, mut hi) = (0, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if m.width(&cut(mid), px, weight) <= max { lo = mid } else { hi = mid - 1 }
    }
    (lo > 0).then(|| { let t = cut(lo); let w = m.width(&t, px, weight); (t, w) })
}

struct Pen<'a> { m: &'a dyn Measure, out: Vec<Shape>, hits: Vec<(Rect, Hit)> }
impl Pen<'_> {
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, x: f32, y: f32, h: f32, text: &str, px: f32, weight: Weight, ink: Ink, faded: bool) -> f32 {
        let w = self.m.width(text, px, weight);
        self.out.push(Shape::Text { rect: Rect { x, y, w, h }, text: text.into(), px, weight, ink, faded, strike: false });
        w
    }
}

fn day_ink(date: Date, holiday: bool, o: &Options) -> Ink {
    match date.weekday() {
        _ if holiday => Ink::Red,
        0 => Ink::Red,
        6 if o.saturday_blue => Ink::Blue,
        6 => Ink::Red,
        _ => Ink::Normal,
    }
}
/// Mark of today. On a red day the mark is red too.
fn today_fill(ink: Ink) -> Ink { if ink == Ink::Normal { Ink::Accent } else { ink } }
fn on_today(ink: Ink) -> Ink { if ink == Ink::Normal { Ink::OnAccent } else { Ink::OnRed } }
pub const WEEKDAYS: [&str; 7] = ["일", "월", "화", "수", "목", "금", "토"];

/// Room around the name of a duty.
const EDGE: f32 = 4.0;
fn chip(m: &dyn Measure, name: &str, z: &Size) -> f32 { m.width(name, z.small, Weight::SemiBold) + EDGE * 2.0 * z.s }

/// Sizes used in one window, in physical pixels.
struct Size { s: f32, body: f32, small: f32, num: f32, line: f32, top: f32, pad: f32, gap: f32,
    /// Width for text in a cell, a little less than the narrowest cell has. It grows with every pixel of the window,
    /// unlike the cells, which are rounded to whole pixels. What fits is decided with it, so that nothing comes and goes.
    room: f32 }

/// Grid that follows from the text size `base`.
struct Grid { z: Size, head: f32, wd_h: f32, grid_y: f32, avail: f32, min_cell: f32, rows: u32, cell: f32 }
fn grid(base: f32, t: f32, s: f32, w: f32, h: f32, want: u32) -> Grid {
    let dip = |v: f32| ((v * t * 2.0).round() / 2.0).max(MIN_FONT) * s;
    let body = dip(base);
    // Grows slowly with the cell, so that a wider cell always has more room inside
    let edge = (4.0 + ((w / 7.0 / s - 80.0) / 20.0).clamp(0.0, 1.0) * 3.0) * s;
    let gap = (2.0 * s).round().max(1.0);
    let z = Size {
        s, body, gap,
        room: (w + gap) / 7.0 - gap - edge * 2.0 - 2.0,
        small: dip((base - 1.0).max(11.0)),
        num: dip(base * 1.24),
        line: (body * 1.58).round(),
        top: (body * 2.0).round(),
        pad: edge.round(),
    };
    let head = (body * (2.3 + ((h / s - 200.0) / 120.0).clamp(0.0, 1.0) * 0.6)).round();
    let wd_h = (body * 1.7).round();
    let grid_y = head + wd_h + z.gap * 2.0;
    let avail = h - grid_y;
    let min_cell = (z.num * 1.5 + 9.0 * s).round();
    // When the month does not fit, fewer weeks are shown instead of smaller text.
    let rows = want.min((((avail + z.gap) / (min_cell + z.gap)).floor() as u32).max(1));
    let cell = (avail + z.gap) / rows as f32 - z.gap;
    Grid { z, head, wd_h, grid_y, avail, min_cell, rows, cell }
}

pub fn compose(f: Frame, c: &Content, o: &Options, m: &dyn Measure) -> Layout {
    let s = f.scale;
    let (w, h) = ((f.w as f32).max(MIN_WIDTH * s).round(), (f.h as f32).max(MIN_HEIGHT * s).round());
    let month_weeks = weeks_in_month(c.year, c.month, o.week_start);
    let want = o.weeks.unwrap_or(month_weeks).clamp(1, 8);

    // Text size from the width and height of a cell, in steps of 0.5.
    // In a very narrow window showing the whole month comes before the chosen text size.
    let cell_w = w / 7.0 / s;
    let cell_h = h / s / (want as f32 + 1.0);
    let t = f.text.min(cell_w / 25.0);
    const LEAST: f32 = 11.0;
    let base = (((8.6 + cell_w * 0.022).min(cell_h / 5.2)).clamp(LEAST, 15.0) * 2.0).round() / 2.0;
    let col = |i: usize| -> f32 { (i as f32 * (w + (2.0 * s).round().max(1.0)) / 7.0).round() };
    let bar = (3.0 * s).round() + (5.0 * s).round();
    // Whether titles are shown is decided with the smallest text. Otherwise a larger window could grow the text and lose the titles.
    // The number of weeks depends on the height only.
    let shown = grid(LEAST, f.text, s, w, h, want).rows;
    let titled = |g: &Grid| shown == want && g.rows == want && g.cell.floor() >= g.z.top + g.z.line + 2.0 * s;
    let least = grid(LEAST, t, s, w, h, shown);
    let cw = col(1) - least.z.gap;
    let full = |g: &Grid| g.z.room >= bar + m.width("00:00", g.z.small, Weight::Regular) + 5.0 * s + g.z.body * 4.6;
    let detail = if cw < 60.0 * s * t || !titled(&least) { Detail::Dots } else if full(&least) { Detail::Full } else { Detail::Titles };
    // Lunar dates are shown when the widest one fits next to the date, so that a month never has them only here and there.
    // Duties stand before them: a stripe, one letter, the whole name. This is the same for the whole month too.
    let widest = |short: bool, z: &Size| c.info.values().filter_map(|i| i.duty.as_ref()).map(|d| if short { &d.short } else { &d.name }).collect::<HashSet<_>>().into_iter().map(|n| chip(m, n, z)).fold(0.0, f32::max);
    let on_duty = c.info.values().any(|i| i.duty.is_some());
    let duty_w = |g: &Grid| if on_duty { widest(false, &g.z) + 6.0 * s } else { 0.0 };
    let duty = |g: &Grid| {
        let left = g.z.room - m.width("30", g.z.num, Weight::SemiBold) - 10.0 * s;
        if !on_duty { 0 } else if left >= widest(false, &g.z) { 2 } else if left >= widest(true, &g.z) { 1 } else { 0u8 }
    };
    let moon = |g: &Grid| g.z.room >= m.width("30", g.z.num, Weight::SemiBold) + 10.0 * s + duty_w(g) + m.width("윤12.30", g.z.small, Weight::Regular);
    let lunar = o.lunar && detail != Detail::Dots && moon(&least);
    // Next to a duty the name of a holiday has less room. It goes below the date only in a smaller window, never because the text grew.
    let named = |g: &Grid| !on_duty || c.info.iter().filter(|(d, _)| d.month() == c.month).all(|(d, i)| {
        let Some(name) = &i.holiday else { return true };
        let beside = |g: &Grid, more: Option<(&str, Weight)>| {
            let day = m.width(&d.day().to_string(), g.z.num, Weight::SemiBold) + if *d == c.today { 10.0 } else { 6.0 } * s;
            g.z.room - day - duty_w(g) >= m.width(name, g.z.small, Weight::SemiBold) + more.map_or(0.0, |(t, w)| m.width(t, g.z.small, w) + 6.0 * s)
        };
        [None, Some(("+9", Weight::SemiBold)), i.lunar.as_deref().map(|l| (l, Weight::Regular))].into_iter().all(|k| beside(g, k) || !beside(&least, k))
    });
    // The first four lines of a day matter more than larger text
    let lines = |g: &Grid| ((g.cell.floor() - g.z.top - 2.0 * s) / g.z.line).floor().max(0.0) as usize;
    let keep = lines(&least).min(4);
    let fits = |g: &Grid| match detail { Detail::Dots => g.rows == shown, Detail::Titles => titled(g), Detail::Full => titled(g) && full(g) } && (!lunar || moon(g)) && (detail == Detail::Dots || (duty(g) >= duty(&least) && named(g))) && (detail == Detail::Dots || lines(g) >= keep);
    let mut size = base;
    let g = loop {
        let g = grid(size, t, s, w, h, shown);
        if size <= LEAST || fits(&g) { break g }
        size -= 0.5;
    };
    let duties = Duties { stage: duty(&g), room: duty_w(&g) };
    let Grid { z, head, wd_h, grid_y, avail, min_cell, rows, mut cell, .. } = g;
    let body = z.body;
    let body_y = head + z.gap;
    let mut pen = Pen { m, out: Vec::new(), hits: Vec::new() };
    header(&mut pen, c, o, w, head, &z);

    // Spare height becomes a list of entries below the grid. The days keep four lines and the name of a holiday.
    let most = if detail == Detail::Dots { cw.max(min_cell) } else { (cw * 1.05).max(z.top + z.line * 5.0 + 2.0 * s) }.ceil();
    let rest = avail - rows as f32 * (most + z.gap);
    // A chosen number of weeks asks for larger days instead.
    let list = rest >= z.line * 4.0 + z.pad && (o.weeks.is_none() || detail == Detail::Dots);
    if list {
        // Height the list does not need goes to the cells.
        let enough = (z.line * 14.0).max(h * 0.3);
        let tall = (avail - enough) / rows as f32 - z.gap;
        cell = tall.min(if detail == Detail::Dots { most * 1.4 } else { f32::MAX }).max(most).round();
    }
    let row = |r: u32| (grid_y + r as f32 * (cell + z.gap)).round();

    let first = Date::new(c.year, c.month, 1).expect("the 1st exists").week_start(o.week_start);
    let in_month = c.today.ymd().0 == c.year && c.today.month() == c.month;
    let last_skip = month_weeks.saturating_sub(rows);
    let this_week = if in_month { c.today.week_start(o.week_start).days_since(first) as u32 / 7 } else { 0 };
    let skip = o.skip.unwrap_or(this_week).min(last_skip);
    let start = first.add(skip as i32 * 7);

    for i in 0..7 {
        let x = col(i);
        let cell_width = col(i + 1) - z.gap - x;
        pen.out.push(Shape::Panel { rect: Rect { x, y: body_y, w: cell_width, h: wd_h }, tone: Tone::Header });
        let d = start.add(i as i32);
        let ink = match day_ink(d, false, o) { Ink::Normal => Ink::Sub, k => k };
        let name = WEEKDAYS[d.weekday() as usize];
        let nw = m.width(name, z.small, Weight::SemiBold);
        let nx = if detail == Detail::Dots { x + ((cell_width - nw) / 2.0).max(0.0) } else { x + z.pad };
        pen.text(nx, body_y, wd_h, name, z.small, Weight::SemiBold, ink, false);
    }

    // Rounding makes rows differ by a pixel; the number of lines stays the same.
    let lines = ((cell.floor() - z.top - 2.0 * s) / z.line).floor().max(0.0) as usize;
    let mut days = Vec::new();
    for r in 0..rows {
        let y = row(r);
        let bottom = if r + 1 == rows && !list { h } else { row(r + 1) - z.gap };
        let cells: Vec<Rect> = (0..7).map(|i| Rect { x: col(i), y, w: col(i + 1) - z.gap - col(i), h: bottom - y }).collect();
        week(&mut pen, c, o, start.add(r as i32 * 7), &cells, lines, detail, lunar, &duties, &z, &mut days);
    }
    let below = if list {
        let y = row(rows);
        agenda(&mut pen, c, o, Rect { x: 0.0, y, w, h: h - y }, &z)
    } else { Vec::new() };
    Layout { shapes: pen.out, detail, weeks: rows, list, days, agenda: below, body_px: body, skip, last_skip, lunar, head, hits: pen.hits }
}

/// How duties are shown in this window.
struct Duties { /// 0 = a stripe, 1 = one letter, 2 = the name
    stage: u8, /// Room kept for the widest name
    room: f32 }

/// Header. The most important parts are placed first, as far as there is room.
fn header(pen: &mut Pen, c: &Content, o: &Options, w: f32, h: f32, z: &Size) {
    let s = z.s;
    pen.out.push(Shape::Panel { rect: Rect { x: 0.0, y: 0.0, w, h }, tone: Tone::Header });
    let pad = (8.0 * s).round();
    let big = (h * 0.56).min(z.body * 2.0).round();
    let title = format!("{}월", c.month);
    let title_w = pen.m.width(&title, big, Weight::Bold);
    let year = c.year.to_string();
    let year_w = pen.m.width(&year, z.body, Weight::Regular) + 7.0 * s;
    let today_w = pen.m.width("오늘", z.body, Weight::Regular) + 12.0 * s;
    let button = (h * 0.72).round();
    let count = o.icons.len().max(1);
    let mut left = w - pad * 2.0 - title_w - 8.0 * s - button;
    let mut take = |need: f32| { let ok = left >= need; if ok { left -= need } ok };
    let arrows = take(button * 2.0);
    let today = arrows && take(today_w);
    let show_year = today && take(year_w);
    let icons = show_year && take(button * (count - 1) as f32);
    let mut x = pad;
    if show_year { pen.text(x, 0.0, h, &year, z.body, Weight::Regular, Ink::Sub, false); x += year_w; }
    pen.text(x, 0.0, h, &title, big, Weight::Bold, Ink::Normal, false);
    x += title_w + 8.0 * s;
    let by = ((h - button) / 2.0).round();
    let icon = |pen: &mut Pen, x: f32, icon| {
        let rect = Rect { x: x.round(), y: by, w: button, h: button };
        pen.out.push(Shape::Icon { rect, icon, ink: Ink::Normal });
        pen.hits.push((rect, Hit::Icon(icon)));
    };
    if arrows { icon(pen, x, Icon::Prev); x += button; }
    if today { pen.text(x + 6.0 * s, 0.0, h, "오늘", z.body, Weight::Regular, Ink::Normal, false); pen.hits.push((Rect { x, y: by, w: today_w, h: button }, Hit::Today)); x += today_w; }
    if arrows { icon(pen, x, Icon::Next); x += button; }
    if icons {
        // Some of the header stays free to move the window with
        let mut room = left - 70.0 * s;
        for (i, (name, n)) in c.ddays.iter().enumerate() {
            let Some((name, _)) = fit(pen.m, name, z.small, Weight::Regular, z.small * 11.0) else { continue };
            let tail = days_left(*n);
            let (nw, tw) = (pen.m.width(&name, z.small, Weight::Regular), pen.m.width(&tail, z.small, Weight::Bold));
            let (lead, inset, tall) = ((if i == 0 { 8.0 } else { 6.0 } * s).round(), 7.0 * s, (z.small * 1.8).round());
            let wide = (inset * 2.0 + nw + 5.0 * s + tw).ceil();
            if room < lead + wide { break }
            room -= lead + wide;
            let rect = Rect { x: x.round() + lead, y: ((h - tall) / 2.0).round(), w: wide, h: tall };
            pen.out.push(Shape::Outline { rect, ink: Ink::Sub, line: s.round().max(1.0), radius: Some(4.0 * s) });
            pen.hits.push((rect, Hit::Dday(i)));
            pen.text(rect.x + inset, rect.y, tall, &name, z.small, Weight::Regular, Ink::Normal, false);
            pen.text(rect.x + inset + nw + 5.0 * s, rect.y, tall, &tail, z.small, Weight::Bold, Ink::Accent, false);
            x = rect.right();
        }
        for (i, k) in o.icons.iter().enumerate() {
            icon(pen, w - pad / 2.0 - button * (count - i) as f32, *k);
        }
    } else if let Some(k) = o.icons.last() {
        icon(pen, w - pad / 2.0 - button, if o.icons.len() > 1 { Icon::More } else { *k });
    }
}

#[allow(clippy::too_many_arguments)]
fn week(pen: &mut Pen, c: &Content, o: &Options, start: Date, cells: &[Rect], cap: usize, detail: Detail, lunar: bool, duties: &Duties, z: &Size, days: &mut Vec<Placed>) {
    let s = z.s;
    let end = start.add(6);
    let none = DayInfo::default();
    let info = |d: Date| c.info.get(&d).unwrap_or(&none);
    let faded = |d: Date| d.month() != c.month || d.ymd().0 != c.year;
    let ink_of = |d: Date| day_ink(d, info(d).holiday.is_some(), o);
    for (i, rect) in cells.iter().enumerate() {
        let d = start.add(i as i32);
        let tone = if info(d).holiday.is_some() { Tone::Holiday } else if faded(d) { Tone::OtherMonth } else { Tone::Cell };
        pen.out.push(Shape::Panel { rect: *rect, tone });
    }
    let mut spans: Vec<(usize, &Span)> = c.spans.iter().enumerate().filter(|(_, p)| p.from <= end && p.to >= start).collect();
    spans.sort_by_key(|(_, p)| (p.from, -p.to.days_since(p.from)));

    if detail == Detail::Dots {
        for (i, r) in cells.iter().enumerate() {
            let d = start.add(i as i32);
            let label = d.day().to_string();
            let nw = pen.m.width(&label, z.num, Weight::SemiBold);
            let nh = (z.num * 1.4).round();
            let nx = r.x + (r.w - nw) / 2.0;
            let block = nh + 7.0 * s;
            let ny = (r.y + (r.h - block) / 2.0).round().max(r.y);
            let mut ink = ink_of(d);
            if d == c.today {
                let bw = (nw + 8.0 * s).min(r.w);
                pen.out.push(Shape::Fill { rect: Rect { x: r.x + (r.w - bw) / 2.0, y: ny, w: bw, h: nh }, ink: today_fill(ink), radius: 3.0 * s, faded: false });
                ink = on_today(ink);
            }
            pen.text(nx, ny, nh, &label, z.num, Weight::SemiBold, ink, faded(d));
            let colors: Vec<u8> = spans.iter().filter(|p| p.1.covers(d)).map(|p| p.1.color)
                .chain(c.items.get(&d).into_iter().flatten().map(|e| e.color)).collect();
            let dot = (5.0 * s).round();
            let step = dot + (2.0 * s).round();
            if let Some(k) = &info(d).duty {
                let room = (r.bottom() - (ny + nh + 1.0 * s + dot)).floor();
                stripe(pen, r, (3.0 * s).round().min(room - 1.0).max(1.0), k.color, faded(d));
            }
            let shown = colors.len().min(3).min((r.w / step) as usize);
            let mut x = (r.x + (r.w - (shown as f32 * step - (step - dot))) / 2.0).round();
            for k in &colors[..shown] {
                pen.out.push(Shape::Fill { rect: Rect { x, y: ny + nh + 1.0 * s, w: dot, h: dot }, ink: Ink::Palette(*k), radius: dot / 2.0, faded: faded(d) });
                x += step;
            }
            days.push(Placed { date: d, rect: *r, shown, hidden: colors.len() - shown });
        }
        return;
    }

    let sep = 6.0 * s;
    let label_w = |pen: &Pen, d: Date| pen.m.width(&d.day().to_string(), z.num, Weight::SemiBold) + if d == c.today { 4.0 * s } else { 0.0 };
    let total = |d: Date| c.items.get(&d).map_or(0, Vec::len) + spans.iter().filter(|p| p.1.covers(d)).count();
    // A holiday name that does not fit next to the date moves to the first line.
    let mut used: Vec<Vec<bool>> = vec![Vec::new(); 7];
    let mut inline = [false; 7];
    for i in 0..7 {
        let d = start.add(i as i32);
        let Some(name) = &info(d).holiday else { continue };
        let room = z.room - label_w(pen, d) - sep - duties.room;
        // Multi-day entries can be pushed out of sight, so room for +n is kept.
        let crossed = spans.iter().any(|p| p.1.covers(d));
        let spare = if crossed || total(d) >= cap { pen.m.width(&format!("+{}", total(d)), z.small, Weight::SemiBold) + sep } else { 0.0 };
        // With lines to spare the name also makes way for the solar term and the lunar date.
        let wide = |t: &Option<String>, on: bool, weight| t.as_ref().filter(|_| on).map_or(0.0, |t| pen.m.width(t, z.small, weight) + sep);
        let beside = if total(d) < cap { wide(&info(d).term, true, Weight::SemiBold) + wide(&info(d).lunar, lunar, Weight::Regular) } else { 0.0 };
        inline[i] = pen.m.width(name, z.small, Weight::SemiBold) + spare + beside <= room;
        if !inline[i] {
            used[i].push(true);
            if let Some((text, w)) = fit(pen.m, name, z.small, Weight::SemiBold, cells[i].w - z.pad * 2.0) {
                let rect = Rect { x: cells[i].x + z.pad, y: cells[i].y + z.top, w, h: z.line };
                pen.out.push(Shape::Text { rect, text, px: z.small, weight: Weight::SemiBold, ink: Ink::Red, faded: faded(d), strike: false });
            }
        }
    }
    let mut hidden = [0usize; 7];
    let mut shown = [0usize; 7];
    for &(n, p) in &spans {
        let a = p.from.days_since(start).max(0) as usize;
        let b = p.to.days_since(start).min(6) as usize;
        let lane = (0..).find(|&l| (a..=b).all(|i| !used[i].get(l).copied().unwrap_or(false))).expect("there is always a free lane");
        for i in a..=b {
            if used[i].len() <= lane { used[i].resize(lane + 1, false) }
            used[i][lane] = true;
            if lane < cap { shown[i] += 1 } else { hidden[i] += 1 }
        }
        if lane >= cap { continue }
        let edge = (3.0 * s).round();
        let x = cells[a].x + edge;
        let rect = Rect { x, y: cells[a].y + z.top + lane as f32 * z.line + s.round(), w: cells[b].right() - edge - x, h: z.line - (2.0 * s).round() };
        let done = p.kind == Kind::Todo { done: true };
        pen.out.push(Shape::Fill { rect, ink: Ink::Palette(p.color), radius: 2.0 * s, faded: done });
        let inset = z.pad - edge + 2.0 * s;
        // Every day of the bar can be taken, and the ends where it really begins and ends
        for i in a..=b { pen.hits.push((Rect { x: cells[i].x, w: cells[i].w + z.gap, ..rect }, Hit::Span(start.add(i as i32), n))) }
        let grip = (5.0 * s).round();
        if p.from >= start { pen.hits.push((Rect { w: grip, ..rect }, Hit::End(n, false))) }
        if p.to <= end { pen.hits.push((Rect { x: rect.right() - grip, w: grip, ..rect }, Hit::End(n, true))) }
        let mut at = x + inset;
        if let Kind::Todo { done } = p.kind {
            let k = (z.small * 0.92).round();
            pen.out.push(Shape::Check { rect: Rect { x: at.round(), y: rect.y + ((rect.h - k) / 2.0).round(), w: k, h: k }, done, faded: false, on_bar: true });
            pen.hits.push((Rect { x: x + grip, w: at + k + 3.0 * s - x - grip, ..rect }, Hit::SpanCheck(start.add(a as i32), n)));
            at = at.round() + k + (4.0 * s).round();
        }
        if let (Some((hour, minute)), true) = (p.time, detail == Detail::Full) {
            at += pen.text(at, rect.y, rect.h, &format!("{hour:02}:{minute:02}"), z.small, Weight::Regular, Ink::White, false) + 5.0 * s;
        }
        if let Some((text, w)) = fit(pen.m, &p.title, z.small, Weight::SemiBold, rect.right() - inset - at) {
            pen.out.push(Shape::Text { rect: Rect { x: at, y: rect.y, w, h: rect.h }, text, px: z.small, weight: Weight::SemiBold, ink: Ink::White, faded: false, strike: done });
        }
    }
    for i in 0..7 {
        let d = start.add(i as i32);
        let r = cells[i];
        let mut lane = 0;
        for (n, e) in c.items.get(&d).into_iter().flatten().enumerate() {
            while used[i].get(lane).copied().unwrap_or(false) { lane += 1 }
            if lane >= cap { hidden[i] += 1; continue }
            let row = Rect { x: r.x + z.pad, y: r.y + z.top + lane as f32 * z.line, w: r.w - z.pad * 2.0, h: z.line };
            item(pen, e, (Hit::Item(d, n), Hit::Check(d, n)), row, detail == Detail::Full, faded(d), z);
            shown[i] += 1;
            lane += 1;
        }
        // Date line, in order of priority: date, holiday name, +n, solar term, lunar date.
        let label = d.day().to_string();
        let nw = pen.m.width(&label, z.num, Weight::SemiBold);
        let mut ink = ink_of(d);
        let mut x = r.x + z.pad;
        if d == c.today {
            let nh = (z.num * 1.4).round();
            pen.out.push(Shape::Fill { rect: Rect { x: x - 3.0 * s, y: r.y + ((z.top - nh) / 2.0).round(), w: nw + 6.0 * s, h: nh }, ink: today_fill(ink), radius: 3.0 * s, faded: false });
            ink = on_today(ink);
        }
        pen.text(x, r.y, z.top, &label, z.num, Weight::SemiBold, ink, faded(d));
        x += label_w(pen, d) + sep;
        let mut right = r.right() - z.pad;
        let mut left = z.room - label_w(pen, d) - sep;
        if let Some(k) = &info(d).duty {
            let more = if hidden[i] > 0 { pen.m.width(&format!("+{}", hidden[i]), z.small, Weight::SemiBold) + sep } else { 0.0 };
            // Closer to +n before it becomes a stripe
            let tight = if inline[i] { 0.0 } else { left - more + sep / 2.0 };
            let names = [(2, &k.name), (1, &k.short)].map(|(stage, n)| (stage, n, chip(pen.m, n, z)));
            match names.into_iter().find(|(stage, _, w)| duties.stage >= *stage && *w <= (left - more).max(tight)) {
                Some((_, name, w)) => {
                    let tall = (z.small * 1.5).round();
                    let rect = Rect { x, y: r.y + ((z.top - tall) / 2.0).round(), w, h: tall };
                    pen.out.push(Shape::Fill { rect, ink: Ink::Duty(k.color), radius: 3.0 * s, faded: faded(d) });
                    pen.text(x + EDGE * s, rect.y, tall, name, z.small, Weight::SemiBold, Ink::White, faded(d));
                    x += w + sep;
                }
                None => stripe(pen, &r, (2.0 * s).floor().max(1.0), k.color, faded(d)),
            }
        }
        // As if the widest name was there, so that nothing goes when the window grows and the name comes
        left -= duties.room;
        if let (Some(name), true) = (&info(d).holiday, inline[i]) {
            let w = pen.text(x, r.y, z.top, name, z.small, Weight::SemiBold, Ink::Red, faded(d)) + sep;
            (x, left) = (x + w, left - w);
        }
        if hidden[i] > 0 {
            let more = format!("+{}", hidden[i]);
            let w = pen.m.width(&more, z.small, Weight::SemiBold);
            pen.text(right - w, r.y, z.top, &more, z.small, Weight::SemiBold, Ink::Accent, faded(d));
            (right, left) = (right - w - sep, left - w - sep);
        }
        if let Some(term) = &info(d).term && pen.m.width(term, z.small, Weight::SemiBold) <= left {
            left -= pen.text(x, r.y, z.top, term, z.small, Weight::SemiBold, Ink::Accent, faded(d)) + sep;
        }
        if let (Some(moon), true) = (&info(d).lunar, lunar) {
            let w = pen.m.width(moon, z.small, Weight::Regular);
            if w <= left { pen.text(right - w, r.y, z.top, moon, z.small, Weight::Regular, Ink::Sub, faded(d)); }
        }
        days.push(Placed { date: d, rect: r, shown: shown[i], hidden: hidden[i] });
    }
}

/// Colour of a duty along the lower edge of a day.
fn stripe(pen: &mut Pen, r: &Rect, h: f32, color: u8, faded: bool) {
    // Clear of the round corners
    let side = (r.w * 0.08).round();
    pen.out.push(Shape::Fill { rect: Rect { x: r.x + side, y: r.bottom() - h, w: r.w - side * 2.0, h }, ink: Ink::Duty(color), radius: 0.0, faded });
}

/// One entry.
#[allow(clippy::too_many_arguments)]
fn item(pen: &mut Pen, e: &Item, (whole, check): (Hit, Hit), row: Rect, time: bool, faded: bool, z: &Size) {
    let s = z.s;
    let mut x = row.x;
    let mut strike = false;
    pen.hits.push((row, whole));
    if let Kind::Todo { .. } = e.kind { pen.hits.push((Rect { w: (z.body * 0.92 + 5.0 * s).round().min(row.w), ..row }, check)) }
    match e.kind {
        Kind::Event => {
            let (bw, bh) = ((3.0 * s).round(), (z.body * 1.05).round());
            pen.out.push(Shape::Fill { rect: Rect { x, y: row.y + ((row.h - bh) / 2.0).round(), w: bw, h: bh }, ink: Ink::Palette(e.color), radius: 1.0 * s, faded });
            x += bw + (5.0 * s).round();
        }
        Kind::Todo { done } => {
            let k = (z.body * 0.92).round();
            pen.out.push(Shape::Check { rect: Rect { x, y: row.y + ((row.h - k) / 2.0).round(), w: k, h: k }, done, faded, on_bar: false });
            x += k + (5.0 * s).round();
            strike = done;
        }
    }
    if let (Some((hour, minute)), true) = (e.time, time) {
        x += pen.text(x, row.y, row.h, &format!("{hour:02}:{minute:02}"), z.small, Weight::Regular, Ink::Sub, faded) + 5.0 * s;
    }
    if let Some((text, w)) = fit(pen.m, &e.title, z.body, Weight::Regular, row.right() - x) {
        pen.out.push(Shape::Text { rect: Rect { x, y: row.y, w, h: row.h }, text, px: z.body, weight: Weight::Regular, ink: if strike { Ink::Sub } else { Ink::Normal }, faded, strike });
    }
}

/// List of entries from today on. Only days with an entry or a holiday are listed.
fn agenda(pen: &mut Pen, c: &Content, o: &Options, area: Rect, z: &Size) -> Vec<Placed> {
    let s = z.s;
    pen.out.push(Shape::Panel { rect: area, tone: Tone::Cell });
    let pad = (8.0 * s).round();
    let col = pen.m.width("30", z.num, Weight::SemiBold) + 4.0 * s + pen.m.width("일", z.small, Weight::Regular) + 10.0 * s;
    let first = Date::new(c.year, c.month, 1).expect("the 1st exists");
    let from = if c.today.ymd().0 == c.year && c.today.month() == c.month { c.today } else { first };
    // A column for duties, at most a quarter of the width
    let names: HashSet<&Duty> = c.info.values().filter_map(|i| i.duty.as_ref()).collect();
    let most = (area.w * 0.25).round();
    let duty_w = names.iter().map(|d| chip(pen.m, &d.name, z)).filter(|w| *w <= most).chain(names.iter().map(|d| chip(pen.m, &d.short, z))).fold(0.0, f32::max);
    let col_with = col + duty_w + 7.0 * s;
    let show = !names.is_empty() && area.w - pad * 2.0 - col_with >= z.body * 7.0;
    let col = if show { col_with } else { col };
    let mut y = area.y + (5.0 * s).round();
    let bottom = area.bottom() - (3.0 * s).round();
    let mut days = Vec::new();
    let mut month = from.month();
    for n in 0..62 {
        let d = from.add(n);
        let holiday = c.info.get(&d).and_then(|i| i.holiday.clone());
        let mut lines: Vec<(Item, (Hit, Hit))> = c.spans.iter().enumerate().filter(|(_, p)| p.covers(d))
            .map(|(n, p)| (Item { title: p.title.clone(), time: p.time.filter(|_| p.from == d), kind: p.kind, color: p.color }, (Hit::Span(d, n), Hit::SpanCheck(d, n)))).collect();
        lines.extend(c.items.get(&d).into_iter().flatten().cloned().enumerate().map(|(n, e)| (e, (Hit::Item(d, n), Hit::Check(d, n)))));
        let extra = usize::from(holiday.is_some());
        let duty = c.info.get(&d).and_then(|i| i.duty.as_ref());
        // Today always, and the duty of tomorrow
        if lines.is_empty() && extra == 0 && d != c.today && !(show && duty.is_some() && d == c.today.add(1)) { continue }
        // A line with the month separates days of different months.
        let turned = d.month() != month;
        let room = (((bottom - y) / z.line).floor().max(0.0) as usize).saturating_sub(usize::from(turned));
        if room == 0 { break }
        if turned {
            month = d.month();
            pen.text(area.x + pad, y, z.line, &format!("{month}월"), z.small, Weight::SemiBold, Ink::Sub, false);
            y += z.line;
        }
        let rows = (lines.len() + extra).max(1).min(room);
        let label = d.day().to_string();
        let ink = day_ink(d, holiday.is_some(), o);
        let nw = pen.text(area.x + pad, y, z.line, &label, z.num, Weight::SemiBold, ink, false);
        pen.text(area.x + pad + nw + 4.0 * s, y, z.line, WEEKDAYS[d.weekday() as usize], z.small, Weight::Regular, if ink == Ink::Normal { Ink::Sub } else { ink }, false);
        if d == c.today {
            pen.out.push(Shape::Fill { rect: Rect { x: area.x, y, w: (3.0 * s).round(), h: rows as f32 * z.line }, ink: Ink::Accent, radius: 0.0, faded: false });
        }
        let x = area.x + pad + col;
        if let Some(k) = duty.filter(|_| show) {
            let name = if chip(pen.m, &k.name, z) <= duty_w { &k.name } else { &k.short };
            let tall = (z.small * 1.5).round().min(z.line);
            let rect = Rect { x: x - duty_w - 7.0 * s, y: y + ((z.line - tall) / 2.0).round(), w: chip(pen.m, name, z), h: tall };
            pen.out.push(Shape::Fill { rect, ink: Ink::Duty(k.color), radius: 3.0 * s, faded: false });
            pen.text(rect.x + EDGE * s, rect.y, tall, name, z.small, Weight::SemiBold, Ink::White, false);
        }
        let max = area.right() - pad - x;
        let shown = rows.saturating_sub(extra).min(lines.len());
        let hidden = lines.len() - shown;
        let more = format!("+{hidden}");
        let more_w = if hidden > 0 { pen.m.width(&more, z.small, Weight::SemiBold) + 6.0 * s } else { 0.0 };
        if let Some(name) = &holiday
            && let Some((text, w)) = fit(pen.m, name, z.body, Weight::SemiBold, max - if rows == 1 { more_w } else { 0.0 }) {
                pen.out.push(Shape::Text { rect: Rect { x, y, w, h: z.line }, text, px: z.body, weight: Weight::SemiBold, ink: Ink::Red, faded: false, strike: false });
        }
        let wide = 8.0 * s + pen.m.width("00:00", z.small, Weight::Regular) + 5.0 * s + z.body * 4.6;
        for (i, (e, hits)) in lines.iter().take(shown).enumerate() {
            let last = i + extra + 1 == rows;
            let row = Rect { x, y: y + (i + extra) as f32 * z.line, w: max - if last { more_w } else { 0.0 }, h: z.line };
            item(pen, e, *hits, row, row.w >= wide, false, z);
        }
        let used = rows as f32 * z.line;
        if hidden > 0 {
            pen.text(area.right() - pad - more_w + 6.0 * s, y + used - z.line, z.line, &more, z.small, Weight::SemiBold, Ink::Accent, false);
        }
        days.push(Placed { date: d, rect: Rect { x: area.x, y, w: area.w, h: used }, shown, hidden });
        y += used + (5.0 * s).round();
    }
    days
}
