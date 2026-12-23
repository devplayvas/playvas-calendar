//! Shift work: an order of duties that starts over after its last one.
use crate::date::Date;

/// Longest order in days, and longest name of a duty in characters.
pub const LONGEST: usize = 42;
pub const NAME: usize = 8;
/// Different duties in one order.
pub const KINDS: usize = 8;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Rota {
    /// First day it is for. `None` = all days.
    pub from: Option<Date>,
    /// A day with the first duty of the order.
    pub start: Date,
    /// Empty = no duties.
    pub order: Vec<String>,
}
impl Rota {
    /// Place in the order on a day.
    pub fn place(&self, d: Date) -> Option<usize> { (!self.order.is_empty()).then(|| d.days_since(self.start).rem_euclid(self.order.len() as i32) as usize) }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Duty { pub name: String, /// One letter for narrow cells.
    pub short: String, pub color: u8 }

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Duties {
    /// In the order of their first day.
    pub rotas: Vec<Rota>,
    /// Colours that were chosen.
    pub colors: Vec<(String, u8)>,
}
impl Duties {
    pub fn rota(&self, d: Date) -> Option<&Rota> { self.rotas.iter().rev().find(|r| r.from.is_none_or(|f| f <= d)) }
    pub fn on(&self, d: Date) -> Option<&str> { let r = self.rota(d)?; Some(&r.order[r.place(d)?]) }
    /// The duty of a day as it is shown.
    pub fn shown(&self, d: Date) -> Option<Duty> {
        let name = self.on(d)?;
        Some(Duty { short: short(name, &self.rota(d)?.order), color: self.color(name), name: name.into() })
    }
    /// Every duty once, those of the latest order first.
    pub fn names(&self) -> Vec<String> {
        let mut all: Vec<String> = Vec::new();
        for n in self.rotas.iter().rev().flat_map(|r| &r.order) { if !all.contains(n) { all.push(n.clone()) } }
        all
    }
    pub fn color(&self, name: &str) -> u8 { self.colors.iter().find(|c| c.0 == name).map_or_else(|| usual_color(name), |c| c.1) }
    pub fn paint(&mut self, name: &str, color: u8) {
        self.colors.retain(|c| c.0 != name);
        self.colors.push((name.into(), color));
    }
    /// Uses an order for all days, or from a day on. The days before it then keep what they have.
    pub fn set(&mut self, order: Vec<String>, today: Date, from: Option<Date>) {
        let start = match from { None => self.rota(today).map_or(today, |r| r.start), Some(f) => f };
        self.rotas.retain(|r| from.is_some_and(|f| r.from.is_none_or(|x| x < f)));
        if !(order.is_empty() && self.rotas.is_empty()) { self.rotas.push(Rota { from, start, order }) }
    }
    /// Makes today the day at a place in the order.
    pub fn align(&mut self, today: Date, place: usize) {
        if let Some(r) = self.rotas.iter_mut().rev().find(|r| r.from.is_none_or(|f| f <= today)) { r.start = today.add(-(place as i32)) }
    }

    /// Stored form of the orders: `from/start/name,name;…`
    pub fn code(&self) -> String {
        self.rotas.iter().map(|r| format!("{}/{}/{}", r.from.map_or(String::new(), |d| d.number().to_string()), r.start.number(), r.order.join(","))).collect::<Vec<_>>().join(";")
    }
    pub fn color_code(&self) -> String { self.colors.iter().map(|(n, c)| format!("{n}={c}")).collect::<Vec<_>>().join(",") }
    /// Parts that cannot be read are left out.
    pub fn from_code(rotas: &str, colors: &str) -> Duties {
        let rota = |s: &str| {
            let mut p = s.splitn(3, '/');
            let (from, start, order) = (p.next()?, p.next()?, p.next()?);
            let from = if from.is_empty() { None } else { Some(Date::from_number(from.parse().ok()?)) };
            Some(Rota { from, start: Date::from_number(start.parse().ok()?), order: order.split(',').filter(|n| !n.is_empty()).map(Into::into).collect() })
        };
        let color = |s: &str| { let (n, c) = s.split_once('=')?; Some((n.to_string(), c.parse().ok().filter(|c| *c < 7)?)) };
        Duties { rotas: rotas.split(';').filter_map(rota).collect(), colors: colors.split(',').filter_map(color).collect() }
    }
}

/// The first letter, or another one when several duties begin with it.
fn short(name: &str, order: &[String]) -> String {
    let others = || order.iter().filter(|o| *o != name);
    let own = name.chars().enumerate().find(|(i, c)| others().all(|o| o.chars().nth(*i) != Some(*c)));
    own.map(|o| o.1).or(name.chars().next()).map_or(String::new(), String::from)
}
/// Colour of a duty before another one is chosen.
fn usual_color(name: &str) -> u8 {
    let upper = name.to_uppercase();
    let is = |starts: &[&str]| starts.iter().any(|s| upper.starts_with(s));
    if is(&["휴", "OFF", "연차"]) || upper == "O" { 0 }
    else if is(&["비", "야간후"]) { 6 }
    else if is(&["야", "심", "밤", "N"]) { 5 }
    else if is(&["오후", "석", "저녁", "E", "S"]) { 1 }
    else if is(&["오전", "조", "새벽", "아침"]) { 2 }
    else if is(&["당", "숙"]) { 3 }
    else { 4 }
}

/// Reads an order: `주간·주간·야간·비번·휴무`, `D D E E N N OFF`, `주주야야비휴`.
pub fn read(text: &str) -> Vec<String> {
    let split = |c: char| c.is_whitespace() || c.is_control() || matches!(c, '·' | ',' | '/' | '|' | ';' | '-' | '>' | '→' | '=' | '.' | 'ㆍ' | '・');
    let words: Vec<&str> = text.split(split).filter(|w| !w.is_empty()).collect();
    // One word of nothing but short names is one name per letter
    let letters = |w: &str, all: &str, least: usize| w.chars().count() >= least && w.chars().all(|c| all.contains(c));
    let mut out: Vec<String> = Vec::new();
    for w in words {
        if letters(w, "주야비휴조석심당", 2) || letters(w, "DENOS", 3) { out.extend(w.chars().map(String::from)) }
        else { out.push(w.chars().take(NAME).collect()) }
    }
    let mut kinds: Vec<String> = Vec::new();
    out.retain(|n| kinds.contains(n) || (kinds.len() < KINDS && { kinds.push(n.clone()); true }));
    out.truncate(LONGEST);
    out
}
