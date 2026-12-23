//! Everything an entry says, in a window next to its day or to the entry window. Saved when it closes.
use crate::{app::{App, SCOPE_NAMES, SCOPES, app}, editor, pick::{self, Pick}, sheet::{self, Field}, system::{Menu, message, show, work_areas}};
use playvas_calendar_core::{date::Date, layout::Rect, more::{self, MEMO as LETTERS, More}, note::{self, Line}, panel::{self, DAY, DETAIL, Details, FROM, LAST, LINK, MEMO, PLACE, Panel, Part, TITLE, UNTIL}, place::{self, Area}, repeat::Repeat, theme::PALETTE};
use playvas_calendar_store::{Entry, Scope};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::{Controls::EM_SETSEL, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};
use windows::core::*;

const CLASS: PCWSTR = w!("PlayvasCalendarDetail");
/// Another window is used now.
const DONE: u32 = WM_APP + 3;

struct Detail {
    hwnd: HWND, scale: f32, fields: Vec<Field>,
    /// As it was when the window opened
    entry: Entry,
    today: Date,
    date: Cell<Date>, line: RefCell<Line>, more: RefCell<More>, color: Cell<u8>,
    chosen: Cell<Option<Scope>>,
    panel: RefCell<Option<Panel<Part>>>,
    /// A message of this window is shown.
    tells: Cell<bool>, closing: Cell<bool>,
}
thread_local! { static OPEN: RefCell<Option<Rc<Detail>>> = const { RefCell::new(None) }; }
fn current() -> Option<Rc<Detail>> { OPEN.with(|o| o.borrow().clone()) }
pub fn is_open() -> bool { current().is_some() }
pub fn is(hwnd: HWND) -> bool { current().is_some_and(|d| d.hwnd == hwnd) }

pub fn register(instance: HINSTANCE) { sheet::register(instance, CLASS, Some(detail_proc)) }

/// Opens next to a day or to the entry window.
pub fn open(app: &App, entry: Entry, next: Area, scale: f32) -> Result<()> { unsafe {
    if !close() { return Ok(()) }
    let work = place::home(next, &work_areas());
    let (w, gap) = ((DETAIL * scale).round() as i32, (6.0 * scale).round() as i32);
    let x = if next.right() + gap + w <= work.right() { next.right() + gap } else { next.x - gap - w };
    let hwnd = sheet::window(CLASS, w!("Playvas Calendar"), WS_EX_TOOLWINDOW | WS_EX_TOPMOST, x.min(work.right() - w).max(work.x), next.y, w, 10)?;
    let mut fields = Vec::new();
    for n in 0..8 {
        let (px, weight, limit) = match n { TITLE => (15.0, 700, 500), MEMO => (13.0, 400, LETTERS), LINK => (13.0, 400, 2000), _ => (13.0, 400, 200) };
        fields.push(Field::with(hwnd, "", px, weight, n == MEMO, limit, scale, field_proc).inspect_err(|_| { let _ = DestroyWindow(hwnd); })?);
    }
    let today = app.count().today;
    let d = Rc::new(Detail { hwnd, scale, fields, today, date: Cell::new(entry.date), line: RefCell::new(entry.line.clone()), more: RefCell::new(entry.more.clone()), color: Cell::new(entry.color), entry, chosen: Default::default(), panel: Default::default(), tells: Cell::new(false), closing: Cell::new(true) });
    // Not listened to until it is filled in
    OPEN.with(|o| *o.borrow_mut() = Some(d.clone()));
    d.fields[TITLE].set(&d.entry.line.title);
    d.fields[PLACE].set(&d.entry.more.place);
    d.fields[LINK].set(&d.entry.more.link);
    d.fields[MEMO].set(&d.entry.more.memo.replace('\n', "\r\n"));
    d.write();
    d.closing.set(false);
    d.arrange(app);
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = SetForegroundWindow(hwnd);
    d.focus(TITLE, false);
    Ok(())
} }
/// Saves and closes. `false` when saving failed; the window then stays open.
pub fn close() -> bool {
    let Some(d) = current() else { return true };
    if d.closing.replace(true) { return false }
    if !d.save() { d.closing.set(false); return false }
    end(&d);
    true
}
fn end(d: &Detail) {
    OPEN.with(|o| o.borrow_mut().take());
    for f in &d.fields { f.release() }
    unsafe { let _ = DestroyWindow(d.hwnd); }
}

impl Detail {
    /// Writes days and times into their controls.
    fn write(&self) {
        let (l, m) = (self.line.borrow(), self.more.borrow());
        let time = |t: Option<more::Clock>| t.map_or(String::new(), |(h, m)| format!("{h:02}:{m:02}"));
        let texts = [(DAY, more::named(self.date.get(), self.today)), (FROM, time(l.time)), (LAST, l.span.map_or(String::new(), |s| more::named(s.1, self.today))), (UNTIL, time(m.until))];
        drop((l, m));
        for (n, text) in texts { if self.fields[n].text() != text { self.fields[n].set(&text) } }
    }
    /// Takes what stands in the controls for a day or a time. What cannot be read goes back to what it was.
    fn settle(&self) {
        {
            let (mut l, mut m) = (self.line.borrow_mut(), self.more.borrow_mut());
            let text = |n: usize| self.fields[n].text();
            let was = self.date.get();
            if let Some(d) = more::day(&text(DAY), was, self.today) && d != was {
                self.date.set(d);
                // It covers as many days as before
                if let Some((a, b)) = l.span { let n = d.days_since(was); l.span = Some((a.add(n), b.add(n))) }
                // A rule cannot change together with one of its days
                // One that was just chosen is for the new day
                l.repeat = if self.entry.origin.is_some() { self.entry.line.repeat.clone() } else { l.repeat.take().map(|r| r.along(was, d)) };
            } else if let Some((a, b)) = l.span && let Some(d) = more::day(&text(LAST), b, self.today) && d != b && d > a && d.days_since(a) < note::LONGEST {
                l.span = Some((a, d));
                if self.entry.origin.is_some() { l.repeat = self.entry.line.repeat.clone() }
            }
            if let Some(t) = more::clock(&text(FROM)) && t != l.time { *m = m.moved(l.time, t); l.time = t }
            // The end that was typed goes before the one that moved along
            // Without a beginning it waits for one
            else if let Some(t) = more::clock(&text(UNTIL)) { m.until = t }
        }
        self.write();
    }
    /// Takes the other texts.
    fn take(&self) {
        let one = |n: usize| self.fields[n].text().split_whitespace().collect::<Vec<_>>().join(" ");
        let (mut l, mut m) = (self.line.borrow_mut(), self.more.borrow_mut());
        let title = one(TITLE);
        // Not when only the spaces in it differ from what is shown
        let was = &self.entry;
        l.title = if title.is_empty() || title == was.line.title.split_whitespace().collect::<Vec<_>>().join(" ") { was.line.title.clone() } else { title };
        m.place = one(PLACE);
        m.link = one(LINK);
        m.memo = self.fields[MEMO].text().replace("\r\n", "\n").trim_end().to_string();
    }
    fn moved(&self) -> bool { self.date.get() != self.entry.date || self.line.borrow().span != self.entry.line.span }
    /// The days a change is for, and which can be chosen. `None` = there is nothing to ask.
    fn scope(&self) -> Option<(Scope, [bool; 3])> {
        let (l, m, was) = (self.line.borrow(), self.more.borrow(), &self.entry);
        was.origin?;
        // What is done is done on that day only
        if !self.moved() && (Line { done: was.line.done, ..l.clone() }) == was.line && *m == was.more { return None }
        let usable = if self.moved() { [true, false, false] } else { [l.repeat == was.line.repeat, true, true] };
        let first = SCOPES[usable.iter().position(|u| *u).unwrap_or(0)];
        Some((self.chosen.get().filter(|c| SCOPES.iter().zip(usable).any(|(s, u)| u && s == c)).unwrap_or(first), usable))
    }
    fn arrange(&self, app: &App) {
        self.take();
        let scope = self.scope();
        let (panel, fields, h) = {
            let (l, m) = (self.line.borrow(), self.more.borrow());
            let zero = if l.time.is_some() { "정각" } else { "당일" };
            let ends = |r: &Repeat| r.until.map_or(r.to_string(), |d| { let (y, m, k) = d.ymd(); format!("{r} ~ {y}/{m}/{k}") });
            panel::detail(self.scale, &app.fonts, app.shade(), &Details {
                done: l.done, several: l.span.is_some(), remind: l.remind.iter().map(|n| note::before(*n, zero)).collect(), repeat: l.repeat.as_ref().map_or(String::new(), ends), opens: more::web(&m.link).is_some(), sign: m.sign, color: self.color.get() as usize % PALETTE.len(),
                scopes: scope.map_or(Vec::new(), |(now, usable)| (0..3).map(|i| (SCOPE_NAMES[i].to_string(), SCOPES[i] == now, usable[i])).collect()),
            })
        };
        for (f, r) in self.fields.iter().zip(fields) { f.place(r) }
        self.panel.replace(Some(panel));
        unsafe {
            let mut r = RECT::default();
            let _ = GetWindowRect(self.hwnd, &mut r);
            let a = Area { x: r.left, y: r.top, w: (DETAIL * self.scale).round() as i32, h: h as i32 };
            let work = place::home(a, &work_areas());
            let _ = SetWindowPos(self.hwnd, None, a.x, a.y.min(work.bottom() - a.h).max(work.y), a.w, a.h, SWP_NOZORDER | SWP_NOACTIVATE);
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }
    fn save(&self) -> bool {
        for f in &self.fields { f.finish_syllable() }
        // Twice: a day or a time and the one that belongs to it may both have been typed
        self.settle();
        self.take();
        let Some(app) = app() else { return false };
        if self.line.borrow().time.is_none() { self.more.borrow_mut().until = None }
        let (l, m) = (self.line.borrow().clone(), self.more.borrow().clone());
        let e = &self.entry;
        if l == e.line && m == e.more && self.date.get() == e.date && self.color.get() == e.color { return true }
        let scope = self.scope().map_or(Scope::This, |s| s.0);
        app.edited.set(unsafe { GetTickCount64() });
        app.change(|s| s.revise(e, self.date.get(), &l, &m, self.color.get(), scope)).is_some()
    }
    /// Puts the cursor into a control, at its end or with all of it selected.
    fn focus(&self, n: usize, all: bool) { unsafe {
        let _ = SetFocus(Some(self.fields[n].hwnd));
        let end = if all { (0, -1) } else { let n = self.fields[n].text().encode_utf16().count(); (n, n as isize) };
        SendMessageW(self.fields[n].hwnd, EM_SETSEL, Some(WPARAM(end.0)), Some(LPARAM(end.1)));
    } }
    fn hit(&self, (x, y): (f32, f32)) -> Option<Part> { self.panel.borrow().as_ref()?.hit(x, y) }
    /// The point above a part, on the screen.
    fn above(&self, part: Part) -> POINT {
        let r = self.panel.borrow().as_ref().and_then(|p| p.hits().iter().find(|h| h.1 == part).map(|h| h.0)).unwrap_or(Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 });
        let mut p = POINT { x: r.x as i32, y: r.y as i32 };
        unsafe { let _ = ClientToScreen(self.hwnd, &mut p); }
        p
    }
    fn press(&self, app: &App, part: Part) {
        for f in &self.fields { f.finish_syllable() }
        self.settle();
        match part {
            Part::Remove => return self.remove(app),
            Part::Done => { let mut l = self.line.borrow_mut(); l.done = l.done.map(|d| !d) }
            Part::Remind | Part::Repeat => {
                // One day of a rule that was moved has no rule of its own
                if part == Part::Repeat && self.entry.origin.is_some() && self.moved() { return }
                let now = self.line.borrow().clone();
                let f = pick::ask(self.hwnd, if part == Part::Repeat { Pick::Repeat } else { Pick::Remind }, &now, self.date.get(), self.above(part));
                if self.closing.get() { return }
                if let Some(f) = f { f(&mut self.line.borrow_mut()) }
            }
            Part::Open => {
                let page = more::web(&self.more.borrow().link);
                if let Some(page) = page && !show(&page) { self.tells.set(true); message(Some(self.hwnd), "링크를 열 수 없음"); self.tells.set(false) }
            }
            Part::Sign(s) => { let mut m = self.more.borrow_mut(); m.sign = if m.sign == Some(s) { None } else { Some(s) } }
            Part::Color(c) => self.color.set(c),
            Part::Scope(i) => self.chosen.set(Some(SCOPES[i])),
        }
        self.arrange(app);
    }
    fn remove(&self, app: &App) {
        let e = &self.entry;
        let scope = if e.origin.is_some() {
            let Ok(m) = Menu::new() else { return };
            for (i, name) in SCOPE_NAMES.iter().enumerate() { m.add(i + 1, &format!("{name} 삭제"), true, false) }
            let Some(n) = m.show(self.hwnd, self.above(Part::Remove), true).checked_sub(1) else { return };
            SCOPES[n]
        } else { Scope::This };
        if self.closing.replace(true) { return }
        end(self);
        app.edited.set(unsafe { GetTickCount64() });
        app.change(|s| s.remove(e, scope));
        editor::again(app);
    }
}

unsafe extern "system" fn detail_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let other = || DefWindowProcW(hwnd, msg, w, l);
    let (Some(d), Some(app)) = (current().filter(|d| d.hwnd == hwnd), app()) else { return other() };
    match msg {
        WM_PAINT => { let p = d.panel.borrow(); if let Some(p) = &*p { sheet::paint(&app, hwnd, &p.shapes, &[], &app.shade().theme(), d.scale) } else { return other() } }
        WM_ERASEBKGND => return LRESULT(1),
        WM_CTLCOLOREDIT => { let s = app.shade(); return sheet::colors(w, s.ink, if l.0 == d.fields[TITLE].hwnd.0 as isize { s.back } else { s.chip }) }
        WM_COMMAND if d.closing.get() => {}
        WM_COMMAND if (w.0 >> 16) as u32 == EN_CHANGE => d.arrange(&app),
        WM_COMMAND if (w.0 >> 16) as u32 == EN_KILLFOCUS => { d.settle(); d.arrange(&app) }
        WM_LBUTTONDOWN => if let Some(p) = d.hit(((l.0 as i16) as f32 + 0.5, ((l.0 >> 16) as i16) as f32 + 0.5)) { d.press(&app, p) },
        WM_SETCURSOR if HWND(w.0 as *mut _) == hwnd => { SetCursor(LoadCursorW(None, if d.hit(sheet::mouse(hwnd)).is_some() { IDC_HAND } else { IDC_ARROW }).ok()); return LRESULT(1) }
        WM_SETFOCUS => d.focus(TITLE, false),
        WM_ACTIVATE if w.0 & 0xffff == 0 && !d.closing.get() && !d.tells.get() => { let _ = PostMessageW(Some(hwnd), DONE, WPARAM(0), LPARAM(0)); }
        DONE => if close() { editor::follow(&app) },
        WM_CLOSE => if close() { editor::again(&app) },
        _ => return other(),
    }
    LRESULT(0)
} }
unsafe extern "system" fn field_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let Some((d, n)) = current().and_then(|d| { let n = d.fields.iter().position(|f| f.hwnd == hwnd)?; Some((d, n)) }) else { return DefWindowProcW(hwnd, msg, w, l) };
    let held = |k: VIRTUAL_KEY| GetKeyState(k.0 as i32) < 0;
    let leaves = n != MEMO || held(VK_CONTROL);
    match msg {
        WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) {
            VK_ESCAPE => { let _ = PostMessageW(Some(d.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)); return LRESULT(0) }
            VK_RETURN if leaves => { let _ = PostMessageW(Some(d.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)); return LRESULT(0) }
            VK_TAB => {
                let step = if held(VK_SHIFT) { d.fields.len() - 1 } else { 1 };
                let mut to = n;
                loop { to = (to + step) % d.fields.len(); if to == n || IsWindowVisible(d.fields[to].hwnd).as_bool() { break } }
                d.focus(to, to != MEMO);
                return LRESULT(0);
            }
            VK_A if held(VK_CONTROL) => { SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1))); return LRESULT(0) }
            _ => {}
        },
        // Characters of the keys above, which would only beep
        WM_CHAR if matches!(w.0, 1 | 9 | 27) || (leaves && matches!(w.0, 10 | 13)) => return LRESULT(0),
        _ => {}
    }
    CallWindowProcW(d.fields[n].before, hwnd, msg, w, l)
} }
