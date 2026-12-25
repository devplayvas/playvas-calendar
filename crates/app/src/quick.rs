//! The quick entry: one line that can be written in front of every program.
use crate::{app::{App, app, listed}, sheet::{self, Field}, system::work_areas};
use playvas_calendar_core::{layout::{Icon, WEEKDAYS}, note::{self, Near}, date::Date, panel::{self, Panel, QUICK, QUICK_LINES}, place::{self, Area}, theme::PALETTE};
use playvas_calendar_store::Entry;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::{Controls::EM_SETSEL, HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};
use windows::core::*;

const CLASS: PCWSTR = w!("PlayvasCalendarQuick");
const DONE: u32 = WM_APP + 3;
/// Entries closer than this many minutes are pointed out.
const NEAR: i32 = 60;

struct Quick {
    hwnd: HWND, field: Field, scale: Cell<f32>,
    /// What was used before.
    before: HWND,
    color: Cell<u8>,
    /// The day it was opened on. What is shown is what is stored, also after midnight.
    today: Date,
    panel: RefCell<Option<Panel<usize>>>,
}
thread_local! { static OPEN: RefCell<Option<Rc<Quick>>> = const { RefCell::new(None) }; }
fn current() -> Option<Rc<Quick>> { OPEN.with(|o| o.borrow().clone()) }
/// What was written when something else was used, also before the calendar was started again.
fn kept(app: &App) -> String { app.store.borrow().setting("kept").ok().flatten().unwrap_or_default() }
fn keep_text(text: &str) { if let Some(app) = app() && kept(&app) != text { app.save("kept", text); } }

pub fn register(instance: HINSTANCE) { sheet::register(instance, CLASS, Some(quick_proc)) }

/// Opens on the monitor with the mouse, or closes the window that is open.
pub fn open(app: &App) -> Result<()> { unsafe {
    if current().is_some() { close(true); return Ok(()) }
    let before = app.before();
    let mut p = POINT::default();
    let _ = GetCursorPos(&mut p);
    let work = place::home(Area { x: p.x, y: p.y, w: 1, h: 1 }, &work_areas());
    // The scale of the monitor is known once the window is there
    let hwnd = sheet::window(CLASS, w!("Playvas Calendar"), WS_EX_TOOLWINDOW | WS_EX_TOPMOST, work.x + work.w / 2, work.y + work.h / 5, 10, 10)?;
    let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
    let _ = SetWindowPos(hwnd, None, work.x + (work.w - (QUICK.0 * scale) as i32) / 2, work.y + work.h / 5, 10, 10, SWP_NOZORDER | SWP_NOACTIVATE);
    let text = kept(app);
    let field = Field::new(hwnd, &text, 17.0, scale, field_proc).inspect_err(|_| { let _ = DestroyWindow(hwnd); })?;
    let q = Rc::new(Quick { hwnd, field, scale: Cell::new(scale), before, color: Cell::new(app.store.borrow().color), today: app.count().today, panel: Default::default() });
    OPEN.with(|o| *o.borrow_mut() = Some(q.clone()));
    q.arrange(app);
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = SetForegroundWindow(hwnd);
    let _ = SetFocus(Some(q.field.hwnd));
    let end = text.encode_utf16().count();
    SendMessageW(q.field.hwnd, EM_SETSEL, Some(WPARAM(end)), Some(LPARAM(end as isize)));
    Ok(())
} }
/// `keep` = the text is there again next time.
pub fn close(keep: bool) {
    let Some(q) = current() else { return };
    // As long as the control still belongs to the window
    if keep { q.field.finish_syllable(); }
    keep_text(&if keep { q.field.text() } else { String::new() });
    if OPEN.with(|o| o.borrow_mut().take()).is_none() { return }
    q.field.release();
    unsafe {
        // Back to what was used before, unless something else was chosen
        if GetForegroundWindow() == q.hwnd && IsWindow(Some(q.before)).as_bool() { let _ = SetForegroundWindow(q.before); }
        let _ = DestroyWindow(q.hwnd);
    }
}
/// Titles were hidden or shown.
pub fn refresh(app: &App) { if let Some(q) = current() { q.arrange(app) } }

impl Quick {
    fn arrange(&self, app: &App) {
        let q = note::quick(&self.field.text(), self.today, Near { today: self.today });
        let l = &q.line;
        let date = q.date.unwrap_or(self.today);
        // A rule begins on the first day it gives
        let date = l.repeat.as_ref().and_then(|r| r.first(date)).unwrap_or(date);
        let named = |d: Date, year: i32| { let (y, m, k) = d.ymd(); format!("{}{m}월 {k}일 {}", if y == year { String::new() } else { format!("{y}년 ") }, WEEKDAYS[d.weekday() as usize]) };
        let name = |d| named(d, self.today.ymd().0);
        let sticks = app.sticks(&q);
        let mut read = if sticks { vec![(Icon::Entries, "할 일 스티커".into())] } else { vec![(Icon::Date, match l.span { Some((a, b)) => format!("{} ~ {}", name(a), named(b, a.ymd().0)), None => name(date) })] };
        if let Some((h, m)) = l.time { read.push((Icon::Clock, format!("{h:02}:{m:02}"))) }
        if let Some(r) = &l.repeat { read.push((Icon::Repeat, r.until.map_or(r.to_string(), |d| { let (y, m, k) = d.ymd(); format!("{r} ~ {}{m}/{k}", if d.days_since(date) < 365 { String::new() } else { format!("{y}/") }) }))) }
        if !l.remind.is_empty() { read.push((Icon::Bell, l.remind.iter().map(|m| note::before(*m, if l.time.is_some() { "정각" } else { "당일" })).collect::<Vec<_>>().join(", "))) }
        if l.done.is_some() && !sticks { read.push((Icon::Entries, "할 일".into())) }
        if l.dday { read.push((Icon::Flag, "D-day".into())) }
        let colors: Vec<(u32, bool)> = PALETTE.iter().enumerate().map(|(i, c)| (*c, i == self.color.get() as usize)).collect();
        // The entries of that day
        let there = if sticks { Ok(Vec::new()) } else { app.store.borrow().range(date, date) };
        let there = there.unwrap_or_else(|e| { eprintln!("day not read: {e}"); Vec::new() });
        let minutes = |t: (u8, u8)| t.0 as i32 * 60 + t.1 as i32;
        let apart = |e: &Entry| Some((minutes(e.line.time.filter(|_| e.date == date)?) - minutes(l.time?)).abs()).filter(|n| *n < NEAR);
        // Those that are close are always shown
        let mut chosen: Vec<usize> = (0..there.len()).collect();
        chosen.sort_by_key(|i| (apart(&there[*i]).is_none(), *i));
        chosen.truncate(QUICK_LINES);
        chosen.sort();
        let theme = app.shade().theme();
        let lines: Vec<panel::Entry> = chosen.iter().map(|i| { let e = &there[*i]; panel::Entry { note: apart(e).map_or(String::new(), |n| if n == 0 { "같은 시각".into() } else { format!("{n}분 차이") }), ..listed(e, date, &theme) } }).collect();
        let scale = self.scale.get();
        let (p, h) = panel::quick(scale, &app.fonts, app.shade(), &read, &colors, &lines, there.len() - lines.len(), app.veiled());
        self.field.place(p.field);
        self.panel.replace(Some(p));
        unsafe {
            let _ = SetWindowPos(self.hwnd, None, 0, 0, (QUICK.0 * scale).round() as i32, h as i32, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }
    fn save(&self, app: &App) {
        self.field.finish_syllable();
        let q = note::quick(&self.field.text(), self.today, Near { today: self.today });
        // A day alone is no entry yet
        if q.line.title.is_empty() { return }
        // First out of the way: a message about a failure is in front then, and the text is kept
        let (date, color) = (q.date.unwrap_or(self.today), self.color.get());
        close(true);
        if app.sticks(&q) { if app.stick_on(&q.line.title, color) { keep_text(""); } }
        else if app.add(date, q.line, Some(color)) { keep_text(""); }
    }
}

unsafe extern "system" fn quick_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let other = || DefWindowProcW(hwnd, msg, w, l);
    let (Some(q), Some(app)) = (current().filter(|q| q.hwnd == hwnd), app()) else { return other() };
    let hit = |x: f32, y: f32| q.panel.borrow().as_ref().and_then(|p| p.hit(x, y));
    match msg {
        WM_PAINT => { let p = q.panel.borrow(); if let Some(p) = &*p { sheet::paint(&app, hwnd, &p.shapes, &[], &app.shade().theme(), q.scale.get()) } else { return other() } }
        WM_ERASEBKGND => return LRESULT(1),
        WM_CTLCOLOREDIT => return sheet::field_colors(w, app.shade()),
        WM_COMMAND if (w.0 >> 16) as u32 == EN_CHANGE => q.arrange(&app),
        WM_LBUTTONDOWN => if let Some(n) = hit((l.0 as i16) as f32 + 0.5, ((l.0 >> 16) as i16) as f32 + 0.5) { q.color.set(n as u8); q.arrange(&app) },
        WM_SETCURSOR if HWND(w.0 as *mut _) == hwnd => { let (x, y) = sheet::mouse(hwnd); SetCursor(LoadCursorW(None, if hit(x, y).is_some() { IDC_HAND } else { IDC_ARROW }).ok()); return LRESULT(1) }
        WM_SETFOCUS => { let _ = SetFocus(Some(q.field.hwnd)); }
        WM_DPICHANGED => { q.scale.set(GetDpiForWindow(hwnd).max(96) as f32 / 96.0); q.field.scale(q.scale.get()); q.arrange(&app) }
        WM_ACTIVATE if w.0 & 0xffff == 0 => { let _ = PostMessageW(Some(hwnd), DONE, WPARAM(0), LPARAM(0)); }
        DONE => close(true),
        WM_CLOSE => close(false),
        _ => return other(),
    }
    LRESULT(0)
} }
unsafe extern "system" fn field_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let (Some(q), Some(app)) = (current().filter(|q| q.field.hwnd == hwnd), app()) else { return DefWindowProcW(hwnd, msg, w, l) };
    match msg {
        WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) {
            VK_ESCAPE => { let _ = PostMessageW(Some(q.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)); return LRESULT(0) }
            VK_RETURN => { q.save(&app); return LRESULT(0) }
            VK_A if GetKeyState(VK_CONTROL.0 as i32) < 0 => { SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1))); return LRESULT(0) }
            _ => {}
        },
        WM_CHAR if matches!(w.0, 1 | 13 | 27) => return LRESULT(0),
        _ => {}
    }
    CallWindowProcW(q.field.before, hwnd, msg, w, l)
} }
