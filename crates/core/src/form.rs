//! One entry while it is written or changed: what the buttons and text controls of the window of a day say, without the window.
use crate::{date::Date, layout::{Content, Item, Kind, Span}, more::{self, Clock, More, Sign}, note::{self, Line, MORNING, Near, REMIND_MOST, REMINDERS}, repeat::*, style::{self, Every, Size, Style}};

/// Everything an entry says, and the day it begins on.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Draft { pub date: Date, pub line: Line, pub more: More, pub color: u8 }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort { Event, Todo, Dday }
impl Sort {
    pub const ALL: [(Sort, &str); 3] = [(Sort::Event, "일정"), (Sort::Todo, "할 일"), (Sort::Dday, "D-day")];
    pub fn of(l: &Line) -> Sort { if l.dday { Sort::Dday } else if l.done.is_some() { Sort::Todo } else { Sort::Event } }
    fn give(self, l: &mut Line) { if Sort::of(l) != self { (l.done, l.dday) = ((self == Sort::Todo).then_some(false), self == Sort::Dday) } }
}
/// The list that is open below its button.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum List { Date, /// The last day.
    Last, Time, Repeat, Remind, /// Colours and size of the title.
    Look }
/// How a rule ends.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ends { Never, Day, Count }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unit { Minutes, Hours, Days }

/// What a click in the window means.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Do {
    Close, /// An entry of the day, and its check box.
    Row(usize), Check(usize), Kind(Sort), List(List), /// What was read in the title is taken or not.
    Read, More, Sign(Sign), Open, Scope(usize), Remove, /// Which days are removed.
    RemoveScope(usize), Cancel, Save, /// In the lists. `Turn` = other months.
    Day(Date), Turn(i32), AllDay(bool), Time(Clock), Length(u16), /// 0 = none
    Rule(usize), Weekday(u32), /// The look: a colour that is `None` follows the entry. `Pick` = one that is not among them, for the text or behind it.
    Form(style::Form), Ink(Option<u32>), Back(Option<u32>), Pick(bool), Bold, Strike, Size(Size), /// One of those that were used last.
    Recent(usize), /// What is on the day instead of an entry, and all that can be chosen there.
    Decor, Wash(Option<u32>), PickWash, Part(u8), Every(Every), Sticker(Option<usize>), Emoji,
    Ends(Ends), Holidays(Holidays), Remind(u16), Unit(Unit), AddRemind, /// The list itself, between its buttons.
    Nothing,
}

/// Times that are one click away.
pub const TIMES: [Clock; 12] = [(9, 0), (10, 0), (12, 0), (14, 0), (17, 0), (18, 0), (18, 30), (19, 0), (19, 30), (20, 0), (21, 0), (22, 0)];
/// The same for how long it takes, in minutes.
pub const LENGTHS: [(u16, &str); 4] = [(0, "없음"), (30, "30분"), (60, "1시간"), (90, "1시간 30분")];
/// Turns of a rule that can be counted.
const COUNT: u16 = 999;

#[derive(Clone, Debug)]
pub struct Form {
    /// The day the window is for, and the one of now.
    pub day: Date, pub today: Date,
    /// The entry as it was, and whether it repeats. `None` = a new one.
    pub was: Option<(Draft, bool)>,
    now: Draft,
    title: String,
    /// The title stays as it is written.
    literal: bool,
    /// Before what was read moved to the buttons.
    before: Option<(Draft, String)>,
    pub list: Option<List>, pub month: (i32, u32), held: Option<(Date, Date)>,
    pub more: bool, ends: Ends, count: u16,
    /// A reminder that is put together.
    ahead: u16, unit: Unit, clock: Clock,
    chosen: Option<usize>,
    /// It asks which days are removed.
    pub removing: bool,
    /// Looks that were used last.
    pub recent: Vec<Style>,
}

/// `당일 09:00`, `2일 전 18:00`. With a time of the entry `정각`, `30분 전`.
pub fn reminder(minutes: u16, timed: bool) -> String {
    if timed { return note::before(minutes, "정각") }
    let at = MORNING as i32 - minutes as i32;
    let (days, clock) = (-at.div_euclid(1440), at.rem_euclid(1440));
    format!("{} {:02}:{:02}", if days == 0 { "당일".into() } else { note::before(days as u16 * 1440, "") }, clock / 60, clock % 60)
}
/// The name of a rule in two parts, `매월` and `24일`.
pub fn rule(r: &Repeat) -> (String, String) {
    if *r == (Repeat { until: r.until, ..Repeat::workdays() }) { return ("평일".into(), String::new()) }
    let text = Repeat { holidays: Holidays::Keep, ..r.clone() }.to_string();
    match text.split_once(' ') { Some((a, b)) => (a.into(), b.into()), None => (text, String::new()) }
}
/// The day of the turn `n`, or of the last one before the calendar ends.
fn turn(r: &Repeat, start: Date, n: u16) -> Date {
    let (r, mut left, mut last) = (Repeat { until: None, ..r.clone() }, n as usize, start);
    for i in 0.. {
        let from = start.add(i * 400);
        if from.ymd().0 > 2100 { break }
        for (day, _) in r.days(start, from, from.add(399)) { last = day; left -= 1; if left == 0 { return day } }
    }
    last
}
fn clean(text: &str) -> String { text.split_whitespace().collect::<Vec<_>>().join(" ") }

/// A look after a click in its list. `recent` = those that were used last.
pub fn restyle(s: Style, what: Do, recent: &[Style]) -> Style {
    match what {
        Do::Form(f) => s.formed(f),
        Do::Ink(ink) => Style { ink, ..s },
        Do::Back(back) => s.backed(back),
        Do::Bold => Style { bold: !s.bold, ..s },
        Do::Strike => Style { strike: !s.strike, ..s },
        Do::Size(size) => Style { size, ..s },
        Do::Recent(n) => recent.get(n).copied().unwrap_or(s),
        _ => s,
    }
}
impl Form {
    /// For a new entry.
    pub fn new(day: Date, today: Date, kind: Sort, color: u8) -> Form {
        let mut line = Line::default();
        kind.give(&mut line);
        Form { day, today, was: None, now: Draft { date: day, line, more: More::default(), color }, title: String::new(), literal: false, before: None, list: None, month: (day.ymd().0, day.month()), held: None, more: false, ends: Ends::Never, count: 10, ahead: 1, unit: Unit::Days, clock: (9, 0), chosen: None, removing: false, recent: Vec::new() }
    }
    /// For one that is there. `repeats` = it is a day of a repeating entry.
    pub fn of(day: Date, today: Date, was: Draft, repeats: bool) -> Form {
        let m = &was.more;
        let more = !(m.place.is_empty() && m.link.is_empty() && m.memo.is_empty() && m.sign.is_none());
        Form { title: was.line.title.clone(), now: was.clone(), more, ..Form { was: Some((was, repeats)), ..Form::new(day, today, Sort::Event, 0) } }
    }
    /// A new entry over several days.
    pub fn over(mut self, from: Date, to: Date) -> Form { self.cover(from, to); self }

    pub fn title(&self) -> &str { &self.title }
    pub fn more_text(&self) -> &More { &self.now.more }
    fn repeats(&self) -> bool { self.was.as_ref().is_some_and(|w| w.1) }
    fn read_in(&self, title: &str) -> Option<note::Quick> {
        if self.was.is_some() { return None }
        let q = note::quick(title, self.now.date, Near { today: self.today });
        let plain = q.date.is_none() && Line { title: String::new(), ..q.line.clone() } == Line::default();
        // A day without a title is a title
        (!plain && !q.line.title.is_empty()).then_some(q)
    }
    /// Whether something is read in the title, `Some(false)` = but it stays there.
    pub fn reads(&self) -> Option<bool> { if self.before.is_some() { return Some(true) } self.read_in(&self.title).map(|_| !self.literal) }
    /// The entry as it is meant now, with what was read in its title.
    pub fn shown(&self) -> Draft {
        let mut d = self.now.clone();
        d.line.title = clean(&self.title);
        // Spaces alone are no change
        if let Some((was, _)) = &self.was && (d.line.title.is_empty() || d.line.title == clean(&was.line.title)) { d.line.title = was.line.title.clone() }
        if let Some(q) = self.read_in(&self.title).filter(|_| !self.literal) {
            let l = q.line;
            if let Some((a, b)) = l.span { d.line.span = Some((a, b)); d.date = a } else if let Some(to) = q.date { self.go(&mut d, to) }
            if l.time.is_some() { d.more = d.more.moved(d.line.time, l.time); d.line.time = l.time }
            if l.repeat.is_some() { d.line.repeat = l.repeat }
            if !l.remind.is_empty() { d.line.remind = l.remind }
            if l.done.is_some() { (d.line.done, d.line.dday) = (l.done, false) }
            if l.dday { Sort::Dday.give(&mut d.line) }
            d.line.title = l.title;
        }
        // A rule begins on the first day it gives
        if !self.repeats() && let Some(first) = d.line.repeat.as_ref().and_then(|r| r.first(d.date)) && first != d.date {
            if let Some((a, b)) = &mut d.line.span { *b = first.add(b.days_since(*a)); *a = first }
            d.date = first;
        }
        if d.line.time.is_none() { d.more.until = None }
        d
    }
    /// What is stored. `None` when nothing was written.
    pub fn result(&self) -> Option<Draft> {
        let mut f = self.clone();
        f.take();
        let mut d = f.shown();
        // What was written elsewhere is not lost without a title
        if d.line.title.is_empty() { d.line.title = [&d.more.place, &d.more.memo, &d.more.link].into_iter().map(|t| clean(t.trim_start().lines().next().unwrap_or(""))).find(|t| !t.is_empty())?.chars().take(500).collect() }
        Some(d)
    }
    pub fn changed(&self) -> bool { self.was.as_ref().is_none_or(|w| self.shown() != w.0) }
    /// What was read goes to the buttons, and the title keeps the rest.
    fn take(&mut self) {
        if self.reads() != Some(true) || self.before.is_some() { return }
        let d = self.shown();
        self.before = Some((self.now.clone(), std::mem::replace(&mut self.title, d.line.title.clone())));
        self.now = d;
        self.recount();
    }

    /// Moves an entry to another day. It covers as many days as before.
    fn go(&self, d: &mut Draft, to: Date) {
        let n = to.days_since(d.date);
        if n == 0 { return }
        if let Some((a, b)) = d.line.span { d.line.span = Some((a.add(n), b.add(n))) }
        d.line.repeat = match &self.was {
            // A rule cannot change together with one of its days
            Some((was, true)) => was.line.repeat.clone(),
            _ => d.line.repeat.take().map(|r| r.along(d.date, to)),
        };
        d.date = to;
    }
    fn cover(&mut self, from: Date, to: Date) {
        let mut d = self.now.clone();
        d.line.span = None;
        self.go(&mut d, from);
        d.line.span = (from != to).then_some((from, to));
        if let Some((was, true)) = &self.was { d.line.repeat = was.line.repeat.clone() }
        self.now = d;
        self.recount();
    }
    fn set_time(&mut self, t: Option<Clock>) { self.now.more = self.now.more.moved(self.now.line.time, t); self.now.line.time = t }
    /// The end follows the rule.
    fn recount(&mut self) {
        let start = self.shown().date;
        let (ends, count) = (self.ends, self.count);
        let Some(r) = &mut self.now.line.repeat else { return };
        match ends {
            Ends::Count => r.until = Some(turn(r, start, count)),
            _ if !matches!(self.was, Some((_, true))) => r.until = r.until.map(|u| u.max(start)),
            _ => {}
        }
    }
    pub fn moved(&self) -> bool { let d = self.shown(); self.was.as_ref().is_some_and(|(w, _)| w.date != d.date || w.line.span != d.line.span) }
    /// The rule stays as it is, because only this day was moved.
    pub fn fixed(&self) -> bool { self.repeats() && self.moved() }
    /// The days a change is for (this one, this and the later ones, all), and which can be chosen. `None` = there is nothing to ask.
    pub fn scope(&self) -> Option<(usize, [bool; 3])> {
        let (was, true) = self.was.as_ref()? else { return None };
        let d = self.shown();
        let checked = d.line.done.is_some() && was.line.done.is_some();
        // What is done is done on that day only, and all days have one colour
        if (Draft { line: Line { done: if checked { was.line.done } else { d.line.done }, ..d.line.clone() }, color: was.color, ..d.clone() }) == *was { return None }
        let usable = if self.moved() { [true, false, false] } else { [d.line.repeat == was.line.repeat, true, true] };
        // A look is meant for all of them
        let look = d.more.style != was.more.style && (Draft { more: More { style: was.more.style, ..d.more.clone() }, color: was.color, ..d.clone() }) == *was;
        let first = if look && usable[2] { 2 } else { usable.iter().position(|u| *u).unwrap_or(0) };
        Some((self.chosen.filter(|c| usable[*c]).unwrap_or(first), usable))
    }

    /// Rules for the day, after the one it has when that is another one.
    pub fn rules(&self) -> Vec<Repeat> {
        let d = self.shown();
        let mut all: Vec<Repeat> = Repeat::choices(d.date).into_iter().filter(|r| r.every == 1).collect();
        if let Some(r) = &d.line.repeat && !all.iter().any(|c| self.is_rule(c, r)) { all.insert(0, Repeat { every: 1, until: None, ..r.clone() }) }
        all
    }
    fn is_rule(&self, choice: &Repeat, now: &Repeat) -> bool {
        let workdays = |r: &Repeat| r.on == On::Week(WORKDAYS) && r.holidays == Holidays::Skip;
        if workdays(choice) || workdays(now) { return workdays(choice) && workdays(now) }
        // Other days of the week are chosen below
        choice.on == now.on || matches!((choice.on, now.on), (On::Week(_), On::Week(_)))
    }
    /// The position of the rule in `rules`.
    pub fn rule(&self) -> Option<usize> { let d = self.shown(); let now = d.line.repeat?; self.rules().iter().position(|c| self.is_rule(c, &now)) }
    /// A count is only offered for a rule that begins here.
    pub fn counts(&self) -> bool { !self.repeats() }
    pub fn ends(&self) -> Ends { self.ends }
    /// Reminders to choose from.
    pub fn reminders(&self) -> Vec<u16> {
        let d = self.shown();
        let mut all = if d.line.time.is_some() { vec![0, 5, 10, 30, 60, 1440] } else { vec![0, 1440, 2880, 10_080] };
        all.extend(&d.line.remind);
        all.sort();
        all.dedup();
        all
    }
    pub fn unit(&self) -> Unit { self.unit }
    /// The reminder that is put together, if it can be added.
    pub fn new_reminder(&self) -> Option<u16> {
        let l = self.shown().line;
        let n = self.ahead as i32;
        let minutes = if l.time.is_none() { n * 1440 + MORNING as i32 - (self.clock.0 as i32 * 60 + self.clock.1 as i32) } else { n * match self.unit { Unit::Minutes => 1, Unit::Hours => 60, Unit::Days => 1440 } };
        u16::try_from(minutes).ok().filter(|m| *m <= REMIND_MOST && l.remind.len() < REMINDERS && !l.remind.contains(m))
    }
    /// Days that are chosen in the list of days: first, last, and whether the mouse holds them.
    pub fn span(&self) -> (Date, Date, bool) {
        let d = self.shown();
        let (a, b) = d.line.span.unwrap_or((d.date, d.date));
        match self.held {
            Some((_, to)) if self.list == Some(List::Last) => (a, a.max(to), true),
            Some((from, to)) if from != to => (from.min(to), from.max(to), true),
            // One day takes the others along
            Some((_, to)) => (to, to.add(b.days_since(a)), true),
            None => (a, b, false),
        }
    }
    pub fn can_be_last(&self, d: Date) -> bool { let n = d.days_since(self.shown().date); (0..note::LONGEST).contains(&n) }
    /// How long it takes, in minutes.
    pub fn length(&self) -> u16 {
        let d = self.shown();
        let minutes = |t: Clock| t.0 as i32 * 60 + t.1 as i32;
        d.line.time.zip(d.more.until).map_or(0, |(a, b)| match (minutes(b) - minutes(a)).rem_euclid(1440) { 0 => 1440, n => n as u16 })
    }
    /// What stands in the two text controls of the open list.
    pub fn small(&self) -> [String; 2] {
        let d = self.shown();
        let clock = |t: Option<Clock>| t.map_or(String::new(), |(h, m)| format!("{h:02}:{m:02}"));
        match self.list {
            Some(List::Time) => [clock(d.line.time), clock(d.more.until)],
            Some(List::Repeat) => [d.line.repeat.as_ref().map_or(1, |r| r.every).to_string(), match self.ends {
                Ends::Never => String::new(), Ends::Count => self.count.to_string(),
                Ends::Day => d.line.repeat.and_then(|r| r.until).map_or(String::new(), |u| more::named(u, self.today)),
            }],
            Some(List::Remind) => [self.ahead.to_string(), clock(Some(self.clock))],
            _ => Default::default(),
        }
    }
    /// Something was written into one of them. What cannot be read changes nothing.
    pub fn write_small(&mut self, second: bool, text: &str) {
        let number = |most: u16| text.trim().parse::<u16>().ok().filter(|n| (1..=most).contains(n));
        let before = self.now.clone();
        match (self.list, second) {
            (Some(List::Time), false) => if let Some(t @ Some(_)) = more::clock(text) { self.set_time(t) },
            (Some(List::Time), true) => if let Some(t) = more::clock(text) && self.now.line.time.is_some() { self.now.more.until = t },
            (Some(List::Repeat), false) => if let Some(n) = number(EVERY) && let Some(r) = &mut self.now.line.repeat { r.every = n; self.recount() },
            (Some(List::Repeat), true) if self.ends == Ends::Count => if let Some(n) = number(COUNT) { self.count = n; self.recount() },
            (Some(List::Repeat), true) => {
                let start = self.shown().date;
                if let Some(r) = &mut self.now.line.repeat && let Some(u) = more::day(text, r.until.unwrap_or(start), self.today).filter(|u| *u >= start) { r.until = Some(u) }
            }
            (Some(List::Remind), false) => if let Ok(n) = text.trim().parse::<u16>() { self.ahead = n.min(999) },
            (Some(List::Remind), true) => if let Some(Some(t)) = more::clock(text) { self.clock = t },
            _ => {}
        }
        if self.now != before { self.before = None }
    }
    /// The entry was ticked, or is to be done again, and that is stored already.
    pub fn tick(&mut self, done: bool) {
        for l in self.was.iter_mut().map(|w| &mut w.0.line).chain([&mut self.now.line]) { if l.done.is_some() { l.done = Some(done) } }
    }
    pub fn write_title(&mut self, text: &str) { if text != self.title { self.title = text.into(); self.before = None } }
    pub fn write_more(&mut self, place: &str, link: &str, memo: &str) {
        let m = &mut self.now.more;
        // Spaces and line ends alone are no change
        let new = |was: &mut String, text: String| if clean(was) != clean(&text) || was.lines().count() != text.lines().count() { *was = text };
        new(&mut m.place, clean(place));
        new(&mut m.link, clean(link));
        new(&mut m.memo, memo.replace("\r\n", "\n").trim_end().to_string());
    }

    /// The mouse was pressed on a day of the list, moved to another one, and let go.
    pub fn hold(&mut self, d: Date) { if self.list != Some(List::Last) || self.can_be_last(d) { self.held = Some((d, d)) } }
    pub fn reach(&mut self, d: Date) -> bool {
        let last = self.list == Some(List::Last);
        let ok = !last || self.can_be_last(d);
        let Some((from, to)) = &mut self.held else { return false };
        let d = d.clamp(from.add(1 - note::LONGEST), from.add(note::LONGEST - 1));
        if *to == d || !ok { return false }
        if last { *from = d }
        *to = d;
        true
    }
    pub fn holds(&self) -> bool { self.held.is_some() }
    pub fn let_go(&mut self) {
        if self.held.is_none() { return }
        let (a, b, _) = self.span();
        self.held = None;
        self.list = None;
        self.before = None;
        if b.days_since(a) < note::LONGEST { self.cover(a, b) }
    }

    pub fn open(&mut self, list: List) {
        self.held = None;
        self.list = Some(list);
        let d = self.shown();
        let at = if list == List::Last { d.line.span.map_or(d.date, |s| s.1) } else { d.date };
        self.month = (at.ymd().0, at.month());
        self.ends = match d.line.repeat.as_ref().and_then(|r| r.until) { None => Ends::Never, Some(_) if self.ends == Ends::Count => Ends::Count, Some(_) => Ends::Day };
        (self.ahead, self.unit) = if d.line.time.is_some() { (15, Unit::Minutes) } else { (3, Unit::Days) };
    }
    /// Does what a button says, as far as it is about the entry.
    pub fn press(&mut self, what: Do) {
        let before = self.now.clone();
        // The buttons show what was read, so they work with it
        if !matches!(what, Do::Read | Do::More | Do::Scope(_) | Do::Remove | Do::Cancel | Do::Nothing | Do::Turn(_) | Do::Save | Do::Close | Do::Open | Do::Pick(_) | Do::Decor) { self.take() }
        let taken = self.now.clone();
        match what {
            Do::Kind(k) => if Sort::of(&self.now.line) != k {
                k.give(&mut self.now.line);
                // Back to what it was
                if let Some((was, _)) = self.was.as_ref().filter(|w| Sort::of(&w.0.line) == k) { self.now.line.done = was.line.done }
            },
            Do::List(List::Repeat) if self.fixed() => {}
            Do::List(l) => if self.list == Some(l) { self.list = None } else { self.open(l) },
            Do::Read => match self.before.take() {
                Some((now, title)) => { (self.now, self.title, self.literal, self.list) = (now, title, true, None); return }
                None => self.literal = !self.literal,
            },
            Do::More => { self.more = !self.more; self.list = None }
            Do::Form(_) | Do::Ink(_) | Do::Back(_) | Do::Bold | Do::Strike | Do::Size(_) | Do::Recent(_) => self.now.more.style = restyle(self.now.more.style, what, &self.recent),
            Do::Sign(s) => { let m = &mut self.now.more; m.sign = if m.sign == Some(s) { None } else { Some(s) } }
            Do::Scope(i) => self.chosen = Some(i),
            Do::Remove => (self.removing, self.list) = (true, None),
            Do::Cancel => self.removing = false,
            Do::Turn(n) => { let k = self.month.0 * 12 + self.month.1 as i32 - 1 + n; if (1900..=2100).contains(&k.div_euclid(12)) { self.month = (k.div_euclid(12), k.rem_euclid(12) as u32 + 1) } }
            Do::Day(d) => { self.hold(d); self.let_go() }
            Do::AllDay(true) => self.set_time(None),
            Do::AllDay(false) => if self.now.line.time.is_none() { self.set_time(Some((9, 0))) },
            Do::Time(t) => self.set_time(Some(t)),
            Do::Length(n) => if let Some((h, m)) = self.now.line.time { let end = (h as u16 * 60 + m as u16 + n) % 1440; self.now.more.until = (n > 0).then_some(((end / 60) as u8, (end % 60) as u8)) },
            Do::Rule(0) => { self.now.line.repeat = None; self.ends = Ends::Never }
            Do::Rule(n) => if let Some(c) = self.rules().into_iter().nth(n - 1) {
                let was = self.now.line.repeat.take();
                let same = was.as_ref().is_some_and(|r| self.is_rule(&c, r));
                self.now.line.repeat = if same { was } else {
                    let kept = was.as_ref().filter(|r| r.on != On::Week(WORKDAYS)).map_or(Holidays::Keep, |r| r.holidays);
                    Some(Repeat { until: was.and_then(|r| r.until), holidays: if c.holidays == Holidays::Keep { kept } else { c.holidays }, ..c })
                };
                self.recount();
            },
            Do::Weekday(w) => if let Some(r) = &mut self.now.line.repeat && let On::Week(days) = &mut r.on && *days ^ 1 << w != 0 { *days ^= 1 << w; self.recount() },
            Do::Ends(e) => {
                self.ends = e;
                let start = self.shown().date;
                if let Some(r) = &mut self.now.line.repeat {
                    let far = match r.on { On::Day | On::Week(_) => 91, On::Month(_) | On::Weekday(..) => 365, _ => 3652 };
                    match e { Ends::Never => r.until = None, Ends::Day => r.until = r.until.or(Some(start.add(far))), Ends::Count => {} }
                }
                self.recount();
            }
            Do::Holidays(h) => { if let Some(r) = &mut self.now.line.repeat { r.holidays = h } self.recount() }
            Do::Remind(m) => { let all = &mut self.now.line.remind; if let Some(i) = all.iter().position(|k| *k == m) { all.remove(i); } else if all.len() < REMINDERS { all.push(m); all.sort() } }
            Do::AddRemind => if let Some(m) = self.new_reminder() { self.now.line.remind.push(m); self.now.line.remind.sort() },
            Do::Unit(u) => self.unit = u,
            Do::Close | Do::Row(_) | Do::Check(_) | Do::Open | Do::RemoveScope(_) | Do::Save | Do::Nothing | Do::Pick(_) | Do::Decor | Do::Wash(_) | Do::PickWash | Do::Part(_) | Do::Every(_) | Do::Sticker(_) | Do::Emoji => {}
        }
        // Something was chosen, so the title cannot go back to what it was
        if self.now != taken && self.now != before { self.before = None }
    }
    /// What the buttons of a day, a time, a rule and the reminders say.
    pub fn time_name(&self) -> String {
        let d = self.shown();
        let clock = |(h, m): Clock| format!("{h:02}:{m:02}");
        let Some(from) = d.line.time else { return "하루 종일".into() };
        match d.more.until { None => clock(from), Some(to) => format!("{} – {}{}", clock(from), if to <= from && d.line.span.is_none() { "다음 날 " } else { "" }, clock(to)) }
    }
    pub fn rule_name(&self) -> String { self.shown().line.repeat.map_or("안 함".into(), |r| r.until.map_or(r.to_string(), |u| { let (y, m, k) = u.ymd(); format!("{r} ~ {y}/{m}/{k}") })) }
    pub fn remind_name(&self) -> String {
        let l = self.shown().line;
        if l.remind.is_empty() { return "없음".into() }
        let all: Vec<String> = l.remind.iter().rev().map(|m| reminder(*m, l.time.is_some())).collect();
        // One time at the end is enough when it is the same for all
        let tail = |s: &str| s.rsplit_once(' ').map(|(a, b)| (a.to_string(), b.to_string()));
        if l.time.is_none() && let Some(parts) = all.iter().map(|s| tail(s)).collect::<Option<Vec<_>>>() && parts.iter().all(|p| p.1 == parts[0].1) { return format!("{} {}", parts.iter().map(|p| &*p.0).collect::<Vec<_>>().join(", "), parts[0].1) }
        all.join(", ")
    }
}

/// Where an entry stands among those that are shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum At { Day(Date, usize), Span(usize) }
/// Shows an entry in the calendar before it is stored. `was` = the one that is changed; of a rule only that day is shown.
pub fn preview(c: &mut Content, was: Option<At>, new: bool, d: &Draft) {
    let kind = d.line.done.map_or(Kind::Event, |done| Kind::Todo { done });
    let item = Item { title: d.line.title.clone(), time: d.line.time, kind, color: d.color, style: d.more.style, sign: d.more.sign, late: 0, note: d.more.note().into() };
    let span = d.line.span.map(|(a, b)| { let mut s = Span::new(&d.line.title, a, b, d.color); (s.time, s.kind, s.sign, s.style) = (d.line.time, kind, d.more.sign, d.more.style); s });
    match (was, &span) {
        (Some(At::Span(n)), Some(s)) if n < c.spans.len() => { c.spans[n] = s.clone(); return }
        (Some(At::Day(day, n)), None) if day == d.date && let Some(i) = c.items.get_mut(&day).and_then(|l| l.get_mut(n)) => { *i = item; return }
        (Some(At::Span(n)), _) if n < c.spans.len() => { c.spans.remove(n); }
        (Some(At::Day(day, n)), _) => if let Some(l) = c.items.get_mut(&day) && n < l.len() { l.remove(n); },
        _ => {}
    }
    if let Some(s) = span { return c.spans.push(s) }
    let days = match (&d.line.repeat, new, c.info.keys().min(), c.info.keys().max()) {
        (Some(r), true, Some(from), Some(to)) => r.days(d.date, *from, *to).into_iter().map(|d| d.0).collect(),
        _ => vec![d.date],
    };
    for day in days { c.items.entry(day).or_default().push(item.clone()) }
}
