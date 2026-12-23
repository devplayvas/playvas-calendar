//! Entry window of one day: one line per entry, saved when it closes.
use crate::{app::{App, SCOPE_NAMES, SCOPES, app}, sheet::finish_syllable, system::{Menu, load_font}};
use playvas_calendar_core::{date::{Date, days_in_month}, note::{self, Line}, place::{self, Area}, repeat::{Holidays, On, Repeat, WORKDAYS}};
use playvas_calendar_render::{FONT_BOLD, FONT_REGULAR, PALETTE};
use playvas_calendar_store::{COLOR, Entry, Key, Mark, Scope, match_lines};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Dwm::*, Gdi::*};
use windows::Win32::System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetTickCount64};
use windows::Win32::UI::{Controls::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};
use windows::core::*;

const CLASS: PCWSTR = w!("PlayvasCalendarEditor");
const DONE: u32 = WM_APP + 3;
const SIZE: (f32, f32) = (420.0, 232.0);
const HEAD: f32 = 30.0;
const FOOT: f32 = 34.0;
/// Column with what was recognised in each line.
const SIDE: f32 = 116.0;
/// Row that asks which days of a repeating entry a change is for.
const BAR: f32 = 32.0;
const INK: u32 = 0x1c2430;
const SUB: u32 = 0x64707f;
const ACCENT: u32 = 0x0b7a63;
const WEEKDAYS: [&str; 7] = ["일", "월", "화", "수", "목", "금", "토"];

struct Editor {
    hwnd: HWND,
    text: HWND,
    date: Date,
    scale: f32,
    /// Entries as they were when the window opened
    saved: Vec<Entry>,
    /// Every line, with the entry it was and the colour that was chosen for it here
    lines: RefCell<(Vec<String>, Vec<Mark>)>,
    /// Lines without a title that were written by the program. They are not saved.
    drafts: RefCell<Vec<String>>,
    chosen: Cell<Option<Scope>>,
    /// Whether the row for the scope is shown
    asks: Cell<bool>,
    /// Where the recognised parts were drawn, with the number of their line
    chips: RefCell<Vec<(usize, RECT)>>,
    closing: Cell<bool>,
    /// The text control handles its own messages here
    before: WNDPROC,
    loaded: [HANDLE; 2],
    font: HFONT, bold: HFONT, small: HFONT, symbols: HFONT, cross: HFONT,
}
thread_local! { static OPEN: RefCell<Option<Rc<Editor>>> = const { RefCell::new(None) }; }
fn current() -> Option<Rc<Editor>> { OPEN.with(|o| o.borrow().clone()) }

#[derive(Clone, Copy, PartialEq)]
enum Part { Close, Todo, Dday, Span, Repeat, Remind, Remove, Color(u8), Chip(usize), Scope(usize) }

pub fn register(instance: HINSTANCE) { unsafe {
    RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(editor_proc), hInstance: instance, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), lpszClassName: CLASS, ..Default::default() });
} }

/// Opens next to the cell. `at` = the entry the cursor goes to, otherwise a new line at the end, which begins with `draft`.
pub fn open(app: &App, date: Date, at: Option<&Key>, draft: Option<String>, cell: Area, scale: f32) -> Result<()> { unsafe {
    if !close() { return Ok(()) }
    let saved = app.store.borrow().range(date, date).map_err(|e| Error::new(E_FAIL, e.to_string()))?;
    let px = |v: f32| (v * scale).round() as i32;
    let (w, h) = (px(SIZE.0), px(SIZE.1));
    let gap = px(4.0);
    let work = place::home(cell, &crate::system::work_areas());
    // To the right of the cell, or to the left when there is no room
    let x = if cell.right() + gap + w <= work.right() { cell.right() + gap } else { cell.x - gap - w };
    let x = x.min(work.right() - w).max(work.x);
    let y = cell.y.min(work.bottom() - h).max(work.y);
    let instance = GetModuleHandleW(None)?.into();
    let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, CLASS, w!("Playvas Calendar"), WS_POPUP | WS_CLIPCHILDREN, x, y, w, h, None, None, Some(instance), None)?;
    let corner = DWMWCP_ROUND;
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as *const _, size_of_val(&corner) as u32);
    let style = WS_CHILD | WS_VISIBLE | WINDOW_STYLE((ES_MULTILINE | ES_AUTOVSCROLL) as u32);
    let mut lines: Vec<String> = saved.iter().map(|s| note::format(&s.line, date)).collect();
    let line = at.and_then(|k| saved.iter().position(|e| e.key() == *k));
    if line.is_none() && (!lines.is_empty() || draft.is_some()) { lines.push(draft.clone().unwrap_or_default()) }
    // A window that is not filled in must never be saved: it is only registered below, once it has its text
    let text = CreateWindowExW(Default::default(), w!("EDIT"), None, style, px(11.0), px(HEAD + 8.0), px(SIZE.0 - 11.0 - SIDE - 14.0), px(SIZE.1 - HEAD - FOOT - 14.0), Some(hwnd), None, Some(instance), None)
        .and_then(|t| SetWindowTextW(t, &HSTRING::from(lines.join("\r\n"))).map(|_| t))
        .inspect_err(|_| { let _ = DestroyWindow(hwnd); })?;
    let loaded = [load_font(FONT_REGULAR), load_font(FONT_BOLD)];
    let font = |name: &str, size: f32, weight: i32| crate::system::font(name, px(size), weight);
    let before = std::mem::transmute::<isize, WNDPROC>(SetWindowLongPtrW(text, GWLP_WNDPROC, text_proc as *const () as isize));
    let marks = (0..lines.len()).map(|n| Mark { color: None, was: Some(n).filter(|n| *n < saved.len()) }).collect();
    let e = Rc::new(Editor {
        lines: RefCell::new((lines.clone(), marks)),
        hwnd, text, date, scale, saved, drafts: RefCell::new(draft.iter().map(|d| d.trim().to_string()).collect()), chosen: Cell::new(None), asks: Cell::new(false), chips: Default::default(), closing: Cell::new(false), before, loaded,
        font: font("Pretendard", 14.0, 400), bold: font("Pretendard", 12.0, 700), small: font("Pretendard", 11.0, 400), symbols: font(&app.symbols(), 14.0, 400), cross: font(&app.symbols(), 10.0, 400),
    });
    OPEN.with(|o| *o.borrow_mut() = Some(e.clone()));
    e.send(WM_SETFONT, e.font.0 as usize, 0);
    e.send(EM_LIMITTEXT, 20_000, 0);
    e.changed();
    let upto = line.map_or(lines.len(), |n| n + 1);
    let end = lines[..upto].iter().map(|l| l.encode_utf16().count() + 2).sum::<usize>().saturating_sub(2);
    e.send(EM_SETSEL, end, end as isize);
    e.send(EM_SCROLLCARET, 0, 0);
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = SetForegroundWindow(hwnd);
    let _ = SetFocus(Some(text));
    Ok(())
} }

/// Saves and closes. `false` when saving failed; the window then stays open with its text.
pub fn close() -> bool {
    let Some(e) = current() else { return true };
    if e.closing.replace(true) { return false }
    if !e.save() { e.closing.set(false); return false }
    OPEN.with(|o| o.borrow_mut().take());
    unsafe {
        SetWindowLongPtrW(e.text, GWLP_WNDPROC, std::mem::transmute::<WNDPROC, isize>(e.before));
        let _ = DestroyWindow(e.hwnd);
        for f in [e.font, e.bold, e.small, e.symbols, e.cross] { let _ = DeleteObject(f.into()); }
        for f in e.loaded { let _ = RemoveFontMemResourceEx(f); }
    }
    true
}

impl Editor {
    fn px(&self, v: f32) -> i32 { (v * self.scale).round() as i32 }
    fn send(&self, msg: u32, w: usize, l: isize) -> isize { unsafe { SendMessageW(self.text, msg, Some(WPARAM(w)), Some(LPARAM(l))).0 } }
    fn content(&self) -> Vec<u16> { unsafe {
        let mut buffer = vec![0u16; GetWindowTextLengthW(self.text) as usize + 1];
        let n = GetWindowTextW(self.text, &mut buffer) as usize;
        buffer.truncate(n);
        buffer
    } }
    /// Position of the first character and text of every line.
    fn lines(&self) -> Vec<(usize, String)> {
        let mut at = 0;
        self.content().split(|c| *c == 10).map(|l| {
            let start = at;
            at += l.len() + 1;
            (start, String::from_utf16_lossy(l.strip_suffix(&[13]).unwrap_or(l)))
        }).collect()
    }
    fn cursor(&self) -> usize {
        let mut from = 0u32;
        self.send(EM_GETSEL, &mut from as *mut _ as usize, 0);
        from as usize
    }
    /// Number, position and text of the cursor's line.
    fn line(&self) -> Option<(usize, usize, String)> {
        let at = self.cursor();
        self.lines().into_iter().enumerate().rev().find(|(_, l)| l.0 <= at).map(|(n, (at, text))| (n, at, text))
    }
    fn read(&self, text: &str) -> Option<Line> {
        if self.drafts.borrow().iter().any(|d| d == note::unmarked(text)) { None } else { note::parse(text, self.date) }
    }
    /// Lines that become entries, with their numbers.
    fn parsed(&self) -> Vec<(usize, Line)> { self.lines().iter().enumerate().filter_map(|(n, l)| Some((n, self.read(&l.1)?))).collect() }
    fn marks(&self, numbers: &[usize]) -> Vec<Mark> { let l = self.lines.borrow(); numbers.iter().map(|n| l.1.get(*n).copied().unwrap_or_default()).collect() }
    fn color(&self) -> u8 {
        let Some((n, ..)) = self.line() else { return COLOR };
        let usual = app().map_or(COLOR, |a| a.store.borrow().color);
        if let Some(c) = self.lines.borrow().1.get(n).and_then(|m| m.color) { return c }
        let (numbers, lines): (Vec<usize>, Vec<Line>) = self.parsed().into_iter().unzip();
        let entry = numbers.iter().position(|k| *k == n).and_then(|i| match_lines(&self.saved, &lines, &self.marks(&numbers))[i]);
        entry.map_or(usual, |k| self.saved[k].color)
    }
    /// The scope for the lines as they are now, and whether a rule was changed. `None` = there is nothing to ask.
    fn scope(&self) -> Option<(Scope, bool)> {
        let (numbers, lines): (Vec<usize>, Vec<Line>) = self.parsed().into_iter().unzip();
        let rule = Scope::needed(&self.saved, &lines, &self.marks(&numbers))?;
        Some((self.chosen.get().filter(|c| !(rule && *c == Scope::This)).unwrap_or(if rule { Scope::Later } else { Scope::This }), rule))
    }
    /// Called after every change of the text.
    fn changed(&self) {
        let now: Vec<String> = self.lines().into_iter().map(|l| l.1).collect();
        {
            let mut l = self.lines.borrow_mut();
            let marks = note::follow(&l.0, &now).into_iter().map(|k| k.map(|k| l.1[k]).unwrap_or_default()).collect();
            *l = (now, marks);
        }
        let asks = self.scope().is_some();
        if self.asks.replace(asks) != asks {
            let bar = if asks { BAR } else { 0.0 };
            unsafe { let _ = SetWindowPos(self.text, None, 0, 0, self.px(SIZE.0 - 11.0 - SIDE - 14.0), self.px(SIZE.1 - HEAD - FOOT - 14.0 - bar), SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE); }
            self.send(EM_SCROLLCARET, 0, 0);
        }
        self.refresh();
    }

    /// A Korean syllable may still be in composition.
    fn finish_syllable(&self) { finish_syllable(self.text) }
    fn save(&self) -> bool {
        self.finish_syllable();
        if self.content().is_empty() && unsafe { GetWindowTextLengthW(self.text) } > 0 { return false }
        let Some(app) = app() else { return false };
        self.changed();
        let (numbers, lines): (Vec<usize>, Vec<Line>) = self.parsed().into_iter().unzip();
        let marks = self.marks(&numbers);
        let scope = self.scope().map_or(Scope::This, |s| s.0);
        let Some(changed) = app.change(|s| s.set_day(self.date, &self.saved, &lines, &marks, scope)) else { return false };
        if changed { app.edited.set(unsafe { GetTickCount64() }) }
        true
    }
    fn replace(&self, from: usize, to: usize, with: &str) {
        let with = crate::system::wide(with);
        self.send(EM_SETSEL, from, to as isize);
        self.send(EM_REPLACESEL, 1, with.as_ptr() as isize);
    }

    fn parts(&self) -> Vec<(Part, RECT)> {
        let (w, h) = (self.px(SIZE.0), self.px(SIZE.1));
        let head = self.px(HEAD);
        let foot = self.px(FOOT);
        let mut all = vec![(Part::Close, RECT { left: w - self.px(34.0), top: 0, right: w, bottom: head })];
        for (i, p) in [Part::Todo, Part::Dday, Part::Span, Part::Repeat, Part::Remind, Part::Remove].into_iter().enumerate() {
            let left = self.px(6.0 + 29.0 * i as f32);
            all.push((p, RECT { left, top: h - foot, right: left + self.px(29.0), bottom: h }));
        }
        let step = self.px(19.0);
        for i in 0..7 {
            let left = w - self.px(9.0) - step * (7 - i);
            all.push((Part::Color(i as u8), RECT { left, top: h - foot, right: left + step, bottom: h }));
        }
        if self.asks.get() {
            let wide = self.px(76.0);
            let top = h - foot - self.px(BAR - 4.0);
            for i in 0..3 { let left = self.px(11.0) + wide * i as i32; all.push((Part::Scope(i), RECT { left, top, right: left + wide, bottom: top + self.px(24.0) })) }
        }
        all.extend(self.chips.borrow().iter().map(|(n, r)| (Part::Chip(*n), *r)));
        all
    }
    fn part(&self, x: i32, y: i32) -> Option<Part> { self.parts().into_iter().find(|(_, r)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|p| p.0) }
    fn press(&self, p: Part) {
        self.finish_syllable();
        match p {
            Part::Close => { close(); }
            Part::Todo => if let Some((_, at, text)) = self.line() { self.rewrite(at, &text, &note::toggle_box(&text)) },
            Part::Dday => if let Some((_, at, text)) = self.line() { self.apply(at, &text, |l| l.dday = !l.dday) },
            Part::Chip(n) => if let Some((at, text)) = self.lines().into_iter().nth(n) && let Some(l) = self.read(&text) {
                let box_only = l.time.is_none() && l.span.is_none() && l.repeat.is_none() && l.remind.is_empty() && !l.dday;
                self.rewrite(at, &text, &if box_only { note::toggle_box(&text) } else { note::as_text(&text) });
            },
            Part::Remove => if let Some((_, at, text)) = self.line() {
                let end = at + text.encode_utf16().count();
                let all = self.content().len();
                // The line break after it goes too, or the one before it on the last line
                let (from, to) = if end + 2 <= all { (at, end + 2) } else { (at.saturating_sub(2), end) };
                self.replace(from, to, "");
            },
            Part::Color(c) => if let Some((n, ..)) = self.line() && let Some(to) = self.lines.borrow_mut().1.get_mut(n) { to.color = Some(c) },
            Part::Scope(i) => if self.scope().is_some_and(|(_, rule)| !(rule && SCOPES[i] == Scope::This)) { self.chosen.set(Some(SCOPES[i])) },
            Part::Span | Part::Repeat | Part::Remind => self.choose(p),
        }
        self.refresh();
    }
    fn rewrite(&self, at: usize, old: &str, new: &str) { self.replace(at, at + old.encode_utf16().count(), new) }

    /// Shows a menu for the cursor's line and writes the choice into it.
    fn choose(&self, p: Part) {
        let Some((_, at, text)) = self.line() else { return };
        let mut now = Line::default();
        note::edit(&text, self.date, |l| now = l.clone());
        let start = now.span.map_or(self.date, |s| s.0);
        let (Ok(m), Some((_, r))) = (Menu::new(), self.parts().into_iter().find(|q| q.0 == p)) else { return };
        let date = |d: Date| { let (y, m, k) = d.ymd(); if y == start.ymd().0 { format!("{m}/{k}") } else { format!("{y}/{m}/{k}") } };
        // What every number of the menu does
        let mut does: Vec<Box<dyn Fn(&mut Line)>> = Vec::new();
        let mut add = |m: &Menu, name: &str, on: bool, checked: bool, f: Box<dyn Fn(&mut Line)>| { does.push(f); m.add(does.len(), name, on, checked) };
        match p {
            Part::Span => {
                let days = now.span.map_or(1, |(a, b)| b.days_since(a) + 1);
                for n in (1..=7).chain(Some(days).filter(|n| *n > 7)) {
                    let last = start.add(n - 1);
                    let name = if n == 1 { "하루".into() } else { format!("{n}일\t~ {}", date(last)) };
                    add(&m, &name, true, n == days, Box::new(move |l| l.span = (n > 1).then_some((start, last))));
                }
            }
            Part::Repeat => {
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
            _ => {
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
        let mut corner = POINT { x: r.left, y: r.top };
        unsafe { let _ = ClientToScreen(self.hwnd, &mut corner); }
        // The window may be closed while the menu is open, for example when Windows shuts down
        let Some(f) = m.show(self.hwnd, corner, true).checked_sub(1).and_then(|n| does.get(n)) else { return };
        if self.closing.get() { return }
        self.apply(at, &text, f);
    }
    /// Changes what a line says besides its title.
    fn apply(&self, at: usize, text: &str, f: impl Fn(&mut Line)) {
        let mut draft = false;
        let (new, end) = note::edit(text, self.date, |l| { f(l); draft = l.title.is_empty() && l.time.is_none() });
        if draft { self.drafts.borrow_mut().push(note::unmarked(&new).into()) }
        self.rewrite(at, text, &new);
        let end = at + new[..end].encode_utf16().count();
        self.send(EM_SETSEL, end, end as isize);
    }
    fn refresh(&self) { unsafe { let _ = InvalidateRect(Some(self.hwnd), None, false); } }

    fn paint(&self) { unsafe {
        let mut ps = PAINTSTRUCT::default();
        let screen = BeginPaint(self.hwnd, &mut ps);
        let (w, h) = (self.px(SIZE.0), self.px(SIZE.1));
        // Drawn off screen first, so that it does not flicker while typing
        let dc = CreateCompatibleDC(Some(screen));
        let sheet = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(dc, sheet.into());
        let bgr = |c: u32| COLORREF((c & 0xff) << 16 | (c & 0xff00) | c >> 16);
        let fill = |r: RECT, c: u32| { let b = CreateSolidBrush(bgr(c)); FillRect(dc, &r, b); let _ = DeleteObject(b.into()); };
        let frame = |r: RECT, back: u32, line: u32, round: f32| {
            let (b, p) = (CreateSolidBrush(bgr(back)), CreatePen(PS_SOLID, self.px(1.0).max(1), bgr(line)));
            let (ob, op) = (SelectObject(dc, b.into()), SelectObject(dc, p.into()));
            let _ = RoundRect(dc, r.left, r.top, r.right, r.bottom, self.px(round), self.px(round));
            SelectObject(dc, ob); SelectObject(dc, op);
            let _ = DeleteObject(b.into()); let _ = DeleteObject(p.into());
        };
        let write = |text: &str, mut r: RECT, font: HFONT, c: u32, how: DRAW_TEXT_FORMAT| -> i32 {
            let mut t: Vec<u16> = text.encode_utf16().collect();
            SelectObject(dc, font.into());
            SetTextColor(dc, bgr(c));
            let mut size = r;
            DrawTextW(dc, &mut t, &mut size, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
            DrawTextW(dc, &mut t, &mut r, how | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
            size.right - size.left
        };
        SetBkMode(dc, TRANSPARENT);
        fill(RECT { left: 0, top: 0, right: w, bottom: h }, 0xffffff);
        let head = RECT { left: 0, top: 0, right: w, bottom: self.px(HEAD) };
        fill(head, 0xeef1f5);
        fill(RECT { left: 0, top: h - self.px(FOOT), right: w, bottom: h - self.px(FOOT) + self.px(1.0).max(1) }, 0xe3e7ec);
        let (_, m, d) = self.date.ymd();
        let holiday = playvas_calendar_core::holiday::name_of(self.date);
        let red = holiday.is_some() || self.date.is_weekend();
        let mut r = RECT { left: self.px(11.0), ..head };
        r.left += write(&format!("{m}월 {d}일 {}", WEEKDAYS[self.date.weekday() as usize]), r, self.bold, if red { 0xc0301f } else { INK }, DT_LEFT) + self.px(7.0);
        if let Some(name) = holiday { write(&name, RECT { right: w - self.px(36.0), ..r }, self.small, 0xc0301f, DT_LEFT | DT_END_ELLIPSIS); }
        let color = self.color();
        let scope = self.scope().filter(|_| self.asks.get());
        self.chips.borrow_mut().clear();
        for (p, r) in self.parts() {
            match p {
                Part::Close => { write("\u{E8BB}", r, self.cross, SUB, DT_CENTER); }
                Part::Todo => { write("\u{E73A}", r, self.symbols, SUB, DT_CENTER); }
                Part::Dday => { write("\u{E7C1}", r, self.symbols, SUB, DT_CENTER); }
                Part::Span => { write("\u{E787}", r, self.symbols, SUB, DT_CENTER); }
                Part::Repeat => { write("\u{E8EE}", r, self.symbols, SUB, DT_CENTER); }
                Part::Remind => { write("\u{EA8F}", r, self.symbols, SUB, DT_CENTER); }
                Part::Remove => { write("\u{E74D}", r, self.symbols, SUB, DT_CENTER); }
                Part::Color(c) => {
                    let k = self.px(13.0);
                    let (x, y) = ((r.left + r.right - k) / 2, (r.top + r.bottom - k) / 2);
                    let around = self.px(3.0);
                    if color == c { frame(RECT { left: x - around, top: y - around, right: x + k + around, bottom: y + k + around }, 0xffffff, INK, 5.0) }
                    frame(RECT { left: x, top: y, right: x + k, bottom: y + k }, PALETTE[c as usize], PALETTE[c as usize], 4.0);
                }
                Part::Scope(i) => if let Some((chosen, rule)) = scope {
                    let on = SCOPES[i] == chosen;
                    if on { frame(r, 0xe0f3ee, ACCENT, 5.0) }
                    write(SCOPE_NAMES[i], r, self.small, if on { ACCENT } else if rule && SCOPES[i] == Scope::This { 0xb4bcc6 } else { SUB }, DT_CENTER);
                },
                Part::Chip(_) => {}
            }
        }
        // What was recognised, next to its line
        let (top, bottom) = (self.px(HEAD), h - self.px(FOOT) - if scope.is_some() { self.px(BAR) } else { 0 });
        let icon = self.px(14.0);
        for (n, (at, text)) in self.lines().into_iter().enumerate() {
            let Some(l) = self.read(&text) else { continue };
            // The first one is written out, the others only have their sign
            let mut all: Vec<(&str, String)> = Vec::new();
            if let Some(r) = &l.repeat { all.push(("\u{E8EE}", Repeat { holidays: if r.on == On::Week(WORKDAYS) { r.holidays } else { Holidays::Keep }, ..r.clone() }.to_string())) }
            if let Some((a, b)) = l.span { let d = |d: Date| { let (_, m, k) = d.ymd(); format!("{m}/{k}") }; all.push(("\u{E787}", format!("{}~{}", d(a), d(b)))) }
            if let Some((h, m)) = l.time { all.push(("\u{E823}", format!("{h:02}:{m:02}"))) }
            if let Some(m) = l.remind.first() { all.push(("\u{EA8F}", note::before(*m, if l.time.is_some() { "정각" } else { "당일" }))) }
            if l.dday { all.push(("\u{E7C1}", "D-day".into())) }
            if all.is_empty() && l.done.is_some() { all.push(("\u{E73A}", "할 일".into())) }
            let Some((_, name)) = all.first().cloned() else { continue };
            let y = (self.send(EM_POSFROMCHAR, at, 0) >> 16) as i16 as i32 + self.px(HEAD + 8.0) + self.px(1.0);
            let row = RECT { left: 0, top: y, right: w - self.px(11.0), bottom: y + self.px(15.0) };
            if row.top < top || row.bottom > bottom { continue }
            let mut size = RECT::default();
            let mut t: Vec<u16> = name.encode_utf16().collect();
            SelectObject(dc, self.small.into());
            DrawTextW(dc, &mut t, &mut size, DT_CALCRECT | DT_SINGLELINE);
            let signs = icon * all.len() as i32;
            let wide = (size.right + self.px(3.0)).min(self.px(SIDE - 10.0) - signs);
            let r = RECT { left: row.right - wide - signs - self.px(10.0), ..row };
            frame(r, 0xe0f3ee, 0xe0f3ee, 5.0);
            let mut x = r.left + self.px(4.0);
            for (i, (sign, _)) in all.iter().enumerate() {
                write(sign, RECT { left: x, right: x + icon, ..r }, self.cross, ACCENT, DT_CENTER);
                x += icon;
                if i == 0 { write(&name, RECT { left: x + self.px(2.0), right: x + wide, ..r }, self.small, ACCENT, DT_LEFT | DT_END_ELLIPSIS); x += wide }
            }
            self.chips.borrow_mut().push((n, r));
        }
        let _ = BitBlt(screen, 0, 0, w, h, Some(dc), 0, 0, SRCCOPY);
        SelectObject(dc, GetStockObject(SYSTEM_FONT));
        SelectObject(dc, old);
        let _ = DeleteObject(sheet.into());
        let _ = DeleteDC(dc);
        let _ = EndPaint(self.hwnd, &ps);
    } }
}

unsafe extern "system" fn editor_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let other = || DefWindowProcW(hwnd, msg, w, l);
    let Some(e) = current().filter(|e| e.hwnd == hwnd) else { return other() };
    let point = (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32);
    match msg {
        WM_PAINT => e.paint(),
        WM_ERASEBKGND => return LRESULT(1),
        WM_CTLCOLOREDIT => {
            let dc = HDC(w.0 as *mut _);
            SetTextColor(dc, COLORREF((INK & 0xff) << 16 | (INK & 0xff00) | INK >> 16));
            return LRESULT(GetStockObject(WHITE_BRUSH).0 as isize);
        }
        WM_COMMAND if matches!((w.0 >> 16) as u32, EN_CHANGE) => e.changed(),
        WM_COMMAND if (w.0 >> 16) as u32 == EN_VSCROLL => e.refresh(),
        // The left button must not take the focus from the text
        WM_LBUTTONDOWN => if let Some(p) = e.part(point.0, point.1) { e.press(p) },
        WM_SETCURSOR if HWND(w.0 as *mut _) == hwnd => {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let _ = ScreenToClient(hwnd, &mut p);
            SetCursor(LoadCursorW(None, if e.part(p.x, p.y).is_some() { IDC_HAND } else { IDC_ARROW }).ok());
            return LRESULT(1);
        }
        WM_SETFOCUS => { let _ = SetFocus(Some(e.text)); }
        WM_ACTIVATE if w.0 & 0xffff == 0 && !e.closing.get() => { let _ = PostMessageW(Some(hwnd), DONE, WPARAM(0), LPARAM(0)); }
        DONE | WM_CLOSE => { close(); }
        _ => return other(),
    }
    LRESULT(0)
} }

unsafe extern "system" fn text_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let Some(e) = current().filter(|e| e.text == hwnd) else { return DefWindowProcW(hwnd, msg, w, l) };
    let control = || GetKeyState(VK_CONTROL.0 as i32) < 0;
    let key = VIRTUAL_KEY(w.0 as u16);
    match msg {
        WM_KEYDOWN if key == VK_ESCAPE || (key == VK_RETURN && control()) => { let _ = PostMessageW(Some(e.hwnd), DONE, WPARAM(0), LPARAM(0)); return LRESULT(0) }
        WM_KEYDOWN if key == VK_A && control() => { e.send(EM_SETSEL, 0, -1); return LRESULT(0) }
        // Characters of the keys above, which would only beep
        WM_CHAR if matches!(w.0, 1 | 27) || (w.0 == 10 && control()) => return LRESULT(0),
        _ => {}
    }
    let r = CallWindowProcW(e.before, hwnd, msg, w, l);
    // The chosen colour belongs to the line of the cursor
    if matches!(msg, WM_KEYUP | WM_LBUTTONUP | WM_MOUSEWHEEL) { e.refresh() }
    r
} }
