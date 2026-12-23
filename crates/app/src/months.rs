//! The choice of a month, below its name.
use crate::{app::{App, app}, sheet, system::work_areas};
use playvas_calendar_core::{date::Date, panel::{self, MONTHS, Panel, Pick}, place::{self, Area}};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*};
use windows::core::*;

const CLASS: PCWSTR = w!("PlayvasCalendarMonths");
const DONE: u32 = WM_APP + 3;

struct Months { hwnd: HWND, scale: f32, year: Cell<i32>, shown: (i32, u32), now: (i32, u32), wheel: Cell<i32>, panel: RefCell<Panel<Pick>> }
thread_local! { static OPEN: RefCell<Option<Rc<Months>>> = const { RefCell::new(None) }; }
// When it was closed, in milliseconds since Windows started
thread_local! { static CLOSED: Cell<u64> = const { Cell::new(0) }; }
fn current() -> Option<Rc<Months>> { OPEN.with(|o| o.borrow().clone()) }
pub fn is_open() -> bool { current().is_some() }
/// Whether it is open, or was until the mouse was pressed.
pub fn just_open() -> bool { is_open() || unsafe { GetTickCount64() }.saturating_sub(CLOSED.get()) < 200 }

pub fn register(instance: HINSTANCE) { sheet::register(instance, CLASS, Some(months_proc)) }

/// `shown` = the month in the calendar.
pub fn open(app: &App, name: Area, scale: f32, shown: (i32, u32), today: Date) -> Result<()> { unsafe {
    close();
    let px = |v: f32| (v * scale).round() as i32;
    let size = (px(MONTHS.0), px(MONTHS.1));
    // Its left edge is that of the name
    let a = place::beside(Area { w: size.0, ..name }, size, px(2.0), true, &work_areas());
    let hwnd = sheet::window(CLASS, w!("Playvas Calendar"), WS_EX_TOOLWINDOW | WS_EX_TOPMOST, a.x, a.y, a.w, a.h)?;
    let now = (today.ymd().0, today.month());
    let panel = RefCell::new(panel::months(scale, &app.fonts, app.shade(), shown.0, shown, now));
    OPEN.with(|o| *o.borrow_mut() = Some(Rc::new(Months { hwnd, scale, year: Cell::new(shown.0), shown, now, wheel: Default::default(), panel })));
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = SetForegroundWindow(hwnd);
    Ok(())
} }
pub fn close() {
    let m = OPEN.with(|o| o.borrow_mut().take());
    if let Some(m) = m { unsafe { CLOSED.set(GetTickCount64()); let _ = DestroyWindow(m.hwnd); } }
}

impl Months {
    fn turn(&self, app: &App, year: i32) {
        self.year.set(year.clamp(1900, 2100));
        self.panel.replace(panel::months(self.scale, &app.fonts, app.shade(), self.year.get(), self.shown, self.now));
        unsafe { let _ = InvalidateRect(Some(self.hwnd), None, false); }
    }
}

unsafe extern "system" fn months_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let other = || DefWindowProcW(hwnd, msg, w, l);
    let (Some(m), Some(app)) = (current().filter(|m| m.hwnd == hwnd), app()) else { return other() };
    let hit = |x: f32, y: f32| m.panel.borrow().hit(x, y);
    match msg {
        WM_PAINT => sheet::paint(&app, hwnd, &m.panel.borrow().shapes, &[], &app.shade().theme(), m.scale),
        WM_ERASEBKGND => return LRESULT(1),
        WM_LBUTTONDOWN => match hit((l.0 as i16) as f32 + 0.5, ((l.0 >> 16) as i16) as f32 + 0.5) {
            Some(Pick::Year(y)) => m.turn(&app, y),
            Some(Pick::Month(y, n)) => { close(); app.show_month(y, n, None) }
            None => {}
        },
        WM_SETCURSOR => { let (x, y) = sheet::mouse(hwnd); SetCursor(LoadCursorW(None, if hit(x, y).is_some() { IDC_HAND } else { IDC_ARROW }).ok()); return LRESULT(1) }
        WM_MOUSEWHEEL => {
            let turned = m.wheel.get() + (w.0 >> 16) as i16 as i32;
            m.wheel.set(turned % 120);
            if turned / 120 != 0 { m.turn(&app, m.year.get() - turned / 120) }
        }
        WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) { VK_ESCAPE => close(), VK_LEFT | VK_PRIOR => m.turn(&app, m.year.get() - 1), VK_RIGHT | VK_NEXT => m.turn(&app, m.year.get() + 1), _ => {} },
        WM_ACTIVATE if w.0 & 0xffff == 0 => { let _ = PostMessageW(Some(hwnd), DONE, WPARAM(0), LPARAM(0)); }
        DONE | WM_CLOSE => close(),
        _ => return other(),
    }
    LRESULT(0)
} }
