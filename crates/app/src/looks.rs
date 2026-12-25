//! The look of entries that were picked, or of a to-do, next to the mouse. What is chosen is stored at once.
use crate::{app::{App, app}, sheet, system::work_areas};
use playvas_calendar_core::{day::{self, Looks}, form::{Do, restyle}, panel::Panel, place::{self, Area}, style::Style};
use playvas_calendar_store::Key;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*};
use windows::core::*;

const CLASS: PCWSTR = w!("PlayvasCalendarLooks");
const DONE: u32 = WM_APP + 3;

pub enum About { Entries(Vec<Key>), Todo(String) }
struct Open { hwnd: HWND, scale: f32, about: About, style: Cell<Style>, color: u8, event: bool, several: bool, recent: Vec<Style>, panel: RefCell<Panel<Do>>, changed: Cell<bool>, asks: Cell<bool> }
thread_local! { static OPEN: RefCell<Option<Rc<Open>>> = const { RefCell::new(None) }; }
fn current() -> Option<Rc<Open>> { OPEN.with(|o| o.borrow().clone()) }

pub fn register(instance: HINSTANCE) { sheet::register(instance, CLASS, Some(looks_proc)) }

/// `f` = how they look now.
pub fn open(app: &App, about: About, f: Looks, at: POINT, scale: f32) -> Result<()> { unsafe {
    if !close() { return Ok(()) }
    let recent = app.recent();
    let (panel, h) = day::looks(scale, &app.fonts, app.shade(), &Looks { recent: &recent, ..f });
    let a = place::beside(Area { x: at.x, y: at.y, w: 1, h: 1 }, ((day::LOOK_WIDTH * scale).round() as i32, h as i32), 2, true, &work_areas());
    let hwnd = sheet::window(CLASS, w!("Playvas Calendar"), WS_EX_TOOLWINDOW | WS_EX_TOPMOST, a.x, a.y, a.w, a.h)?;
    OPEN.with(|o| *o.borrow_mut() = Some(Rc::new(Open { hwnd, scale, about, style: Cell::new(f.style), color: f.color, event: f.event, several: f.several, recent, panel: RefCell::new(panel), changed: Default::default(), asks: Default::default() })));
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = SetForegroundWindow(hwnd);
    Ok(())
} }
/// `false` while it asks for a colour.
pub fn close() -> bool {
    let Some(o) = current() else { return true };
    if o.asks.get() { return false }
    OPEN.with(|o| o.borrow_mut().take());
    if o.changed.get() && let Some(app) = app() { app.used(o.style.get()) }
    unsafe { let _ = DestroyWindow(o.hwnd); }
    true
}

impl Open {
    fn press(&self, app: &App, what: Do) {
        let was = self.style.get();
        let what = match what {
            Do::Pick(back) => {
                self.asks.set(true);
                let color = app.pick_color(self.hwnd, if back { was.back } else { was.ink });
                self.asks.set(false);
                unsafe { let _ = SetForegroundWindow(self.hwnd); }
                let Some(c) = color else { return };
                if back { Do::Back(Some(c)) } else { Do::Ink(Some(c)) }
            }
            what => what,
        };
        // Only what was chosen changes in each of them. What is switched is the same for all as for the first one.
        let now = restyle(was, what, &self.recent);
        let same = |s: Style| { let s = restyle(s, what, &self.recent); match what { Do::Bold => Style { bold: now.bold, ..s }, Do::Strike => Style { strike: now.strike, ..s }, _ => s } };
        if now == was && !matches!(&self.about, About::Entries(k) if k.len() > 1) { return }
        let stored = match &self.about {
            About::Todo(id) => app.change(|s| s.style_todo(id, now)),
            About::Entries(keys) => app.change(|s| { let mut all = Vec::new(); for k in keys { all.extend(s.find(k)?) } s.style_all(&all, |e| same(e.more.style)) }),
        };
        if stored.is_none() { return }
        self.style.set(now);
        self.changed.set(true);
        self.panel.replace(day::looks(self.scale, &app.fonts, app.shade(), &Looks { style: now, color: self.color, event: self.event, several: self.several, recent: &self.recent }).0);
        unsafe { let _ = InvalidateRect(Some(self.hwnd), None, false); }
    }
}

unsafe extern "system" fn looks_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let other = || DefWindowProcW(hwnd, msg, w, l);
    let (Some(o), Some(app)) = (current().filter(|o| o.hwnd == hwnd), app()) else { return other() };
    let hit = |x: f32, y: f32| o.panel.borrow().hit(x, y);
    match msg {
        WM_PAINT => sheet::paint(&app, hwnd, &o.panel.borrow().shapes, &[], &app.shade().theme(), o.scale),
        WM_ERASEBKGND => return LRESULT(1),
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => if let Some(what) = hit((l.0 as i16) as f32 + 0.5, ((l.0 >> 16) as i16) as f32 + 0.5) { o.press(&app, what) },
        WM_SETCURSOR => { let (x, y) = sheet::mouse(hwnd); SetCursor(LoadCursorW(None, if hit(x, y).is_some() { IDC_HAND } else { IDC_ARROW }).ok()); return LRESULT(1) }
        WM_KEYDOWN if matches!(VIRTUAL_KEY(w.0 as u16), VK_ESCAPE | VK_RETURN) => { close(); }
        WM_KEYDOWN if GetKeyState(VK_CONTROL.0 as i32) < 0 && matches!(VIRTUAL_KEY(w.0 as u16), VK_Z | VK_Y) => { if close() { app.typed(VIRTUAL_KEY(w.0 as u16)) } }
        WM_ACTIVATE if w.0 & 0xffff == 0 && !o.asks.get() => { let _ = PostMessageW(Some(hwnd), DONE, WPARAM(0), LPARAM(0)); }
        DONE | WM_CLOSE => { close(); }
        _ => return other(),
    }
    LRESULT(0)
} }
