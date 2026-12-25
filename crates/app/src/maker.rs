//! The window in which a theme is made. The calendar shows it at once, and nothing is stored before the button for it.
use crate::{app::{App, app}, files, settings, sheet::{self, Field}, system::{message, work_areas}};
use playvas_calendar_core::{maker::{self, Around, Make, View, WIDTH}, own::{self, Base, NAME, Own, STARTS}, place};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::{Controls::EM_SETSEL, HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};
use windows::core::*;

const CLASS: PCWSTR = w!("PlayvasCalendarMaker");

struct Maker {
    hwnd: HWND, field: Field, scale: Cell<f32>, own: RefCell<Own>, /// The one that is changed.
    id: Option<String>, /// As it was when the window was opened.
    first: (String, Own),
    /// Copies of pictures that were made here.
    fresh: RefCell<Vec<String>>,
    view: RefCell<Option<View>>, slide: Cell<Option<usize>>, /// A window of Windows is open.
    busy: Cell<bool>, asks: Cell<bool>,
}
thread_local! { static OPEN: RefCell<Option<Rc<Maker>>> = const { RefCell::new(None) }; }
fn current() -> Option<Rc<Maker>> { OPEN.with(|o| o.borrow().clone()) }

pub fn register(instance: HINSTANCE) { sheet::register(instance, CLASS, Some(maker_proc)) }
/// Brings it to the front. `false` = it is not open.
pub fn raise() -> bool { current().is_some_and(|m| { unsafe { let _ = SetForegroundWindow(m.hwnd); } true }) }

/// Shows what was changed elsewhere.
pub fn refresh(app: &App) { if let Some(m) = current() { m.arrange(app) } }
/// Before the program ends. `false` = something would be lost, and the window asks about it.
pub fn leave(app: &App) -> bool {
    let Some(m) = current() else { return true };
    m.field.finish_syllable();
    if m.busy.get() || m.changed() { if !m.busy.get() { m.asks.set(true); m.arrange(app) } raise(); return false }
    close();
    true
}
/// `of` = id and name of the one that is changed, `fresh` = a copy of a picture that was made for it.
pub fn open(app: &App, own: Own, of: Option<(String, String)>, fresh: Option<String>) -> Result<()> { unsafe {
    if raise() { return Ok(()) }
    let scale = app.scale();
    let changed = fresh.is_some();
    let (id, name) = of.map_or_else(|| (None, app.free_name()), |(id, name)| (Some(id), name));
    // As high as it is drawn, next to the calendar if there is room
    let h = maker::compose(scale, &app.fonts, app.shade(), &own, Around { editing: id.is_some(), start: None, dense: 100, asks: false }).h;
    let a = place::beside(app.place(), ((WIDTH * scale).round() as i32, h as i32), (12.0 * scale) as i32, false, &work_areas());
    let hwnd = sheet::window(CLASS, w!("Playvas Calendar"), WS_EX_APPWINDOW, a.x, a.y, a.w, a.h)?;
    let field = Field::with(hwnd, &name, 14.0, 400, false, NAME, scale, field_proc).inspect_err(|_| { let _ = DestroyWindow(hwnd); })?;
    // A picture that was chosen is something that could be lost
    let first = (name, if changed { Own::default() } else { own.clone() });
    let m = Rc::new(Maker { hwnd, field, scale: Cell::new(scale), own: RefCell::new(own), id, first, fresh: RefCell::new(fresh.into_iter().collect()), view: Default::default(), slide: Default::default(), busy: Default::default(), asks: Default::default() });
    OPEN.with(|o| *o.borrow_mut() = Some(m.clone()));
    m.show(app);
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = SetForegroundWindow(hwnd);
    Ok(())
} }
/// Closes it without storing anything.
pub fn close() {
    let Some(m) = OPEN.with(|o| o.borrow_mut().take()) else { return };
    m.field.release();
    unsafe { let _ = DestroyWindow(m.hwnd); }
    if let Some(app) = app() {
        app.try_own(None);
        for file in m.fresh.take() { app.forget_photo(&file) }
    }
}

impl Maker {
    /// Draws the window, and the calendar with what was chosen.
    fn show(&self, app: &App) {
        app.try_own(Some(&self.own.borrow()));
        self.arrange(app);
    }
    fn arrange(&self, app: &App) {
        let own = self.own.borrow();
        let seen = app.desktop();
        let around = Around { editing: self.id.is_some(), start: (0..STARTS.len()).find(|n| own::start(*n, seen.as_ref()) == *own), dense: (own.dressed(None, false).sheet.1 * 100.0).round() as u32, asks: self.asks.get() };
        let v = maker::compose(self.scale.get(), &app.fonts, app.shade(), &own, around);
        self.field.place(Some(v.name));
        self.view.replace(Some(v));
        unsafe {
            SendMessageW(self.hwnd, WM_SETICON, Some(WPARAM(ICON_SMALL as usize)), Some(LPARAM(app.tray_icon().0 as isize)));
            let _ = InvalidateRect(Some(self.hwnd), None, false);
            let _ = InvalidateRect(Some(self.field.hwnd), None, true);
        }
    }
    fn name(&self) -> String { own::name(&self.field.text()) }
    fn changed(&self) -> bool { *self.own.borrow() != self.first.1 || self.name() != self.first.0 }
    fn set(&self, app: &App, f: impl FnOnce(&mut Own)) {
        let before = self.own.borrow().clone();
        f(&mut self.own.borrow_mut());
        if *self.own.borrow() != before { self.show(app) } else { self.arrange(app) }
    }
    /// Runs something that opens a window of Windows above this one. `None` when this one is gone afterwards.
    fn ask<T>(&self, f: impl FnOnce() -> T) -> Option<T> {
        if self.busy.replace(true) { return None }
        let r = f();
        self.busy.set(false);
        current().filter(|m| m.hwnd == self.hwnd).map(|_| { unsafe { let _ = SetForegroundWindow(self.hwnd); } r })
    }
    fn mix(&self, app: &App, now: u32, to: impl FnOnce(&mut Own, u32)) {
        if let Some(Some(c)) = self.ask(|| app.pick_color(self.hwnd, Some(now))) { self.set(app, |o| to(o, c)) }
    }
    fn press(&self, app: &App, what: Make) {
        if self.busy.get() { return }
        self.field.finish_syllable();
        if !matches!(what, Make::Cancel) { self.asks.set(false) }
        let now = self.own.borrow().clone();
        match what {
            Make::Start(n) => { let new = own::start(n, app.desktop().as_ref()); self.set(app, |o| *o = new) }
            Make::Set(new) => self.set(app, |o| *o = new),
            Make::Radius(n) => self.set(app, |o| o.radius = n),
            Make::Opacity(n) => self.set(app, |o| o.opacity = n),
            Make::MixSheet(n) => self.mix(app, now.colors[n], |o, c| o.colors[n] = c),
            Make::MixInk => self.mix(app, now.ink.unwrap_or(now.dressed(None, false).ink), |o, c| o.ink = Some(c)),
            Make::MixAccent => self.mix(app, now.accent, |o, c| o.accent = c),
            Make::Photo => match self.ask(|| files::ask_open(self.hwnd, files::Kind::Picture)) {
                Some(Ok(Some(path))) => match app.new_photo(&path) {
                    Ok(photo) => { self.fresh.borrow_mut().push(photo.0.clone()); self.set(app, |o| (o.base, o.photo) = (Base::Photo, Some(photo))) }
                    Err(e) => { self.ask(|| message(Some(self.hwnd), &e)); }
                },
                Some(Err(e)) => { self.ask(|| message(Some(self.hwnd), &format!("파일을 고를 수 없음\n{e}"))); }
                _ => {}
            },
            Make::Export => {
                let name = Some(self.name()).filter(|n| !n.is_empty()).unwrap_or_else(|| self.first.0.clone());
                let file: String = name.chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
                let done = self.ask(|| app.pack_own(&name, &now).and_then(|b| files::ask_save(self.hwnd, &file, files::Kind::Theme).map_err(|e| e.to_string())?.map_or(Ok(()), |p| files::write(&p, &b).map_err(|e| e.to_string()))));
                if let Some(Err(e)) = done { self.ask(|| message(Some(self.hwnd), &format!("내보내기 실패\n{e}"))); }
            }
            Make::Save => {
                let name = Some(self.name()).filter(|n| !n.is_empty()).unwrap_or_else(|| app.free_name());
                match app.keep_own(self.id.clone(), name, now) { Ok(()) => { close(); settings::show_themes(app, true) } Err(e) => { self.ask(|| message(Some(self.hwnd), &e)); } }
            }
            Make::Cancel if self.changed() && !self.asks.get() => { self.asks.set(true); self.arrange(app) }
            Make::Cancel | Make::Leave => { close(); settings::show_themes(app, false) }
            Make::Stay => self.arrange(app),
        }
    }
    fn hit(&self, (x, y): (f32, f32)) -> Option<Make> { self.view.borrow().as_ref()?.panel.hit(x, y) }
    fn slide_at(&self, (x, y): (f32, f32)) -> Option<usize> { self.view.borrow().as_ref()?.panel.slide(x, y) }
    /// What the slider means that is being dragged, with the mouse at `x`.
    fn slid(&self, x: f32) -> Option<Make> { Some(self.view.borrow().as_ref()?.panel.slides().get(self.slide.get()?)?.at(x)) }
}

unsafe extern "system" fn maker_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let other = || DefWindowProcW(hwnd, msg, w, l);
    let (Some(m), Some(app)) = (current().filter(|m| m.hwnd == hwnd), app()) else { return other() };
    match msg {
        WM_PAINT => { let v = m.view.borrow(); if let Some(v) = &*v { sheet::paint(&app, hwnd, &v.panel.shapes, &[], &app.shade().theme(), m.scale.get()) } else { return other() } }
        WM_ERASEBKGND => return LRESULT(1),
        WM_CTLCOLOREDIT => return sheet::field_colors(w, app.shade()),
        // The window is moved by its header
        WM_NCHITTEST => { let at = sheet::mouse(hwnd); return LRESULT(if at.1 < 40.0 * m.scale.get() && m.hit(at).is_none() { HTCAPTION } else { HTCLIENT } as isize) }
        WM_LBUTTONDOWN => {
            let at = ((l.0 as i16) as f32 + 0.5, ((l.0 >> 16) as i16) as f32 + 0.5);
            m.slide.set(m.slide_at(at));
            if m.slide.get().is_some() { SetCapture(hwnd); if let Some(a) = m.slid(at.0) { m.press(&app, a) } }
            else if let Some(a) = m.hit(at) { m.press(&app, a) }
        }
        WM_MOUSEMOVE => if let Some(a) = m.slid((l.0 as i16) as f32 + 0.5) { m.press(&app, a) },
        WM_LBUTTONUP => if m.slide.take().is_some() { let _ = ReleaseCapture(); },
        WM_CAPTURECHANGED => { m.slide.take(); }
        WM_SETCURSOR if HWND(w.0 as *mut _) == hwnd && (l.0 & 0xffff) as u32 == HTCLIENT => {
            let at = sheet::mouse(hwnd);
            SetCursor(LoadCursorW(None, if m.hit(at).is_some() || m.slide_at(at).is_some() { IDC_HAND } else { IDC_ARROW }).ok());
            return LRESULT(1);
        }
        WM_KEYDOWN if VIRTUAL_KEY(w.0 as u16) == VK_ESCAPE => m.press(&app, if m.asks.get() { Make::Stay } else { Make::Cancel }),
        WM_DPICHANGED => {
            let r = &*(l.0 as *const RECT);
            m.scale.set(GetDpiForWindow(hwnd).max(96) as f32 / 96.0);
            m.field.scale(m.scale.get());
            m.arrange(&app);
            let h = m.view.borrow().as_ref().map_or(r.bottom - r.top, |v| v.h as i32);
            let _ = SetWindowPos(hwnd, None, r.left, r.top, (WIDTH * m.scale.get()).round() as i32, h, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        WM_CLOSE => m.press(&app, Make::Cancel),
        _ => return other(),
    }
    LRESULT(0)
} }
unsafe extern "system" fn field_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let Some(m) = current().filter(|m| m.field.hwnd == hwnd) else { return DefWindowProcW(hwnd, msg, w, l) };
    match msg {
        WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) {
            VK_ESCAPE => { let _ = PostMessageW(Some(m.hwnd), WM_KEYDOWN, WPARAM(VK_ESCAPE.0 as usize), LPARAM(0)); return LRESULT(0) }
            VK_RETURN => { m.field.finish_syllable(); let _ = SetFocus(Some(m.hwnd)); return LRESULT(0) }
            VK_A if GetKeyState(VK_CONTROL.0 as i32) < 0 => { SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1))); return LRESULT(0) }
            _ => {}
        },
        WM_CHAR if matches!(w.0, 1 | 13 | 27) => return LRESULT(0),
        _ => {}
    }
    CallWindowProcW(m.field.before, hwnd, msg, w, l)
} }
