//! The settings. Every change takes effect at once.
use crate::{app::{App, app}, sheet::{self, Field}, system::work_areas};
use playvas_calendar_core::{duty, panel::{Panel, SETTINGS}, place::{self, Area}, settings::{self, Act, DUTY}};
use playvas_calendar_render::PALETTE;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::{Controls::EM_SETSEL, HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};
use windows::core::*;

const CLASS: PCWSTR = w!("PlayvasCalendarSettings");

struct Settings {
    hwnd: HWND, field: Field, scale: Cell<f32>,
    page: Cell<usize>, scrolled: Cell<f32>,
    /// What waits for a confirmation.
    ask: RefCell<Option<Act>>,
    panel: RefCell<Option<Panel<Act>>>,
}
thread_local! { static OPEN: RefCell<Option<Rc<Settings>>> = const { RefCell::new(None) }; }
fn current() -> Option<Rc<Settings>> { OPEN.with(|o| o.borrow().clone()) }

pub fn register(instance: HINSTANCE) { sheet::register(instance, CLASS, Some(settings_proc)) }

/// Opens in the middle of the monitor with the calendar, or comes to the front.
pub fn open(app: &App, calendar: Area, scale: f32) -> Result<()> { unsafe {
    if let Some(s) = current() { let _ = SetForegroundWindow(s.hwnd); return Ok(()) }
    let work = place::home(calendar, &work_areas());
    let (w, h) = ((SETTINGS.0 * scale).round() as i32, (SETTINGS.1 * scale).round() as i32);
    let hwnd = sheet::window(CLASS, w!("Playvas Calendar"), WS_EX_APPWINDOW, (work.x + (work.w - w) / 2).max(work.x), (work.y + (work.h - h) / 2).max(work.y), w, h)?;
    let field = Field::new(hwnd, &app.order(), scale, field_proc).inspect_err(|_| { let _ = DestroyWindow(hwnd); })?;
    let s = Rc::new(Settings { hwnd, field, scale: Cell::new(scale), page: Default::default(), scrolled: Default::default(), ask: Default::default(), panel: Default::default() });
    OPEN.with(|o| *o.borrow_mut() = Some(s.clone()));
    s.arrange(app);
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = SetForegroundWindow(hwnd);
    Ok(())
} }
pub fn close() {
    let s = OPEN.with(|o| o.borrow_mut().take());
    if let Some(s) = s { s.field.release(); unsafe { let _ = DestroyWindow(s.hwnd); } }
}
/// Shows what was changed elsewhere, for example in the menu.
pub fn refresh(app: &App) { if let Some(s) = current() { s.arrange(app) } }

impl Settings {
    fn arrange(&self, app: &App) {
        let state = app.state(&duty::read(&self.field.text()), self.ask.borrow().clone());
        let p = settings::compose(self.scale.get(), &app.fonts, &state, self.page.get(), PALETTE, self.scrolled.get());
        self.scrolled.set(self.scrolled.get().clamp(0.0, p.most));
        self.field.place(p.field);
        self.panel.replace(Some(p));
        unsafe {
            SendMessageW(self.hwnd, WM_SETICON, Some(WPARAM(ICON_SMALL as usize)), Some(LPARAM(app.tray_icon().0 as isize)));
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }
    fn act(&self, app: &App, a: Act) {
        let asked = self.ask.take();
        self.field.finish_syllable();
        match a {
            Act::Close => return close(),
            Act::Page(n) => {
                self.page.set(n);
                self.scrolled.set(0.0);
                if n != DUTY { unsafe { let _ = SetFocus(Some(self.hwnd)); } }
            }
            Act::Ask(what) => *self.ask.borrow_mut() = what.map(|a| *a),
            Act::Restore(file) => if asked == Some(Act::Restore(file.clone())) { app.restore(&file); self.field.set(&app.order()) },
            Act::Order { all } => { app.use_order(duty::read(&self.field.text()), all); self.field.set(&app.order()) }
            a => app.act(a),
        }
        // It may have been closed by a message in between
        if current().is_some() { self.arrange(app) }
    }
    fn scroll(&self, app: &App, by: f32) { self.scrolled.set(self.scrolled.get() + by * self.scale.get()); self.arrange(app) }
    fn hit(&self, (x, y): (f32, f32)) -> Option<Act> { self.panel.borrow().as_ref()?.hit(x, y) }
}

unsafe extern "system" fn settings_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let other = || DefWindowProcW(hwnd, msg, w, l);
    let (Some(s), Some(app)) = (current().filter(|s| s.hwnd == hwnd), app()) else { return other() };
    match msg {
        WM_PAINT => { let p = s.panel.borrow(); if let Some(p) = &*p { sheet::paint(&app, hwnd, &p.shapes, s.scale.get()) } else { return other() } }
        WM_ERASEBKGND => return LRESULT(1),
        WM_CTLCOLOREDIT => return sheet::white_field(w),
        WM_COMMAND if (w.0 >> 16) as u32 == EN_CHANGE => { s.ask.take(); s.arrange(&app) }
        // The window is moved by its header
        WM_NCHITTEST => { let (x, y) = sheet::mouse(hwnd); return LRESULT(if y < 32.0 * s.scale.get() && s.hit((x, y)).is_none() { HTCAPTION } else { HTCLIENT } as isize) }
        WM_LBUTTONDOWN => if let Some(a) = s.hit(((l.0 as i16) as f32 + 0.5, ((l.0 >> 16) as i16) as f32 + 0.5)) { s.act(&app, a) },
        WM_SETCURSOR if HWND(w.0 as *mut _) == hwnd && (l.0 & 0xffff) as u32 == HTCLIENT => { SetCursor(LoadCursorW(None, if s.hit(sheet::mouse(hwnd)).is_some() { IDC_HAND } else { IDC_ARROW }).ok()); return LRESULT(1) }
        WM_MOUSEWHEEL => s.scroll(&app, -((w.0 >> 16) as i16 as f32) / 120.0 * 60.0),
        WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) { VK_ESCAPE => close(), VK_NEXT => s.scroll(&app, 300.0), VK_PRIOR => s.scroll(&app, -300.0), _ => {} },
        WM_DPICHANGED => {
            let r = &*(l.0 as *const RECT);
            s.scale.set(GetDpiForWindow(hwnd).max(96) as f32 / 96.0);
            s.field.scale(s.scale.get());
            let _ = SetWindowPos(hwnd, None, r.left, r.top, (SETTINGS.0 * s.scale.get()).round() as i32, (SETTINGS.1 * s.scale.get()).round() as i32, SWP_NOZORDER | SWP_NOACTIVATE);
            s.arrange(&app);
        }
        WM_CLOSE => close(),
        _ => return other(),
    }
    LRESULT(0)
} }
unsafe extern "system" fn field_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let (Some(s), Some(app)) = (current().filter(|s| s.field.hwnd == hwnd), app()) else { return DefWindowProcW(hwnd, msg, w, l) };
    match msg {
        WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) {
            VK_ESCAPE => { let _ = PostMessageW(Some(s.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)); return LRESULT(0) }
            // As the button for all days, if it can be used without a question
            VK_RETURN => {
                s.ask.take();
                s.field.finish_syllable();
                s.arrange(&app);
                let on = s.panel.borrow().as_ref().is_some_and(|p| p.hits().iter().any(|h| h.1 == Act::Order { all: true }));
                if on { s.act(&app, Act::Order { all: true }) }
                return LRESULT(0);
            }
            VK_A if GetKeyState(VK_CONTROL.0 as i32) < 0 => { SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1))); return LRESULT(0) }
            _ => {}
        },
        WM_CHAR if matches!(w.0, 1 | 13 | 27) => return LRESULT(0),
        WM_MOUSEWHEEL => return SendMessageW(s.hwnd, msg, Some(w), Some(l)),
        _ => {}
    }
    CallWindowProcW(s.field.before, hwnd, msg, w, l)
} }
