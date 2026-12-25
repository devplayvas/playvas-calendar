//! Checks a layout and describes every problem found.
//! Besides overlaps and cut text, it compares the layout with the data: every date, name and title that should be there has to be there.
use crate::{layout::*, more::Sign, style::Wash};

fn off_grid(r: &Rect) -> bool { [r.x, r.y, r.w, r.h].iter().any(|v| v.fract() != 0.0) }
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

#[derive(Clone, Copy)]
struct Word<'a> { rect: Rect, text: &'a str, ink: Ink, weight: Weight, faded: bool }

pub fn audit(l: &Layout, f: Frame, c: &Content, o: &Options, m: &dyn Measure) -> Vec<String> {
    let (inner, by) = within(f, &o.look);
    if o.look.margin != [0.0; 3] {
        // Inside its frame a layout is like any other
        let whole = Rect { x: 0.0, y: 0.0, w: inner.w as f32, h: inner.h as f32 };
        let mut k = l.clone();
        k.shift((-by.0, -by.1), whole);
        return audit(&k, inner, c, &Options { look: Look { margin: [0.0; 3], ..o.look }, ..*o }, m);
    }
    let mut bad = Vec::new();
    let s = f.scale;
    let text = (f.text * o.sizes.body.max(o.sizes.day)).max(1.0);
    let whole = Rect { x: 0.0, y: 0.0, w: (f.w as f32).max((MIN_WIDTH * s).round()), h: (f.h as f32).max((MIN_HEIGHT * s).round()) };
    let mut solid: Vec<(Rect, &str)> = Vec::new(); // must not overlap
    let mut bars: Vec<Rect> = Vec::new();
    let mut bands: Vec<Rect> = Vec::new();
    let mut tints: Vec<(Rect, Tone)> = Vec::new();
    let mut cards: Vec<Rect> = Vec::new();
    let mut words: Vec<Word> = Vec::new();
    let mut marks: Vec<Rect> = Vec::new();
    let mut veils: Vec<Rect> = Vec::new();
    let mut duties: Vec<(Rect, u8)> = Vec::new();
    let mut today: Vec<(Rect, Ink)> = Vec::new();
    let mut signs_at: Vec<(Rect, Sign)> = Vec::new();
    let mut boxes: Vec<Rect> = Vec::new(); // check boxes on a colour
    let mut papers: Vec<(Rect, bool)> = Vec::new();
    let mut washes: Vec<(Rect, Wash)> = Vec::new();
    let mut stickers: Vec<(Rect, &str, bool)> = Vec::new();
    if !matches!(l.shapes.first(), Some(Shape::Sheet { rect }) if *rect == whole) || l.shapes.iter().filter(|s| matches!(s, Shape::Sheet { .. })).count() != 1 { bad.push("not one sheet over the whole window".into()) }
    for shape in &l.shapes {
        let rect = match shape {
            Shape::Sheet { rect } | Shape::Rule { rect } => { if off_grid(rect) { bad.push(format!("off the pixel grid {shape:?}")) } rect }
            Shape::Scene { rect, .. } => rect,
            Shape::Card { rect } => { if off_grid(rect) { bad.push(format!("off the pixel grid {shape:?}")) } cards.push(*rect); rect }
            Shape::Plate { rect, .. } => rect,
            Shape::Tint { rect, tone } => { if off_grid(rect) { bad.push(format!("off the pixel grid {shape:?}")) } tints.push((*rect, *tone)); rect }
            Shape::Today { rect, ink } => { today.push((*rect, *ink)); rect }
            Shape::Bar { rect, .. } => { bars.push(*rect); rect }
            Shape::Band { rect, .. } => { bands.push(*rect); marks.push(*rect); rect }
            Shape::Paper { rect, whole, .. } => { papers.push((*rect, *whole)); marks.push(*rect); rect }
            Shape::Wash { rect, wash, .. } => { if off_grid(rect) { bad.push(format!("off the pixel grid {shape:?}")) } washes.push((*rect, *wash)); rect }
            Shape::Sticker { rect, text, faint } => { stickers.push((*rect, text, *faint)); rect }
            Shape::Picture { rect, .. } | Shape::Sample { rect, .. } => rect,
            Shape::Veil { rect, .. } => { if !o.veil { bad.push("hidden title that nobody asked for".into()) } solid.push((*rect, "hidden title")); veils.push(*rect); rect }
            Shape::Fill { rect, ink, .. } => {
                if matches!(ink, Ink::Mark(_) | Ink::Own(_)) { solid.push((*rect, "mark")); marks.push(*rect) }
                if let Ink::Duty(k) = ink { duties.push((*rect, *k)) }
                rect
            }
            Shape::Text { rect, text, px, weight, ink, faded, .. } => {
                if *px < MIN_FONT * s - 0.01 { bad.push(format!("text too small {px} {text}")) }
                if m.width(text, *px, *weight) > rect.w + 0.6 { bad.push(format!("text wider than its box {text}")) }
                if px * 1.2 > rect.h + 0.6 { bad.push(format!("text taller than its box {text} {px} {}", rect.h)) }
                if text.trim().is_empty() || text.chars().any(char::is_control) { bad.push(format!("empty text or line break {text:?}")) }
                solid.push((*rect, text));
                words.push(Word { rect: *rect, text, ink: *ink, weight: *weight, faded: *faded });
                rect
            }
            Shape::Check { rect, on, .. } => { solid.push((*rect, "check box")); if on.is_some() { boxes.push(*rect) } else { marks.push(*rect) } rect }
            Shape::Icon { rect, .. } => { solid.push((*rect, "icon")); rect }
            Shape::Sign { rect, sign, .. } => { if o.veil { bad.push("picture of a hidden title".into()) } solid.push((*rect, "picture")); signs_at.push((*rect, *sign)); rect }
            Shape::Outline { rect, .. } | Shape::Lit { rect } | Shape::Fold { rect, .. } => rect,
        };
        if rect.w <= 0.0 || rect.h <= 0.0 { bad.push(format!("empty shape {shape:?}")) }
        if !inside(rect, &whole) { bad.push(format!("outside the window {shape:?}")) }
    }
    if o.look.cards && !l.days.iter().all(|d| cards.contains(&d.rect)) { bad.push("day without its card".into()) }
    // Every text belongs to one day, to a bar, to the header or to the line of a month in the list
    let grid = l.days.first().map_or(whole.h, |d| d.rect.y);
    let below = l.days.last().map_or(whole.h, |d| d.rect.bottom());
    for w in &words {
        let alone = w.rect.bottom() <= grid + 0.6 || (l.list && w.rect.y >= below);
        if !alone && !l.days.iter().map(|d| &d.rect).chain(&bars).any(|p| inside(&w.rect, p)) { bad.push(format!("text outside its day: {}", w.text)) }
    }
    for b in &bands {
        if !l.days.iter().any(|d| inside(b, &d.rect)) { bad.push("band outside its day".into()) }
        for (r, t) in &solid { if overlap(b, r) && !inside(r, b) { bad.push(format!("band overlaps {t}")) } }
        if bars.iter().any(|a| overlap(a, b)) { bad.push("band overlaps a bar".into()) }
        if solid.iter().filter(|r| r.1 != "picture" && inside(&r.0, b)).count() != 1 { bad.push("band without its title".into()) }
    }
    for (p, whole) in &papers {
        if !l.days.iter().chain(&l.agenda).any(|d| inside(p, &d.rect)) { bad.push("colour outside its day".into()) }
        for (r, t) in &solid { if overlap(p, r) && !inside(r, p) { bad.push(format!("colour of a title overlaps {t}")) } }
        if bars.iter().chain(&bands).any(|a| overlap(a, p)) { bad.push("colour of a title overlaps a bar".into()) }
        let on = solid.iter().filter(|r| r.1 != "picture" && inside(&r.0, p)).count();
        if on == 0 || (!whole && on > 1) { bad.push("colour without its title".into()) }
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
        if a.w > a.h * 3.0 && !o.veil && !words.iter().any(|w| inside(&w.rect, a) && c.spans.iter().any(|p| shortened(w.text, &p.title))) { bad.push("bar without title".into()) }
    }

    // Marks of duties hold their own name and touch nothing else
    for (i, (a, _)) in duties.iter().enumerate() {
        if duties[i + 1..].iter().any(|(b, _)| overlap(a, b)) { bad.push("duties overlap".into()) }
        for (r, t) in &solid { if overlap(a, r) && !(inside(r, a) && c.info.values().filter_map(|i| i.duty.as_ref()).any(|d| d.name == *t || d.short == *t)) { bad.push(format!("duty overlaps {t}")) } }
        if bars.iter().any(|b| overlap(a, b)) { bad.push("duty overlaps a bar".into()) }
    }

    for r in &boxes { if !bars.iter().chain(papers.iter().filter(|p| p.1).map(|p| &p.0)).any(|b| inside(r, b)) { bad.push("check box outside its bar".into()) } }
    if l.detail != Detail::Dots {
        // Every bar of a to-do has its check box
        let todo = |w: &&Word| bars.iter().any(|b| inside(&w.rect, b)) && c.spans.iter().any(|p| p.kind != Kind::Event && shortened(w.text, &p.title)) && !c.spans.iter().any(|p| p.kind == Kind::Event && shortened(w.text, &p.title));
        for w in words.iter().filter(todo) { if !boxes.iter().any(|b| b.y >= w.rect.y - 1.0 && b.bottom() <= w.rect.bottom() + 1.0 && b.right() <= w.rect.x) { bad.push(format!("check box missing on a bar {}", w.text)) } }
    }

    // Nothing that was written by the user can be read
    if o.veil {
        let known = |t: &str| t.is_empty() || c.info.values().any(|i| [&i.holiday, &i.term].into_iter().flatten().any(|n| shortened(t, n)) || i.duty.as_ref().is_some_and(|d| d.name == t || d.short == t));
        let titles: Vec<&str> = c.items.values().flatten().map(|e| &*e.title).chain(c.items.values().flatten().map(|e| &*e.note)).filter(|t| !t.is_empty()).chain(c.spans.iter().map(|p| &*p.title)).chain(c.ddays.iter().map(|d| &*d.0)).collect();
        for w in words.iter().filter(|w| w.text.chars().count() > 1 && !known(w.text)) { if titles.iter().any(|t| shortened(w.text, t)) { bad.push(format!("title that should be hidden: {}", w.text)) } }
    }

    // Header and weekdays
    let month = format!("{}월", c.month);
    if !words.iter().any(|w| w.text == month && w.rect.y == 0.0) { bad.push("month missing".into()) }
    let red_day = |d: crate::date::Date, holiday: bool| holiday || d.weekday() == 0 || (d.weekday() == 6 && !o.saturday_blue);
    if l.days.len() != l.weeks as usize * 7 || l.weeks == 0 { bad.push(format!("{} days for {} weeks", l.days.len(), l.weeks)) }
    if l.days.windows(2).any(|p| p[1].date != p[0].date.add(1)) { bad.push("dates not consecutive".into()) }
    if l.days.first().is_some_and(|p| p.date.weekday() != o.week_start) { bad.push("wrong first weekday".into()) }
    if today.len() != l.days.iter().filter(|d| d.date == c.today).count() { bad.push(format!("today marked {} times", today.len())) }
    let this_month = c.today.month() == c.month && c.today.ymd().0 == c.year;
    if this_month && o.skip.is_none() && o.start.is_none() && !l.days.iter().any(|p| p.date == c.today) { bad.push("today not visible".into()) }
    for p in l.days.iter().take(7) {
        let name = WEEKDAYS[p.date.weekday() as usize];
        let found = words.iter().find(|w| w.text == name && w.rect.y > 0.0 && w.rect.bottom() <= p.rect.y && w.rect.x >= p.rect.x - 0.6 && w.rect.right() <= p.rect.right() + 0.6);
        if found.is_none_or(|w| red_day(p.date, false) != (w.ink == Ink::Red)) { bad.push(format!("wrong weekday {name}")) }
    }
    if l.list != !l.agenda.is_empty() { bad.push("list missing".into()) }

    for (d, agenda) in l.days.iter().map(|d| (d, false)).chain(l.agenda.iter().map(|d| (d, true))) {
        let at = d.date.ymd();
        let here: Vec<&Word> = words.iter().filter(|w| inside(&w.rect, &d.rect)).collect();
        let mut signs: Vec<Rect> = marks.iter().filter(|r| inside(r, &d.rect)).copied().collect();
        signs.sort_by(|a, b| a.y.total_cmp(&b.y));
        let dots = !agenda && l.detail == Detail::Dots;
        // A box, a bar and a colour in one line belong to one entry
        if !dots { signs = signs.into_iter().fold(Vec::new(), |mut all: Vec<Rect>, r| {
            match all.last_mut() { Some(p) if r.y < p.bottom() - 0.6 => { let (x, y, bottom) = (p.x.min(r.x), p.y.min(r.y), p.bottom().max(r.bottom())); *p = Rect { x, y, w: p.right().max(r.right()) - x, h: bottom - y } } _ => all.push(r) }
            all
        }) }
        let spans: Vec<&Span> = c.spans.iter().filter(|p| p.covers(d.date)).collect();
        let items = c.items.get(&d.date).map_or(&[][..], Vec::as_slice);
        let total = items.len() + spans.len();
        // Those without any mark are known by their text
        if !dots && (items.iter().any(Item::bare) || (agenda && spans.iter().any(|p| p.bare()))) {
            let beside = |r: &Rect| !signs.iter().any(|k| k.y < r.y + r.h / 2.0 && k.bottom() > r.y + r.h / 2.0) && !bars.iter().any(|b| inside(r, b));
            let titles: Vec<&str> = items.iter().filter(|e| e.bare()).map(|e| &*e.title).chain(spans.iter().filter(|p| agenda && p.bare()).map(|p| &*p.title)).collect();
            let more: Vec<Rect> = if o.veil { veils.iter().filter(|r| inside(r, &d.rect) && beside(r)).copied().collect() }
                else { here.iter().filter(|w| w.ink != Ink::Sub && matches!(w.weight, Weight::Regular | Weight::Bold) && beside(&w.rect) && titles.iter().any(|t| shortened(w.text, t))).map(|w| w.rect).collect() };
            signs.extend(more.into_iter().map(|r| Rect { x: r.x - 1.0, ..r }));
            signs.sort_by(|a, b| a.y.total_cmp(&b.y));
        }
        if d.shown + d.hidden != total { bad.push(format!("wrong number of entries {at:?} {}+{} != {total}", d.shown, d.hidden)) }

        // Red days
        let holiday = c.info.get(&d.date).and_then(|i| i.holiday.as_deref());
        let label = d.date.day().to_string();
        let today_red = d.date == c.today && today.iter().any(|(r, ink)| *ink == Ink::Red && inside(r, &d.rect));
        let number = here.iter().find(|w| w.text == label && w.weight == Weight::Day);
        match number {
            None => bad.push(format!("date missing {at:?}")),
            Some(w) if red_day(d.date, holiday.is_some()) != (w.ink == Ink::Red || today_red) => bad.push(format!("wrong red day {at:?} {:?}", w.ink)),
            _ => {}
        }
        // Colours of whole days, and what is dimmed
        if !agenda {
            let outside = d.date.month() != c.month || d.date.ymd().0 != c.year;
            let tone = if holiday.is_some() { Some(Tone::Holiday) } else if d.date == c.today && matches!(o.look.today, Today::Block | Today::Ring) { Some(Tone::Today) } else if outside { Some(Tone::Outside) } else { None };
            let own = c.info.get(&d.date).and_then(|i| i.wash);
            if washes.iter().filter(|w| inside(&w.0, &d.rect)).map(|w| w.1).ne(own) { bad.push(format!("wrong colour that was chosen {at:?}")) }
            let sticker = c.info.get(&d.date).map(|i| &*i.sticker).filter(|t| !t.is_empty());
            if stickers.iter().filter(|w| inside(&w.0, &d.rect)).map(|w| w.1).ne(sticker) { bad.push(format!("wrong sticker {at:?}")) }
            for (r, t, faint) in &stickers { if !faint && inside(r, &d.rect) && (solid.iter().any(|w| overlap(&w.0, r)) || bars.iter().chain(papers.iter().map(|p| &p.0)).any(|b| overlap(b, r))) { bad.push(format!("sticker {t} on something {at:?}")) } }
            if tints.iter().find(|t| t.0 == d.rect).map(|t| t.1) != tone.filter(|_| own.is_none()) { bad.push(format!("wrong colour of the day {at:?}")) }
            if number.is_some_and(|w| w.faded != (outside || (o.dim_past && d.date < c.today))) { bad.push(format!("wrongly dimmed {at:?}")) }
        }
        // The duty, by its colour and as far as there is room by its name
        let mark: Vec<_> = duties.iter().filter(|(r, _)| inside(r, &d.rect)).collect();
        match (c.info.get(&d.date).and_then(|i| i.duty.as_ref()), &mark[..]) {
            (None, []) => {}
            // No room next to the titles
            (Some(_), []) if agenda && d.rect.w < 300.0 * s * text => {}
            (Some(k), [(r, color)]) if *color == k.color && (r.h <= 4.0 * s || here.iter().any(|w| inside(&w.rect, r) && (w.text == k.name || w.text == k.short))) => {}
            (k, m) => bad.push(format!("wrong duty {at:?} {k:?} {m:?}")),
        }
        if let Some(name) = holiday && !dots && !here.iter().any(|w| w.ink == Ink::Red && w.text != label && shortened(w.text, name)) {
            bad.push(format!("holiday name missing {at:?}"));
        }
        if dots {
            if signs.len() != d.shown || (total > 0 && d.shown == 0) { bad.push(format!("wrong number of dots {at:?} {} / {}", signs.len(), d.shown)) }
            continue;
        }
        // Solar term and lunar date, unless the holiday or +n needs the room
        let info = c.info.get(&d.date);
        let term = info.and_then(|i| i.term.as_deref());
        let lunar = info.and_then(|i| moon(d.date, i, c.today, o));
        let lunar = lunar.as_deref();
        let free = !agenda && holiday.is_none() && d.hidden == 0;
        let on_line = |t: &str, ink| here.iter().any(|w| w.text == t && w.ink == ink);
        let left = number.map_or(0.0, |w| d.rect.right() - w.rect.right() - 20.0 * s);
        if free && info.is_none_or(|i| i.duty.is_none()) && let Some(t) = term && m.width(t, l.body_px, Weight::SemiBold) <= left && !on_line(t, Ink::Note) { bad.push(format!("solar term missing {at:?}")) }
        if !agenda && lunar.is_none() && here.iter().any(|w| w.text.starts_with("음 ") && w.ink == Ink::Sub) { bad.push(format!("lunar date not asked for {at:?}")) }
        if free && l.lunar && term.is_none() && let Some(t) = lunar && !on_line(t, Ink::Sub) { bad.push(format!("lunar date missing {at:?}")) }
        if !agenda && !l.lunar && let Some(t) = lunar && on_line(t, Ink::Sub) { bad.push(format!("lunar date without room {at:?}")) }
        // As many entries drawn as counted, with their titles in order
        if d.hidden > 0 && !here.iter().any(|w| w.text == format!("+{}", d.hidden) || (d.hidden > 99 && w.ink == Ink::Note && (w.text == "+" || shortened(w.text, &format!("+{}", d.hidden))))) { bad.push(format!("+{} missing {at:?}", d.hidden)) }
        let middle = d.rect.x + d.rect.w / 2.0;
        let drawn_bars = if agenda { 0 } else { bars.iter().filter(|b| b.x <= middle && b.right() >= middle && b.y >= d.rect.y && b.bottom() <= d.rect.bottom() + 0.6).count() };
        if signs.len() + drawn_bars != d.shown { bad.push(format!("entries drawn {at:?} {}+{drawn_bars} / {}", signs.len(), d.shown)) }
        // What is done stands last
        let done = |k: Kind| k == Kind::Todo { done: true };
        let mut titles: Vec<(&str, Kind, Option<Sign>)> = if agenda { spans.iter().map(|p| (&*p.title, p.kind, p.sign)).collect() } else { Vec::new() };
        titles.extend(items.iter().map(|e| (&*e.title, e.kind, e.sign)));
        titles.sort_by_key(|t| done(t.1));
        for (sign, (title, _, picture)) in signs.iter().zip(&titles) {
            let y = sign.y + sign.h / 2.0;
            // Its picture, where the day is wide enough
            let found = signs_at.iter().find(|(r, _)| inside(r, &d.rect) && r.y <= y && r.bottom() >= y && !bars.iter().any(|b| inside(r, b))).map(|r| r.1);
            if found != *picture && !(found.is_none() && (o.veil || d.rect.w < if agenda { 280.0 } else { 100.0 } * s * text)) { bad.push(format!("wrong picture {at:?} {title:?}")) }
            if o.veil { if !veils.iter().any(|v| v.x >= sign.x && v.y <= y && v.bottom() >= y && inside(v, &d.rect)) { bad.push(format!("hidden title missing {at:?}")) } }
            else if !here.iter().any(|w| w.rect.x > sign.x && w.rect.y <= y && w.rect.bottom() >= y && shortened(w.text, title)) { bad.push(format!("title missing {at:?} {title:?}")) }
        }
        // Places and memos: only next to titles that are all there, each in a line of its own
        if !agenda {
            let top = number.map_or(d.rect.y, |w| w.rect.bottom());
            let notes: Vec<_> = here.iter().filter(|w| w.ink == Ink::Sub && w.weight == Weight::Regular && w.rect.y + 0.6 >= top && !signs.iter().any(|k| k.y + k.h / 2.0 > w.rect.y && k.y + k.h / 2.0 < w.rect.bottom())).collect();
            if notes.len() != d.notes || (d.notes > 0 && (d.hidden > 0 || l.detail != Detail::Full || o.veil)) { bad.push(format!("wrong number of notes {at:?} {} / {}", notes.len(), d.notes)) }
            for w in notes { if !items.iter().any(|e| !done(e.kind) && shortened(w.text, &e.note)) { bad.push(format!("note of no entry {at:?} {}", w.text)) } }
        }
        if agenda && (d.date.month() != c.month) {
            let month = format!("{}월", d.date.month());
            if !words.iter().any(|w| w.text == month && w.rect.y > 0.0 && w.rect.y < d.rect.y) { bad.push(format!("month missing in the list {at:?}")) }
        }
    }
    bad
}
