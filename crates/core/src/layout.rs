//! Decides what is drawn where, and at which text size, for any window size.
//!
//! Principles
//! - Text is never stretched. Every window size gets a fresh layout with real font sizes.
//! - The days lie on one sheet and are separated by thin lines, not by boxes.
//! - When space runs out the least important detail goes first: place or memo, number of the week, lunar date, solar term, time, title (colour dots).
//! - Red dates (Saturdays, Sundays, holidays) stay at the smallest size.
//! - Text is measured and only placed where it fits. No line is cut in half.
use crate::{art::corner, date::{Date, weeks_in_month}, duty::Duty, more::Sign, style::{Form, Style, Wash, Worn}};
use std::collections::{HashMap, HashSet};
use unicode_segmentation::UnicodeSegmentation;

pub const MIN_WIDTH: f32 = 180.0;
pub const MIN_HEIGHT: f32 = 140.0;
/// Smallest text on screen, in pixels at 100% scale.
pub const MIN_FONT: f32 = 10.0;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Weight { Regular, SemiBold, Bold, /// Numbers of the days, in the face of the theme.
    Day, /// Name of the month, in the face of the theme.
    Month, /// The year, in the face of the theme.
    Year }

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
pub enum Ink { Normal, Sub, Red, Blue, Accent, /// Words of the accent next to a date.
    Note, OnAccent, OnRed, White, /// What carries white text.
    Palette(u8), /// A dot or a mark in front of a title, in a colour that suits the sheet.
    Mark(u8), /// Mark of a duty, in a colour of the palette.
    Duty(u8), /// A mark in a colour of the user.
    Own(u32), /// Text in a colour of the user, on a day that may have a colour as well. Its lightness follows what is below it.
    Free(u32, Option<Wash>), /// The same in every theme.
    Rgb(u32) }
/// Colour of a whole day on the sheet.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tone { Outside, Today, Holiday }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon { Prev, Next, Search, Sync, Lock, Unlock, Settings, More, Close, /// Pages of the settings.
    Screen, Letters, Date, Entries, Duties, Controls, Data, About, /// What was read in a line.
    Add, Clock, Bell, Repeat, Flag, /// The details of an entry, and the trash.
    Link, Memo, Trash, Restore, /// The sheet of sticky paper.
    Sticker, /// Colours and a sticker for a day.
    Palette, Smile }

#[derive(Clone, PartialEq, Debug)]
pub enum Shape {
    /// A name in its own typeface, as large as the others next to it.
    Sample { rect: Rect, text: String, px: f32, face: crate::typeface::Sample, ink: Ink },
    /// The one sheet everything lies on.
    Sheet { rect: Rect },
    /// What the theme draws on the sheet, with the lower end of the header and the upper end of the days.
    Scene { rect: Rect, head: f32, grid: f32 },
    /// Below a day that has a card, or below the list.
    Card { rect: Rect },
    /// Keeps a button apart from what the theme draws there.
    Plate { rect: Rect, icon: Icon },
    Tint { rect: Rect, tone: Tone },
    /// The colour of a day that the user chose.
    Wash { rect: Rect, wash: Wash, faded: bool },
    /// The sticker of a day, or one that can be chosen. `faint` = behind the text.
    Sticker { rect: Rect, text: String, faint: bool },
    /// A thin line between days or weeks.
    Rule { rect: Rect },
    /// Mark around the number of today, in the way of the theme.
    Today { rect: Rect, ink: Ink },
    Fill { rect: Rect, ink: Ink, radius: f32, faded: bool },
    /// Light colour behind the title of an entry for the whole day.
    Band { rect: Rect, ink: Ink, faded: bool },
    /// Colour of the user behind a title, or behind the `whole` line of it.
    Paper { rect: Rect, color: u32, faded: bool, whole: bool },
    /// An entry over several days. `open` = it goes on before or after this week.
    Bar { rect: Rect, color: u32, faded: bool, open: (bool, bool) },
    Text { rect: Rect, text: String, px: f32, weight: Weight, ink: Ink, faded: bool, strike: bool },
    /// `on` = colour of the text next to it, when it lies on a colour.
    Check { rect: Rect, done: bool, faded: bool, on: Option<u32> },
    /// Stands for a title that is hidden.
    Veil { rect: Rect, faded: bool },
    /// The picture of an entry in front of its title.
    Sign { rect: Rect, sign: Sign, ink: Ink, faded: bool },
    Icon { rect: Rect, icon: Icon, ink: Ink },
    Outline { rect: Rect, ink: Ink, line: f32, radius: f32 },
    /// The lower right corner of a sheet, turned up.
    Fold { rect: Rect, ink: Ink },
    /// Behind a button of what is switched on.
    Lit { rect: Rect },
    /// A picture that was drawn before, by its position.
    Picture { rect: Rect, n: usize },
}

/// How today is marked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Today { Block, Seal, Ring, Underline, Pen }
impl Today {
    /// The number stands on the colour of the mark.
    pub fn solid(self) -> bool { matches!(self, Today::Block | Today::Seal) }
}
/// What a theme changes in the layout.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look { pub today: Today, /// Lines between the days of a week as well.
    pub columns: bool, /// Large numbers, as on a wall calendar.
    pub large: bool, /// Corners of the sheet, at 100%.
    pub radius: f32, /// Every day lies on a card of its own, without lines.
    pub cards: bool, /// Room for a frame above, at both sides and below, at 100%.
    pub margin: [f32; 3], /// Width of a drawing in the upper right corner, at 100%.
    pub corner: f32 }
pub const LOOK: Look = Look { today: Today::Block, columns: false, large: false, radius: 10.0, cards: false, margin: [0.0; 3], corner: 0.0 };
impl Default for Look { fn default() -> Self { LOOK } }

/// Which days show their lunar date.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Moon { Off, /// The first and the fifteenth of a lunar month, and today.
    Main, All }

#[derive(Clone, Debug, Default)]
pub struct DayInfo { pub holiday: Option<String>, pub term: Option<String>, pub lunar: Option<String>, pub duty: Option<Duty>, pub wash: Option<Wash>, pub sticker: String }
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Kind { #[default] Event, Todo { done: bool } }
#[derive(Clone, Debug, Default)]
pub struct Item { pub title: String, /// (hour, minute)
    pub time: Option<(u8, u8)>, pub kind: Kind, pub color: u8, pub style: Style, pub sign: Option<Sign>,
    /// Days since it was to be done, on the day of today.
    pub late: i32,
    /// Place or memo, written below the title where a line is left.
    pub note: String }
impl Item {
    /// Its text begins with nothing in front of it.
    pub(crate) fn bare(&self) -> bool { self.kind == Kind::Event && self.style.worn(self.color) == Worn::Plain }
    /// What is done needs no line for its place.
    fn notes(&self) -> bool { !self.note.is_empty() && self.kind != Kind::Todo { done: true } }
}
/// An entry that covers several days.
#[derive(Clone, Debug)]
pub struct Span { pub title: String, pub(crate) from: Date, pub(crate) to: Date, pub time: Option<(u8, u8)>, pub kind: Kind, pub color: u8, pub style: Style, pub sign: Option<Sign> }
impl Span {
    pub(crate) fn bare(&self) -> bool { self.kind == Kind::Event && self.style.worn(self.color) == Worn::Plain }
    /// Start and end may be given in either order.
    pub fn new(title: &str, a: Date, b: Date, color: u8) -> Span { Span { title: title.into(), from: a.min(b), to: a.max(b), time: None, kind: Kind::Event, color, style: Style::default(), sign: None } }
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
/// Text sizes that were chosen on top of `Frame::text`. 1.0 = normal.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sizes { /// The name of the month and the year.
    pub month: f32, /// The numbers of the days.
    pub day: f32, /// Entries, and everything else.
    pub body: f32 }
impl Default for Sizes { fn default() -> Self { Sizes { month: 1.0, day: 1.0, body: 1.0 } } }
#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub sizes: Sizes,
    pub week_start: u32,
    /// Number of weeks shown. `None` = automatic.
    pub weeks: Option<u32>,
    pub lunar: Moon,
    /// Days before today are dimmed.
    pub dim_past: bool,
    /// Number of the week at its first day.
    pub week_numbers: bool,
    pub look: Look,
    /// Blue Saturdays. Red like Sundays by default.
    pub saturday_blue: bool,
    /// Buttons at the right end of the header. The last one stays when there is no room for all.
    pub icons: &'static [Icon],
    /// First visible week of the month when not all weeks fit. `None` = the week of today.
    pub skip: Option<u32>,
    /// First visible day and number of weeks, for weeks that do not begin with the month. Goes before `weeks` and `skip`.
    pub start: Option<(Date, u32)>,
    /// First day of the list below the grid, which is then always in it. `None` = today, or the first of the month.
    pub list_from: Option<Date>,
    /// Titles are hidden. Times and colours stay.
    pub veil: bool,
    /// The button for the sticker shows that it is there.
    pub lit: bool,
}
impl Default for Options {
    fn default() -> Self { Options { sizes: Sizes::default(), week_start: 0, weeks: None, lunar: Moon::Main, dim_past: true, week_numbers: false, look: Look::default(), saturday_blue: false, icons: &[Icon::Sticker, Icon::Search, Icon::Lock, Icon::Settings, Icon::More], skip: None, start: None, list_from: None, veil: false, lit: false } }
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
    /// The name of the month and the year.
    Month,
    /// The button for a new entry on the day under the mouse.
    Add(Date),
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
pub struct Placed { pub date: Date, pub rect: Rect, pub shown: usize, pub hidden: usize, /// Places and memos below titles.
    pub notes: usize }
#[derive(Clone, Debug)]
pub struct Layout { pub shapes: Vec<Shape>, pub detail: Detail, pub weeks: u32, /// Weeks that were asked for. Fewer are shown when they do not fit.
    pub want: u32, pub list: bool, pub days: Vec<Placed>, /// Days placed in the list below the grid.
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
            .or_else(|| self.day_at(x, y).map(|d| Hit::Day(d.date)))
    }
    pub fn day_at(&self, x: f32, y: f32) -> Option<&Placed> {
        self.days.iter().chain(&self.agenda).find(|d| { let r = &d.rect; x >= r.x && x < r.right() && y >= r.y && y < r.bottom() })
    }
    /// Frames a day.
    pub fn mark(&mut self, d: Date, scale: f32) {
        for p in self.days.iter().chain(&self.agenda).filter(|p| p.date == d) { self.shapes.push(outline(p.rect, scale)) }
    }
    /// Frames entries that were picked.
    pub fn pick(&mut self, on: impl Fn(Hit) -> bool, scale: f32) {
        let by = (2.0 * scale).round();
        let rects: Vec<Rect> = self.hits.iter().filter(|h| on(h.1)).map(|(r, _)| Rect { x: r.x - by, w: r.w + by * 2.0, ..*r }).collect();
        self.shapes.extend(rects.into_iter().map(|r| outline(r, scale)));
    }
    /// Where a button is, also when it is not drawn.
    pub fn button(&self, h: Hit) -> Option<Rect> { self.hits.iter().find(|b| b.1 == h).map(|b| b.0) }
    /// Leaves out the buttons that are only needed with the mouse. The lock stays while it is closed, and the cloud while something is wrong.
    pub fn rest(&mut self, look: &Look, s: f32) {
        let stays = |i: &Icon| matches!(i, Icon::Prev | Icon::Next | Icon::Lock | Icon::Add) || (*i == Icon::Sync && look.corner <= 0.0);
        self.shapes.retain(|s| !matches!(s, Shape::Lit { .. }) && !matches!(s, Shape::Icon { icon, .. } | Shape::Plate { icon, .. } if !stays(icon)));
        // The lock stands beside the drawing in the corner, not on it
        if look.corner <= 0.0 { return }
        let Some(Shape::Sheet { rect: sheet }) = self.shapes.first() else { return };
        let to = (sheet.w - corner(look, sheet.w, s)).round();
        self.shapes.retain(|s| !matches!(s, Shape::Plate { .. }));
        let Some(i) = self.shapes.iter().position(|s| matches!(s, Shape::Icon { icon: Icon::Lock, .. })) else { return };
        let Shape::Icon { rect, .. } = &mut self.shapes[i] else { return };
        rect.x = to - rect.w;
        let (r, head) = (*rect, self.head);
        // Without room it is seen when the mouse comes
        let over = |o: &Rect| o.y < head && o.x < r.right() && r.x < o.right() && o.y < r.bottom() && r.y < o.bottom();
        if self.shapes.iter().any(|s| matches!(s, Shape::Text { rect, .. } | Shape::Icon { rect, icon: Icon::Prev | Icon::Next, .. } if over(rect))) { self.shapes.remove(i); }
    }
    /// Shows that the mouse is on a day: a frame, and a button for a new entry where the line of the date has room.
    pub fn point_at(&mut self, d: Date, s: f32) {
        let Some(p) = self.days.iter().chain(&self.agenda).find(|p| p.date == d).map(|p| p.rect) else { return };
        self.shapes.push(outline(p, s));
        // Its line in the list belongs to it
        if self.days.iter().any(|p| p.date == d) { for p in self.agenda.iter().filter(|p| p.date == d) { self.shapes.push(outline(p.rect, s)) } }
        if self.detail == Detail::Dots || !self.days.iter().any(|p| p.date == d) { return }
        let inside = |r: &Rect| r.x >= p.x - 0.6 && r.right() <= p.right() + 0.6 && r.y >= p.y - 0.6 && r.bottom() <= p.bottom() + 0.6;
        let line = self.shapes.iter().find_map(|k| match k { Shape::Text { rect, weight: Weight::Day, .. } if inside(rect) => Some(*rect), _ => None });
        let Some(line) = line else { return };
        // To the left of the number of hidden entries
        let more = self.shapes.iter().filter_map(|k| match k { Shape::Text { rect, text, ink: Ink::Note, .. } if inside(rect) && rect.y == line.y && text.starts_with('+') => Some(rect.x - 5.0 * s), _ => None });
        let right = more.fold(p.right() - 4.0 * s, f32::min).round();
        let k = (20.0 * s).round().min(line.h - 2.0 * s.floor().max(1.0)).floor();
        let button = Rect { x: right - k, y: line.y + ((line.h - k) / 2.0).round(), w: k, h: k };
        let near = |r: &Rect| r.right() > button.x - 2.0 * s && r.x < button.right() && r.bottom() > button.y && r.y < button.bottom();
        let beside = |k: &Shape| matches!(k, Shape::Text { rect, ink: Ink::Sub, weight: Weight::Regular, .. } if inside(rect) && rect.y == line.y && near(rect));
        // Only the lunar date and the number of the week make way for it
        if self.shapes.iter().any(|k| !beside(k) && matches!(k, Shape::Text { rect, .. } | Shape::Fill { rect, .. } | Shape::Today { rect, .. } if inside(rect) && near(rect))) { return }
        self.shapes.retain(|k| !beside(k));
        self.shapes.push(Shape::Fill { rect: button, ink: Ink::Accent, radius: 3.0 * s, faded: false });
        self.shapes.push(Shape::Icon { rect: button, icon: Icon::Add, ink: Ink::OnAccent });
        self.hits.push((button, Hit::Add(d)));
    }
    /// A button for the first entry of all, below the date of an empty day.
    pub fn invite(&mut self, d: Date, s: f32, m: &dyn Measure) {
        let Some(p) = self.days.iter().find(|p| p.date == d && self.detail != Detail::Dots && p.shown + p.hidden == 0).map(|p| p.rect) else { return };
        let (px, pad) = (self.body_px, (6.0 * s).round());
        let (w, h) = ((m.width("+ 추가", px, Weight::SemiBold) + pad * 2.0).ceil(), (px * 1.7).round());
        let mut r = Rect { x: (p.x + 5.0 * s).round(), y: p.y, w, h };
        // Below everything that stands there
        while let Some(end) = self.shapes.iter().filter_map(|k| match k {
            Shape::Text { rect, .. } | Shape::Fill { rect, .. } | Shape::Today { rect, .. } | Shape::Band { rect, .. } | Shape::Paper { rect, .. } | Shape::Sticker { rect, .. } | Shape::Bar { rect, .. } if rect.x < r.right() && r.x < rect.right() && rect.y < r.bottom() && r.y < rect.bottom() => Some(rect.bottom()), _ => None,
        }).reduce(f32::max) { r.y = (end + 2.0 * s).ceil() }
        if r.right() > p.right() - 3.0 * s || r.bottom() > p.bottom() - 3.0 * s { return }
        self.shapes.push(Shape::Outline { rect: r, ink: Ink::Accent, line: s.max(1.0), radius: 4.0 * s });
        self.shapes.push(Shape::Text { rect: Rect { x: r.x + pad, w: w - pad * 2.0, ..r }, text: "+ 추가".into(), px, weight: Weight::SemiBold, ink: Ink::Accent, faded: false, strike: false });
        self.hits.push((r, Hit::Add(d)));
    }
    /// Whether a day has entries or a name that cannot be read anywhere in the window.
    pub fn hides(&self, d: Date, c: &Content) -> bool {
        if self.agenda.iter().any(|p| p.date == d && p.hidden == 0) { return false }
        self.days.iter().any(|p| p.date == d && (p.hidden > 0 || (self.detail == Detail::Dots && (p.shown > 0 || c.info.get(&d).is_some_and(|i| i.holiday.is_some())))))
    }
    /// Adds an entry that is being dragged: a label next to the mouse and a frame around the days it would cover.
    pub fn carry(&mut self, f: Frame, m: &dyn Measure, title: &str, (back, ink): (u32, u32), at: (f32, f32), to: Option<(Date, Date)>) {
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
        self.shapes.push(Shape::Fill { rect, ink: Ink::Rgb(back), radius: 3.0 * s, faded: false });
        self.shapes.push(Shape::Text { rect: Rect { x: rect.x + inset, w: tw, ..rect }, text, px, weight: Weight::SemiBold, ink: Ink::Rgb(ink), faded: false, strike: false });
    }
}

pub fn outline(rect: Rect, s: f32) -> Shape { Shape::Outline { rect, ink: Ink::Accent, line: (2.0 * s).round(), radius: 4.0 * s } }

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

pub(crate) struct Pen<'a> { pub m: &'a dyn Measure, pub veil: bool, pub out: Vec<Shape>, pub hits: Vec<(Rect, Hit)> }
impl Pen<'_> {
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, x: f32, y: f32, h: f32, text: &str, px: f32, weight: Weight, ink: Ink, faded: bool) -> f32 {
        let w = self.m.width(text, px, weight);
        self.out.push(Shape::Text { rect: Rect { x, y, w, h }, text: text.into(), px, weight, ink, faded, strike: false });
        w
    }
    /// Stands for a title of this width.
    pub fn hide(&mut self, x: f32, y: f32, h: f32, w: f32, px: f32, faded: bool) {
        let tall = (px * 0.62).round();
        self.out.push(Shape::Veil { rect: Rect { x: x.round(), y: y + ((h - tall) / 2.0).round(), w: w.floor().max(1.0), h: tall }, faded });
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
/// Colours of the mark of today and of the number. A mark that is filled is red on a red day, otherwise the number stays red.
fn today_inks(ink: Ink, look: &Look) -> (Ink, Ink) {
    match (look.today.solid(), ink) {
        (true, Ink::Normal) => (Ink::Accent, Ink::OnAccent),
        (true, ink) => (ink, Ink::OnRed),
        (false, ink) => (Ink::Accent, ink),
    }
}
/// The lunar date as it is written on a day, if it belongs there.
pub(crate) fn moon(d: Date, info: &DayInfo, today: Date, o: &Options) -> Option<String> {
    let l = info.lunar.as_ref()?;
    match o.lunar {
        Moon::Off => None,
        Moon::All => Some(l.clone()),
        Moon::Main => (d == today || matches!(l.rsplit('.').next(), Some("1" | "15"))).then(|| format!("음 {l}")),
    }
}
/// What is done goes behind what is not. The numbers stay those of `Content`.
pub(crate) fn in_order(items: &[Item]) -> Vec<(usize, &Item)> {
    let mut all: Vec<_> = items.iter().enumerate().collect();
    all.sort_by_key(|(_, e)| e.kind == Kind::Todo { done: true });
    all
}
pub const WEEKDAYS: [&str; 7] = ["일", "월", "화", "수", "목", "금", "토"];

/// Width of a day from which on pictures stand before titles. Below it the title needs the room.
const SIGNED: f32 = 88.0;
/// Room around the name of a duty.
const EDGE: f32 = 4.0;
fn chip(m: &dyn Measure, name: &str, z: &Size) -> f32 { m.width(name, z.small, Weight::SemiBold) + EDGE * 2.0 * z.s }

/// Sizes used in one window, in physical pixels.
struct Size { s: f32, body: f32, small: f32, num: f32, line: f32, pad: f32,
    /// Height of the line with the date. It is compared as it is and drawn at whole pixels.
    top: f32,
    /// Size of the numbers in the list, and the largest above dots.
    list_num: f32, dot_num: f32,
    /// Size of the text next to the name of the month, which is larger.
    month: f32,
    /// Size that the numbers can reach at this width, not rounded. What fits next to them is decided with it.
    wide: f32,
    /// Width for text in a day, a little less than the narrowest day has. It grows with every pixel of the window,
    /// unlike the days, which are rounded to whole pixels. What fits is decided with it, so that nothing comes and goes.
    room: f32 }

fn ramp(v: f32, from: f32, to: f32) -> f32 { ((v - from) / (to - from)).clamp(0.0, 1.0) }

/// Grid that follows from the text size `base`.
struct Grid { z: Size, head: f32, wd_h: f32, grid_y: f32, avail: f32, min_cell: f32, rows: u32, cell: f32 }
/// `t` = sizes of the text. Widths at a size of 1: `digit` = two digits of a day, `more` = +99.
#[allow(clippy::too_many_arguments)]
fn grid(base: f32, t: Sizes, (digit, more): (f32, f32), s: f32, w: f32, h: f32, want: u32, large: bool) -> Grid {
    let dip = |v: f32, t: f32| ((v * t * 2.0).round() / 2.0).max(MIN_FONT) * s;
    let (body, month, n) = (dip(base, t.body), dip(base, t.month), t.day);
    // Grows slowly with the day, so that a wider one always has more room inside
    let edge = (4.0 + ramp(w / 7.0 / s, 60.0, 130.0) * 5.0) * s;
    // The numbers follow the width of a day alone, so that they never push anything aside when the text grows
    let half = |v: f32| (v / s * 2.0).floor() / 2.0 * s;
    let room = w / 7.0 - edge * 2.0 - 2.0;
    let small = dip((base - 1.0).max(11.0), t.body);
    // Large digits leave room for +99 next to them
    let most_wide = ((room - 6.0 * s - (small * more).max(4.0 * s)) / digit).max(MIN_FONT * s);
    let wide = ((11.0 + w / 7.0 / s * 0.035).clamp(11.0, 17.0) * n * s).min(most_wide);
    let (num, dot_num, line) = (half(wide).max(MIN_FONT * s), dip(14.0, n), (body * 1.6).round());
    let mut z = Size {
        s, body, num, dot_num, month, wide: wide.max(MIN_FONT * s), room, line,
        // The list has lines of the height that its text needs
        list_num: dot_num.min(line / 1.22),
        small,
        // As high as the largest number needs it, so that a wider window never loses a line
        top: (body * 2.2).max(17.0 * n * s * 1.4),
        pad: edge.round(),
    };
    // Depends on the height only
    let head = (body.max(month) * (2.3 + ramp(h / s, 200.0, 320.0) * 0.6 + ramp(h / s, 440.0, 640.0) * 0.9)).round();
    let wd_h = (body * 1.7).round();
    let grid_y = head + wd_h;
    let avail = h - grid_y;
    let min_cell = (dot_num * 1.4 + 8.0 * s).round();
    // When the month does not fit, fewer weeks are shown instead of smaller text.
    let rows = want.min(((avail / min_cell).floor() as u32).max(1));
    let cell = avail / rows as f32;
    if large {
        // The height of the line follows the height of the day, more slowly than it, so that a higher day never loses a line.
        // A narrow day only gets smaller numbers.
        let (most, narrow) = (34.0 * n * s, ((17.0 * n + (w / 7.0 / s - 62.0 * n).max(0.0) * 0.42) * s).min(most_wide));
        let high = (cell * 0.3).min(most);
        z.top = z.top.max(high * 1.12 + 7.0 * s);
        z.num = half(high.min(narrow)).max(num);
        z.wide = z.wide.max(most.min(narrow));
    }
    Grid { z, head, wd_h, grid_y, avail, min_cell, rows, cell }
}

/// The size without the frame of a theme, and where that part begins. The frame gives way in a very small window.
pub(crate) fn within(f: Frame, look: &Look) -> (Frame, (f32, f32)) {
    let s = f.scale;
    let one = |size: i32, least: f32, before: f32, after: f32| {
        let (least, before, after) = ((least * s).round(), (before * s).round(), (after * s).round());
        let size = (size as f32).max(least);
        let inner = if size - least >= before + after { size - before - after } else { least };
        (inner as i32, if before + after > 0.0 { ((size - inner) * before / (before + after)).floor() } else { 0.0 })
    };
    let ((w, x), (h, y)) = (one(f.w, MIN_WIDTH, look.margin[1], look.margin[1]), one(f.h, MIN_HEIGHT, look.margin[0], look.margin[2]));
    (Frame { w, h, ..f }, (x, y))
}
impl Shape {
    fn rect_mut(&mut self) -> &mut Rect {
        use Shape::*;
        match self {
            Sheet { rect } | Scene { rect, .. } | Card { rect } | Plate { rect, .. } | Tint { rect, .. } | Wash { rect, .. } | Sticker { rect, .. } | Rule { rect } | Today { rect, .. } | Fill { rect, .. } | Band { rect, .. } | Paper { rect, .. } | Bar { rect, .. }
            | Text { rect, .. } | Check { rect, .. } | Veil { rect, .. } | Sign { rect, .. } | Icon { rect, .. } | Outline { rect, .. } | Fold { rect, .. } | Lit { rect } | Picture { rect, .. } | Sample { rect, .. } => rect,
        }
    }
}
impl Layout {
    /// Moves everything that is on the sheet, whose own size is `whole`.
    pub(crate) fn shift(&mut self, by: (f32, f32), whole: Rect) {
        let to = |r: &mut Rect| { r.x += by.0; r.y += by.1 };
        for s in &mut self.shapes { match s { Shape::Sheet { rect } => *rect = whole, Shape::Scene { rect, head, grid } => { *rect = whole; *head += by.1; *grid += by.1 } s => to(s.rect_mut()) } }
        for d in self.days.iter_mut().chain(&mut self.agenda) { to(&mut d.rect) }
        for h in &mut self.hits { to(&mut h.0) }
        self.head += by.1;
    }
}

pub fn compose(f: Frame, c: &Content, o: &Options, m: &dyn Measure) -> Layout {
    let (inner, by) = within(f, &o.look);
    let mut l = place(inner, c, o, m);
    let whole = Rect { x: 0.0, y: 0.0, w: (f.w as f32).max((MIN_WIDTH * f.scale).round()), h: (f.h as f32).max((MIN_HEIGHT * f.scale).round()) };
    if (inner.w as f32, inner.h as f32) != (whole.w, whole.h) { l.shift(by, whole) }
    l
}
fn place(f: Frame, c: &Content, o: &Options, m: &dyn Measure) -> Layout {
    let s = f.scale;
    let (w, h) = ((f.w as f32).max(MIN_WIDTH * s).round(), (f.h as f32).max(MIN_HEIGHT * s).round());
    let month_weeks = weeks_in_month(c.year, c.month, o.week_start);
    let want = o.start.map(|s| s.1).or(o.weeks).unwrap_or(month_weeks).clamp(1, 8);

    // Text size from the width and height of a day, in steps of 0.5.
    // In a very narrow window showing the whole month comes before the chosen text size.
    let cell_w = w / 7.0 / s;
    let cell_h = h / s / (want as f32 + 1.0);
    let z = o.sizes;
    let sized = |least: f32| { let by = |part: f32| (f.text * part).clamp(0.5, 2.4).min(least); Sizes { month: by(z.month), day: by(z.day), body: by(z.body) } };
    let (t, tall) = (sized(cell_w / 25.0), sized(f32::MAX));
    let digit = (m.width("30", 100.0, Weight::Day).max(m.width("28", 100.0, Weight::Day)) / 100.0, m.width("+99", 100.0, Weight::SemiBold) / 100.0);
    const LEAST: f32 = 11.0;
    let base = (((10.5 + cell_w * 0.012).min(cell_h / 5.2)).clamp(LEAST, 14.5) * 2.0).round() / 2.0;
    let col = |i: usize| -> f32 { (i as f32 * w / 7.0).round() };
    let bar = (3.0 * s).round() + (5.0 * s).round();
    // Whether titles are shown is decided with the smallest text. Otherwise a larger window could grow the text and lose the titles.
    // The number of weeks depends on the height only.
    let shown = grid(LEAST, tall, digit, s, w, h, want, false).rows;
    let lines = |cell: f32, z: &Size| ((cell - z.top - 3.0 * s) / z.line).floor().max(0.0) as usize;
    let titled = |g: &Grid| shown == want && g.rows == want && lines(g.cell, &g.z) >= 1;
    let least = grid(LEAST, t, digit, s, w, h, shown, false);
    let cw = col(1);
    let full = |g: &Grid| g.z.room >= bar + m.width("00:00", g.z.small, Weight::Regular) + 5.0 * s + g.z.body * 4.6;
    let detail = if cw < 62.0 * s * t.body.max(t.day * 0.65).max(0.8) || !titled(&least) { Detail::Dots } else if full(&least) { Detail::Full } else { Detail::Titles };
    // Large numbers only where there are titles, and never at the cost of them
    let large = o.look.large && detail != Detail::Dots;
    let least = grid(LEAST, t, digit, s, w, h, shown, large);
    // Lunar dates are shown when the widest one fits next to the date, so that a month never has them only here and there.
    // Duties stand before them: a stripe, one letter, the whole name. This is the same for the whole month too.
    let widest = |short: bool, z: &Size| c.info.values().filter_map(|i| i.duty.as_ref()).map(|d| if short { &d.short } else { &d.name }).collect::<HashSet<_>>().into_iter().map(|n| chip(m, n, z)).fold(0.0, f32::max);
    let on_duty = c.info.values().any(|i| i.duty.is_some());
    let duty_w = |g: &Grid| if on_duty { widest(false, &g.z) + 6.0 * s } else { 0.0 };
    let number = |g: &Grid| m.width("30", g.z.wide, Weight::Day) + 10.0 * s;
    let duty = |g: &Grid| {
        let left = g.z.room - number(g);
        if !on_duty { 0 } else if left >= widest(false, &g.z) { 2 } else if left >= widest(true, &g.z) { 1 } else { 0u8 }
    };
    let longest = if o.lunar == Moon::All { "윤12.30" } else { "음 윤12.15" };
    let moonlit = |g: &Grid| g.z.room >= number(g) + duty_w(g) + m.width(longest, g.z.small, Weight::Regular);
    let lunar = o.lunar != Moon::Off && detail != Detail::Dots && moonlit(&least);
    // What stands next to a date, with or without +n, may only leave in a smaller window, never because the text grew.
    // The name of a holiday would go to the first line, the name of a duty would lose letters, a solar term would be gone.
    let beside = |g: &Grid, d: Date, words: &[(&str, Weight)]| {
        let day = m.width(&d.day().to_string(), g.z.wide, Weight::Day) + if d == c.today { 10.0 } else { 6.0 } * s;
        g.z.room - day - duty_w(g) >= words.iter().map(|(t, k)| m.width(t, g.z.small, *k) + 6.0 * s).sum::<f32>() - 6.0 * s
    };
    // The first four lines of a day matter more than larger text, which begins only where they fit
    const LINES: usize = 4;
    let crossed = |d: Date| c.spans.iter().any(|p| p.covers(d));
    let total = |d: Date| c.items.get(&d).map_or(0, Vec::len) + c.spans.iter().filter(|p| p.covers(d)).count();
    // With the lines for places and memos
    let full_lines = |d: Date| total(d) + if detail == Detail::Full { c.items.get(&d).map_or(0, |l| l.iter().filter(|e| e.notes()).count()) } else { 0 };
    // Only such a day can have more than its lines hold
    let busy = |d: Date, i: &DayInfo| crossed(d) || full_lines(d) + i.holiday.is_some() as usize > LINES;
    let named = |g: &Grid| c.info.iter().filter(|(d, _)| d.month() == c.month).all(|(d, i)| {
        let moon = moon(*d, i, c.today, o).filter(|_| lunar);
        fn bold(t: Option<&str>) -> Option<(&str, Weight)> { t.map(|t| (t, Weight::SemiBold)) }
        let keeps = |words: &[(&str, Weight)]| beside(g, *d, words) || !beside(&least, *d, words);
        let alone = |g: &Grid, name: &str| m.width(name, g.z.small, Weight::SemiBold) <= g.z.room;
        // The name of a holiday loses nothing in a line of its own, unless an entry needs that line
        if i.holiday.as_ref().is_some_and(|name| !alone(g, name) && alone(&least, name)) { return false }
        let (name, term, moon) = (bold(i.holiday.as_deref().filter(|_| busy(*d, i))), bold(i.term.as_deref()), moon.as_deref().map(|l| (l, Weight::Regular)));
        if name.is_none() && term.is_none() { return true }
        // All of it with a number that is wider than any
        if beside(g, *d, &[name, term, moon, bold(Some("+9999"))].into_iter().flatten().collect::<Vec<_>>()) { return true }
        // Digits differ in width, so every number that can stand there is tried
        let n = total(*d);
        let more: Vec<String> = if !busy(*d, i) { Vec::new() } else { (1..=n.min(9)).map(|k| format!("+{k}")).chain((n > 9).then(|| "+99".into())).chain((n > 99).then(|| "+999".into())).collect() };
        std::iter::once(None).chain(more.iter().map(|k| Some((k.as_str(), Weight::SemiBold)))).all(|k| [[name, k, None, None], [term, k, None, None], [name, k, term, None], [name, k, term, moon]].iter().all(|l| keeps(&l.iter().flatten().copied().collect::<Vec<_>>())))
    });
    // Where the name of a holiday has a line of its own, the entries of that day need one more. A bar moves with it, on all of its days.
    let extra = |g: &Grid| c.info.iter().filter(|(d, i)| d.month() == c.month && i.holiday.is_some()).any(|(d, i)| {
        let week = d.week_start(o.week_start);
        let full = if crossed(*d) { (0..7).any(|k| full_lines(week.add(k)) >= LINES) } else { full_lines(*d) >= LINES };
        let moon = moon(*d, i, c.today, o).filter(|_| lunar);
        let words = |l: &[Option<(&str, Weight)>]| beside(g, *d, &l.iter().flatten().copied().collect::<Vec<_>>());
        let name = i.holiday.as_deref().map(|n| (n, Weight::SemiBold));
        full && !(words(&[name, Some(("+99", Weight::SemiBold))]) && words(&[name, i.term.as_deref().map(|t| (t, Weight::SemiBold)), moon.as_deref().map(|t| (t, Weight::Regular))]))
    });
    let names: HashSet<&str> = c.info.values().filter_map(|i| i.duty.as_ref()).flat_map(|d| [&*d.name, &*d.short]).collect();
    let duties_stay = |g: &Grid| names.iter().all(|n| ["+9", "+99", "+999"].iter().all(|k| [("8", 6.0), ("30", 6.0), ("8", 10.0), ("30", 10.0)].iter().all(|(day, gap)| {
        let fits = |g: &Grid| g.z.room - m.width(day, g.z.wide, Weight::Day) - gap * s - m.width(k, g.z.small, Weight::SemiBold) - 3.0 * s >= chip(m, n, &g.z);
        fits(g) || !fits(&least)
    })));
    let most_lines = lines(least.cell, &least.z);
    let room = most_lines >= LINES;
    let fits = |g: &Grid| match detail { Detail::Dots => g.rows == shown, Detail::Titles => titled(g), Detail::Full => titled(g) && full(g) }
        && (detail == Detail::Dots || ((o.lunar == Moon::Off || moonlit(g)) && duty(g) >= duty(&least) && named(g) && duties_stay(g) && lines(g.cell, &g.z) >= if most_lines > LINES && extra(g) { LINES + 1 } else { LINES }));
    // Text grows only after the times and the lunar dates have come, as it would shrink again to make room for them
    let mut size = if detail != Detail::Full || !room { LEAST } else { base };
    let g = loop {
        let g = grid(size, t, digit, s, w, h, shown, large);
        if size <= LEAST || fits(&g) { break g }
        size -= 0.5;
    };
    let duties = Duties { stage: duty(&g), room: duty_w(&g) };
    let Grid { mut z, head, wd_h, grid_y, avail, min_cell, rows, mut cell, .. } = g;
    if detail == Detail::Dots { z.num = z.num.min(z.dot_num) }
    let body = z.body;
    let mut pen = Pen { m, veil: o.veil, out: vec![Shape::Sheet { rect: Rect { x: 0.0, y: 0.0, w, h } }, Shape::Scene { rect: Rect { x: 0.0, y: 0.0, w, h }, head, grid: grid_y }], hits: Vec::new() };
    header(&mut pen, c, o, w, head, &z);

    // Spare height becomes a list of entries below the grid. The days keep four lines and the name of a holiday.
    let most = if detail == Detail::Dots { (cw * 0.86).max(min_cell) } else { (cw * 1.05).max(z.top + z.line * 5.0 + 3.0 * s) }.ceil();
    let rest = avail - rows as f32 * most;
    // A chosen number of weeks asks for larger days instead.
    let list = rest >= z.line * 6.0 + z.pad && (o.weeks.is_none() || detail == Detail::Dots);
    if list {
        // Height the list does not need goes to the days.
        let enough = (z.line * 14.0).max(h * 0.3);
        let tall = (avail - enough) / rows as f32;
        cell = tall.min(if detail == Detail::Dots { most * 1.4 } else { f32::MAX }).max(most).round();
    }
    let row = |r: u32| (grid_y + r as f32 * cell).round();

    let first = Date::new(c.year, c.month, 1).expect("the 1st exists").week_start(o.week_start);
    let in_month = c.today.ymd().0 == c.year && c.today.month() == c.month;
    let last_skip = month_weeks.saturating_sub(rows);
    let this_week = if in_month { c.today.week_start(o.week_start).days_since(first) as u32 / 7 } else { 0 };
    let skip = o.skip.unwrap_or(this_week).min(last_skip);
    let start = o.start.map_or(first.add(skip as i32 * 7), |s| s.0.week_start(o.week_start));

    for i in 0..7 {
        let (x, wide) = (col(i), col(i + 1) - col(i));
        let d = start.add(i as i32);
        let ink = match day_ink(d, false, o) { Ink::Normal => Ink::Sub, k => k };
        let name = WEEKDAYS[d.weekday() as usize];
        let nw = m.width(name, z.small, Weight::SemiBold);
        let nx = if detail == Detail::Dots { x + ((wide - nw) / 2.0).max(0.0) } else { x + z.pad };
        pen.text(nx, head, wd_h, name, z.small, Weight::SemiBold, ink, false);
    }

    // Rounding makes rows differ by a pixel; the number of lines stays the same.
    let cap = lines(cell, &z);
    let mut days = Vec::new();
    for r in 0..rows {
        let y = row(r);
        let bottom = if r + 1 == rows && !list { h } else { row(r + 1) };
        let cells: Vec<Rect> = (0..7).map(|i| Rect { x: col(i), y, w: col(i + 1) - col(i), h: bottom - y }).collect();
        week(&mut pen, c, o, start.add(r as i32 * 7), &cells, cap, detail, lunar, &duties, &z, &mut days);
    }
    let below = if list {
        let y = row(rows);
        agenda(&mut pen, c, o, Rect { x: 0.0, y, w, h: h - y }, &z)
    } else { Vec::new() };
    Layout { shapes: pen.out, detail, weeks: rows, want, list, days, agenda: below, body_px: body, skip, last_skip, lunar, head, hits: pen.hits }
}

/// How duties are shown in this window.
struct Duties { /// 0 = a stripe, 1 = one letter, 2 = the name
    stage: u8, /// Room kept for the widest name
    room: f32 }

/// Header. The most important parts are placed first, as far as there is room.
fn header(pen: &mut Pen, c: &Content, o: &Options, w: f32, h: f32, z: &Size) {
    let s = z.s;
    let pad = z.pad.max((8.0 * s).round());
    let button = (h * 0.72).min(z.body * 2.2).round();
    // As high as the header would be for this size
    let mut big = (h * 0.58 * z.month / z.body.max(z.month)).min(z.month * 2.3).round();
    let title = format!("{}월", c.month);
    let mut title_w = pen.m.width(&title, big, Weight::Month);
    // A wide font in a narrow window
    let most = w - pad * 2.0 - 6.0 * s - button;
    if title_w > most { big = (big * most / title_w).floor(); title_w = pen.m.width(&title, big, Weight::Month) }
    let year = c.year.to_string();
    let year_px = z.month.min(big);
    let year_w = pen.m.width(&year, year_px, Weight::Year) + 6.0 * s;
    let today_w = pen.m.width("오늘", z.body, Weight::Regular) + 8.0 * s;
    let count = o.icons.len().max(1);
    let mut left = w - pad * 2.0 - title_w - 6.0 * s - button;
    let mut take = |need: f32| { let ok = left >= need; if ok { left -= need } ok };
    let arrows = take(button * 2.0);
    let today = arrows && take(today_w);
    let show_year = today && take(year_w);
    let icons = show_year && take(button * (count - 1) as f32);
    let mut x = pad;
    if show_year {
        // On one line with the name of the month
        let down = ((big - year_px) * 0.36).max(0.0).min((h - year_px * 1.3) / 2.0).round();
        pen.text(x, down * 2.0, h - down * 2.0, &year, year_px, Weight::Year, Ink::Sub, false);
        x += year_w;
    }
    pen.text(x, 0.0, h, &title, big, Weight::Month, Ink::Normal, false);
    x += title_w + 6.0 * s;
    pen.hits.push((Rect { x: pad, y: 0.0, w: x - pad, h }, Hit::Month));
    let by = ((h - button) / 2.0).round();
    let icon = |pen: &mut Pen, x: f32, icon, ink| {
        let rect = Rect { x: x.round(), y: by, w: button, h: button };
        pen.out.push(Shape::Icon { rect, icon, ink });
        pen.hits.push((rect, Hit::Icon(icon)));
    };
    if arrows { icon(pen, x, Icon::Prev, Ink::Sub); x = x.round() + button; }
    if today { pen.text(x + 4.0 * s, 0.0, h, "오늘", z.body, Weight::Regular, Ink::Sub, false); pen.hits.push((Rect { x, y: by, w: today_w, h: button }, Hit::Today)); x += today_w; }
    if arrows { icon(pen, x, Icon::Next, Ink::Sub); x = x.round() + button; }
    if icons {
        // Some of the header stays free to move the window with
        let mut room = left - 70.0 * s;
        if o.look.corner > 0.0 { room = room.min(w - x - corner(&o.look, w, s) - if o.icons.contains(&Icon::Lock) { button } else { 0.0 } - 10.0 * s) }
        for (i, (name, n)) in c.ddays.iter().enumerate() {
            let Some((name, _)) = fit(pen.m, name, z.small, Weight::Regular, z.small * 11.0) else { continue };
            let tail = days_left(*n);
            let (nw, tw) = (pen.m.width(&name, z.small, Weight::Regular), pen.m.width(&tail, z.small, Weight::Bold));
            let (lead, between, tall) = ((if i == 0 { 10.0 } else { 9.0 } * s).round(), 5.0 * s, (z.small * 1.8).round());
            let wide = (nw + between + tw).ceil();
            if room < lead + wide { break }
            room -= lead + wide;
            let rect = Rect { x: x.round() + lead, y: ((h - tall) / 2.0).round(), w: wide, h: tall };
            pen.hits.push((rect, Hit::Dday(i)));
            if pen.veil { pen.hide(rect.x, rect.y, tall, nw, z.small, false) } else { pen.text(rect.x, rect.y, tall, &name, z.small, Weight::Regular, Ink::Sub, false); }
            pen.text(rect.x + nw + between, rect.y, tall, &tail, z.small, Weight::Bold, Ink::Accent, false);
            x = rect.right();
        }
        for (i, k) in o.icons.iter().enumerate() {
            let (x, on) = (w - pad / 2.0 - button * (count - i) as f32, *k == Icon::Sticker && o.lit);
            if on { let gap = s.round(); pen.out.push(Shape::Lit { rect: Rect { x: x.round() + gap, y: by + gap, w: button - gap * 2.0, h: button - gap * 2.0 } }) }
            if o.look.corner > 0.0 { pen.out.push(Shape::Plate { rect: Rect { x: x.round(), y: by, w: button, h: button }, icon: *k }) }
            icon(pen, x, *k, if on { Ink::Accent } else { Ink::Normal });
        }
    } else if let Some(k) = o.icons.last() {
        if o.look.corner > 0.0 { pen.out.push(Shape::Plate { rect: Rect { x: (w - pad / 2.0 - button).round(), y: by, w: button, h: button }, icon: if o.icons.len() > 1 { Icon::More } else { *k } }) }
        icon(pen, w - pad / 2.0 - button, if o.icons.len() > 1 { Icon::More } else { *k }, Ink::Normal);
    }
}

#[allow(clippy::too_many_arguments)]
fn week(pen: &mut Pen, c: &Content, o: &Options, start: Date, cells: &[Rect], cap: usize, detail: Detail, lunar: bool, duties: &Duties, z: &Size, days: &mut Vec<Placed>) {
    let s = z.s;
    let end = start.add(6);
    let none = DayInfo::default();
    let info = |d: Date| c.info.get(&d).unwrap_or(&none);
    let outside = |d: Date| d.month() != c.month || d.ymd().0 != c.year;
    let faded = |d: Date| outside(d) || (o.dim_past && d < c.today);
    let ink_of = |d: Date| day_ink(d, info(d).holiday.is_some(), o);
    let line = s.floor().max(1.0);
    if o.look.cards { pen.out.extend(cells.iter().map(|r| Shape::Card { rect: *r })) }
    for (i, rect) in cells.iter().enumerate() {
        let d = start.add(i as i32);
        // It takes the place of the other colours of a day
        if let Some(wash) = info(d).wash { pen.out.push(Shape::Wash { rect: Rect { x: rect.x + line, y: rect.y + line, w: rect.w - line * 2.0, h: rect.h - line * 2.0 }, wash, faded: faded(d) }); continue }
        let tone = if info(d).holiday.is_some() { Some(Tone::Holiday) } else if d == c.today && matches!(o.look.today, Today::Block | Today::Ring) { Some(Tone::Today) } else if outside(d) { Some(Tone::Outside) } else { None };
        if let Some(tone) = tone { pen.out.push(Shape::Tint { rect: *rect, tone }) }
    }
    let behind = pen.out.len();
    let side = if o.look.columns { 0.0 } else { z.pad };
    if !o.look.cards { pen.out.push(Shape::Rule { rect: Rect { x: side, y: cells[0].y, w: cells[6].right() - side * 2.0, h: line } }) }
    if o.look.columns { for r in &cells[1..] { pen.out.push(Shape::Rule { rect: Rect { x: r.x, y: r.y + line, w: line, h: r.h - line } }) } }
    let mut spans: Vec<(usize, &Span)> = c.spans.iter().enumerate().filter(|(_, p)| p.from <= end && p.to >= start).collect();
    spans.sort_by_key(|(_, p)| (p.from, -p.to.days_since(p.from)));

    if detail == Detail::Dots {
        for (i, r) in cells.iter().enumerate() {
            let d = start.add(i as i32);
            let label = d.day().to_string();
            let nw = pen.m.width(&label, z.num, Weight::Day);
            let nh = (z.num * 1.4).round();
            let nx = r.x + (r.w - nw) / 2.0;
            let block = nh + 7.0 * s;
            let ny = (r.y + (r.h - block) / 2.0).round().max(r.y);
            let mut ink = ink_of(d);
            if d == c.today {
                let bw = (nw + 8.0 * s).min(r.w);
                let mark;
                (mark, ink) = today_inks(ink, &o.look);
                pen.out.push(Shape::Today { rect: Rect { x: r.x + (r.w - bw) / 2.0, y: ny, w: bw, h: nh }, ink: mark });
            }
            pen.text(nx, ny, nh, &label, z.num, Weight::Day, ink, faded(d));
            let colors: Vec<Ink> = spans.iter().filter(|p| p.1.covers(d)).map(|p| dot(&p.1.style, p.1.color))
                .chain(c.items.get(&d).into_iter().flat_map(|l| in_order(l)).map(|e| dot(&e.1.style, e.1.color))).collect();
            let dot = (5.0 * s).round();
            let step = dot + (2.0 * s).round();
            if let Some(k) = &info(d).duty {
                let room = (r.bottom() - (ny + nh + 1.0 * s + dot)).floor();
                stripe(pen, r, (3.0 * s).round().min(room - 1.0).max(1.0), k.color, faded(d), &o.look, s);
            }
            let shown = colors.len().min(3).min((r.w / step) as usize);
            let mut x = (r.x + (r.w - (shown as f32 * step - (step - dot))) / 2.0).round();
            for k in &colors[..shown] {
                pen.out.push(Shape::Fill { rect: Rect { x, y: ny + nh + 1.0 * s, w: dot, h: dot }, ink: *k, radius: dot / 2.0, faded: faded(d) });
                x += step;
            }
            days.push(Placed { date: d, rect: *r, shown, hidden: colors.len() - shown, notes: 0 });
        }
        stick(pen, start, cells, info, behind, s);
        return;
    }

    let sep = 6.0 * s;
    let top = z.top.floor();
    let around = |d: Date| if d == c.today { 4.0 * s } else { 0.0 };
    // Decided with the widest numbers this width can have, so that a higher window takes nothing away
    let label_w = |pen: &Pen, d: Date| pen.m.width(&d.day().to_string(), z.wide, Weight::Day) + around(d);
    let total = |d: Date| c.items.get(&d).map_or(0, Vec::len) + spans.iter().filter(|p| p.1.covers(d)).count();
    let moon_of = |d: Date| moon(d, info(d), c.today, o).filter(|_| lunar);
    // A holiday name that does not fit next to the date moves to the first line.
    let mut used: Vec<Vec<bool>> = vec![Vec::new(); 7];
    let mut inline = [false; 7];
    for i in 0..7 {
        let d = start.add(i as i32);
        let Some(name) = &info(d).holiday else { continue };
        let room = z.room - label_w(pen, d) - sep - duties.room;
        // Entries over several days can be pushed out of sight, so room for +n is kept.
        let crossed = spans.iter().any(|p| p.1.covers(d));
        let spare = if crossed || total(d) >= cap { pen.m.width(&format!("+{}", total(d)), z.small, Weight::SemiBold) + sep } else { 0.0 };
        // With lines to spare the name also makes way for the solar term and the lunar date.
        let wide = |t: Option<&str>, weight| t.map_or(0.0, |t| pen.m.width(t, z.small, weight) + sep);
        let beside = if total(d) < cap { wide(info(d).term.as_deref(), Weight::SemiBold) + wide(moon_of(d).as_deref(), Weight::Regular) } else { 0.0 };
        inline[i] = pen.m.width(name, z.small, Weight::SemiBold) + spare + beside <= room;
        if !inline[i] {
            used[i].push(true);
            if let Some((text, w)) = fit(pen.m, name, z.small, Weight::SemiBold, z.room) {
                let rect = Rect { x: cells[i].x + z.pad, y: cells[i].y + top, w, h: z.line };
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
        let rect = Rect { x, y: cells[a].y + top + lane as f32 * z.line + s.round(), w: cells[b].right() - edge - x, h: z.line - (2.0 * s).round() };
        let done = p.kind == Kind::Todo { done: true };
        let (back, ink) = p.style.solid(p.color);
        pen.out.push(Shape::Bar { rect, color: back, faded: done || (o.dim_past && p.to < c.today), open: (p.from < start, p.to > end) });
        let inset = z.pad - edge + 2.0 * s;
        // Every day of the bar can be taken, and the ends where it really begins and ends
        for i in a..=b { pen.hits.push((Rect { x: cells[i].x, w: cells[i].w, ..rect }, Hit::Span(start.add(i as i32), n))) }
        let grip = (5.0 * s).round();
        if p.from >= start { pen.hits.push((Rect { w: grip, ..rect }, Hit::End(n, false))) }
        if p.to <= end { pen.hits.push((Rect { x: rect.right() - grip, w: grip, ..rect }, Hit::End(n, true))) }
        let mut at = x + inset;
        if let Kind::Todo { done } = p.kind {
            let k = (z.small * 0.92).round();
            pen.out.push(Shape::Check { rect: Rect { x: at.round(), y: rect.y + ((rect.h - k) / 2.0).round(), w: k, h: k }, done, faded: false, on: Some(ink) });
            pen.hits.push((Rect { x: x + grip, w: at + k + 3.0 * s - x - grip, ..rect }, Hit::SpanCheck(start.add(a as i32), n)));
            at = at.round() + k + (4.0 * s).round();
        }
        if let (Some((hour, minute)), true) = (p.time, detail == Detail::Full) {
            at += pen.text(at, rect.y, rect.h, &format!("{hour:02}:{minute:02}"), z.small, Weight::Regular, Ink::Rgb(ink), false) + 5.0 * s;
        }
        at += sign(pen, p.sign, at, &rect, cells[a].w, z.small, Ink::Rgb(ink), false, z);
        let (px, weight) = (sized(z.small, &p.style, rect.h, s), p.style.weight(Weight::SemiBold));
        if !pen.veil && let Some((text, w)) = fit(pen.m, &p.title, px, weight, rect.right() - inset - at) {
            pen.out.push(Shape::Text { rect: Rect { x: at, y: rect.y, w, h: rect.h }, text, px, weight, ink: Ink::Rgb(ink), faded: false, strike: done || p.style.strike });
        }
    }
    for i in 0..7 {
        let d = start.add(i as i32);
        let r = cells[i];
        let free: Vec<usize> = (0..cap).filter(|l| !used[i].get(*l).copied().unwrap_or(false)).collect();
        let list = in_order(c.items.get(&d).map_or(&[], Vec::as_slice));
        // Every title comes first. What is left goes to places and memos, from the first entry on.
        let mut spare = if detail == Detail::Full && hidden[i] == 0 { free.len().saturating_sub(list.len()) } else { 0 };
        let mut at = 0;
        let mut notes = 0;
        for (n, e) in list {
            // Bars may lie between the free lines. One of them stays empty when a title and its note then come together, so that
            // the note does not go when the name of a holiday moves up and leaves its line.
            let pair = |k: usize| free.get(k + 1).is_some_and(|l| *l == free[k] + 1);
            if e.notes() && at < free.len() && !pair(at) && let Some(k) = (at + 1..free.len()).take(spare.saturating_sub(1)).find(|k| pair(*k)) { spare -= k - at; at = k }
            let Some(&lane) = free.get(at) else { hidden[i] += 1; continue };
            at += 1;
            let row = Rect { x: r.x + z.pad, y: r.y + top + lane as f32 * z.line, w: r.w - z.pad * 2.0, h: z.line };
            item(pen, e, (Hit::Item(d, n), Hit::Check(d, n)), row, When::Day { time: detail == Detail::Full, w: r.w }, faded(d), info(d).wash, z);
            shown[i] += 1;
            if e.notes() && spare > 0 && free.get(at) == Some(&(lane + 1)) {
                at += 1;
                spare -= 1;
                let row = Rect { y: row.y + z.line, ..row };
                pen.hits.push((row, Hit::Item(d, n)));
                // Below the title, behind the mark of the entry
                let x = row.x + (3.0 * s).round() + (5.0 * s).round();
                if !pen.veil && let Some((text, w)) = fit(pen.m, &e.note, z.small, Weight::Regular, row.right() - x) {
                    pen.out.push(Shape::Text { rect: Rect { x, w, h: row.h - (3.0 * s).round(), ..row }, text, px: z.small, weight: Weight::Regular, ink: Ink::Sub, faded: faded(d), strike: false });
                    notes += 1;
                }
            }
        }
        // Date line, in order of priority: date, duty, holiday name, +n, solar term, lunar date, number of the week.
        let label = d.day().to_string();
        let nw = pen.m.width(&label, z.num, Weight::Day);
        let mut ink = ink_of(d);
        let mut x = r.x + z.pad;
        if d == c.today {
            let nh = (z.num * 1.4).round().min(top);
            let mark;
            (mark, ink) = today_inks(ink, &o.look);
            pen.out.push(Shape::Today { rect: Rect { x: x - 3.0 * s, y: r.y + ((top - nh) / 2.0).round(), w: nw + 6.0 * s, h: nh }, ink: mark });
        }
        pen.text(x, r.y, top, &label, z.num, Weight::Day, ink, faded(d));
        x += nw + around(d) + sep;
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
                    let rect = Rect { x, y: r.y + ((top - tall) / 2.0).round(), w, h: tall };
                    pen.out.push(Shape::Fill { rect, ink: Ink::Duty(k.color), radius: 3.0 * s, faded: faded(d) });
                    pen.text(x + EDGE * s, rect.y, tall, name, z.small, Weight::SemiBold, Ink::White, false);
                    x += w + sep;
                }
                None => stripe(pen, &r, (2.0 * s).floor().max(1.0), k.color, faded(d), &o.look, s),
            }
        }
        // As if the widest name was there, so that nothing goes when the window grows and the name comes
        left -= duties.room;
        if let (Some(name), true) = (&info(d).holiday, inline[i]) {
            let w = pen.text(x, r.y, top, name, z.small, Weight::SemiBold, Ink::Red, faded(d)) + sep;
            (x, left) = (x + w, left - w);
        }
        if hidden[i] > 0 {
            // Hundreds of them next to a large number may have to be cut
            let whole = format!("+{}", hidden[i]);
            let (more, w) = fit(pen.m, &whole, z.small, Weight::SemiBold, if hidden[i] < 100 { f32::MAX } else { right - x }).unwrap_or(("+".into(), pen.m.width("+", z.small, Weight::SemiBold)));
            pen.text(right - w, r.y, top, &more, z.small, Weight::SemiBold, Ink::Note, faded(d));
            (right, left) = (right - w - sep, left - w - sep);
        }
        if let Some(term) = &info(d).term && pen.m.width(term, z.small, Weight::SemiBold) <= left {
            left -= pen.text(x, r.y, top, term, z.small, Weight::SemiBold, Ink::Note, faded(d)) + sep;
        }
        if let Some(moon) = moon_of(d) {
            let w = pen.m.width(&moon, z.small, Weight::Regular);
            if w <= left { pen.text(right - w, r.y, top, &moon, z.small, Weight::Regular, Ink::Sub, faded(d)); (right, left) = (right - w - sep, left - w - sep) }
        }
        if o.week_numbers && i == 0 {
            let number = format!("{}주", d.week_number());
            let w = pen.m.width(&number, z.small, Weight::Regular);
            if w <= left { pen.text(right - w, r.y, top, &number, z.small, Weight::Regular, Ink::Sub, faded(d)); }
        }
        days.push(Placed { date: d, rect: r, shown: shown[i], hidden: hidden[i], notes });
    }
    stick(pen, start, cells, info, behind, s);
}

/// Puts the stickers into the lower right corners of the days. One that has no room for itself goes behind the text, to the place `behind`.
fn stick<'a>(pen: &mut Pen, start: Date, cells: &[Rect], info: impl Fn(Date) -> &'a DayInfo, behind: usize, s: f32) {
    for (i, r) in cells.iter().enumerate() {
        let text = &info(start.add(i as i32)).sticker;
        if text.is_empty() { continue }
        let full = (r.h * 0.36).min(r.w * 0.3).min(34.0 * s).max(11.0 * s).min(r.w).min(r.h).floor();
        // Few sizes, as each one has to be drawn while the window is resized
        let full = if full % 2.0 > 0.0 && full - 1.0 >= 11.0 * s { full - 1.0 } else { full };
        let (right, bottom) = ((5.0 * s).min((r.w - full) / 2.0).floor(), (3.0 * s).min((r.h - full) / 2.0).floor());
        let at = |k: f32| Rect { x: r.right() - right - k, y: r.bottom() - bottom - k, w: k, h: k };
        let taken: Vec<Rect> = pen.out[behind..].iter().filter_map(|p| match p {
            Shape::Text { rect, .. } | Shape::Veil { rect, .. } | Shape::Bar { rect, .. } | Shape::Paper { rect, .. } | Shape::Band { rect, .. } | Shape::Check { rect, .. } | Shape::Fill { rect, .. } | Shape::Today { rect, .. } | Shape::Sign { rect, .. } => Some(*rect), _ => None,
        }).filter(|p| p.x < r.right() && p.right() > r.x && p.y < r.bottom() && p.bottom() > r.y).collect();
        let free = |k: f32| { let a = at(k); !taken.iter().any(|p| p.x < a.right() && p.right() > a.x && p.y < a.bottom() && p.bottom() > a.y) };
        let (mut k, least) = (full, (full * 0.6).max(11.0 * s));
        while k >= least && !free(k) { k -= 1.0 }
        if k >= least || free(full) { pen.out.push(Shape::Sticker { rect: at(k), text: text.clone(), faint: false }) } else { pen.out.insert(behind, Shape::Sticker { rect: at(full), text: text.clone(), faint: true }) }
    }
}
/// A mark or a dot in the colour of an entry.
pub(crate) fn dot(style: &Style, color: u8) -> Ink { style.back.map_or(Ink::Mark(color), Ink::Own) }
/// Text size of a title in a line of the height `h`.
fn sized(px: f32, style: &Style, h: f32, s: f32) -> f32 { (px * style.size.factor()).max(px.min(MIN_FONT * s)).min((h / 1.2).max(px)) }

/// A title with everything that changes its look.
pub(crate) struct Title<'a> { pub text: &'a str, pub color: u8, pub style: Style, pub done: bool, pub px: f32, /// Weight without a choice of the user.
    pub usual: Weight, pub faded: bool, pub wash: Option<Wash>, pub veil: bool, pub s: f32, /// The line belongs to others as well, so that a colour stays behind the title.
    pub alone: bool }
impl Title<'_> {
    /// Text colour of the whole line, when it lies on a colour.
    pub fn on(&self) -> Option<u32> { match self.style.worn(self.color) { Worn::Full(_, ink) => Some(ink), _ => None } }
    /// The colour of the whole line.
    pub fn back(&self, out: &mut Vec<Shape>, rect: Rect) { if let Worn::Full(color, _) = self.style.worn(self.color) { out.push(Shape::Paper { rect, color, faded: self.faded || self.done, whole: true }) } }
    /// Writes it from `x` to `right` and returns where it ends. `None` = there is no room.
    pub fn write(&self, out: &mut Vec<Shape>, m: &dyn Measure, x: f32, right: f32, row: &Rect) -> Option<f32> {
        let worn = self.style.worn(self.color);
        let marker = matches!(worn, Worn::Marker(..)) || (self.alone && matches!(worn, Worn::Full(..)));
        let side = if marker { (4.0 * self.s).round() } else { 0.0 };
        let inset = if marker { self.s.round() } else { 0.0 };
        let line = Rect { y: row.y + inset, h: row.h - inset * 2.0, ..*row };
        let (px, weight) = (sized(self.px, &self.style, line.h, self.s), self.style.weight(self.usual));
        // A size that has no room is given up, and then what is beside the text
        let (small, usual) = (px.min(self.px), self.usual);
        let ((text, w), px, weight, side) = [(px, weight, side), (small, usual, side), (small, usual, 0.0)].into_iter().find_map(|(px, k, side)| fit(m, self.text, px, k, right - x - side * 2.0).map(|t| (t, px, k, side)))?;
        // A colour that was chosen keeps its strength, what is written on it does too
        let (ink, faded) = match worn {
            Worn::Marker(color, ink) | Worn::Full(color, ink) if marker => { out.push(Shape::Paper { rect: Rect { x: x.floor(), w: (x.fract() + w + side * 2.0).ceil(), ..line }, color, faded: self.faded || self.done, whole: matches!(worn, Worn::Full(..)) }); (Ink::Rgb(ink), false) }
            Worn::Full(_, ink) => (Ink::Rgb(ink), false),
            _ => (if self.done { Ink::Sub } else { self.style.ink.map_or(Ink::Normal, |c| Ink::Free(c, self.wash)) }, self.faded),
        };
        let x = x + side;
        if self.veil {
            let tall = (px * 0.62).round();
            out.push(Shape::Veil { rect: Rect { x: (x + 1.0).round(), y: line.y + ((line.h - tall) / 2.0).round(), w: (w - 2.0).floor().max(1.0), h: tall }, faded: self.faded });
        } else { out.push(Shape::Text { rect: Rect { x, w, ..line }, text, px, weight, ink, faded, strike: self.done || self.style.strike }) }
        Some(x + w + side)
    }
}

/// Colour of a duty along the lower edge of a day.
fn stripe(pen: &mut Pen, r: &Rect, h: f32, color: u8, faded: bool, look: &Look, s: f32) {
    // Clear of the round corners of the sheet
    let side = (r.w * 0.08).max(look.radius * 0.7 * s).round();
    pen.out.push(Shape::Fill { rect: Rect { x: r.x + side, y: r.bottom() - h, w: r.w - side * 2.0, h }, ink: Ink::Duty(color), radius: 0.0, faded });
}

/// What stands before a title.
enum When { /// In a day. An entry without a time lies on its colour.
    Day { time: bool, /// Width of the day.
        w: f32 }, /// In the list, with the last day of an entry that goes on.
    List { time: bool, until: Option<String> } }

/// One entry. Its title comes before the time and the picture.
#[allow(clippy::too_many_arguments)]
fn item(pen: &mut Pen, e: &Item, (whole, check): (Hit, Hit), row: Rect, when: When, faded: bool, wash: Option<Wash>, z: &Size) {
    pen.hits.push((row, whole));
    if let Kind::Todo { .. } = e.kind { pen.hits.push((Rect { w: (z.body * 0.92 + 5.0 * z.s).round().min(row.w), ..row }, check)) }
    let before = pen.out.len();
    for (time, sign) in [(true, e.sign), (false, e.sign), (false, None)] {
        pen.out.truncate(before);
        if written(pen, e, row, &when, time, sign, faded, wash, z) { return }
    }
}
#[allow(clippy::too_many_arguments)]
fn written(pen: &mut Pen, e: &Item, row: Rect, when: &When, clock: bool, picture: Option<Sign>, faded: bool, wash: Option<Wash>, z: &Size) -> bool {
    let s = z.s;
    let mut x = row.x;
    let in_day = matches!(when, When::Day { .. });
    let worn = e.style.worn(e.color);
    let banded = worn == Worn::Usual && e.kind == Kind::Event && e.time.is_none() && e.late == 0 && in_day;
    let title = Title { text: &e.title, color: e.color, style: e.style, done: e.kind == Kind::Todo { done: true }, px: z.body, usual: if banded { Weight::SemiBold } else { Weight::Regular }, faded, wash, veil: pen.veil, s, alone: false };
    let on = title.on();
    let out = if in_day { (3.0 * s).round() } else { 0.0 };
    let around = Rect { x: row.x - out, y: row.y + s.round(), w: row.w + out * 2.0, h: row.h - s.round() * 2.0 };
    // Within the colour behind it
    let line = if banded || on.is_some() { Rect { y: row.y + s.round(), h: row.h - s.round() * 2.0, ..row } } else { row };
    title.back(&mut pen.out, around);
    if banded { pen.out.push(Shape::Band { rect: around, ink: dot(&e.style, e.color), faded }) }
    // In the list there is no room beside the line
    if banded || on.is_some() { x += if in_day { 1.0 } else { 4.0 } * s }
    if let Kind::Todo { done } = e.kind {
        let k = (z.body * 0.92).round();
        pen.out.push(Shape::Check { rect: Rect { x, y: row.y + ((row.h - k) / 2.0).round(), w: k, h: k }, done, faded, on });
        x += k + (5.0 * s).round();
    }
    let barred = match worn { Worn::Usual => e.kind == Kind::Event && !banded, Worn::Bar => e.kind == Kind::Event || e.style.form == Form::Bar, _ => false };
    if barred {
        let (bw, bh) = ((3.0 * s).round(), (z.body * 1.05).round());
        pen.out.push(Shape::Fill { rect: Rect { x, y: row.y + ((row.h - bh) / 2.0).round(), w: bw, h: bh }, ink: dot(&e.style, e.color), radius: 1.0 * s, faded });
        x += bw + (5.0 * s).round();
    }
    let (time, until, wide) = match when { When::Day { time, w } => (*time, None, *w), When::List { time, until } => (*time, until.clone(), row.w) };
    let late = (e.late > 0).then(|| late(e.late));
    let before = late.or(e.time.map(|(h, m)| format!("{h:02}:{m:02}"))).or(until).filter(|_| time && clock);
    if let Some(t) = before { x += pen.text(x, line.y, line.h, &t, z.small, Weight::Regular, on.map_or(Ink::Sub, Ink::Rgb), faded && on.is_none()) + 5.0 * s }
    x += sign(pen, picture, x, &line, wide, z.body, on.map_or(if title.done { Ink::Sub } else { Ink::Normal }, Ink::Rgb), faded, z);
    let end = row.right() - if on.is_some() && !in_day { 4.0 * s } else { 0.0 };
    // In the list there is room behind the title
    let Some(x) = title.write(&mut pen.out, pen.m, x, end, &line) else { return false };
    let x = x + 8.0 * s;
    if !pen.veil && !in_day && e.notes() && end - x >= z.small * 4.0 && let Some((text, w)) = fit(pen.m, &e.note, z.small, Weight::Regular, end - x) {
        pen.out.push(Shape::Text { rect: Rect { x, w, ..line }, text, px: z.small, weight: Weight::Regular, ink: on.map_or(Ink::Sub, Ink::Rgb), faded: faded && on.is_none(), strike: false });
    }
    true
}
/// `3일 지남`
pub fn late(days: i32) -> String { format!("{days}일 지남") }

/// The picture of an entry, where a day is wide enough for it. Returns the width it takes.
#[allow(clippy::too_many_arguments)]
fn sign(pen: &mut Pen, sign: Option<Sign>, x: f32, row: &Rect, wide: f32, px: f32, ink: Ink, faded: bool, z: &Size) -> f32 {
    // Like a title it is what somebody wrote
    let Some(sign) = sign.filter(|_| !pen.veil && wide >= SIGNED * z.s * (z.small / (11.0 * z.s)).max(1.0)) else { return 0.0 };
    let k = (px * 1.15).round();
    let x = x.round();
    pen.out.push(Shape::Sign { rect: Rect { x, y: row.y + ((row.h - k) / 2.0).round(), w: k, h: k }, sign, ink, faded });
    k + (4.0 * z.s).round()
}

/// List of entries from today on. Only days with an entry or a holiday are listed.
/// `~31일`, the last day of an entry that goes on after `d`.
pub fn until(last: Date, d: Date) -> Option<String> { (last > d).then(|| if last.month() == d.month() { format!("~{}일", last.day()) } else { format!("~{}.{}", last.month(), last.day()) }) }
fn agenda(pen: &mut Pen, c: &Content, o: &Options, area: Rect, z: &Size) -> Vec<Placed> {
    let s = z.s;
    pen.out.push(if o.look.cards { Shape::Card { rect: area } } else { Shape::Rule { rect: Rect { h: s.floor().max(1.0), ..area } } });
    let pad = (8.0 * s).round();
    let col = pen.m.width("30", z.list_num, Weight::Day) + 4.0 * s + pen.m.width("오늘", z.small, Weight::Regular) + 9.0 * s;
    let first = Date::new(c.year, c.month, 1).expect("the 1st exists");
    let from = o.list_from.unwrap_or(if c.today.ymd().0 == c.year && c.today.month() == c.month { c.today } else { first });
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
    let mut month = c.month;
    for n in 0..62 {
        let d = from.add(n);
        let holiday = c.info.get(&d).and_then(|i| i.holiday.clone());
        type Line = (Item, Option<String>, (Hit, Hit));
        let mut lines: Vec<Line> = c.spans.iter().enumerate().filter(|(_, p)| p.covers(d)).map(|(n, p)| {
            let until = until(p.to, d);
            (Item { title: p.title.clone(), time: p.time.filter(|_| p.from == d), kind: p.kind, color: p.color, style: p.style, sign: p.sign, late: 0, note: String::new() }, until, (Hit::Span(d, n), Hit::SpanCheck(d, n)))
        }).collect();
        lines.extend(c.items.get(&d).into_iter().flatten().cloned().enumerate().map(|(n, e)| (e, None, (Hit::Item(d, n), Hit::Check(d, n)))));
        lines.sort_by_key(|l| l.0.kind == Kind::Todo { done: true });
        let extra = usize::from(holiday.is_some());
        let duty = c.info.get(&d).and_then(|i| i.duty.as_ref());
        // Today always, and the duty of tomorrow
        if lines.is_empty() && extra == 0 && d != c.today && o.list_from != Some(d) && !(show && duty.is_some() && d == c.today.add(1)) { continue }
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
        if d == c.today {
            let out = (2.0 * s).round();
            pen.out.push(Shape::Tint { rect: Rect { x: area.x, y: y - out, w: area.w, h: rows as f32 * z.line + out * 2.0 }, tone: Tone::Today });
        }
        let ink = day_ink(d, holiday.is_some(), o);
        let nw = pen.text(area.x + pad, y, z.line, &d.day().to_string(), z.list_num, Weight::Day, ink, false);
        pen.text(area.x + pad + nw + 4.0 * s, y, z.line, if d == c.today { "오늘" } else { WEEKDAYS[d.weekday() as usize] }, z.small, Weight::Regular, if ink == Ink::Normal { Ink::Sub } else { ink }, false);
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
        let wide = 8.0 * s + pen.m.width("~12.30", z.small, Weight::Regular) + 5.0 * s + z.body * 4.6;
        for (i, (e, until, hits)) in lines.iter().take(shown).enumerate() {
            let last = i + extra + 1 == rows;
            let row = Rect { x, y: y + (i + extra) as f32 * z.line, w: max - if last { more_w } else { 0.0 }, h: z.line };
            item(pen, e, *hits, row, When::List { time: row.w >= wide, until: until.clone() }, false, None, z);
        }
        let used = rows as f32 * z.line;
        if hidden > 0 {
            pen.text(area.right() - pad - more_w + 6.0 * s, y + used - z.line, z.line, &more, z.small, Weight::SemiBold, Ink::Note, false);
        }
        days.push(Placed { date: d, rect: Rect { x: area.x, y, w: area.w, h: used }, shown, hidden, notes: 0 });
        y += used + (6.0 * s).round();
    }
    days
}
