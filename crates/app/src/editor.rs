//! The window of a day: its entries, and one that is written or changed. Saved when it closes.
use crate::{app::{App, SCOPES, app, listed}, sheet::{self, Field}, system::{area, message, show, work_areas}};
use playvas_calendar_core::{date::Date, day::{self, Around, FIRST, LINK, MEMO, PLACE, ROW, ROWS, SECOND, TITLE, View, WIDTH}, form::{Do, Draft, Ends, Form, List, Sort}, more::{self, MEMO as LETTERS}, place::{self, Area}};
use playvas_calendar_store::{Entry, Key, Scope};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::{Controls::EM_SETSEL, HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};
use windows::core::*;

const CLASS: PCWSTR = w!("PlayvasCalendarEditor");
/// Another window is used now.
const DONE: u32 = WM_APP + 3;
/// `Enter` in one of its text controls, and in which.
const ENTER: u32 = WM_APP + 4;

struct Editor {
    hwnd: HWND, scale: Cell<f32>, date: Date, fields: Vec<Field>,
    /// Where it stands while the screen is high enough
    top: Cell<i32>,
    form: RefCell<Form>,
    /// The entries of the day, and the one that is changed
    entries: RefCell<Vec<Entry>>, entry: RefCell<Option<Entry>>,
    view: RefCell<Option<View>>,
    first: Cell<usize>,
    /// An entry the mouse holds, where it took it, and the place it would go to.
    grip: Cell<Option<(usize, f32, Option<usize>)>>,
    wheel: Cell<i32>,
    /// The control of a list that was written into since its value was taken.
    typed: Cell<Option<usize>>,
    /// What the calendar shows of it.
    seen: RefCell<Option<Draft>>,
    /// The text controls are being filled, a message is shown, the window is being saved.
    fills: Cell<bool>, tells: Cell<bool>, closing: Cell<bool>,
    /// The text controls that were written into meanwhile, one bit for each.
    missed: Cell<u8>,
}
thread_local! { static OPEN: RefCell<Option<Rc<Editor>>> = const { RefCell::new(None) }; }
fn scale_of(hwnd: HWND) -> f32 { unsafe { GetDpiForWindow(hwnd).max(96) as f32 / 96.0 } }
fn current() -> Option<Rc<Editor>> { OPEN.with(|o| o.borrow().clone()) }
pub fn is_open() -> bool { current().is_some() }
/// The day of the open window, the entry that is changed in it, and what it says now when that is to be seen in the calendar.
pub fn preview() -> Option<(Date, Option<Key>, Option<Draft>)> {
    let e = current().filter(|e| !e.closing.get())?;
    let key = e.entry.borrow().as_ref().map(|e| e.key());
    let form = e.form.try_borrow().ok()?;
    Some((e.date, key, form.result().filter(|_| form.changed())))
}

pub fn register(instance: HINSTANCE) { sheet::register(instance, CLASS, Some(editor_proc)) }

/// Opens next to the cell. `at` = the entry that is changed, `days` = those of a new one.
pub fn open(app: &App, date: Date, at: Option<&Key>, days: Option<(Date, Date)>, cell: Area) -> Result<()> { unsafe {
    if !close() { return Ok(()) }
    let work = place::home(cell, &work_areas());
    // The scale of the monitor is known once the window is there
    let hwnd = sheet::window(CLASS, w!("Playvas Calendar"), WS_EX_TOOLWINDOW | WS_EX_TOPMOST, work.x + work.w / 2, work.y + work.h / 2, 10, 10)?;
    let scale = scale_of(hwnd);
    let (w, gap) = ((WIDTH * scale).round() as i32, (4.0 * scale).round() as i32);
    // To the right of the cell, or to the left when there is no room
    let x = if cell.right() + gap + w <= work.right() { cell.right() + gap } else { cell.x - gap - w };
    let _ = SetWindowPos(hwnd, None, x.min(work.right() - w).max(work.x), cell.y.max(work.y), w, 10, SWP_NOZORDER | SWP_NOACTIVATE);
    let mut fields = Vec::new();
    for n in 0..6 {
        let (px, weight, limit) = match n { TITLE => (15.0, 700, 500), MEMO => (13.0, 400, LETTERS), LINK => (13.0, 400, 2000), PLACE => (13.0, 400, 200), _ => (13.0, 400, 30) };
        fields.push(Field::with(hwnd, "", px, weight, n == MEMO, limit, scale, field_proc).inspect_err(|_| { let _ = DestroyWindow(hwnd); })?);
    }
    let e = Rc::new(Editor { hwnd, scale: Cell::new(scale), date, fields, top: Cell::new(cell.y.max(work.y)), form: RefCell::new(Form::new(date, app.count().today, Sort::Event, 0)), entries: Default::default(), entry: Default::default(), view: Default::default(), first: Default::default(), grip: Default::default(), wheel: Default::default(), typed: Default::default(), seen: Default::default(), fills: Default::default(), tells: Default::default(), closing: Default::default(), missed: Default::default() });
    OPEN.with(|o| *o.borrow_mut() = Some(e.clone()));
    e.read(app);
    e.turn_to(app, at);
    if let Some((a, b)) = days { let mut f = e.form.borrow_mut(); *f = f.clone().over(a, b) }
    e.arrange(app, None);
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = SetForegroundWindow(hwnd);
    e.focus(TITLE, false);
    Ok(())
} }
/// Saves and closes. `false` when saving failed; the window then stays open with its text.
pub fn close() -> bool { finish(true) }
fn finish(save: bool) -> bool {
    let (Some(e), Some(app)) = (current(), app()) else { return true };
    if e.closing.get() { return false }
    // The last syllable is still taken as written
    if save { e.settle() }
    e.closing.set(true);
    if save && !e.store(&app) { e.reopen(&app); return false }
    OPEN.with(|o| o.borrow_mut().take());
    for f in &e.fields { f.release() }
    unsafe { let _ = DestroyWindow(e.hwnd); }
    // Without the day it stood for
    app.redraw(None);
    true
}

impl Editor {
    fn read(&self, app: &App) {
        let r = app.store.borrow().range(self.date, self.date);
        match r { Ok(l) => { self.entries.replace(l); } Err(e) => eprintln!("entries not read: {e}") }
    }
    /// Goes on with an entry of the day, or with a new one.
    fn turn_to(&self, app: &App, key: Option<&Key>) {
        let today = app.count().today;
        let at = key.and_then(|k| self.entries.borrow().iter().position(|e| e.key() == *k));
        let entry = at.map(|n| self.entries.borrow()[n].clone());
        let form = match &entry {
            Some(e) => Form::of(self.date, today, Draft { date: e.date, line: e.line.clone(), more: e.more.clone(), color: e.color }, e.origin.is_some()),
            None => {
                let store = app.store.borrow();
                let kind = store.setting("kind").ok().flatten().and_then(|k| Sort::ALL.get(k.parse::<usize>().ok()?).map(|s| s.0));
                Form::new(self.date, today, kind.unwrap_or(Sort::Event), store.color)
            }
        };
        let m = form.more_text().clone();
        let title = form.title().to_string();
        self.form.replace(form);
        self.entry.replace(entry);
        self.typed.set(None);
        self.fill(TITLE, &title);
        for (n, text) in [(PLACE, m.place), (LINK, m.link), (MEMO, m.memo.replace('\n', "\r\n"))] { self.fill(n, &text) }
        let n = at.unwrap_or(self.entries.borrow().len().saturating_sub(1));
        self.first.set(self.first.get().clamp((n + 1).saturating_sub(ROWS), n));
    }
    fn fill(&self, n: usize, text: &str) {
        if self.fields[n].text() == text { return }
        self.fills.set(true);
        self.fields[n].set(text);
        self.fills.set(false);
    }
    /// Takes what was written into a control of the open list last.
    fn settle(&self) {
        for f in &self.fields { f.finish_syllable() }
        if let Some(n) = self.typed.take() { self.form.borrow_mut().write_small(n == SECOND, &self.fields[n].text()) }
    }
    /// Stores the entry, if there is something to store.
    fn store(&self, app: &App) -> bool {
        self.settle();
        let (d, changed, new) = { let f = self.form.borrow(); (f.result(), f.changed(), f.was.is_none()) };
        let Some(d) = d.filter(|_| changed) else { return true };
        app.edited.set(unsafe { GetTickCount64() });
        if new {
            let kind = Sort::ALL.iter().position(|s| s.0 == Sort::of(&d.line)).unwrap_or(0).to_string();
            let Some(_) = app.change(|s| { if s.setting("kind")?.as_ref() != Some(&kind) { s.set_setting("kind", &kind)? } s.add_all(d.date, d.line, d.more, d.color) }) else { return false };
            return true;
        }
        let scope = self.form.borrow().scope().map_or(Scope::This, |s| SCOPES[s.0]);
        let Some(e) = self.entry.borrow().clone() else { return true };
        app.change(|s| s.revise(&e, d.date, &d.line, &d.more, d.color, scope)).is_some()
    }
    /// Nothing is being stored any more. What was written while a message told that it failed is taken now.
    fn reopen(&self, app: &App) {
        self.closing.set(false);
        let missed = self.missed.take();
        for n in (0..self.fields.len()).filter(|n| missed & 1 << n != 0) { self.wrote(app, n) }
    }
    /// Stores it and goes on with another one. `false` = that failed, and nothing changes.
    fn go_on(&self, app: &App, key: Option<&Key>) -> bool {
        if self.closing.get() { return false }
        self.settle();
        self.closing.set(true);
        let stored = self.store(app);
        self.reopen(app);
        if stored { self.read(app); self.turn_to(app, key) }
        stored
    }
    /// Draws it again. `typing` = the control that is being written into, which keeps its text.
    fn arrange(&self, app: &App, typing: Option<usize>) {
        let mut r = RECT::default();
        unsafe { let _ = GetWindowRect(self.hwnd, &mut r); }
        let at = Area { y: self.top.get(), h: 1, ..area(&r) };
        let work = place::home(at, &work_areas());
        let form = self.form.borrow().clone();
        let entries = self.entries.borrow();
        let key = self.entry.borrow().as_ref().map(|e| e.key());
        let theme = app.solid();
        let head = app.day(self.date, entries.iter().map(|e| listed(e, self.date, &theme)).collect());
        let around = Around { head: &head, chosen: key.and_then(|k| entries.iter().position(|e| e.key() == k)), first: self.first.get(), moved: self.grip.get().and_then(|g| Some((g.0, g.2?))), week_start: app.week_start() };
        let v = day::compose(self.scale.get(), &app.fonts, app.shade(), &form, &around, work.h as f32);
        let small = form.small();
        if typing != Some(TITLE) { self.fill(TITLE, form.title()) }
        for (n, text) in [(FIRST, &small[0]), (SECOND, &small[1])] { if typing != Some(n) { self.fill(n, text) } }
        let lost = v.fields.iter().zip(&self.fields).any(|(r, f)| r.is_none() && unsafe { GetFocus() } == f.hwnd);
        for (f, r) in self.fields.iter().zip(&v.fields) { f.place(*r) }
        let h = v.h as i32;
        let to = if v.fields[TITLE].is_some() { TITLE } else { FIRST };
        self.view.replace(Some(v));
        drop(entries);
        unsafe {
            let y = at.y.min(work.bottom() - h).max(work.y);
            if (r.top, r.bottom) != (y, y + h) { let _ = SetWindowPos(self.hwnd, None, r.left, y, r.right - r.left, h, SWP_NOZORDER | SWP_NOACTIVATE); }
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
        if lost { self.focus(to, false) }
        let now = form.result().filter(|_| form.changed());
        if *self.seen.borrow() != now || !unsafe { IsWindowVisible(self.hwnd) }.as_bool() { self.seen.replace(now); app.redraw(None) }
    }
    /// Puts the cursor into a control, at its end or with all of it selected.
    fn focus(&self, n: usize, all: bool) { unsafe {
        let _ = SetFocus(Some(self.fields[n].hwnd));
        let end = if all { (0, -1) } else { let n = self.fields[n].text().encode_utf16().count(); (n, n as isize) };
        SendMessageW(self.fields[n].hwnd, EM_SETSEL, Some(WPARAM(end.0)), Some(LPARAM(end.1)));
    } }
    fn hit(&self, (x, y): (f32, f32)) -> Option<Do> { self.view.borrow().as_ref()?.panel.hit(x, y).filter(|h| *h != Do::Nothing) }
    /// The mouse is over the open list.
    fn in_list(&self, (x, y): (f32, f32)) -> bool { self.view.borrow().as_ref().and_then(|v| v.list).is_some_and(|r| x >= r.x && x < r.right() && y >= r.y && y < r.bottom()) }
    fn shown(&self) -> usize { self.view.borrow().as_ref().map_or(0, |v| (v.rows.h / (ROW * self.scale.get())).round() as usize) }
    fn shut_list(&self, app: &App) { if self.form.borrow().list.is_some() { self.settle(); self.form.borrow_mut().list = None; self.arrange(app, None) } }

    fn press(&self, app: &App, at: (f32, f32)) {
        self.settle();
        let Some(what) = self.hit(at) else {
            if self.in_list(at) { return self.arrange(app, None) }
            if self.form.borrow().list.is_some() { return self.shut_list(app) }
            // It is moved by its head
            if self.view.borrow().as_ref().is_some_and(|v| at.1 < v.rows.y) { unsafe {
                let mut p = POINT::default();
                let _ = GetCursorPos(&mut p);
                SendMessageW(self.hwnd, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(LPARAM(((p.y as u16 as isize) << 16) | p.x as u16 as isize)));
                let mut r = RECT::default();
                if GetWindowRect(self.hwnd, &mut r).is_ok() { self.top.set(r.top) }
            } }
            return;
        };
        match what {
            Do::Close => { close(); return }
            Do::Save => return self.enter(app),
            Do::Cancel if !self.form.borrow().removing => { finish(false); return }
            Do::Remove if self.form.borrow().was.as_ref().is_some_and(|w| !w.1) => return self.remove(app, Scope::This),
            Do::RemoveScope(i) => return self.remove(app, SCOPES[i]),
            Do::Row(n) => { self.grip.set(Some((n, at.1, None))); unsafe { SetCapture(self.hwnd); } return }
            Do::Check(n) => return self.check(app, n),
            Do::Day(d) => { self.form.borrow_mut().hold(d); unsafe { SetCapture(self.hwnd); } }
            Do::Open => {
                let page = more::web(&self.form.borrow().more_text().link);
                if let Some(page) = page && !show(&page) { self.tells.set(true); message(Some(self.hwnd), "링크를 열 수 없음"); self.tells.set(false) }
            }
            _ => {
                self.form.borrow_mut().press(what);
                // What is shown now is written next
                if what == Do::More && self.form.borrow().more { self.arrange(app, None); return self.focus(PLACE, false) }
            }
        }
        self.arrange(app, None);
    }
    /// The entry is complete: a new one is followed by the next, and changes close the window.
    fn enter(&self, app: &App) {
        let new = self.form.borrow().was.is_none() && self.form.borrow().result().is_some();
        if !new { close(); return }
        let day = self.form.borrow().result().map(|d| d.date);
        if self.go_on(app, None) {
            self.first.set(self.entries.borrow().len());
            if let Some(d) = day && d != self.date { app.frame(d) }
            self.arrange(app, None);
            self.focus(TITLE, false);
        }
    }
    fn check(&self, app: &App, n: usize) {
        let Some(e) = self.entries.borrow().get(n).cloned() else { return };
        let (own, done) = (self.entry.borrow().as_ref().is_some_and(|o| o.key() == e.key()), e.line.done != Some(true));
        let stored = app.change(|s| s.set_done(&e, done)).is_some();
        self.read(app);
        // What is being written about it goes on
        if own && stored {
            let now = self.entries.borrow().iter().find(|o| o.key() == e.key()).cloned();
            if let Some(now) = now { self.entry.replace(Some(now)); self.form.borrow_mut().tick(done) }
        }
        self.arrange(app, None);
    }
    fn remove(&self, app: &App, scope: Scope) {
        let Some(e) = self.entry.borrow().clone() else { return };
        app.edited.set(unsafe { GetTickCount64() });
        if self.closing.replace(true) { return }
        let gone = app.change(|s| s.remove(&e, scope)).is_some();
        self.reopen(app);
        if gone { finish(false); }
    }
    /// The mouse moved with the button held down.
    fn drag(&self, app: &App, at: (f32, f32)) {
        if let Some((n, from, to)) = self.grip.get() {
            if to.is_none() && (at.1 - from).abs() < 5.0 * self.scale.get() { return }
            let day = self.entries.borrow();
            // The others have no place of their own
            if day.get(n).is_none_or(|e| e.origin.is_some() || e.line.span.is_some()) { return }
            let top = self.view.borrow().as_ref().map_or(0.0, |v| v.rows.y);
            let new = (self.first.get().min(day.len() - self.shown()) as f32 + (at.1 - top) / (ROW * self.scale.get())).round().clamp(0.0, day.len() as f32) as usize;
            drop(day);
            if to != Some(new) { self.grip.set(Some((n, from, Some(new)))); self.arrange(app, None) }
        } else if self.form.borrow().holds() && let Some(Do::Day(d)) = self.hit(at) && self.form.borrow_mut().reach(d) { self.arrange(app, None) }
    }
    fn let_go(&self, app: &App) {
        let grip = self.grip.take();
        let held = self.form.borrow().holds();
        unsafe { if GetCapture() == self.hwnd { let _ = ReleaseCapture(); } }
        match grip {
            Some((n, _, None)) => {
                let key = self.entries.borrow().get(n).map(|e| e.key());
                if self.entry.borrow().as_ref().map(|e| e.key()) == key || self.go_on(app, key.as_ref()) { self.arrange(app, None); self.focus(TITLE, false) }
            }
            Some((n, _, Some(to))) => {
                let (e, to) = { let day = self.entries.borrow(); (day[n].clone(), day[..to].iter().enumerate().filter(|(i, e)| *i != n && e.origin.is_none() && e.line.span.is_none()).count()) };
                app.change(|s| s.put_at(&e, to));
                self.read(app);
                self.arrange(app, None);
            }
            None if held => { self.form.borrow_mut().let_go(); self.arrange(app, None) }
            None => {}
        }
    }
    fn turn_wheel(&self, app: &App, turned: i32, at: (f32, f32)) {
        let turned = self.wheel.get() + turned;
        self.wheel.set(turned % 120);
        let steps = -(turned / 120);
        if steps == 0 || self.grip.get().is_some() { return }
        if self.in_list(at) {
            if !matches!(self.form.borrow().list, Some(List::Date | List::Last)) { return }
            self.form.borrow_mut().press(Do::Turn(steps));
        } else {
            let most = self.entries.borrow().len() - self.shown();
            self.first.set(self.first.get().min(most).saturating_add_signed(steps as isize).min(most));
        }
        self.arrange(app, None);
    }
    /// Something was written.
    fn wrote(&self, app: &App, n: usize) {
        let text = |n: usize| self.fields[n].text();
        match n {
            TITLE => self.form.borrow_mut().write_title(&text(TITLE)),
            FIRST | SECOND => {
                self.typed.set(Some(n));
                // A day is only taken when it is complete
                let f = self.form.borrow();
                if n == SECOND && f.list == Some(List::Repeat) && f.ends() == Ends::Day { return }
                drop(f);
                self.form.borrow_mut().write_small(n == SECOND, &text(n));
            }
            _ => self.form.borrow_mut().write_more(&text(PLACE), &text(LINK), &text(MEMO)),
        }
        self.arrange(app, Some(n));
    }
}

unsafe extern "system" fn editor_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let other = || DefWindowProcW(hwnd, msg, w, l);
    let (Some(e), Some(app)) = (current().filter(|e| e.hwnd == hwnd), app()) else { return other() };
    let at = ((l.0 as i16) as f32 + 0.5, ((l.0 >> 16) as i16) as f32 + 0.5);
    match msg {
        WM_PAINT => { let v = e.view.borrow(); if let Some(v) = &*v {
            let mut shapes = v.panel.shapes.clone();
            shapes.extend(e.fields.iter().position(|f| f.hwnd == GetFocus()).and_then(|n| v.around(n, e.scale.get(), app.shade())));
            sheet::paint(&app, hwnd, &shapes, &[], &app.shade().theme(), e.scale.get()) } else { return other() } }
        WM_ERASEBKGND => return LRESULT(1),
        WM_CTLCOLOREDIT => { let s = app.shade(); return sheet::colors(w, s.ink, if e.fields[FIRST..].iter().any(|f| f.hwnd.0 as isize == l.0) { s.chip } else { s.raise }) }
        WM_COMMAND if e.fills.get() => {}
        WM_COMMAND if e.closing.get() => if (w.0 >> 16) as u32 == EN_CHANGE && let Some(n) = e.fields.iter().position(|f| f.hwnd.0 as isize == l.0) { e.missed.set(e.missed.get() | 1 << n) },
        WM_COMMAND => if let Some(n) = e.fields.iter().position(|f| f.hwnd.0 as isize == l.0) { match (w.0 >> 16) as u32 {
            EN_CHANGE => e.wrote(&app, n),
            EN_KILLFOCUS if e.typed.get() == Some(n) => { e.settle(); e.arrange(&app, None) }
            EN_SETFOCUS | EN_KILLFOCUS => { let _ = InvalidateRect(Some(hwnd), None, false); }
            _ => {}
        } },
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => e.press(&app, at),
        WM_MOUSEMOVE if w.0 & 1 != 0 => e.drag(&app, at),
        WM_LBUTTONUP => e.let_go(&app),
        // Another window has taken the mouse
        WM_CAPTURECHANGED if HWND(l.0 as *mut _) != hwnd => if e.grip.take().is_some_and(|g| g.2.is_some()) { e.arrange(&app, None) },
        WM_MOUSEWHEEL => e.turn_wheel(&app, (w.0 >> 16) as i16 as i32, sheet::mouse(hwnd)),
        WM_SETCURSOR if HWND(w.0 as *mut _) == hwnd => { SetCursor(LoadCursorW(None, if e.hit(sheet::mouse(hwnd)).is_some() { IDC_HAND } else { IDC_ARROW }).ok()); return LRESULT(1) }
        WM_DPICHANGED => {
            let to = &*(l.0 as *const RECT);
            e.scale.set(scale_of(hwnd));
            for f in &e.fields { f.scale(e.scale.get()) }
            let _ = SetWindowPos(hwnd, None, to.left, to.top, (WIDTH * e.scale.get()).round() as i32, to.bottom - to.top, SWP_NOZORDER | SWP_NOACTIVATE);
            e.top.set(to.top);
            e.arrange(&app, e.typed.get());
        }
        WM_SETFOCUS => e.focus(TITLE, false),
        WM_ACTIVATE if w.0 & 0xffff == 0 && !e.closing.get() && !e.tells.get() => { let _ = PostMessageW(Some(hwnd), DONE, WPARAM(0), LPARAM(0)); }
        ENTER => {
            let list = e.form.borrow().list;
            e.settle();
            match list {
                Some(List::Remind) if w.0 >= FIRST && e.form.borrow().new_reminder().is_some() => { e.form.borrow_mut().press(Do::AddRemind); e.arrange(&app, None) }
                Some(_) => e.shut_list(&app),
                None => e.enter(&app),
            }
        }
        DONE => { close(); }
        // One step back after the other
        WM_CLOSE => if e.form.borrow().list.is_some() { e.shut_list(&app) } else if e.form.borrow().removing { e.form.borrow_mut().press(Do::Cancel); e.arrange(&app, None) } else { close(); },
        _ => return other(),
    }
    LRESULT(0)
} }
unsafe extern "system" fn field_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let Some((e, n)) = current().and_then(|e| { let n = e.fields.iter().position(|f| f.hwnd == hwnd)?; Some((e, n)) }) else { return DefWindowProcW(hwnd, msg, w, l) };
    let held = |k: VIRTUAL_KEY| GetKeyState(k.0 as i32) < 0;
    let leaves = n != MEMO || held(VK_CONTROL);
    match msg {
        WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) {
            VK_ESCAPE => { let _ = PostMessageW(Some(e.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)); return LRESULT(0) }
            VK_RETURN if leaves => { let _ = PostMessageW(Some(e.hwnd), ENTER, WPARAM(n), LPARAM(0)); return LRESULT(0) }
            VK_TAB => {
                let step = if held(VK_SHIFT) { e.fields.len() - 1 } else { 1 };
                let mut to = n;
                loop { to = (to + step) % e.fields.len(); if to == n || IsWindowVisible(e.fields[to].hwnd).as_bool() { break } }
                e.focus(to, to != MEMO);
                return LRESULT(0);
            }
            VK_A if held(VK_CONTROL) => { SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1))); return LRESULT(0) }
            _ => {}
        },
        // A click into the entry itself shuts the list
        WM_LBUTTONDOWN if n < FIRST && e.form.borrow().list.is_some() => if let Some(app) = app() { e.shut_list(&app) },
        // Characters of the keys above, which would only beep
        WM_CHAR if matches!(w.0, 1 | 9 | 27) || (leaves && matches!(w.0, 10 | 13)) => return LRESULT(0),
        _ => {}
    }
    CallWindowProcW(e.fields[n].before, hwnd, msg, w, l)
} }
