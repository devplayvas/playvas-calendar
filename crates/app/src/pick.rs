//! Menus for what an entry says besides its title.
use crate::system::Menu;
use playvas_calendar_core::{date::{Date, days_in_month}, note::{self, Line}, repeat::{Holidays, On, Repeat, WORKDAYS}};
use windows::Win32::Foundation::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Pick { Span, Repeat, Remind }

/// Shows a menu above `corner` and returns what the choice does to the line.
pub fn ask(owner: HWND, what: Pick, now: &Line, day: Date, corner: POINT) -> Option<Box<dyn Fn(&mut Line)>> {
    let start = now.span.map_or(day, |s| s.0);
    let m = Menu::new().ok()?;
    let date = |d: Date| { let (y, m, k) = d.ymd(); if y == start.ymd().0 { format!("{m}/{k}") } else { format!("{y}/{m}/{k}") } };
    // What every number of the menu does
    let mut does: Vec<Box<dyn Fn(&mut Line)>> = Vec::new();
    let mut add = |m: &Menu, name: &str, on: bool, checked: bool, f: Box<dyn Fn(&mut Line)>| { does.push(f); m.add(does.len(), name, on, checked) };
    match what {
        Pick::Span => {
            let days = now.span.map_or(1, |(a, b)| b.days_since(a) + 1);
            for n in (1..=7).chain(Some(days).filter(|n| *n > 7)) {
                let last = start.add(n - 1);
                let name = if n == 1 { "하루".into() } else { format!("{n}일\t~ {}", date(last)) };
                add(&m, &name, true, n == days, Box::new(move |l| l.span = (n > 1).then_some((start, last))));
            }
        }
        Pick::Repeat => {
            let old = now.repeat.clone();
            add(&m, "없음", true, old.is_none(), Box::new(|l| l.repeat = None));
            let same = |a: &Repeat, b: &Repeat| a.on == b.on && a.every == b.every;
            let mut rules = Repeat::choices(start);
            if let Some(r) = &old && !rules.iter().any(|c| same(c, r)) { rules.insert(0, Repeat { until: None, holidays: Holidays::Keep, ..r.clone() }) }
            for c in rules {
                let chosen = old.as_ref().is_some_and(|r| same(&c, r));
                let name = c.to_string();
                add(&m, &name, true, chosen, Box::new(move |l| {
                    let was = l.repeat.take();
                    let kept = was.as_ref().filter(|r| r.on != On::Week(WORKDAYS)).map_or(Holidays::Keep, |r| r.holidays);
                    l.repeat = Some(Repeat { until: was.and_then(|r| r.until), holidays: if c.holidays == Holidays::Keep { kept } else { c.holidays }, ..c.clone() });
                }));
            }
            m.line();
            for (name, h) in [("공휴일 포함", Holidays::Keep), ("공휴일 제외", Holidays::Skip), ("공휴일 다음 평일", Holidays::Next)] {
                add(&m, name, old.is_some(), old.as_ref().is_some_and(|r| r.holidays == h), Box::new(move |l| if let Some(r) = &mut l.repeat { r.holidays = h }));
            }
            m.line();
            let until = old.as_ref().and_then(|r| r.until);
            m.sub("종료", old.is_some(), |m| {
                let mut end = |name: &str, d: Option<Date>| add(m, name, true, until == d, Box::new(move |l| if let Some(r) = &mut l.repeat { r.until = d }));
                end("없음", None);
                let after = |n: i32| {
                    let (y, m, k) = start.ymd();
                    let n = y * 12 + m as i32 - 1 + n;
                    let (y, m) = (n.div_euclid(12), n.rem_euclid(12) as u32 + 1);
                    Date::new(y, m, k.min(days_in_month(y, m)))
                };
                let all = [("1개월", 1), ("3개월", 3), ("6개월", 6), ("1년", 12)].map(|(name, n)| (name, after(n)));
                for (name, d) in all { if let Some(d) = d { end(&format!("{name}\t{}", date(d)), Some(d)) } }
                if let Some(u) = until.filter(|u| !all.iter().any(|a| a.1 == Some(*u))) { end(&date(u), Some(u)) }
            });
        }
        Pick::Remind => {
            let mut all = if now.time.is_some() { vec![0, 5, 10, 30, 60, 1440, 10_080] } else { vec![0, 1440, 2880, 10_080] };
            all.extend(&now.remind);
            all.sort();
            all.dedup();
            for n in all {
                let on = now.remind.contains(&n);
                add(&m, &note::before(n, if now.time.is_some() { "정각" } else { "당일" }), on || now.remind.len() < note::REMINDERS, on, Box::new(move |l| {
                    if on { l.remind.retain(|k| *k != n) } else { l.remind.push(n); l.remind.sort() }
                }));
            }
        }
    }
    let n = m.show(owner, corner, true).checked_sub(1)?;
    (n < does.len()).then(|| does.swap_remove(n))
}
