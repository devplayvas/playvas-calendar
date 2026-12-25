//! The small calendar next to the notification area: a month, what comes next, and a line for a new entry.
use crate::{app::{App, Loaded, app}, sheet::{self, Field}, system::work_areas};
use playvas_calendar_core::{art::{Art, Ground}, date::{Date, days_in_month}, layout::{self, Frame, Hit, Icon, Layout, Look, Options}, note, panel::{self, LINE}, place::{self, Area}, theme::Theme};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::{Controls::EM_SETSEL, HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};
use windows::core::*;

const CLASS: PCWSTR = w!("PlayvasCalendarCorner");
const DONE: u32 = WM_APP + 3;
const SIZE: (f32, f32) = (340.0, 604.0);

struct Corner {
    hwnd: HWND, field: Field, scale: f32,
    /// The day that new entries are for. The list begins with it.
    day: Cell<Date>,
    data: RefCell<Option<Loaded>>,
    layout: RefCell<Option<Layout>>,
    wheel: Cell<i32>,
}
thread_local! {
    static OPEN: RefCell<Option<Rc<Corner>>> = const { RefCell::new(None) };
    static KEPT: RefCell<String> = const { RefCell::new(String::new()) };
    /// When it was closed, and whether that was by the click that is going on, in milliseconds since Windows started.
    static CLOSED: Cell<(u64, bool)> = const { Cell::new((0, false)) };
}
fn current() -> Option<Rc<Corner>> { OPEN.with(|o| o.borrow().clone()) }

pub fn register(instance: HINSTANCE) { sheet::register(instance, CLASS, Some(corner_proc)) }

/// The button went down on the icon. A window that was open has lost the focus by now.
pub fn pressed() {
    let by_click = current().is_some() || unsafe { GetTickCount64() }.saturating_sub(CLOSED.get().0) < 300;
    CLOSED.set((CLOSED.get().0, by_click));
}
/// Whether the click that ends now has closed it.
pub fn just_closed() -> bool { let (at, by_click) = CLOSED.get(); CLOSED.set((at, false)); if by_click { close() } by_click }

/// Opens next to the icon, inside the work area.
pub fn open(app: &App, icon: Area) -> Result<()> { unsafe {
    close();
    let work = place::home(icon, &work_areas());
    let hwnd = sheet::window(CLASS, w!("Playvas Calendar"), WS_EX_TOOLWINDOW | WS_EX_TOPMOST, work.right() - 10, work.bottom() - 10, 10, 10)?;
    let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
    let px = |v: f32| (v * scale).round() as i32;
    let gap = px(10.0);
    let (w, h) = (px(SIZE.0), px(SIZE.1).min(work.h - gap * 2));
    let x = (icon.x + icon.w / 2 - w / 2).min(work.right() - gap - w).max(work.x + gap);
    let y = (icon.y - gap - h).min(work.bottom() - gap - h).max(work.y + gap);
    let _ = SetWindowPos(hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
    let text = KEPT.take();
    let field = Field::new(hwnd, &text, 13.0, scale, field_proc).inspect_err(|_| { let _ = DestroyWindow(hwnd); })?;
    let c = Rc::new(Corner { hwnd, field, scale, day: Cell::new(app.count().today), data: Default::default(), layout: Default::default(), wheel: Default::default() });
    OPEN.with(|o| *o.borrow_mut() = Some(c.clone()));
    c.load(app);
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = SetForegroundWindow(hwnd);
    let _ = SetFocus(Some(c.field.hwnd));
    let end = text.encode_utf16().count();
    SendMessageW(c.field.hwnd, EM_SETSEL, Some(WPARAM(end)), Some(LPARAM(end as isize)));
    Ok(())
} }
/// The text is there again next time.
pub fn close() {
    let Some(c) = current() else { return };
    // As long as the control still belongs to the window
    c.field.finish_syllable();
    KEPT.replace(c.field.text());
    if OPEN.with(|o| o.borrow_mut().take()).is_none() { return }
    c.field.release();
    unsafe { let _ = DestroyWindow(c.hwnd); CLOSED.set((GetTickCount64(), CLOSED.get().1)); }
}
/// Entries or settings were changed.
pub fn refresh(app: &App) { if let Some(c) = current() { c.load(app) } }

impl Corner {
    /// Reads the month of the day.
    fn load(&self, app: &App) {
        let (y, m, _) = self.day.get().ymd();
        match app.read(y, m, None) { Ok(d) => { self.data.replace(Some(d)); } Err(e) => eprintln!("month not read: {e}") }
        self.arrange(app);
    }
    fn theme(&self, app: &App) -> Theme { let t = app.solid(); Theme { look: Look { radius: 0.0, cards: false, margin: [0.0; 3], corner: 0.0, ..t.look }, ground: Ground::Plain, art: [Art::None; 2], ..t } }
    fn size(&self) -> (i32, i32) { let mut r = RECT::default(); let _ = unsafe { GetClientRect(self.hwnd, &mut r) }; (r.right, r.bottom) }
    /// The day and the entry that the line means.
    fn written(&self, app: &App) -> (Date, note::Line) {
        let q = note::quick(&self.field.text(), self.day.get(), app.count());
        (q.date.unwrap_or(self.day.get()), q.line)
    }
    fn arrange(&self, app: &App) {
        let data = self.data.borrow();
        let Some(data) = &*data else { return };
        let theme = self.theme(app);
        let (w, h) = self.size();
        let frame = Frame { w, h: h - (LINE * self.scale).round() as i32, scale: self.scale, text: 1.0 };
        let day = self.day.get();
        let o = Options { skip: None, start: None, weeks: None, week_numbers: false, icons: &[], list_from: Some(day), ..app.options(&theme) };
        let mut l = layout::compose(frame, &data.content, &o, &app.fonts.of(&theme));
        if day != app.count().today { l.shapes.extend(l.days.iter().find(|p| p.date == day).map(|p| layout::outline(p.rect, self.scale))) }
        let (y, m, k) = self.written(app).0.ymd();
        let name = if y == app.count().today.ymd().0 { format!("{m}월 {k}일") } else { format!("{y}년 {m}월 {k}일") };
        let (line, field) = panel::line(self.scale, &app.fonts, app.shade(), w as f32, frame.h as f32, &name);
        l.shapes.extend(line);
        self.field.place(Some(field));
        self.layout.replace(Some(l));
        unsafe { let _ = InvalidateRect(Some(self.hwnd), None, false); }
    }
    fn choose(&self, app: &App, d: Date) {
        if !(1900..=2100).contains(&d.ymd().0) { return }
        self.day.set(d);
        self.load(app);
    }
    /// The same day of another month, or today in its own.
    fn turn(&self, app: &App, months: i32) {
        let (y, m, _) = self.day.get().ymd();
        let n = y * 12 + m as i32 - 1 + months;
        let (y, m) = (n.div_euclid(12), n.rem_euclid(12) as u32 + 1);
        let today = app.count().today;
        let day = if (y, m) == (today.ymd().0, today.month()) { today.day() } else { 1 };
        if let Some(d) = Date::new(y, m, day.min(days_in_month(y, m))) { self.choose(app, d) }
    }
    fn click(&self, app: &App, h: Hit) {
        match h {
            Hit::Icon(Icon::Prev) => self.turn(app, -1),
            Hit::Icon(Icon::Next) => self.turn(app, 1),
            Hit::Today => self.choose(app, app.count().today),
            Hit::Check(..) | Hit::SpanCheck(..) => {
                let e = self.data.borrow().as_ref().and_then(|d| d.entry(h));
                if let Some((e, _)) = e { app.change(|s| s.set_done(&e, e.line.done != Some(true))); }
            }
            Hit::Day(d) | Hit::Item(d, _) | Hit::Span(d, _) => self.choose(app, d),
            Hit::Dday(_) | Hit::End(..) => {
                let e = self.data.borrow().as_ref().and_then(|d| d.entry(h));
                if let Some((_, d)) = e { self.choose(app, d) }
            }
            _ => {}
        }
    }
    fn save(&self, app: &App) {
        self.field.finish_syllable();
        let (date, line) = self.written(app);
        if line.title.is_empty() { return }
        let day = line.repeat.as_ref().and_then(|r| r.first(date)).unwrap_or(date);
        if app.add(date, line, None) && current().is_some_and(|c| c.hwnd == self.hwnd) { self.field.set(""); self.choose(app, day) }
    }
}

unsafe extern "system" fn corner_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let other = || DefWindowProcW(hwnd, msg, w, l);
    let (Some(c), Some(app)) = (current().filter(|c| c.hwnd == hwnd), app()) else { return other() };
    let hit = |x: f32, y: f32| c.layout.borrow().as_ref().and_then(|l| l.hit(x, y));
    match msg {
        WM_PAINT => { let p = c.layout.borrow(); if let Some(p) = &*p { sheet::paint(&app, hwnd, &p.shapes, &[], &c.theme(&app), c.scale) } else { return other() } }
        WM_ERASEBKGND => return LRESULT(1),
        WM_CTLCOLOREDIT => return sheet::field_colors(w, app.shade()),
        WM_COMMAND if (w.0 >> 16) as u32 == EN_CHANGE => c.arrange(&app),
        WM_LBUTTONDOWN => if let Some(h) = hit((l.0 as i16) as f32 + 0.5, ((l.0 >> 16) as i16) as f32 + 0.5) { c.click(&app, h) },
        WM_SETCURSOR if HWND(w.0 as *mut _) == hwnd => {
            let (x, y) = sheet::mouse(hwnd);
            let on = matches!(hit(x, y), Some(Hit::Icon(_) | Hit::Today | Hit::Dday(_) | Hit::Check(..) | Hit::SpanCheck(..)));
            SetCursor(LoadCursorW(None, if on { IDC_HAND } else { IDC_ARROW }).ok());
            return LRESULT(1);
        }
        WM_MOUSEWHEEL => {
            let turned = c.wheel.get() + (w.0 >> 16) as i16 as i32;
            c.wheel.set(turned % 120);
            if turned / 120 != 0 { c.turn(&app, -turned / 120) }
        }
        WM_SETFOCUS => { let _ = SetFocus(Some(c.field.hwnd)); }
        WM_ACTIVATE if w.0 & 0xffff == 0 => { let _ = PostMessageW(Some(hwnd), DONE, WPARAM(0), LPARAM(0)); }
        DONE | WM_CLOSE => close(),
        _ => return other(),
    }
    LRESULT(0)
} }
unsafe extern "system" fn field_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let (Some(c), Some(app)) = (current().filter(|c| c.field.hwnd == hwnd), app()) else { return DefWindowProcW(hwnd, msg, w, l) };
    match msg {
        WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) {
            VK_ESCAPE => { let _ = PostMessageW(Some(c.hwnd), DONE, WPARAM(0), LPARAM(0)); return LRESULT(0) }
            VK_RETURN => { c.save(&app); return LRESULT(0) }
            VK_UP => { c.choose(&app, c.day.get().add(-1)); return LRESULT(0) }
            VK_DOWN => { c.choose(&app, c.day.get().add(1)); return LRESULT(0) }
            VK_PRIOR => { c.turn(&app, -1); return LRESULT(0) }
            VK_NEXT => { c.turn(&app, 1); return LRESULT(0) }
            VK_A if GetKeyState(VK_CONTROL.0 as i32) < 0 => { SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1))); return LRESULT(0) }
            _ => {}
        },
        WM_CHAR if matches!(w.0, 1 | 13 | 27) => return LRESULT(0),
        WM_MOUSEWHEEL => return SendMessageW(c.hwnd, msg, Some(w), Some(l)),
        _ => {}
    }
    CallWindowProcW(c.field.before, hwnd, msg, w, l)
} }
