//! Checks a layout and describes every problem found.
//! Besides overlaps and cut text, it compares the layout with the data: every date, name and title that should be there has to be there.
use crate::layout::*;

fn overlap(a: &Rect, b: &Rect) -> bool {
    a.right().min(b.right()) - a.x.max(b.x) > 0.6 && a.bottom().min(b.bottom()) - a.y.max(b.y) > 0.6
}
fn inside(a: &Rect, b: &Rect) -> bool {
    a.x >= b.x - 0.6 && a.y >= b.y - 0.6 && a.right() <= b.right() + 0.6 && a.bottom() <= b.bottom() + 0.6
}
/// Whether `shown` is `full` or `full` shortened with ….
fn shortened(shown: &str, full: &str) -> bool {
    let full = one_line(full);
    shown == full || shown.strip_suffix('…').is_some_and(|p| !p.is_empty() && full.starts_with(p))
}
fn is_bar(r: &Rect) -> bool { r.w > r.h * 1.5 }

struct Word<'a> { rect: Rect, text: &'a str, ink: Ink }

pub fn audit(l: &Layout, f: Frame, c: &Content, o: &Options, m: &dyn Measure) -> Vec<String> {
    let mut bad = Vec::new();
    let s = f.scale;
    let whole = Rect { x: 0.0, y: 0.0, w: (f.w as f32).max((MIN_WIDTH * s).round()), h: (f.h as f32).max((MIN_HEIGHT * s).round()) };
    let mut solid: Vec<(Rect, &str)> = Vec::new(); // must not overlap
    let mut bars: Vec<Rect> = Vec::new();
    let mut panels: Vec<Rect> = Vec::new();
    let mut words: Vec<Word> = Vec::new();
    let mut marks: Vec<Rect> = Vec::new();
    let mut duties: Vec<(Rect, u8)> = Vec::new();
    let mut red_fill: Vec<Rect> = Vec::new();
    let mut boxes: Vec<Rect> = Vec::new(); // check boxes on bars
    for shape in &l.shapes {
        let rect = match shape {
            Shape::Panel { rect, .. } => {
                if [rect.x, rect.y, rect.w, rect.h].iter().any(|v| v.fract() != 0.0) { bad.push(format!("panel off the pixel grid {rect:?}")) }
                panels.push(*rect);
                rect
            }
            Shape::Fill { rect, ink, .. } => {
                if matches!(ink, Ink::Palette(_)) {
                    if is_bar(rect) { bars.push(*rect) } else { solid.push((*rect, "mark")); marks.push(*rect) }
                }
                if let Ink::Duty(k) = ink { duties.push((*rect, *k)) }
                if *ink == Ink::Red { red_fill.push(*rect) }
                rect
            }
            Shape::Text { rect, text, px, weight, ink, .. } => {
                if *px < MIN_FONT * s - 0.01 { bad.push(format!("text too small {px} {text}")) }
                if m.width(text, *px, *weight) > rect.w + 0.6 { bad.push(format!("text wider than its box {text}")) }
                if px * 1.2 > rect.h + 0.6 { bad.push(format!("text taller than its box {text} {px} {}", rect.h)) }
                if text.trim().is_empty() || text.chars().any(char::is_control) { bad.push(format!("empty text or line break {text:?}")) }
                solid.push((*rect, text));
                words.push(Word { rect: *rect, text, ink: *ink });
                rect
            }
            Shape::Check { rect, on_bar, .. } => { solid.push((*rect, "check box")); if *on_bar { boxes.push(*rect) } else { marks.push(*rect) } rect }
            Shape::Icon { rect, .. } => { solid.push((*rect, "icon")); rect }
            Shape::Outline { rect, .. } => rect,
        };
        if rect.w <= 0.0 || rect.h <= 0.0 { bad.push(format!("empty shape {shape:?}")) }
        if !inside(rect, &whole) { bad.push(format!("outside the window {shape:?}")) }
    }
    for w in &words {
        if !panels.iter().chain(&bars).any(|p| inside(&w.rect, p)) { bad.push(format!("text outside its panel: {}", w.text)) }
    }
    solid.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
    for (i, a) in solid.iter().enumerate() {
        for b in &solid[i + 1..] {
            if b.0.x >= a.0.right() { break }
            if overlap(&a.0, &b.0) { bad.push(format!("overlap: {} / {}", a.1, b.1)) }
        }
    }
    for (i, a) in bars.iter().enumerate() {
        for b in &bars[i + 1..] { if overlap(a, b) { bad.push("bars overlap".into()) } }
        for (r, t) in &solid { if overlap(a, r) && !inside(r, a) { bad.push(format!("bar overlaps {t}")) } }
        if a.w > a.h * 3.0 && !words.iter().any(|w| w.ink == Ink::White && inside(&w.rect, a) && c.spans.iter().any(|p| shortened(w.text, &p.title))) { bad.push("bar without title".into()) }
    }

    // Marks of duties hold their own name and touch nothing else
    for (i, (a, _)) in duties.iter().enumerate() {
        if duties[i + 1..].iter().any(|(b, _)| overlap(a, b)) { bad.push("duties overlap".into()) }
        for (r, t) in &solid { if overlap(a, r) && !(inside(r, a) && c.info.values().filter_map(|i| i.duty.as_ref()).any(|d| d.name == *t || d.short == *t)) { bad.push(format!("duty overlaps {t}")) } }
        if bars.iter().any(|b| overlap(a, b)) { bad.push("duty overlaps a bar".into()) }
    }

    for r in &boxes { if !bars.iter().any(|b| inside(r, b)) { bad.push("check box outside its bar".into()) } }
    if l.detail != Detail::Dots {
        // Every bar of a to-do has its check box
        let todo = |w: &&Word| w.ink == Ink::White && c.spans.iter().any(|p| p.kind != Kind::Event && shortened(w.text, &p.title)) && !c.spans.iter().any(|p| p.kind == Kind::Event && shortened(w.text, &p.title));
        for w in words.iter().filter(todo) { if !boxes.iter().any(|b| b.y >= w.rect.y - 1.0 && b.bottom() <= w.rect.bottom() + 1.0 && b.right() <= w.rect.x) { bad.push(format!("check box missing on a bar {}", w.text)) } }
    }

    // Header and weekdays
    let month = format!("{}월", c.month);
    if !words.iter().any(|w| w.text == month && w.rect.y == 0.0) { bad.push("month missing".into()) }
    let red_day = |d: crate::date::Date, holiday: bool| holiday || d.weekday() == 0 || (d.weekday() == 6 && !o.saturday_blue);
    if l.days.len() != l.weeks as usize * 7 || l.weeks == 0 { bad.push(format!("{} days for {} weeks", l.days.len(), l.weeks)) }
    if l.days.windows(2).any(|p| p[1].date != p[0].date.add(1)) { bad.push("dates not consecutive".into()) }
    if l.days.first().is_some_and(|p| p.date.weekday() != o.week_start) { bad.push("wrong first weekday".into()) }
    let this_month = c.today.month() == c.month && c.today.ymd().0 == c.year;
    if this_month && o.skip.is_none() && !l.days.iter().any(|p| p.date == c.today) { bad.push("today not visible".into()) }
    for p in l.days.iter().take(7) {
        let name = WEEKDAYS[p.date.weekday() as usize];
        let found = words.iter().find(|w| w.text == name && w.rect.y > 0.0 && w.rect.bottom() <= p.rect.y && w.rect.x >= p.rect.x - 0.6 && w.rect.right() <= p.rect.right() + 0.6);
        if found.is_none_or(|w| red_day(p.date, false) != (w.ink == Ink::Red)) { bad.push(format!("wrong weekday {name}")) }
    }
    if l.list != !l.agenda.is_empty() { bad.push("list missing".into()) }

    for (d, agenda) in l.days.iter().map(|d| (d, false)).chain(l.agenda.iter().map(|d| (d, true))) {
        let at = d.date.ymd();
        let here: Vec<&Word> = words.iter().filter(|w| inside(&w.rect, &d.rect)).collect();
        let mut signs: Vec<&Rect> = marks.iter().filter(|r| inside(r, &d.rect)).collect();
        signs.sort_by(|a, b| a.y.total_cmp(&b.y));
        let spans: Vec<&Span> = c.spans.iter().filter(|p| p.covers(d.date)).collect();
        let items = c.items.get(&d.date).map_or(&[][..], Vec::as_slice);
        let total = items.len() + spans.len();
        if d.shown + d.hidden != total { bad.push(format!("wrong number of entries {at:?} {}+{} != {total}", d.shown, d.hidden)) }

        // Red days
        let holiday = c.info.get(&d.date).and_then(|i| i.holiday.as_deref());
        let label = d.date.day().to_string();
        let today_red = d.date == c.today && red_fill.iter().any(|r| inside(r, &d.rect));
        match here.iter().find(|w| w.text == label) {
            None => bad.push(format!("date missing {at:?}")),
            Some(w) if red_day(d.date, holiday.is_some()) != (w.ink == Ink::Red || today_red) => bad.push(format!("wrong red day {at:?} {:?}", w.ink)),
            _ => {}
        }
        // The duty, by its colour and as far as there is room by its name
        let mark: Vec<_> = duties.iter().filter(|(r, _)| inside(r, &d.rect)).collect();
        match (c.info.get(&d.date).and_then(|i| i.duty.as_ref()), &mark[..]) {
            (None, []) => {}
            // No room next to the titles
            (Some(_), []) if agenda && d.rect.w < 300.0 * s * f.text.max(1.0) => {}
            (Some(k), [(r, color)]) if *color == k.color && (r.h <= 4.0 * s || here.iter().any(|w| inside(&w.rect, r) && (w.text == k.name || w.text == k.short))) => {}
            (k, m) => bad.push(format!("wrong duty {at:?} {k:?} {m:?}")),
        }
        let dots = !agenda && l.detail == Detail::Dots;
        if let Some(name) = holiday && !dots && !here.iter().any(|w| w.ink == Ink::Red && w.text != label && shortened(w.text, name)) {
            bad.push(format!("holiday name missing {at:?}"));
        }
        if dots {
            if signs.len() != d.shown || (total > 0 && d.shown == 0) { bad.push(format!("wrong number of dots {at:?} {} / {}", signs.len(), d.shown)) }
            continue;
        }
        // Solar term and lunar date, unless the holiday or +n needs the room
        let info = c.info.get(&d.date);
        let (term, lunar) = (info.and_then(|i| i.term.as_deref()), info.and_then(|i| i.lunar.as_deref()));
        let free = !agenda && holiday.is_none() && d.hidden == 0;
        let on_line = |t: &str, ink| here.iter().any(|w| w.text == t && w.ink == ink);
        let left = here.iter().find(|w| w.text == label).map_or(0.0, |w| d.rect.right() - w.rect.right() - 17.0 * s);
        if free && info.is_none_or(|i| i.duty.is_none()) && let Some(t) = term && m.width(t, l.body_px, Weight::SemiBold) <= left && !on_line(t, Ink::Accent) { bad.push(format!("solar term missing {at:?}")) }
        if free && l.lunar && term.is_none() && let Some(t) = lunar && !on_line(t, Ink::Sub) { bad.push(format!("lunar date missing {at:?}")) }
        if !agenda && !l.lunar && let Some(t) = lunar && on_line(t, Ink::Sub) { bad.push(format!("lunar date without room {at:?}")) }
        // As many entries drawn as counted, with their titles in order
        if d.hidden > 0 && !here.iter().any(|w| w.text == format!("+{}", d.hidden)) { bad.push(format!("+{} missing {at:?}", d.hidden)) }
        let middle = d.rect.x + d.rect.w / 2.0;
        let drawn_bars = if agenda { 0 } else { bars.iter().filter(|b| b.x <= middle && b.right() >= middle && b.y >= d.rect.y && b.bottom() <= d.rect.bottom() + 0.6).count() };
        if signs.len() + drawn_bars != d.shown { bad.push(format!("entries drawn {at:?} {}+{drawn_bars} / {}", signs.len(), d.shown)) }
        let titles: Vec<&str> = if agenda { spans.iter().map(|p| &*p.title).chain(items.iter().map(|e| &*e.title)).collect() } else { items.iter().map(|e| &*e.title).collect() };
        for (sign, title) in signs.iter().zip(&titles) {
            let y = sign.y + sign.h / 2.0;
            if !here.iter().any(|w| w.rect.x > sign.x && w.rect.y <= y && w.rect.bottom() >= y && shortened(w.text, title)) { bad.push(format!("title missing {at:?} {title:?}")) }
        }
        if agenda && (d.date.month() != c.month) {
            let month = format!("{}월", d.date.month());
            if !words.iter().any(|w| w.text == month && w.rect.y > 0.0 && w.rect.y < d.rect.y) { bad.push(format!("month missing in the list {at:?}")) }
        }
    }
    bad
}
