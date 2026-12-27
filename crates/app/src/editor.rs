//! The window of a day: its entries, and one that is written or changed. Saved when it closes.
use crate::{app::{App, SCOPES, app, listed}, sheet::{self, Field}, system::{area, message, show, work_areas}};
use playvas_calendar_core::{date::Date, day::{self, Around, Dressing, FIRST, LINK, MEMO, PLACE, ROW, ROWS, SECOND, TITLE, View, WIDTH}, form::{Do, Draft, Ends, Form, List, Sort}, more::{self, MEMO as LETTERS}, place::{self, Area}, style::{self, Decor, Every, STICKERS, Wash}};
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
/// Timer: a sticker was written. It may come in several pieces.
const WRITTEN: usize = 1;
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
    /// What is on the day, while that is chosen, and as it is stored. The slider that is held.
    dressing: RefCell<Option<Dressing>>, stored: RefCell<Dressing>, /// What lay on the day every month or year before the window changed it. It stays when the day alone gets something else.
    under: Cell<Option<Every>>, slide: Cell<Option<usize>>,
    /// How much of a new colour is seen.
    part: Cell<u8>,
    /// It was opened for what is on the day.
    dresses: Cell<bool>,
    /// Text and background of the title.
    title: Cell<(u32, u32)>,
    /// The control of a list that was written into since its value was taken.
    typed: Cell<Option<usize>>,
    /// What the calendar shows of it.
    seen: RefCell<Option<Draft>>,
    /// The text controls are being filled, a message is shown, the window is being saved.
    fills: Cell<bool>, tells: Cell<bool>, /// It closes once `tells` is over.
    shut: Cell<bool>, closing: Cell<bool>,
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

/// What is tried out on the day of the window.
pub fn decor() -> Option<(Date, Decor)> {
    let e = current().filter(|e| e.slide.get().is_some())?;
    let k = e.dressing.try_borrow().ok()?.as_ref()?.decor.clone();
    Some((e.date, k))
}

pub fn register(instance: HINSTANCE) { sheet::register(instance, CLASS, Some(editor_proc)) }

/// Opens next to the cell. `at` = the entry that is changed, `days` = those of a new one, `dress` = begins with what is on the day.
pub fn open(app: &App, date: Date, at: Option<&Key>, days: Option<(Date, Date)>, cell: Area, dress: bool) -> Result<()> { unsafe {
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
    let e = Rc::new(Editor { hwnd, scale: Cell::new(scale), date, fields, top: Cell::new(cell.y.max(work.y)), form: RefCell::new(Form::new(date, app.count().today, Sort::Event, 0)), entries: Default::default(), entry: Default::default(), view: Default::default(), first: Default::default(), grip: Default::default(), wheel: Default::default(), dressing: Default::default(), stored: Default::default(), slide: Default::default(), part: Cell::new(style::PART), under: Default::default(), shut: Default::default(), dresses: Cell::new(dress), title: Default::default(), typed: Default::default(), seen: Default::default(), fills: Default::default(), tells: Default::default(), closing: Default::default(), missed: Default::default() });
    OPEN.with(|o| *o.borrow_mut() = Some(e.clone()));
    e.read(app);
    e.turn_to(app, at);
    if let Some((a, b)) = days { let mut f = e.form.borrow_mut(); *f = f.clone().over(a, b) }
    if dress { e.dress(app) }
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
    // A window of Windows that belongs to it is waited for
    if e.closing.get() || e.tells.get() { return false }
    // The last syllable is still taken as written
    if save { e.settle() }
    e.closing.set(true);
    e.end_slide(&app);
    e.take_sticker(&app);
    if save && !e.store(&app) { e.reopen(&app); return false }
    OPEN.with(|o| o.borrow_mut().take());
    for f in &e.fields { f.release() }
    unsafe { let _ = DestroyWindow(e.hwnd); }
    // Without the day it stood for
    app.redraw(None);
    true
}

/// Stores what was written before Windows ends, also while a window of Windows that belongs to it is open.
pub fn leave() -> bool {
    let (Some(e), Some(app)) = (current(), app()) else { return true };
    if e.tells.get() { e.go_on(&app, None) } else { close() }
}
/// Stores and closes, as soon as a window of Windows that belongs to it is closed.
pub fn close_soon() {
    if !close() && let Some(e) = current() && e.tells.get() { e.shut.set(true) }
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
        let mut form = form;
        form.recent = app.recent();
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
        let style = d.more.style;
        let restyled = style != self.form.borrow().was.as_ref().map_or(Default::default(), |w| w.0.more.style);
        app.edited.set(unsafe { GetTickCount64() });
        if new {
            let kind = Sort::ALL.iter().position(|s| s.0 == Sort::of(&d.line)).unwrap_or(0).to_string();
            let Some(_) = app.change(|s| { if s.setting("kind")?.as_ref() != Some(&kind) { s.set_setting("kind", &kind)? } s.add_all(d.date, d.line, d.more, d.color) }) else { return false };
            if restyled { app.used(style) }
            return true;
        }
        let scope = self.form.borrow().scope().map_or(Scope::This, |s| SCOPES[s.0]);
        let Some(e) = self.entry.borrow().clone() else { return true };
        // Another computer may have removed it meanwhile. What is written is not lost with it
        if matches!(app.store.borrow().find(&e.key()), Ok(None)) {
            let mut line = d.line;
            if e.origin.is_some() { line.repeat = None }
            return app.change(|s| s.add_all(d.date, line, d.more, d.color)).is_some();
        }
        let stored = app.change(|s| s.revise(&e, d.date, &d.line, &d.more, d.color, scope)).is_some();
        if stored && restyled { app.used(style) }
        stored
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
        let dressing = self.dressing.borrow().clone();
        let entries = self.entries.borrow();
        let key = self.entry.borrow().as_ref().map(|e| e.key());
        let head = app.day(self.date, entries.iter().map(|e| listed(e, self.date)).collect());
        let around = Around { head: &head, chosen: key.and_then(|k| entries.iter().position(|e| e.key() == k)), first: self.first.get(), moved: self.grip.get().and_then(|g| Some((g.0, g.2?))), week_start: app.week_start(), dressing: dressing.as_ref() };
        let v = day::compose(self.scale.get(), &app.fonts, app.shade(), &form, &around, work.h as f32);
        let small = form.small();
        if typing != Some(TITLE) { self.fill(TITLE, form.title()) }
        if dressing.is_none() { for (n, text) in [(FIRST, &small[0]), (SECOND, &small[1])] { if typing != Some(n) { self.fill(n, text) } } }
        let title = day::title_colors(&form, app.shade());
        if self.title.replace(title) != title { unsafe { let _ = InvalidateRect(Some(self.fields[TITLE].hwnd), None, true); } }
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
        // A list may lie over it
        if self.view.borrow().as_ref().is_none_or(|v| v.fields[n].is_none()) { if GetFocus() != self.hwnd { let _ = SetFocus(Some(self.hwnd)); } return }
        let _ = SetFocus(Some(self.fields[n].hwnd));
        let end = if all { (0, -1) } else { let n = self.fields[n].text().encode_utf16().count(); (n, n as isize) };
        SendMessageW(self.fields[n].hwnd, EM_SETSEL, Some(WPARAM(end.0)), Some(LPARAM(end.1)));
    } }
    fn hit(&self, (x, y): (f32, f32)) -> Option<Do> { self.view.borrow().as_ref()?.panel.hit(x, y).filter(|h| *h != Do::Nothing) }
    /// The mouse is over the open list.
    fn in_list(&self, (x, y): (f32, f32)) -> bool { self.view.borrow().as_ref().and_then(|v| v.list).is_some_and(|r| x >= r.x && x < r.right() && y >= r.y && y < r.bottom()) }
    fn shown(&self) -> usize { self.view.borrow().as_ref().map_or(0, |v| (v.rows.h / (ROW * self.scale.get())).round() as usize) }
    fn shut_list(&self, app: &App) { if self.form.borrow().list.is_some() { self.settle(); self.form.borrow_mut().list = None; self.arrange(app, None) } }

    /// Shows what is on the day, or the entry again.
    fn dress(&self, app: &App) {
        self.take_sticker(app);
        if self.dressing.take().is_some() { return }
        let read = app.store.borrow().decor(self.date);
        match read {
            Ok((decor, every)) => {
                if let Some(w) = decor.wash { self.part.set(w.part) }
                let now = Dressing { decor, every, writes: false };
                self.stored.replace(now.clone());
                self.under.set(Some(every).filter(|e| *e != Every::Once));
                self.form.borrow_mut().list = None;
                self.dressing.replace(Some(now));
            }
            Err(e) => eprintln!("day not read: {e}"),
        }
    }
    /// Done with what is on the day.
    fn dressed(&self, app: &App) {
        if self.dresses.get() { close(); return }
        self.dress(app);
        self.arrange(app, None);
        self.focus(TITLE, false);
    }
    /// Stores what was chosen for the day.
    fn keep_decor(&self, app: &App) {
        let Some(mut k) = self.dressing.borrow().clone() else { return };
        let was = self.stored.borrow().clone();
        if (&k.decor, k.every) == (&was.decor, was.every) || (k.decor.is_empty() && was.decor.is_empty()) { return }
        // What another computer has put there since stays, unless it was changed here as well
        let there = app.store.borrow().decor(self.date);
        if let Ok((there, every)) = there && every == was.every {
            if k.decor.wash == was.decor.wash { k.decor.wash = there.wash }
            if k.decor.sticker == was.decor.sticker { k.decor.sticker = there.sticker }
        }
        let from = Some(was.every).filter(|e| k.every != Every::Once || self.under.get() != Some(*e));
        if app.change(|s| s.set_decor(self.date, &k.decor, k.every, from)).is_none() { self.dressing.replace(Some(Dressing { writes: k.writes, ..was })); return }
        // Another one may lie below the one that was taken away, or above the new one
        let read = app.store.borrow().decor(self.date);
        let now = match read { Ok((decor, every)) if !decor.is_empty() => { if every != k.every { self.under.set(Some(every).filter(|e| *e != Every::Once)) } Dressing { decor, every, writes: k.writes } } _ => k };
        self.stored.replace(now.clone());
        self.dressing.replace(Some(now));
    }
    fn decorate(&self, app: &App, what: Do) {
        let Some(mut k) = self.dressing.borrow().clone() else { return };
        match what {
            Do::Wash(c) => k.decor.wash = c.map(|color| Wash { color, part: self.part.get() }),
            Do::PickWash => if let Some(color) = self.ask_color(app, k.decor.wash.map(|w| w.color)) { k.decor.wash = Some(Wash { color, part: self.part.get() }) },
            Do::Part(part) => { self.part.set(part); if let Some(w) = &mut k.decor.wash { w.part = part } }
            Do::Every(e) => k.every = e,
            Do::Sticker(n) => { let new = n.map_or("", |n| STICKERS[n]); k.decor.sticker = if k.decor.sticker == new { String::new() } else { new.into() }; k.writes = false }
            Do::Emoji => k.writes = true,
            _ => {}
        }
        self.dressing.replace(Some(k));
        if self.slide.get().is_none() { self.keep_decor(app) }
        self.arrange(app, None);
        if what == Do::Emoji { self.focus(FIRST, true); app.show_emoji() }
    }
    /// Takes the last sign of what was written as the sticker.
    fn take_sticker(&self, app: &App) {
        if !self.dressing.borrow().as_ref().is_some_and(|k| k.writes) { return }
        unsafe { let _ = KillTimer(Some(self.hwnd), WRITTEN); }
        let text = self.fields[FIRST].text();
        if text.is_empty() { return }
        self.fill(FIRST, "");
        let Some(sticker) = style::sticker(&text) else { return };
        if let Some(k) = &mut *self.dressing.borrow_mut() { k.decor.sticker = sticker.into() }
        self.keep_decor(app);
    }
    fn ask_color(&self, app: &App, now: Option<u32>) -> Option<u32> {
        self.tells.set(true);
        let c = app.pick_color(self.hwnd, now);
        self.tells.set(false);
        unsafe { let _ = SetForegroundWindow(self.hwnd); if self.shut.take() { let _ = PostMessageW(Some(self.hwnd), DONE, WPARAM(0), LPARAM(0)); } }
        c
    }

    fn press(&self, app: &App, at: (f32, f32)) {
        self.settle();
        self.take_sticker(app);
        let slide = self.view.borrow().as_ref().and_then(|v| v.panel.slide(at.0, at.1));
        if slide.is_some() { self.slide.set(slide); unsafe { SetCapture(self.hwnd); } return self.slid(app, at.0) }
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
            Do::Save if self.dressing.borrow().is_some() => return self.dressed(app),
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
            Do::Decor => { self.dresses.set(false); self.dress(app); self.arrange(app, None); return self.focus(TITLE, false) }
            Do::Wash(_) | Do::PickWash | Do::Part(_) | Do::Every(_) | Do::Sticker(_) | Do::Emoji => return self.decorate(app, what),
            Do::Pick(back) => {
                let now = { let f = self.form.borrow(); let s = f.shown().more.style; if back { s.back } else { s.ink } };
                if let Some(c) = self.ask_color(app, now) { self.form.borrow_mut().press(if back { Do::Back(Some(c)) } else { Do::Ink(Some(c)) }) }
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
            // Nothing else of it: what another computer has changed would look like something that is taken back here
            if let Some(o) = self.entry.borrow_mut().as_mut() { o.line.done = Some(done) }
            self.form.borrow_mut().tick(done);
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
    /// The slider follows the mouse. It is stored when it is let go.
    fn slid(&self, app: &App, x: f32) {
        let what = self.slide.get().and_then(|n| Some(self.view.borrow().as_ref()?.panel.slides().get(n)?.at(x)));
        let Some(Do::Part(part)) = what else { return };
        let same = self.dressing.borrow().as_ref().and_then(|k| k.decor.wash).is_none_or(|w| w.part == part);
        if !same { self.decorate(app, Do::Part(part)); app.redraw(None) }
    }
    fn end_slide(&self, app: &App) -> bool {
        if self.slide.take().is_none() { return false }
        self.keep_decor(app);
        self.arrange(app, None);
        true
    }
    /// The mouse moved with the button held down.
    fn drag(&self, app: &App, at: (f32, f32)) {
        if self.slide.get().is_some() { return self.slid(app, at.0) }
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
        if self.end_slide(app) { unsafe { let _ = ReleaseCapture(); } return }
        let grip = self.grip.take();
        let held = self.form.borrow().holds();
        unsafe { if GetCapture() == self.hwnd { let _ = ReleaseCapture(); } }
        match grip {
            Some((n, _, None)) => {
                self.dressing.take();
                self.dresses.set(false);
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
        if self.dressing.borrow().is_some() { if n == FIRST { unsafe { SetTimer(Some(self.hwnd), WRITTEN, 150, None); } } return }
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
        WM_CTLCOLOREDIT => {
            let s = app.shade();
            if e.fields[TITLE].hwnd.0 as isize == l.0 { let (ink, back) = e.title.get(); return sheet::colors(w, ink, back) }
            return sheet::colors(w, s.ink, if e.dressing.borrow().is_none() && e.fields[FIRST..].iter().any(|f| f.hwnd.0 as isize == l.0) { s.chip } else { s.raise });
        }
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
        WM_CAPTURECHANGED if HWND(l.0 as *mut _) != hwnd => if e.end_slide(&app) {} else if e.grip.take().is_some_and(|g| g.2.is_some()) { e.arrange(&app, None) },
        WM_MOUSEWHEEL => e.turn_wheel(&app, (w.0 >> 16) as i16 as i32, sheet::mouse(hwnd)),
        WM_SETCURSOR if HWND(w.0 as *mut _) == hwnd => { SetCursor(LoadCursorW(None, if e.hit(sheet::mouse(hwnd)).is_some() || { let (x, y) = sheet::mouse(hwnd); e.view.borrow().as_ref().is_some_and(|v| v.panel.slide(x, y).is_some()) } { IDC_HAND } else { IDC_ARROW }).ok()); return LRESULT(1) }
        WM_DPICHANGED => {
            let to = &*(l.0 as *const RECT);
            e.scale.set(scale_of(hwnd));
            for f in &e.fields { f.scale(e.scale.get()) }
            let _ = SetWindowPos(hwnd, None, to.left, to.top, (WIDTH * e.scale.get()).round() as i32, to.bottom - to.top, SWP_NOZORDER | SWP_NOACTIVATE);
            e.top.set(to.top);
            e.arrange(&app, e.typed.get());
        }
        WM_SETFOCUS => e.focus(TITLE, false),
        WM_TIMER if w.0 == WRITTEN => { e.take_sticker(&app); e.arrange(&app, None) }
        // While no text control is visible
        WM_KEYDOWN if w.0 == VK_ESCAPE.0 as usize => { let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)); }
        WM_KEYDOWN if w.0 == VK_RETURN.0 as usize => if e.dressing.borrow().is_some() { e.dressed(&app) } else { e.shut_list(&app) },
        WM_ACTIVATE if w.0 & 0xffff == 0 && !e.closing.get() && !e.tells.get() => { let _ = PostMessageW(Some(hwnd), DONE, WPARAM(0), LPARAM(0)); }
        ENTER if e.dressing.borrow().is_some() => { e.take_sticker(&app); e.arrange(&app, None) }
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
        WM_CLOSE => if e.dressing.borrow().is_some() { e.dressed(&app) } else if e.form.borrow().list.is_some() { e.shut_list(&app) } else if e.form.borrow().removing { e.form.borrow_mut().press(Do::Cancel); e.arrange(&app, None) } else { close(); },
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
