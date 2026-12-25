//! The search: a small window below its button that closes as soon as something else is used.
use crate::{app::{App, app}, sheet::{self, Field}, system::work_areas};
use playvas_calendar_core::{date::Date, layout::WEEKDAYS, panel::{self, Found, LINES, Panel, SEARCH}, place::{self, Area}};
use playvas_calendar_store::{Kind, Match};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::{Controls::EM_SETSEL, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};
use windows::core::*;

const CLASS: PCWSTR = w!("PlayvasCalendarSearch");
const DONE: u32 = WM_APP + 3;
const KINDS: [(&str, Kind); 4] = [("전체", Kind::All), ("일정", Kind::Events), ("할 일", Kind::Todos), ("D-day", Kind::Ddays)];

#[derive(Clone, Copy, PartialEq)]
enum Act { Kind(Kind), Open(usize) }

struct Search {
    hwnd: HWND, field: Field, scale: f32, today: Date,
    kind: Cell<Kind>,
    found: RefCell<Vec<Match>>,
    /// The uppermost visible line, and the one that Enter opens.
    first: Cell<usize>, chosen: Cell<usize>,
    wheel: Cell<i32>,
    panel: RefCell<Option<Panel<Act>>>,
}
thread_local! { static OPEN: RefCell<Option<Rc<Search>>> = const { RefCell::new(None) }; }
fn current() -> Option<Rc<Search>> { OPEN.with(|o| o.borrow().clone()) }

pub fn register(instance: HINSTANCE) { sheet::register(instance, CLASS, Some(search_proc)) }

/// Opens below a place on the screen, with the right edges in line.
pub fn open(app: &App, below: Area, scale: f32, today: Date) -> Result<()> { unsafe {
    close();
    let px = |v: f32| (v * scale).round() as i32;
    let work = place::home(below, &work_areas());
    // As high as it can get, so that it never has to move
    let (w, most) = (px(SEARCH), px(82.0 + 28.0 * LINES as f32 + 6.0));
    let x = (below.right() - w).min(work.right() - w).max(work.x);
    let y = (below.bottom() + px(4.0)).min(work.bottom() - most).max(work.y);
    let hwnd = sheet::window(CLASS, w!("Playvas Calendar"), WS_EX_TOOLWINDOW | WS_EX_TOPMOST, x, y, w, px(82.0))?;
    let field = Field::new(hwnd, "", 14.0, scale, field_proc).inspect_err(|_| { let _ = DestroyWindow(hwnd); })?;
    let s = Rc::new(Search { hwnd, field, scale, today, kind: Default::default(), found: Default::default(), first: Default::default(), chosen: Default::default(), wheel: Default::default(), panel: Default::default() });
    OPEN.with(|o| *o.borrow_mut() = Some(s.clone()));
    s.look(app);
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = SetForegroundWindow(hwnd);
    let _ = SetFocus(Some(s.field.hwnd));
    Ok(())
} }
pub fn close() {
    let s = OPEN.with(|o| o.borrow_mut().take());
    if let Some(s) = s { s.field.release(); unsafe { let _ = DestroyWindow(s.hwnd); } }
}
/// Titles were hidden or shown.
pub fn refresh(app: &App) { if let Some(s) = current() { s.arrange(app) } }

impl Search {
    /// Searches again for what stands in the control.
    fn look(&self, app: &App) {
        let text = self.field.text();
        let all = self.kind.get() == Kind::All && text.trim().is_empty();
        let found = if all { Ok(Vec::new()) } else { app.store.borrow().search(&text, self.kind.get(), self.today) };
        let found = found.unwrap_or_else(|e| { eprintln!("search failed: {e}"); Vec::new() });
        // Begins with what comes next, so that the past is below and the future above it
        let next = found.iter().rposition(|m| m.entry.last() >= self.today).unwrap_or(0);
        self.chosen.set(next);
        self.first.set((next + 3).saturating_sub(LINES).min(found.len().saturating_sub(LINES)));
        self.found.replace(found);
        self.arrange(app);
    }
    fn arrange(&self, app: &App) {
        let theme = app.theme();
        let kinds = KINDS.map(|(n, k)| (n, k == self.kind.get(), Act::Kind(k)));
        let lines: Vec<Found> = self.found.borrow().iter().map(|m| {
            let (e, (y, mo, d)) = (&m.entry, m.entry.date.ymd());
            let left = e.date.days_since(self.today);
            Found {
                date: format!("{y}-{mo:02}-{d:02} {}", WEEKDAYS[e.date.weekday() as usize]), title: e.line.title.clone(), at: m.at.clone(), color: e.more.style.back.map_or(theme.mark(e.color), |c| theme.seen(c, None, playvas_calendar_core::theme::OWN)),
                right: if self.kind.get() == Kind::Ddays { playvas_calendar_core::layout::days_left(if e.date <= self.today && self.today <= e.last() { 0 } else { left }) } else { e.line.time.map_or(String::new(), |(h, m)| format!("{h:02}:{m:02}")) },
            }
        }).collect();
        let (p, h) = panel::search(self.scale, &app.fonts, app.shade(), &kinds, &lines, Act::Open, self.first.get(), self.chosen.get(), !self.field.text().trim().is_empty() || self.kind.get() != Kind::All, app.veiled());
        self.field.place(p.field);
        self.panel.replace(Some(p));
        unsafe {
            let _ = SetWindowPos(self.hwnd, None, 0, 0, (SEARCH * self.scale).round() as i32, h as i32, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }
    fn step(&self, app: &App, by: i32) {
        let n = self.found.borrow().len();
        if n == 0 { return }
        let to = (self.chosen.get() as i32 + by).clamp(0, n as i32 - 1) as usize;
        self.chosen.set(to);
        self.first.set(self.first.get().clamp((to + 1).saturating_sub(LINES), to));
        self.arrange(app);
    }
    fn scroll(&self, app: &App, by: i32) {
        let most = self.found.borrow().len().saturating_sub(LINES) as i32;
        self.first.set((self.first.get() as i32 + by).clamp(0, most) as usize);
        self.arrange(app);
    }
    fn act(&self, app: &App, a: Act) {
        // The end of a syllable can change the list
        let day = if let Act::Open(n) = a { self.found.borrow().get(n).map(|m| m.entry.date) } else { None };
        self.field.finish_syllable();
        match a {
            Act::Kind(k) => { self.kind.set(k); self.look(app) }
            Act::Open(_) => {
                if let Some(d) = day { close(); app.go(d) }
            }
        }
    }
    fn hit(&self, (x, y): (f32, f32)) -> Option<Act> { self.panel.borrow().as_ref()?.hit(x, y) }
}

unsafe extern "system" fn search_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let other = || DefWindowProcW(hwnd, msg, w, l);
    let (Some(s), Some(app)) = (current().filter(|s| s.hwnd == hwnd), app()) else { return other() };
    match msg {
        WM_PAINT => { let p = s.panel.borrow(); if let Some(p) = &*p { sheet::paint(&app, hwnd, &p.shapes, &[], &app.shade().theme(), s.scale) } else { return other() } }
        WM_ERASEBKGND => return LRESULT(1),
        WM_CTLCOLOREDIT => return sheet::field_colors(w, app.shade()),
        WM_COMMAND if (w.0 >> 16) as u32 == EN_CHANGE => s.look(&app),
        WM_LBUTTONDOWN => if let Some(a) = s.hit(((l.0 as i16) as f32 + 0.5, ((l.0 >> 16) as i16) as f32 + 0.5)) { s.act(&app, a) },
        WM_SETCURSOR if HWND(w.0 as *mut _) == hwnd => { SetCursor(LoadCursorW(None, if s.hit(sheet::mouse(hwnd)).is_some() { IDC_HAND } else { IDC_ARROW }).ok()); return LRESULT(1) }
        WM_MOUSEWHEEL => {
            let turned = s.wheel.get() + (w.0 >> 16) as i16 as i32;
            s.wheel.set(turned % 120);
            if turned / 120 != 0 { s.scroll(&app, -turned / 120 * 3) }
        }
        WM_SETFOCUS => { let _ = SetFocus(Some(s.field.hwnd)); }
        WM_ACTIVATE if w.0 & 0xffff == 0 => { let _ = PostMessageW(Some(hwnd), DONE, WPARAM(0), LPARAM(0)); }
        DONE | WM_CLOSE => close(),
        _ => return other(),
    }
    LRESULT(0)
} }
unsafe extern "system" fn field_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let (Some(s), Some(app)) = (current().filter(|s| s.field.hwnd == hwnd), app()) else { return DefWindowProcW(hwnd, msg, w, l) };
    match msg {
        WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) {
            VK_ESCAPE => { let _ = PostMessageW(Some(s.hwnd), DONE, WPARAM(0), LPARAM(0)); return LRESULT(0) }
            VK_RETURN => { s.act(&app, Act::Open(s.chosen.get())); return LRESULT(0) }
            VK_UP => { s.step(&app, -1); return LRESULT(0) }
            VK_DOWN => { s.step(&app, 1); return LRESULT(0) }
            VK_PRIOR => { s.step(&app, -(LINES as i32)); return LRESULT(0) }
            VK_NEXT => { s.step(&app, LINES as i32); return LRESULT(0) }
            VK_A if GetKeyState(VK_CONTROL.0 as i32) < 0 => { SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1))); return LRESULT(0) }
            _ => {}
        },
        // Characters of the keys above, which would only beep
        WM_CHAR if matches!(w.0, 1 | 13 | 27) => return LRESULT(0),
        WM_MOUSEWHEEL => return SendMessageW(s.hwnd, msg, Some(w), Some(l)),
        _ => {}
    }
    CallWindowProcW(s.field.before, hwnd, msg, w, l)
} }
