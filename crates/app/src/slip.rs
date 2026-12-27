//! A text control on top of the sticker, for a to-do or the memo. In front of everything, so that it can be read while the
//! sticker is partly covered. Saved when it closes.
use crate::{app::app, sheet::{self, Field}, sticker};
use playvas_calendar_core::{layout::{Ink, Rect, Shape}, place::Area};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::{Controls::EM_SETSEL, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};
use windows::core::*;

const CLASS: PCWSTR = w!("PlayvasCalendarSlip");
const DONE: u32 = WM_APP + 3;
/// Height of the letters at 100%, as on the sticker.
const PX: f32 = 13.0;
/// Letters of the memo at most.
const LONG: usize = 10_000;

#[derive(Clone, PartialEq)]
pub enum What { /// A new to-do
    New, /// The title of the one with this id
    Title(String), Memo }
struct Slip { hwnd: HWND, field: Field, what: What, was: String, scale: f32, closing: Cell<bool> }
thread_local! { static OPEN: RefCell<Option<Rc<Slip>>> = const { RefCell::new(None) }; }
fn current() -> Option<Rc<Slip>> { OPEN.with(|o| o.borrow().clone()) }
pub fn is_open() -> bool { current().is_some() }

pub fn register(instance: HINSTANCE) { sheet::register(instance, CLASS, Some(slip_proc)) }

/// Space around its text.
pub fn inset(scale: f32) -> i32 { (6.0 * scale).round() as i32 }
/// Opens at a place of the screen.
pub fn open(what: What, text: &str, at: Area, scale: f32) -> Result<()> { unsafe {
    if !close() { return Ok(()) }
    let hwnd = sheet::window(CLASS, w!("Playvas Calendar"), WS_EX_TOOLWINDOW | WS_EX_TOPMOST, at.x, at.y, at.w, at.h)?;
    let lines = what == What::Memo;
    let face = crate::app::app().and_then(|a| a.written_in());
    let field = Field::in_face(hwnd, &text.replace('\n', "\r\n"), PX, 400, lines, if lines { LONG } else { 500 }, scale, face, field_proc).inspect_err(|_| { let _ = DestroyWindow(hwnd); })?;
    let (w, h, side) = (at.w as f32, at.h as f32, inset(scale) as f32);
    let corner = DWMWCP_ROUNDSMALL;
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as *const _, size_of_val(&corner) as u32);
    let tall = if lines { h - side } else { (PX * scale * 1.35).round() };
    let s = Rc::new(Slip { hwnd, field, what, was: text.into(), scale, closing: Cell::new(false) });
    OPEN.with(|o| *o.borrow_mut() = Some(s.clone()));
    // Only now: the control hears of its size through `field_proc`, which looks for the window
    s.field.place(Some(Rect { x: side, y: ((h - tall) / 2.0).round(), w: w - side * 1.5, h: tall }));
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = SetForegroundWindow(hwnd);
    let _ = SetFocus(Some(s.field.hwnd));
    let end = s.field.text().encode_utf16().count();
    SendMessageW(s.field.hwnd, EM_SETSEL, Some(WPARAM(end)), Some(LPARAM(end as isize)));
    Ok(())
} }
/// Saves and closes. `false` when saving failed; the window then stays open.
pub fn close() -> bool { finish(true) }
fn finish(save: bool) -> bool {
    let (Some(s), Some(app)) = (current(), app()) else { return true };
    if s.closing.replace(true) { return false }
    if save {
        s.field.finish_syllable();
        let text = s.field.text().replace("\r\n", "\n");
        app.edited.set(unsafe { GetTickCount64() });
        if text.trim_end() != s.was.trim_end() && !app.write_down(&s.what, &s.was, &text) { s.closing.set(false); return false }
    }
    OPEN.with(|o| o.borrow_mut().take());
    s.field.release();
    unsafe { let _ = DestroyWindow(s.hwnd); }
    if s.what == What::Memo { sticker::written() }
    true
}

unsafe extern "system" fn slip_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let other = || DefWindowProcW(hwnd, msg, w, l);
    let (Some(s), Some(app)) = (current().filter(|s| s.hwnd == hwnd), app()) else { return other() };
    match msg {
        WM_PAINT => {
            let mut r = RECT::default();
            let _ = GetClientRect(hwnd, &mut r);
            let (rect, c) = (Rect { x: 0.0, y: 0.0, w: r.right as f32, h: r.bottom as f32 }, sticker::paper());
            sheet::paint(&app, hwnd, &[Shape::Fill { rect, ink: Ink::Rgb(c.chip), radius: 0.0, faded: false }, Shape::Outline { rect, ink: Ink::Rgb(c.accent), line: s.scale.round().max(1.0), radius: 0.0 }], &[], &c.theme(), s.scale)
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_CTLCOLOREDIT => { let c = sticker::paper(); return sheet::colors(w, c.ink, c.chip) }
        WM_SETFOCUS => { let _ = SetFocus(Some(s.field.hwnd)); }
        WM_ACTIVATE if w.0 & 0xffff == 0 && !s.closing.get() => { let _ = PostMessageW(Some(hwnd), DONE, WPARAM(0), LPARAM(0)); }
        DONE => { close(); }
        // Nothing brings back a memo, so it is never left
        WM_CLOSE => { finish(s.what == What::Memo); }
        _ => return other(),
    }
    LRESULT(0)
} }
unsafe extern "system" fn field_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let Some(s) = current().filter(|s| s.field.hwnd == hwnd) else { return DefWindowProcW(hwnd, msg, w, l) };
    let control = GetKeyState(VK_CONTROL.0 as i32) < 0;
    let leaves = s.what != What::Memo || control;
    match msg {
        WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) {
            VK_ESCAPE => { let _ = PostMessageW(Some(s.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)); return LRESULT(0) }
            VK_RETURN if leaves => {
                s.field.finish_syllable();
                // One after another, until nothing more is written
                let next = s.what == What::New && !s.field.text().trim().is_empty();
                drop(s);
                if close() && next { sticker::write_new() }
                return LRESULT(0);
            }
            VK_A if control => { SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1))); return LRESULT(0) }
            _ => {}
        },
        WM_CHAR if matches!(w.0, 1 | 27) || (leaves && matches!(w.0, 10 | 13)) => return LRESULT(0),
        _ => {}
    }
    CallWindowProcW(s.field.before, hwnd, msg, w, l)
} }
