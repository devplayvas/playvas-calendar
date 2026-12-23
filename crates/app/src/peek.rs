//! A day as a whole, next to its cell while the mouse rests on it. Clicks go through it.
use crate::{app::{App, app}, sheet, system::work_areas};
use playvas_calendar_core::{layout::Shape, panel::{self, Day}, place::{self, Area}};
use std::cell::RefCell;
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

const CLASS: PCWSTR = w!("PlayvasCalendarDay");

struct Peek { hwnd: HWND, shapes: Vec<Shape>, scale: f32 }
thread_local! { static OPEN: RefCell<Option<Rc<Peek>>> = const { RefCell::new(None) }; }

pub fn register(instance: HINSTANCE) { sheet::register(instance, CLASS, Some(peek_proc)) }

/// `below` = below the cell, otherwise beside it.
pub fn show(app: &App, day: Day, cell: Area, below: bool, scale: f32) -> Result<()> { unsafe {
    hide();
    let (shapes, (w, h)) = panel::peek(scale, &app.fonts, app.shade(), &day, app.veiled());
    let a = place::beside(cell, (w as i32, h as i32), (6.0 * scale).round() as i32, below, &work_areas());
    let hwnd = sheet::window(CLASS, w!("Playvas Calendar"), WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT, a.x, a.y, a.w, a.h)?;
    let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
    OPEN.with(|o| *o.borrow_mut() = Some(Rc::new(Peek { hwnd, shapes, scale })));
    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    Ok(())
} }
pub fn hide() {
    let p = OPEN.with(|o| o.borrow_mut().take());
    if let Some(p) = p { unsafe { let _ = DestroyWindow(p.hwnd); } }
}

unsafe extern "system" fn peek_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let open = OPEN.with(|o| o.borrow().clone()).filter(|p| p.hwnd == hwnd);
    match (msg, open, app()) {
        (WM_PAINT, Some(p), Some(app)) => { sheet::paint(&app, hwnd, &p.shapes, &[], &app.shade().theme(), p.scale); LRESULT(0) }
        (WM_ERASEBKGND, ..) => LRESULT(1),
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
} }
