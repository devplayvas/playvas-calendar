//! The sheet of sticky paper with what is to be done. It lies on the desktop like the calendar, always just above it.
use crate::{app::{App, app, listed_when, point}, editor, sheet, slip, system::*};
use playvas_calendar_core::{layout::Rect, panel::{Panel, Shade}, place::{self, Area, Edge}, sticker::{self as shown, Dated, Group, HEAD, LEAST, PAPERS, SIZE, Sheet, Spot, Task}};
use playvas_calendar_store::{Entry, Key, Todo};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Dwm::*, Gdi::*};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};
use windows::core::*;

const CLASS: PCWSTR = w!("PlayvasCalendarSticker");
const LEFT_HELD: usize = 1;

struct Sticker {
    hwnd: HWND, color: Cell<usize>,
    /// What stands on it, in the order of `sheet`.
    todos: RefCell<Vec<Todo>>, dated: RefCell<Vec<Entry>>, sheet: RefCell<Sheet>,
    panel: RefCell<Option<Panel<Spot>>>,
    /// Rows that can be above the visible ones.
    most: Cell<usize>,
    pressed: RefCell<Option<(Spot, Option<Key>)>>, at: Cell<(i32, i32)>,
    wheel: Cell<i32>,
    /// Where the user put it and the DPI there, kept while a monitor is missing.
    wanted: Cell<(Area, i32)>, placing: Cell<bool>,
}
thread_local! { static OPEN: RefCell<Option<Rc<Sticker>>> = const { RefCell::new(None) }; }
fn current() -> Option<Rc<Sticker>> { OPEN.with(|o| o.borrow().clone()) }

pub fn register(instance: HINSTANCE) { sheet::register(instance, CLASS, Some(sticker_proc)) }

pub fn open(app: &App) -> Result<()> { unsafe {
    if current().is_some() { return Ok(()) }
    let setting = |key: &str| app.store.borrow().setting(key).ok().flatten();
    let saved: Option<Vec<i32>> = setting("sticker").and_then(|v| v.split(',').map(|n| n.parse().ok()).collect());
    let wanted = match saved.as_deref() {
        Some([x, y, w, h, dpi]) if *dpi > 0 => (Area { x: *x, y: *y, w: *w, h: *h }, *dpi),
        // Next to the calendar
        _ => {
            let (scale, near) = (app.scale(), app.place());
            let px = |v: f32| (v * scale).round() as i32;
            (place::beside(near, (px(SIZE.0), px(SIZE.1)), px(12.0), false, &work_areas()), (scale * 96.0).round() as i32)
        }
    };
    let a = place::reachable(wanted.0, &work_areas(), wanted.1 as f32 / 96.0);
    let hwnd = sheet::window(CLASS, w!("Playvas Calendar"), WS_EX_TOOLWINDOW, a.x, a.y, a.w, a.h)?;
    let corner = DWMWCP_ROUNDSMALL;
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as *const _, size_of_val(&corner) as u32);
    let color = setting("sticker_color").and_then(|n| n.parse().ok()).filter(|n| *n < PAPERS.len()).unwrap_or(0);
    let s = Rc::new(Sticker { hwnd, color: Cell::new(color), todos: Default::default(), dated: Default::default(), sheet: Default::default(), panel: Default::default(), most: Default::default(), pressed: Default::default(), at: Default::default(), wheel: Default::default(), wanted: Cell::new(wanted), placing: Default::default() });
    OPEN.with(|o| *o.borrow_mut() = Some(s.clone()));
    s.put_back();
    s.read(app);
    show(app.visible());
    Ok(())
} }
pub fn close() { let s = OPEN.with(|o| o.borrow_mut().take()); if let Some(s) = s { unsafe { let _ = DestroyWindow(s.hwnd); } } }
/// Together with the calendar.
pub fn show(on: bool) { if let Some(s) = current() { unsafe { let _ = ShowWindow(s.hwnd, if on { SW_SHOWNOACTIVATE } else { SW_HIDE }); } settle() } }
/// Just above the calendar, wherever that is now.
pub fn settle() { if let Some(s) = current() { unsafe { let _ = SetWindowPos(s.hwnd, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } } }
/// Monitors were changed.
pub fn put_back() { if let Some(s) = current() { s.put_back() } }
/// Entries or settings were changed.
pub fn refresh(app: &App) { if let Some(s) = current() { s.read(app) } }
/// Whether it is what is seen at a place of the screen.
pub fn covers(x: i32, y: i32) -> bool { current().is_some_and(|s| { let a = s.place(); unsafe { IsWindowVisible(s.hwnd) }.as_bool() && x >= a.x && x < a.right() && y >= a.y && y < a.bottom() }) }
/// The memo is not written any more.
pub fn written() { if let (Some(s), Some(app)) = (current(), app()) && std::mem::take(&mut s.sheet.borrow_mut().writes) { s.arrange(&app) } }
pub fn guard(on: bool) { if let Some(s) = current() { let _ = shield(s.hwnd, on); } }
pub fn paper() -> &'static Shade { &PAPERS[current().map_or(0, |s| s.color.get())].1 }
pub fn paint(app: &App, color: usize) { if let Some(s) = current() { s.color.set(color); app.save("sticker_color", &color.to_string()); s.arrange(app) } }

/// Opens the line for a new one, or for the next.
pub fn write_new() {
    let (Some(s), Some(app)) = (current(), app()) else { return };
    if !slip::close() { return }
    // It comes after all others, which may not be visible
    let before = s.todos.borrow().len();
    for skip in [before.saturating_sub(3), before] { if s.button(Spot::Add).is_none() { s.scroll(&app, skip) } }
    if let Some(row) = s.button(Spot::Add) { s.slip(&app, slip::What::New, "", s.line(&app, row)) }
}

impl Sticker {
    fn dpi(&self) -> i32 { unsafe { GetDpiForWindow(self.hwnd).max(96) as i32 } }
    /// It grows with the text of the calendar.
    fn scale(&self, app: &App) -> f32 { self.dpi() as f32 / 96.0 * app.body() }
    fn place(&self) -> Area { let mut r = RECT::default(); unsafe { let _ = GetWindowRect(self.hwnd, &mut r); } area(&r) }
    fn move_to(&self, a: Area) { unsafe { let _ = SetWindowPos(self.hwnd, None, a.x, a.y, a.w, a.h, SWP_NOACTIVATE | SWP_NOZORDER); } }
    fn put_back(&self) {
        let ((a, dpi), work) = (self.wanted.get(), work_areas());
        self.placing.set(true);
        self.move_to(place::reachable(a, &work, dpi as f32 / 96.0));
        let now = self.dpi();
        if now != dpi { self.move_to(place::reachable(Area { w: a.w * now / dpi, h: a.h * now / dpi, ..a }, &work, now as f32 / 96.0)) }
        self.placing.set(false);
    }
    /// Larger text needs more room than it may have.
    fn grow(&self, app: &App) {
        let (a, k) = (self.place(), self.scale(app));
        let (w, h) = (a.w.max((LEAST.0 * k).ceil() as i32), a.h.max((LEAST.1 * k).ceil() as i32));
        if (w, h) != (a.w, a.h) { self.placing.set(true); self.move_to(place::reachable(Area { w, h, ..a }, &work_areas(), self.dpi() as f32 / 96.0)); self.placing.set(false) }
    }
    fn read(&self, app: &App) {
        self.grow(app);
        let today = app.count().today;
        let read = || -> playvas_calendar_store::Result<_> {
            let store = app.store.borrow();
            let mut dated: Vec<(Group, Entry)> = store.late(today)?.into_iter().map(|e| (Group::Late, e)).collect();
            let mut known = HashSet::new();
            for e in store.range(today, today.add(13))?.into_iter().filter(|e| e.line.done.is_some()) {
                let Some(group) = shown::group(today, app.week_start(), e.date) else { continue };
                // Of what repeats only the next one
                if e.origin.is_some() && !known.insert(e.id.clone()) { continue }
                dated.push((group, e));
            }
            // Those of a group in the order of the days, as they were read
            dated.sort_by_key(|(g, e)| (*g, *g != Group::Late && e.line.done == Some(true)));
            Ok((store.todos(today)?, dated, store.setting("memo")?.unwrap_or_default()))
        };
        let (todos, dated, memo) = match read() { Ok(r) => r, Err(e) => { eprintln!("to-dos not read: {e}"); return } };
        let (skip, writes) = { let s = self.sheet.borrow(); (s.skip, s.writes) };
        self.sheet.replace(Sheet {
            tasks: todos.iter().map(|t| Task { title: t.title.clone(), done: t.done.is_some(), color: t.color, style: t.style }).collect(),
            dated: dated.iter().map(|(g, e)| Dated { group: *g, title: e.line.title.clone(), done: e.line.done == Some(true), when: listed_when(e, *g, today), color: e.color, style: e.more.style }).collect(),
            memo, skip, writes,
        });
        self.todos.replace(todos);
        self.dated.replace(dated.into_iter().map(|d| d.1).collect());
        self.arrange(app);
    }
    fn arrange(&self, app: &App) {
        let a = self.place();
        let paper = &PAPERS[self.color.get()].1;
        let (panel, most) = shown::compose(self.scale(app), &app.fonts.of(&app.on_paper(paper)), paper, &self.sheet.borrow(), (a.w as f32, a.h as f32), app.veiled());
        self.panel.replace(Some(panel));
        self.most.set(most);
        let mut sheet = self.sheet.borrow_mut();
        sheet.skip = sheet.skip.min(most);
        unsafe { let _ = InvalidateRect(Some(self.hwnd), None, false); }
    }
    fn scroll(&self, app: &App, skip: usize) { self.sheet.borrow_mut().skip = skip; self.arrange(app) }
    fn hit(&self, x: i32, y: i32) -> Option<Spot> { self.panel.borrow().as_ref()?.hit(x as f32 + 0.5, y as f32 + 0.5) }
    /// Where something is on the screen.
    fn button(&self, spot: Spot) -> Option<Area> { let r = self.panel.borrow().as_ref()?.hits().iter().find(|h| h.1 == spot)?.0; Some(self.on_screen(r)) }
    fn on_screen(&self, r: Rect) -> Area { let a = self.place(); Area { x: a.x + r.x as i32, y: a.y + r.y as i32, w: r.w as i32, h: r.h as i32 } }
    fn todo(&self, spot: Spot) -> Option<Todo> { match spot { Spot::Task(n) | Spot::TaskCheck(n) => self.todos.borrow().get(n).cloned(), _ => None } }
    fn entry(&self, spot: Spot) -> Option<Entry> { match spot { Spot::Dated(n) | Spot::DatedCheck(n) => self.dated.borrow().get(n).cloned(), _ => None } }
    /// What is there, together with what it belongs to.
    fn target(&self, x: i32, y: i32) -> Option<(Spot, Option<Key>)> {
        let spot = self.hit(x, y)?;
        Some((spot, self.entry(spot).map(|e| e.key()).or_else(|| Some((self.todo(spot)?.id, None)))))
    }
    /// The place for the text of a row, whose letters stay where they are.
    fn line(&self, app: &App, row: Area) -> Area {
        let s = self.scale(app);
        let from = shown::text_at(s) as i32 - slip::inset(s);
        Area { x: row.x + from, w: row.w - from - (6.0 * s) as i32, ..row }
    }
    fn slip(&self, app: &App, what: slip::What, text: &str, at: Area) {
        if let Err(e) = slip::open(what, text, at, self.scale(app)) { message(None, &format!("입력 창을 열 수 없음\n{e}")) }
    }
    fn press(&self, app: &App, x: i32, y: i32) {
        app.hide_whole();
        if !editor::close() { return }
        // What was just written may have moved the others under the mouse
        let moved = unsafe { GetTickCount64() }.saturating_sub(app.edited.get()) < 400;
        let target = self.target(x, y).filter(|t| !(moved && matches!(t.0, Spot::DatedCheck(_))));
        self.at.set((x, y));
        if target.is_some() { unsafe { SetCapture(self.hwnd); } }
        self.pressed.replace(target);
    }
    /// The mouse moved with the button held down. What is dragged out of here goes on in the calendar.
    fn drag(&self, app: &App, x: i32, y: i32) {
        let Some((spot, key)) = self.pressed.borrow().clone() else { return };
        let (from, dpi) = (self.at.get(), self.dpi() as u32);
        let near = |from: i32, to: i32, side| (to - from).abs() < unsafe { GetSystemMetricsForDpi(side, dpi) };
        if key.is_none() || (near(from.0, x, SM_CXDRAG) && near(from.1, y, SM_CYDRAG)) { return }
        let (todo, entry) = (self.todo(spot).filter(|t| key.as_ref().is_some_and(|k| k.0 == t.id)), self.entry(spot).filter(|e| Some(e.key()) == key));
        self.pressed.take();
        let a = self.place();
        if !app.take_over(todo, entry, (a.x + x, a.y + y)) { unsafe { let _ = ReleaseCapture(); } }
    }
    fn release(&self, app: &App, x: i32, y: i32) {
        let pressed = self.pressed.take();
        unsafe { if GetCapture() == self.hwnd { let _ = ReleaseCapture(); } }
        if let Some(p) = pressed && self.target(x, y).as_ref() == Some(&p) { self.click(app, p.0) }
    }
    fn click(&self, app: &App, spot: Spot) {
        let today = app.count().today;
        match spot {
            Spot::Close => app.set_todos(false),
            Spot::More => self.menu(app, None),
            Spot::Add => write_new(),
            Spot::Task(_) => if let (Some(t), Some(row)) = (self.todo(spot), self.button(spot)) { self.slip(app, slip::What::Title(t.id), &t.title, self.line(app, row)) },
            Spot::TaskCheck(_) => if let Some(t) = self.todo(spot) { app.change(|s| s.check_todo(&t.id, t.done.is_none().then_some(today))); },
            Spot::Dated(_) => if let (Some(e), Some(row)) = (self.entry(spot), self.button(spot)) { app.edit_at(e.date, Some(&e.key()), None, Area { x: self.place().x, w: self.place().w, ..row }) },
            Spot::DatedCheck(_) => if let Some(e) = self.entry(spot) { app.change(|s| s.set_done(&e, e.line.done != Some(true))); },
            Spot::Memo => {
                if !slip::close() { return }
                self.sheet.borrow_mut().writes = true;
                self.arrange(app);
                let Some(r) = self.panel.borrow().as_ref().and_then(|p| p.field) else { return written() };
                let (s, text) = (self.scale(app), self.sheet.borrow().memo.clone());
                let (r, side) = (self.on_screen(r), slip::inset(s));
                // Below the heading. A very low sheet has room for a few lines only beyond its lower end
                let h = r.h.max((60.0 * s) as i32);
                let end = place::home(self.place(), &work_areas()).bottom();
                self.slip(app, slip::What::Memo, &text, Area { x: r.x - side, y: r.y.min(end - h), w: r.w + side * 2, h });
                if !slip::is_open() { written() }
            }
        }
    }
    fn menu(&self, app: &App, spot: Option<Spot>) {
        if !editor::close() || !slip::close() { return }
        let (entry, todo) = (spot.and_then(|s| self.entry(s)), spot.and_then(|s| self.todo(s)));
        app.menu_of(entry.map(|e| { let d = e.date; (e, d) }), None, todo, Some(self.color.get()));
    }
}

unsafe extern "system" fn sticker_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let other = || DefWindowProcW(hwnd, msg, w, l);
    let (Some(s), Some(app)) = (current().filter(|s| s.hwnd == hwnd), app()) else { return other() };
    match msg {
        WM_WINDOWPOSCHANGING => {
            let p = &mut *(l.0 as *mut WINDOWPOS);
            let above = GetWindow(app.calendar.get(), GW_HWNDPREV).unwrap_or_default();
            if above == hwnd { p.flags |= SWP_NOZORDER } else {
                let top = above.is_invalid() || GetWindowLongPtrW(above, GWL_EXSTYLE) & WS_EX_TOPMOST.0 as isize != 0;
                p.hwndInsertAfter = if top { HWND_TOP } else { above };
                p.flags &= !SWP_NOZORDER;
            }
        }
        WM_NCHITTEST => {
            let ((x, y), a) = (point(l), s.place());
            let (x, y) = (x - a.x, y - a.y);
            let head = (y as f32) < HEAD * s.scale(&app);
            // A locked one stays where it is, but what is done can be ticked
            let code = match place::edge(x, y, a.w, a.h, s.dpi() as f32 / 96.0).filter(|_| !app.locked()) {
                Some(Edge::Left) => HTLEFT, Some(Edge::Right) => HTRIGHT, Some(Edge::Top) => HTTOP, Some(Edge::Bottom) => HTBOTTOM,
                Some(Edge::TopLeft) => HTTOPLEFT, Some(Edge::TopRight) => HTTOPRIGHT, Some(Edge::BottomLeft) => HTBOTTOMLEFT, Some(Edge::BottomRight) => HTBOTTOMRIGHT,
                None if head && !app.locked() && s.hit(x, y).is_none() => HTCAPTION,
                None => HTCLIENT,
            };
            return LRESULT(code as isize);
        }
        WM_SETCURSOR if (l.0 & 0xffff) as u32 == HTCLIENT => {
            let (x, y) = sheet::mouse(hwnd);
            let id = match s.hit(x as i32, y as i32) { Some(Spot::Task(_) | Spot::Memo) => IDC_IBEAM, Some(_) => IDC_HAND, None => IDC_ARROW };
            SetCursor(LoadCursorW(None, id).ok());
            return LRESULT(1);
        }
        WM_GETMINMAXINFO => { let (m, k) = (&mut *(l.0 as *mut MINMAXINFO), s.scale(&app)); m.ptMinTrackSize = POINT { x: (LEAST.0 * k).ceil() as i32, y: (LEAST.1 * k).ceil() as i32 } }
        WM_MOVING => {
            let r = &mut *(l.0 as *mut RECT);
            let a = place::snap(area(r), &work_areas(), (10.0 * s.scale(&app)) as i32);
            *r = RECT { left: a.x, top: a.y, right: a.right(), bottom: a.bottom() };
            return LRESULT(1);
        }
        WM_SIZE => s.arrange(&app),
        WM_ENTERSIZEMOVE => { app.moves(true); slip::close(); }
        WM_EXITSIZEMOVE => { app.moves(false); let (a, dpi) = (s.place(), s.dpi()); s.wanted.set((a, dpi)); app.save("sticker", &format!("{},{},{},{},{dpi}", a.x, a.y, a.w, a.h)); }
        WM_DPICHANGED => { if !s.placing.get() { s.move_to(area(&*(l.0 as *const RECT))) } s.arrange(&app) }
        WM_PAINT => { let p = s.panel.borrow(); let Some(p) = &*p else { return other() }; sheet::paint(&app, hwnd, &p.shapes, &[], &app.on_paper(&PAPERS[s.color.get()].1), s.scale(&app)) }
        WM_ERASEBKGND => return LRESULT(1),
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => { let (x, y) = point(l); s.press(&app, x, y) }
        WM_MOUSEMOVE => if w.0 & LEFT_HELD != 0 { let (x, y) = point(l); s.drag(&app, x, y) } else { s.pressed.take(); },
        WM_LBUTTONUP => { let (x, y) = point(l); s.release(&app, x, y) }
        WM_CAPTURECHANGED => { s.pressed.take(); }
        WM_RBUTTONUP => { let (x, y) = point(l); if editor::close() { s.menu(&app, s.hit(x, y)) } }
        WM_NCRBUTTONUP => s.menu(&app, None),
        WM_MOUSEWHEEL => {
            let turned = s.wheel.get() + (w.0 >> 16) as i16 as i32;
            s.wheel.set(turned % 120);
            let to = s.sheet.borrow().skip.saturating_add_signed(-(turned / 120) as isize * 3).min(s.most.get());
            if to != s.sheet.borrow().skip && slip::close() { s.scroll(&app, to) }
        }
        WM_KEYDOWN if w.0 == VK_ESCAPE.0 as usize => app.step_back(),
        WM_KEYDOWN if GetKeyState(VK_CONTROL.0 as i32) < 0 => app.typed(VIRTUAL_KEY(w.0 as u16)),
        WM_CLOSE => app.set_todos(false),
        _ => return other(),
    }
    LRESULT(0)
} }
