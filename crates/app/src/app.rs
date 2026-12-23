//! The calendar window and everything it reacts to.
//!
//! Two windows: `hub` is never shown and owns the notification area icon and the clock,
//! `calendar` is the visible one. Nothing runs between events, and no picture is kept after it was handed to Windows.
use crate::{editor, system::*, toast::*};
use playvas_calendar_core::{date::Date, holiday, layout::*, lunar, note, place::{self, Area, Edge, Preset}, remind};
use playvas_calendar_render::*;
use playvas_calendar_store::{COLOR, Due, Entry, Key, Scope, Store};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::{LibraryLoader::GetModuleHandleW, Shutdown::*, SystemInformation::GetTickCount64, Threading::*};
use windows::Win32::UI::{Accessibility::*, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};
use windows::core::*;

const CLASS: PCWSTR = w!("PlayvasCalendar");
const HUB: PCWSTR = w!("PlayvasCalendarHub");
/// A second start asks the first one to show itself.
const SHOW: u32 = WM_APP + 2;
const MIDNIGHT: usize = 1;
const MONITORS: usize = 2;
const DESKTOP: usize = 3;
/// A dragged entry rests on one of the month buttons.
const TURN: usize = 4;
const REMIND: usize = 5;
/// Minutes until a reminder comes again.
const AGAIN: i64 = 10;
/// Reminders this many minutes late were missed, for example while the computer was off.
const LATE: i64 = 5;
/// Missed reminders older than this many days are left out.
const OLDEST: i64 = 7;
/// `MK_LBUTTON`
const LEFT_HELD: usize = 1;
/// Looks at the desktop taken every 60 ms after it came to the front.
const LOOKS: u32 = 15;
const TEXT_SIZES: [u32; 5] = [85, 100, 115, 130, 150];
const THEME_NAMES: [&str; 3] = ["유리", "한지", "잉크"];
pub const SCOPES: [Scope; 3] = [Scope::This, Scope::Later, Scope::All];
pub const SCOPE_NAMES: [&str; 3] = ["이 일정", "이후 모두", "전체"];
const COLOR_NAMES: [&str; 7] = ["빨강", "주황", "초록", "청록", "파랑", "보라", "회색"];

#[derive(Clone, Copy)]
struct View {
    year: i32,
    month: u32,
    skip: Option<u32>,
    today: Date,
    theme: usize,
    /// Text size in percent
    text: u32,
    locked: bool,
    lunar: bool,
    terms: bool,
}

#[derive(Clone)]
enum Grab {
    /// An entry, taken on this day
    Move(Entry, Date),
    /// The first (`false`) or last (`true`) day of an entry over several days
    End(Entry, bool),
    /// Several days for a new entry, beginning here
    New(Date),
}
/// What is being dragged, with the mouse in window coordinates.
struct Carry { grab: Grab, at: (i32, i32) }
impl Grab {
    /// The days it would cover when it is dropped on `d`. `None` = nothing changes.
    fn days(&self, d: Date) -> Option<(Date, Date)> {
        let days = match self {
            Grab::Move(e, from) => { let n = d.days_since(*from); (e.date.add(n), e.last().add(n)) }
            Grab::End(e, false) => (d.min(e.last()), d.max(e.last())),
            Grab::End(e, true) => (d.min(e.date), d.max(e.date)),
            Grab::New(from) => (d.min(*from), d.max(*from)),
        };
        let same = match self { Grab::Move(e, _) | Grab::End(e, _) => (e.date, e.last()), Grab::New(d) => (*d, *d) };
        (days != same && days.1.days_since(days.0) < note::LONGEST).then_some(days)
    }
}
fn short(d: Date) -> String { let (_, m, k) = d.ymd(); format!("{m}/{k}") }

pub struct App {
    hub: HWND,
    pub calendar: Cell<HWND>,
    pub store: RefCell<Store>,
    fonts: Fonts,
    canvas: Canvas,
    tray: Tray,
    toasts: Toasts,
    /// Reminders up to this minute were shown.
    reminded: Cell<i64>,
    view: Cell<View>,
    /// Where the user put the window and the DPI there, kept while a monitor is missing.
    wanted: Cell<(Area, i32)>,
    /// The user is moving or resizing the window.
    dragging: Cell<bool>,
    /// The program is placing the window and has chosen its size.
    placing: Cell<bool>,
    content: RefCell<Content>,
    /// Entries of one day, and those over several days, in the order of `content`
    entries: RefCell<HashMap<Date, Vec<Entry>>>,
    spans: RefCell<Vec<Entry>>,
    layout: RefCell<Option<Layout>>,
    drawn: Cell<(i32, i32)>,
    pressed: RefCell<Option<(Hit, Option<Key>)>>,
    pressed_at: Cell<(i32, i32)>,
    carry: RefCell<Option<Carry>>,
    /// The month button under a dragged entry.
    turning: Cell<Option<Icon>>,
    /// Months left to turn while the mouse rests there.
    turns: Cell<u32>,
    quiet: Cell<bool>,
    /// When the entry window last changed something, in milliseconds since Windows started.
    pub edited: Cell<u64>,
    wheel: Cell<i32>,
    /// Above the desktop while Windows shows the desktop (Win+D).
    raised: Cell<bool>,
    looks: Cell<u32>,
    taskbar: u32,
}

thread_local! { static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) }; }
pub fn app() -> Option<Rc<App>> { APP.with(|a| a.borrow().clone()) }

pub fn main() {
    if let Err(e) = run() { message(None, &format!("시작 실패\n{e}")) }
}

fn run() -> std::result::Result<(), Box<dyn std::error::Error>> { unsafe {
    let args: Vec<String> = std::env::args().collect();
    // Another folder can be given, so that tests never touch real entries.
    let other = args.iter().any(|a| a == "--data");
    let folder = match args.iter().position(|a| a == "--data").and_then(|i| args.get(i + 1)) {
        Some(f) => PathBuf::from(f),
        None => PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA")?).join("Playvas").join("Calendar"),
    };
    std::fs::create_dir_all(&folder)?;
    let title = HSTRING::from(folder.to_string_lossy().to_lowercase().as_str());
    let mutex = HSTRING::from(format!("PlayvasCalendar-{}", title.to_string().replace(['\\', '/'], "|")));
    let _only = CreateMutexW(None, false, &mutex)?;
    if GetLastError() == ERROR_ALREADY_EXISTS {
        if let Ok(other) = FindWindowW(HUB, &title) { PostMessageW(Some(other), SHOW, WPARAM(0), LPARAM(0))? }
        return Ok(());
    }

    init()?;
    let store = Store::open(&folder.join("calendar.db")).map_err(|e| format!("일정 파일을 열 수 없음\n{}\n{e}", folder.join("calendar.db").display()))?;
    let (today, _) = now();
    let backup = store.backup(today);
    let setting = |key: &str| store.setting(key).ok().flatten();
    let number = |key: &str| setting(key).and_then(|v| v.parse::<u32>().ok());
    let (year, month, _) = today.ymd();
    let view = View { year, month, skip: None, today, theme: number("theme").unwrap_or(0).min(2) as usize, text: number("text").unwrap_or(100).clamp(80, 160), locked: number("locked") == Some(1), lunar: number("lunar") != Some(0), terms: number("terms") != Some(0) };
    let saved: Option<Vec<i32>> = setting("place").and_then(|v| v.split(',').map(|n| n.parse().ok()).collect());

    let instance = GetModuleHandleW(None)?.into();
    let class = |name, style, f: WNDPROC| RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, style, lpfnWndProc: f, hInstance: instance, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), lpszClassName: name, ..Default::default() });
    class(HUB, Default::default(), Some(hub_proc));
    class(CLASS, CS_DBLCLKS, Some(calendar_proc));
    editor::register(instance);
    let hub = CreateWindowExW(WS_EX_TOOLWINDOW, HUB, &title, WS_POPUP, 0, 0, 0, 0, None, None, Some(instance), None)?;
    let reminded = setting("reminded").and_then(|v| v.parse().ok()).unwrap_or(minute().0);
    let app = Rc::new(App {
        toasts: Toasts::new(hub, if other { "Playvas.Calendar.Other" } else { "Playvas.Calendar" }, folder.join("icon.png")), reminded: Cell::new(reminded), spans: Default::default(),
        hub, calendar: Default::default(), store: RefCell::new(store), fonts: Fonts::new()?, canvas: Canvas::new()?, tray: Tray::new(hub), view: Cell::new(view),
        wanted: Cell::new((Area { x: 0, y: 0, w: 0, h: 0 }, 96)), dragging: Default::default(), placing: Default::default(), edited: Default::default(), content: RefCell::new(Content { year, month, today, info: HashMap::new(), items: HashMap::new(), spans: Vec::new(), ddays: Vec::new() }),
        entries: Default::default(), layout: Default::default(), drawn: Default::default(), pressed: Default::default(), pressed_at: Default::default(), carry: Default::default(), turning: Default::default(), turns: Default::default(), quiet: Default::default(), wheel: Default::default(), raised: Default::default(), looks: Default::default(),
        taskbar: RegisterWindowMessageW(w!("TaskbarCreated")),
    });
    APP.with(|a| *a.borrow_mut() = Some(app.clone()));

    let work = work_areas();
    let mut place = place::first(&work, GetDpiForSystem() as f32 / 96.0);
    if let Some([x, y, w, h, ..]) = saved.as_deref() { place = Area { x: *x, y: *y, w: *w, h: *h } }
    let style = WS_EX_LAYERED | WS_EX_TOOLWINDOW | if view.locked { WS_EX_TRANSPARENT } else { Default::default() };
    let shown = place::reachable(place, &work, 1.0);
    let calendar = CreateWindowExW(style, CLASS, w!("Playvas Calendar"), WS_POPUP, shown.x, shown.y, shown.w, shown.h, None, None, Some(instance), None)?;
    app.calendar.set(calendar);
    let dpi = saved.as_deref().and_then(|s| s.get(4).copied()).filter(|d| *d > 0).unwrap_or(GetDpiForSystem() as i32);
    app.wanted.set((place, dpi));
    app.put_back();
    app.reload();
    let _ = ShowWindow(calendar, SW_SHOWNOACTIVATE);
    let _ = app.tray.show(&app.canvas, &app.fonts, today);
    if backup.is_err() { app.tray.notify("Playvas Calendar", "백업 실패", true) }
    app.wait_for_tomorrow();
    app.remind();
    let watch = |event, last| SetWinEventHook(event, last, None, Some(windows_changed), 0, 0, WINEVENT_OUTOFCONTEXT);
    let hooks = [watch(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND), watch(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND)];
    app.follow_desktop();

    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    for h in hooks { let _ = UnhookWinEvent(h); }
    app.toasts.clear();
    app.tray.remove();
    // DirectWrite must be released while the process is still whole, not when the thread is torn down
    APP.with(|a| a.borrow_mut().take());
    drop(app);
    Ok(())
} }

unsafe extern "system" fn windows_changed(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    let Some(app) = app() else { return };
    app.follow_desktop();
    // The message comes before the desktop is in front, so it is looked at again for a moment
    if is_desktop(unsafe { GetForegroundWindow() }) {
        app.looks.set(LOOKS);
        unsafe { SetTimer(Some(app.hub), DESKTOP, 60, None); }
    }
}

/// The desktop itself: icons and wallpaper.
fn is_desktop(hwnd: HWND) -> bool { unsafe {
    let mut name = [0u16; 32];
    let n = GetClassNameW(hwnd, &mut name) as usize;
    matches!(String::from_utf16_lossy(&name[..n]).as_str(), "Progman" | "WorkerW")
} }

impl App {
    fn scale(&self) -> f32 { unsafe { GetDpiForWindow(self.calendar.get()).max(96) as f32 / 96.0 } }
    fn place(&self) -> Area { let mut r = RECT::default(); unsafe { let _ = GetWindowRect(self.calendar.get(), &mut r); } area(&r) }
    fn move_to(&self, a: Area) { unsafe { let _ = SetWindowPos(self.calendar.get(), None, a.x, a.y, a.w, a.h, SWP_NOACTIVATE | SWP_NOZORDER); } }
    /// Puts the window where the user wanted it, as far as the monitors allow.
    fn put_back(&self) {
        let (a, dpi) = self.wanted.get();
        let work = work_areas();
        self.placing.set(true);
        self.move_to(place::reachable(a, &work, dpi as f32 / 96.0));
        // The monitor may have another scale now
        let now = unsafe { GetDpiForWindow(self.calendar.get()) } as i32;
        if now > 0 && now != dpi {
            self.move_to(place::reachable(Area { w: a.w * now / dpi, h: a.h * now / dpi, ..a }, &work, now as f32 / 96.0));
        }
        self.placing.set(false);
    }
    fn remember_place(&self) {
        let a = self.place();
        let dpi = unsafe { GetDpiForWindow(self.calendar.get()) } as i32;
        self.wanted.set((a, dpi));
        self.save("place", &format!("{},{},{},{},{dpi}", a.x, a.y, a.w, a.h));
    }
    fn save(&self, key: &str, value: &str) {
        let r = self.store.borrow().set_setting(key, value);
        if let Err(e) = r { message(None, &format!("설정 저장 실패\n{e}")) }
    }
    /// Windows brings the desktop in front of all windows on Win+D. The calendar then moves just above it,
    /// and back to the bottom as soon as another window is used.
    fn follow_desktop(&self) { unsafe {
        let me = self.calendar.get();
        let front = GetForegroundWindow();
        // Own windows, menus and messages change nothing
        let mut process = 0;
        GetWindowThreadProcessId(front, Some(&mut process));
        if process == GetCurrentProcessId() { return }
        let mut next = GetWindow(me, GW_HWNDPREV);
        let mut covered = false;
        while let Ok(w) = next {
            if IsWindowVisible(w).as_bool() && is_desktop(w) { covered = true; break }
            next = GetWindow(w, GW_HWNDPREV);
        }
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        if is_desktop(front) && covered {
            self.raised.set(true);
            let _ = SetWindowPos(me, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
            let _ = SetWindowPos(me, Some(HWND_NOTOPMOST), 0, 0, 0, 0, flags);
        } else if !self.raised.get() || !is_desktop(front) {
            // Also when it was not raised: a window that was minimized went below the calendar and may be back
            self.raised.set(false);
            let _ = SetWindowPos(me, Some(HWND_BOTTOM), 0, 0, 0, 0, flags);
        }
    } }

    fn wait_for_tomorrow(&self) { unsafe { SetTimer(Some(self.hub), MIDNIGHT, now().1 + 500, None); } }
    fn check_day(&self) {
        let (today, _) = now();
        let mut v = self.view.get();
        if today != v.today {
            // Someone looking at the current month goes on looking at it
            if (v.year, v.month) == (v.today.ymd().0, v.today.month()) { (v.year, v.month, _) = today.ymd(); v.skip = None }
            v.today = today;
            self.view.set(v);
            let backup = self.store.borrow().backup(today).is_err();
            self.reload();
            let _ = self.tray.show(&self.canvas, &self.fonts, today);
            if backup { self.tray.notify("Playvas Calendar", "백업 실패", true) }
        }
        self.wait_for_tomorrow();
        self.remind();
    }

    /// Shows the reminders that are due and waits for the next one.
    fn remind(&self) {
        let now = minute().0;
        // The clock may have been set back
        let last = self.reminded.get().clamp(now - OLDEST * 1440, now);
        let due = self.store.borrow().due(last, now);
        if let Ok(due) = due {
            if self.reminded.replace(now) != now {
                let store = self.store.borrow();
                let _ = store.set_setting("reminded", &now.to_string()).and_then(|_| store.forget_snoozed(now));
            }
            // The last one of each entry
            let last_of = |i: usize, d: &Due| !due[i + 1..].iter().any(|o| o.entry.key() == d.entry.key());
            let (late, mut fresh): (Vec<Due>, Vec<Due>) = due.iter().enumerate().filter(|(i, d)| last_of(*i, d)).map(|(_, d)| d.clone()).partition(|d| d.at + LATE <= now);
            let when = |d: &Due| remind::when(&d.entry.line, d.entry.date, now);
            if late.len() > 1 {
                let mut lines: Vec<String> = late.iter().rev().take(if late.len() > 4 { 3 } else { 4 }).map(|d| format!("{} · {}", d.entry.line.title, when(d))).collect();
                if late.len() > 4 { lines.push(format!("외 {}개", late.len() - 3)) }
                self.tell(&format!("놓친 알림 {}개", late.len()), &lines.join("\n"), None, false);
            } else { fresh.splice(0..0, late); }
            for d in fresh { self.tell(&d.entry.line.title, &when(&d), Some(d.entry.key()), d.entry.line.done.is_some()) }
        }
        self.wait_for_reminder();
    }
    fn tell(&self, title: &str, text: &str, about: Option<Key>, todo: bool) {
        let draw = |to: &std::path::Path| self.canvas.save(&self.canvas.day_icon(128, None, &self.fonts)?, to);
        // Notifications of programs can be switched off in Windows
        if self.toasts.show(title, text, about, todo, draw).is_err() { self.tray.notify(title, text, false) }
    }
    /// Looks up the next reminder of today. Those of tomorrow are looked up at midnight.
    fn wait_for_reminder(&self) {
        let (now, passed) = minute();
        let store = self.store.borrow();
        // From the last time on: a minute may have begun since
        let next = store.due(self.reminded.get().min(now), (now.div_euclid(1440) + 1) * 1440 - 1).ok().and_then(|d| d.first().map(|d| d.at));
        // Notifications of entries that were removed or are done
        let over: Vec<Key> = self.toasts.open().into_iter().filter(|k| store.find(k).is_ok_and(|e| e.is_none_or(|e| e.line.done == Some(true)))).collect();
        drop(store);
        if !over.is_empty() { self.toasts.withdraw(|k| over.contains(k)) }
        unsafe { match next {
            Some(at) => { SetTimer(Some(self.hub), REMIND, (((at - now).max(0) * 60_000) as u32).saturating_sub(passed) + 50, None); }
            None => { let _ = KillTimer(Some(self.hub), REMIND); }
        } }
    }
    fn answer(&self) {
        for (about, answer) in self.toasts.answers() {
            let entry = about.as_ref().and_then(|k| self.store.borrow().find(k).ok().flatten());
            match (answer, entry) {
                (Answer::Later, Some(e)) => {
                    let r = self.store.borrow().snooze(&e.key(), minute().0 + AGAIN);
                    if let Err(e) = r { message(None, &format!("저장 실패\n{e}")) }
                    self.wait_for_reminder();
                }
                (Answer::Done, Some(e)) => { self.change(|s| s.set_done(&e, true)); }
                (Answer::Open, e) => {
                    self.set_visible(true);
                    let d = e.as_ref().map_or(self.view.get().today, |e| e.date);
                    self.show_day(d);
                    if let Some(e) = e { self.edit(d, Some(&e.key()), None) }
                }
                _ => {}
            }
        }
    }

    /// Reads the entries of the visible days and draws them.
    pub fn reload(&self) {
        let v = self.view.get();
        let Some(first) = Date::new(v.year, v.month, 1) else { return };
        // The grid starts up to six days earlier, the list below it reaches two months ahead
        let (from, to) = (first.add(-7), first.add(100));
        // Not inside the match: the store must be free while the message is open
        let found = self.store.borrow().range(from, to);
        let found = match found { Ok(f) => f, Err(e) => { self.cancel(); message(None, &format!("일정을 읽을 수 없음\n{e}")); return } };
        let mut entries: HashMap<Date, Vec<Entry>> = HashMap::new();
        let (several, single): (Vec<Entry>, Vec<Entry>) = found.into_iter().partition(|e| e.line.span.is_some());
        for e in single { entries.entry(e.date).or_default().push(e) }
        let kind = |e: &Entry| e.line.done.map_or(Kind::Event, |done| Kind::Todo { done });
        let spans = several.iter().map(|e| { let mut s = Span::new(&e.line.title, e.date, e.last(), e.color); (s.time, s.kind) = (e.line.time, kind(e)); s }).collect();
        let items = entries.iter().map(|(d, l)| (*d, l.iter().map(|e| Item { title: e.line.title.clone(), time: e.line.time, kind: kind(e), color: e.color }).collect())).collect();
        let info = (0..=to.days_since(from)).map(|i| from.add(i)).map(|d| (d, DayInfo {
            holiday: holiday::name_of(d),
            term: lunar::term(d).filter(|_| v.terms).map(Into::into),
            lunar: lunar::of(d).filter(|_| v.lunar).map(|l| l.to_string()),
        })).collect();
        *self.content.borrow_mut() = Content { year: v.year, month: v.month, today: v.today, info, items, spans, ddays: Vec::new() };
        *self.entries.borrow_mut() = entries;
        *self.spans.borrow_mut() = several;
        self.redraw(None);
    }

    /// Draws the window, at a new place if one is given. Place and picture change in one step.
    fn redraw(&self, to: Option<Area>) {
        let a = to.unwrap_or_else(|| self.place());
        let v = self.view.get();
        self.drawn.set((a.w, a.h));
        let frame = Frame { w: a.w, h: a.h, scale: self.scale(), text: v.text as f32 / 100.0 };
        let options = Options { lunar: v.lunar, icons: if v.locked { &[Icon::Lock, Icon::More] } else { &[Icon::Unlock, Icon::More] }, skip: v.skip, ..Default::default() };
        let mut l = compose(frame, &self.content.borrow(), &options, &self.fonts);
        if let Some(c) = &*self.carry.borrow() {
            let to = self.goal(&l, c);
            let days = to.map(|(a, b)| format!("{}~{}", short(a), short(b)));
            let label = match &c.grab {
                Grab::Move(e, _) => Some((e.line.title.clone(), e.color)),
                Grab::End(e, _) => Some((days.unwrap_or(e.line.title.clone()), e.color)),
                Grab::New(_) => days.map(|d| (d, COLOR)),
            };
            if let Some((text, color)) = label { l.carry(frame, &self.fonts, &text, color, (c.at.0 as f32, c.at.1 as f32), to) }
        }
        let done = self.canvas.draw(&l, &self.fonts, &THEMES[v.theme], frame).and_then(|p| self.present(&p, a));
        *self.layout.borrow_mut() = Some(l);
        if let Err(e) = done { eprintln!("drawing failed: {e}") }
    }
    fn present(&self, p: &Picture, a: Area) -> Result<()> { unsafe {
        let b = bitmap(p)?;
        let dc = CreateCompatibleDC(None);
        let old = SelectObject(dc, b.into());
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
        let size = SIZE { cx: p.w as i32, cy: p.h as i32 };
        let r = UpdateLayeredWindow(self.calendar.get(), None, Some(&POINT { x: a.x, y: a.y }), Some(&size), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(b.into());
        r
    } }

    fn show_month(&self, year: i32, month: u32, skip: Option<u32>) {
        if !(1900..=2100).contains(&year) { return }
        self.view.set(View { year, month, skip, ..self.view.get() });
        self.reload();
    }
    fn turn(&self, months: i32, skip: Option<u32>) {
        let v = self.view.get();
        let n = v.year * 12 + v.month as i32 - 1 + months;
        self.show_month(n.div_euclid(12), n.rem_euclid(12) as u32 + 1, skip);
    }
    pub fn show_day(&self, d: Date) {
        let (y, m, _) = d.ymd();
        // The week of today is chosen by itself. Any other is asked for, as a small calendar does not show all weeks.
        let week = Date::new(y, m, 1).map(|first| (d.days_since(first.week_start(0)) / 7) as u32);
        self.show_month(y, m, week.filter(|_| d != self.view.get().today));
    }
    /// One step of the wheel: a week when not all weeks fit, otherwise a month.
    fn scroll(&self, step: i32) {
        let Some((skip, last)) = self.layout.borrow().as_ref().map(|l| (l.skip as i32, l.last_skip as i32)) else { return };
        let next = skip + step;
        if last == 0 { self.turn(step, None) }
        else if (0..=last).contains(&next) { self.view.set(View { skip: Some(next as u32), ..self.view.get() }); self.redraw(None) }
        else { self.turn(step, Some(if step > 0 { 0 } else { 99 })) }
    }
    fn set_text(&self, percent: u32) {
        let text = percent.clamp(80, 160);
        if text == self.view.get().text { return }
        self.view.set(View { text, ..self.view.get() });
        self.save("text", &text.to_string());
        self.redraw(None);
    }
    /// Clicks pass through a locked calendar. It is unlocked from the notification area.
    fn set_locked(&self, locked: bool) { unsafe {
        self.view.set(View { locked, ..self.view.get() });
        self.save("locked", if locked { "1" } else { "0" });
        let h = self.calendar.get();
        let style = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let bit = WS_EX_TRANSPARENT.0 as isize;
        SetWindowLongPtrW(h, GWL_EXSTYLE, if locked { style | bit } else { style & !bit });
        self.redraw(None);
    } }
    fn set_visible(&self, on: bool) { unsafe {
        if !on { self.cancel() }
        let _ = ShowWindow(self.calendar.get(), if on { SW_SHOWNOACTIVATE } else { SW_HIDE });
        if on { self.follow_desktop() }
    } }
    fn visible(&self) -> bool { unsafe { IsWindowVisible(self.calendar.get()).as_bool() } }

    /// Runs a change of the entries and shows the result.
    pub fn change<T>(&self, f: impl FnOnce(&mut Store) -> playvas_calendar_store::Result<T>) -> Option<T> {
        // What is written now for a time that has passed is not due
        self.remind();
        let r = f(&mut self.store.borrow_mut());
        match r {
            Ok(v) => { self.reload(); self.wait_for_reminder(); Some(v) }
            Err(e) => { self.redraw(None); message(None, &format!("저장 실패\n{e}")); None }
        }
    }
    fn undo(&self, redo: bool) {
        let day = self.change(|s| if redo { s.redo() } else { s.undo() }).flatten();
        if let Some(d) = day && !self.layout.borrow().as_ref().is_some_and(|l| l.days.iter().any(|p| p.date == d)) { self.show_day(d) }
    }
    pub fn symbols(&self) -> String { self.fonts.symbols() }
    /// The entry at a place, and the day it was pointed at.
    fn entry(&self, h: Hit) -> Option<(Entry, Date)> {
        match h {
            Hit::Item(d, n) | Hit::Check(d, n) => Some((self.entries.borrow().get(&d)?.get(n)?.clone(), d)),
            Hit::Span(d, n) | Hit::SpanCheck(d, n) => Some((self.spans.borrow().get(n)?.clone(), d)),
            Hit::End(n, last) => { let e = self.spans.borrow().get(n)?.clone(); let d = if last { e.last() } else { e.date }; Some((e, d)) }
            _ => None,
        }
    }

    fn hit(&self, x: i32, y: i32) -> Option<Hit> { self.layout.borrow().as_ref()?.hit(x as f32 + 0.5, y as f32 + 0.5) }
    /// What is under the mouse, together with the entry it belongs to.
    fn target(&self, x: i32, y: i32) -> Option<(Hit, Option<Key>)> {
        let h = self.hit(x, y)?;
        Some((h, self.entry(h).map(|e| e.0.key())))
    }
    fn press(&self, x: i32, y: i32) {
        // The click that closed the entry window may have moved the entries under the mouse
        let moved = unsafe { GetTickCount64() }.saturating_sub(self.edited.get()) < 400;
        *self.pressed.borrow_mut() = self.target(x, y).filter(|t| !(moved && matches!(t.0, Hit::Check(..) | Hit::SpanCheck(..))));
        self.pressed_at.set((x, y));
        // Entries and days can be dragged, also with the mouse outside the window
        if self.pressed.borrow().as_ref().is_some_and(|p| p.1.is_some() || matches!(p.0, Hit::Day(_))) { unsafe { SetCapture(self.calendar.get()); } }
    }
    /// The days a dragged entry would go to.
    fn goal(&self, l: &Layout, c: &Carry) -> Option<(Date, Date)> {
        c.grab.days(l.day_at(c.at.0 as f32 + 0.5, c.at.1 as f32 + 0.5, 2.0 * self.scale())?.date)
    }
    /// The mouse moved with the button held down.
    fn drag(&self, x: i32, y: i32) {
        let mut carry = self.carry.borrow_mut();
        if let Some(c) = &mut *carry {
            if c.at == (x, y) { return }
            c.at = (x, y);
        } else {
            let Some((hit, key)) = self.pressed.borrow().clone() else { return };
            let dpi = (self.scale() * 96.0) as u32;
            let near = |from: i32, to: i32, side| (to - from).abs() < unsafe { GetSystemMetricsForDpi(side, dpi) };
            let from = self.pressed_at.get();
            if near(from.0, x, SM_CXDRAG) && near(from.1, y, SM_CYDRAG) { return }
            let grab = match (hit, self.entry(hit).filter(|e| Some(e.0.key()) == key)) {
                (Hit::Day(d), _) => Grab::New(d),
                (Hit::End(_, last), Some((e, _))) => Grab::End(e, last),
                (_, Some((e, d))) => Grab::Move(e, d),
                _ => return,
            };
            *carry = Some(Carry { grab, at: (x, y) });
        }
        drop(carry);
        // Coming back later is not a click any more
        if self.target(x, y) != *self.pressed.borrow() { self.pressed.take(); }
        let button = match self.hit(x, y) { Some(Hit::Icon(i @ (Icon::Prev | Icon::Next))) => Some(i), _ => None };
        if self.turning.replace(button) != button { unsafe {
            let _ = KillTimer(Some(self.calendar.get()), TURN);
            self.turns.set(12);
            if button.is_some() { SetTimer(Some(self.calendar.get()), TURN, 600, None); }
        } }
        let day = self.layout.borrow().as_ref().is_some_and(|l| l.day_at(x as f32 + 0.5, y as f32 + 0.5, 2.0 * self.scale()).is_some());
        let end = self.carry.borrow().as_ref().is_some_and(|c| matches!(c.grab, Grab::End(..)));
        unsafe { SetCursor(LoadCursorW(None, if !day && button.is_none() { IDC_NO } else if end { IDC_SIZEWE } else { IDC_ARROW }).ok()); }
        self.redraw(None);
    }
    /// Ends dragging and returns the entry with the days it was dropped on.
    fn drop_carry(&self) -> Option<(Grab, Option<(Date, Date)>)> {
        let c = self.carry.take()?;
        self.turning.set(None);
        unsafe { let _ = KillTimer(Some(self.calendar.get()), TURN); }
        let to = self.layout.borrow().as_ref().and_then(|l| self.goal(l, &c));
        Some((c.grab, to))
    }
    /// Leaves the dragged entry where it was.
    fn cancel(&self) {
        self.pressed.take();
        let dragged = self.drop_carry().is_some();
        // Not when another window has taken the mouse
        unsafe { if GetCapture() == self.calendar.get() { let _ = ReleaseCapture(); } }
        if dragged { self.redraw(None) }
    }
    fn release(&self, x: i32, y: i32) {
        let pressed = self.pressed.take();
        if let Some(c) = &mut *self.carry.borrow_mut() { c.at = (x, y) }
        let dropped = self.drop_carry();
        unsafe { let _ = ReleaseCapture(); }
        match dropped {
            Some((Grab::Move(e, _), Some((to, _)))) => { self.change(|s| s.move_by(&e, to.days_since(e.date))); return }
            Some((Grab::End(e, _), Some((from, to)))) => { self.change(|s| s.set_span(&e, from, to)); return }
            Some((Grab::New(_), Some((from, to)))) => { self.redraw(None); self.edit(from, None, Some(note::edit("", from, |l| l.span = Some((from, to))).0)); return }
            Some(_) => self.redraw(None),
            None => {}
        }
        if let Some(p) = pressed && self.target(x, y).as_ref() == Some(&p) { self.click(p.0) }
    }
    fn click(&self, h: Hit) {
        match h {
            Hit::Icon(Icon::Prev) => self.turn(-1, None),
            Hit::Icon(Icon::Next) => self.turn(1, None),
            Hit::Icon(Icon::Lock | Icon::Unlock) => self.set_locked(!self.view.get().locked),
            Hit::Icon(_) => self.menu(None),
            Hit::Today => self.show_day(self.view.get().today),
            Hit::Check(..) | Hit::SpanCheck(..) => if let Some((e, _)) = self.entry(h) { self.change(|s| s.set_done(&e, e.line.done != Some(true))); },
            Hit::Day(_) | Hit::Item(..) | Hit::Span(..) | Hit::End(..) => {}
        }
    }
    /// Opens the entry window of a day, at an entry or at a new line that begins with `draft`.
    fn edit(&self, d: Date, at: Option<&Key>, draft: Option<String>) {
        let a = self.place();
        let cell = self.layout.borrow().as_ref().and_then(|l| l.days.iter().find(|p| p.date == d).or(l.agenda.iter().find(|p| p.date == d)).map(|p| p.rect));
        // Next to the calendar when the day is not visible
        let cell = cell.map_or(a, |r| Area { x: a.x + r.x as i32, y: a.y + r.y as i32, w: r.w as i32, h: r.h as i32 });
        if let Err(e) = editor::open(self, d, at, draft, cell, self.scale()) { message(None, &format!("입력 창을 열 수 없음\n{e}")) }
    }

    /// Menu at the mouse. `at` = the day or entry that was clicked.
    fn menu(&self, at: Option<Hit>) {
        let v = self.view.get();
        let (undo, redo) = { let s = self.store.borrow(); (s.can_undo(), s.can_redo()) };
        let Ok(m) = Menu::new() else { return };
        let strings = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let entry = at.and_then(|h| self.entry(h));
        let day = match at { Some(Hit::Day(d)) => Some(d), _ => entry.as_ref().map(|e| e.1) };
        if day.is_some() { m.add(50, "입력", true, false) }
        if let Some((e, _)) = &entry {
            m.list("색", 40, &strings(&COLOR_NAMES), Some(e.color as usize));
            if e.origin.is_some() { m.list("삭제", 51, &strings(&SCOPE_NAMES), None) } else { m.add(51, "삭제", true, false) }
        }
        if day.is_some() { m.line() }
        m.add(3, "실행 취소\tCtrl+Z", undo, false);
        m.add(4, "다시 실행\tCtrl+Y", redo, false);
        m.line();
        m.list("크기", 10, &strings(&["작게", "보통", "크게", "전체"]), None);
        m.list("글자 크기", 20, &TEXT_SIZES.map(|t| format!("{t}%")), TEXT_SIZES.iter().position(|t| *t == v.text));
        m.list("테마", 30, &strings(&THEME_NAMES), Some(v.theme));
        m.add(7, "음력", true, v.lunar);
        m.add(8, "24절기", true, v.terms);
        m.line();
        m.add(1, if self.visible() { "달력 숨기기" } else { "달력 표시" }, true, false);
        m.add(2, "잠금", true, v.locked);
        m.add(5, "시작 프로그램", true, starts_with_windows());
        m.line();
        m.add(6, "종료", true, false);
        let mut p = POINT::default();
        let id = unsafe {
            let _ = GetCursorPos(&mut p);
            // Without these two calls the menu does not close on a click elsewhere
            let _ = SetForegroundWindow(self.hub);
            let id = m.show(self.hub, p, false);
            let _ = PostMessageW(Some(self.hub), WM_NULL, WPARAM(0), LPARAM(0));
            id
        };
        self.command(id, day, entry.map(|e| e.0));
    }
    fn command(&self, id: usize, day: Option<Date>, entry: Option<Entry>) {
        match id {
            1 => self.set_visible(!self.visible()),
            2 => self.set_locked(!self.view.get().locked),
            3 | 4 => self.undo(id == 4),
            5 => if let Err(e) = start_with_windows(!starts_with_windows()) { message(None, &format!("시작 프로그램 변경 실패\n{e}")) },
            6 => if editor::close() { unsafe { let _ = DestroyWindow(self.calendar.get()); let _ = DestroyWindow(self.hub); } },
            7 | 8 => {
                let mut v = self.view.get();
                let (key, on) = if id == 7 { ("lunar", &mut v.lunar) } else { ("terms", &mut v.terms) };
                *on = !*on;
                let value = if *on { "1" } else { "0" };
                self.view.set(v);
                self.reload();
                self.save(key, value);
            }
            10..=13 => {
                let p = [Preset::Small, Preset::Medium, Preset::Large, Preset::Full][id - 10];
                self.move_to(place::preset(p, self.place(), &work_areas(), self.scale()));
                self.remember_place();
            }
            20..=24 => self.set_text(TEXT_SIZES[id - 20]),
            30..=32 => {
                self.view.set(View { theme: id - 30, ..self.view.get() });
                self.save("theme", &(id - 30).to_string());
                self.redraw(None);
            }
            40..=46 => if let Some(e) = entry { self.change(|s| s.set_color(&e, (id - 40) as u8)); },
            50 => if let Some(d) = day { self.edit(d, entry.map(|e| e.key()).as_ref(), None) },
            51..=53 => if let Some(e) = entry { self.change(|s| s.remove(&e, SCOPES[id - 51])); },
            _ => {}
        }
    }
}

fn point(l: LPARAM) -> (i32, i32) { (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32) }

unsafe extern "system" fn hub_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    if msg == WM_DESTROY { PostQuitMessage(0); return LRESULT(0) }
    let Some(app) = app() else { return DefWindowProcW(hwnd, msg, w, l) };
    match msg {
        TRAY => match l.0 as u32 {
            WM_LBUTTONUP => app.set_visible(!app.visible()),
            WM_RBUTTONUP => app.menu(None),
            _ => {}
        },
        SHOW => app.set_visible(true),
        WM_TIMER if w.0 == MIDNIGHT => app.check_day(),
        WM_TIMER if w.0 == REMIND => app.remind(),
        ANSWER => app.answer(),
        WM_TIMER if w.0 == DESKTOP => {
            app.follow_desktop();
            app.looks.set(app.looks.get().saturating_sub(1));
            if app.looks.get() == 0 || app.raised.get() { let _ = KillTimer(Some(hwnd), DESKTOP); }
        }
        WM_TIMER if w.0 == MONITORS => if !app.dragging.get() { let _ = KillTimer(Some(hwnd), MONITORS); app.put_back() },
        WM_TIMECHANGE | WM_POWERBROADCAST => { app.check_day(); return LRESULT(1) }
        // Windows moves windows around for a moment after monitors changed
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE => { SetTimer(Some(hwnd), MONITORS, 1500, None); }
        WM_QUERYENDSESSION => {
            if editor::close() { return LRESULT(1) }
            let _ = ShutdownBlockReasonCreate(app.calendar.get(), w!("저장 실패"));
            return LRESULT(0);
        }
        // The process ends right after this
        WM_ENDSESSION if w.0 != 0 => app.toasts.clear(),
        WM_ENDSESSION => { let _ = ShutdownBlockReasonDestroy(app.calendar.get()); }
        m if m == app.taskbar => { let _ = app.tray.show(&app.canvas, &app.fonts, app.view.get().today); }
        _ => return DefWindowProcW(hwnd, msg, w, l),
    }
    LRESULT(0)
} }

unsafe extern "system" fn calendar_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let other = || DefWindowProcW(hwnd, msg, w, l);
    let Some(app) = app().filter(|a| a.calendar.get() == hwnd) else { return other() };
    match msg {
        WM_WINDOWPOSCHANGING => {
            let p = &mut *(l.0 as *mut WINDOWPOS);
            if !app.raised.get() { p.hwndInsertAfter = HWND_BOTTOM; p.flags &= !SWP_NOZORDER; }
        }
        WM_NCHITTEST => {
            let (x, y) = point(l);
            let a = app.place();
            let (x, y) = (x - a.x, y - a.y);
            let code = match place::edge(x, y, a.w, a.h, app.scale()) {
                Some(Edge::Left) => HTLEFT, Some(Edge::Right) => HTRIGHT, Some(Edge::Top) => HTTOP, Some(Edge::Bottom) => HTBOTTOM,
                Some(Edge::TopLeft) => HTTOPLEFT, Some(Edge::TopRight) => HTTOPRIGHT, Some(Edge::BottomLeft) => HTBOTTOMLEFT, Some(Edge::BottomRight) => HTBOTTOMRIGHT,
                None if app.hit(x, y).is_none() && app.layout.borrow().as_ref().is_some_and(|l| (y as f32) < l.head) => HTCAPTION,
                None => HTCLIENT,
            };
            return LRESULT(code as isize);
        }
        WM_SETCURSOR if (l.0 & 0xffff) as u32 == HTCLIENT => {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let a = app.place();
            let hit = app.hit(p.x - a.x, p.y - a.y);
            let button = matches!(hit, Some(Hit::Icon(_) | Hit::Today | Hit::Check(..) | Hit::SpanCheck(..)));
            SetCursor(LoadCursorW(None, if button { IDC_HAND } else if let Some(Hit::End(..)) = hit { IDC_SIZEWE } else { IDC_ARROW }).ok());
            return LRESULT(1);
        }
        WM_SIZING => {
            let r = &mut *(l.0 as *mut RECT);
            let (min_w, min_h) = ((MIN_WIDTH * app.scale()).ceil() as i32, (MIN_HEIGHT * app.scale()).ceil() as i32);
            let side = w.0 as u32;
            if r.right - r.left < min_w { if matches!(side, WMSZ_LEFT | WMSZ_TOPLEFT | WMSZ_BOTTOMLEFT) { r.left = r.right - min_w } else { r.right = r.left + min_w } }
            if r.bottom - r.top < min_h { if matches!(side, WMSZ_TOP | WMSZ_TOPLEFT | WMSZ_TOPRIGHT) { r.top = r.bottom - min_h } else { r.bottom = r.top + min_h } }
            app.redraw(Some(area(r)));
            return LRESULT(1);
        }
        WM_MOVING => {
            let r = &mut *(l.0 as *mut RECT);
            let a = place::snap(area(r), &work_areas(), (10.0 * app.scale()) as i32);
            *r = RECT { left: a.x, top: a.y, right: a.right(), bottom: a.bottom() };
            return LRESULT(1);
        }
        WM_SIZE => { let a = app.place(); if app.drawn.get() != (a.w, a.h) && a.w > 0 { app.redraw(None) } }
        WM_ENTERSIZEMOVE => app.dragging.set(true),
        WM_EXITSIZEMOVE => { app.dragging.set(false); app.remember_place() }
        WM_DPICHANGED => { if !app.placing.get() { app.move_to(area(&*(l.0 as *const RECT))) } app.redraw(None) }
        WM_LBUTTONDOWN => { let (x, y) = point(l); app.press(x, y) }
        WM_LBUTTONUP => { let (x, y) = point(l); app.release(x, y) }
        WM_MOUSEMOVE => if w.0 & LEFT_HELD != 0 { let (x, y) = point(l); app.drag(x, y) } else { app.cancel() },
        WM_CAPTURECHANGED => app.cancel(),
        WM_TIMER if w.0 == TURN => {
            // The button moves when the name of the month gets longer or shorter
            let rests = |i| app.carry.borrow().as_ref().is_some_and(|c| app.hit(c.at.0, c.at.1) == Some(Hit::Icon(i)));
            match app.turning.get().filter(|i| app.turns.get() > 0 && rests(*i)) {
                Some(i) => { app.turns.set(app.turns.get() - 1); app.turn(if i == Icon::Prev { -1 } else { 1 }, None) }
                None => { app.turning.set(None); let _ = KillTimer(Some(hwnd), TURN); }
            }
        }
        WM_RBUTTONDOWN => { let on = app.carry.borrow().is_some(); app.quiet.set(on); if on { app.cancel() } }
        WM_LBUTTONDBLCLK => {
            let (x, y) = point(l);
            match app.hit(x, y) {
                Some(Hit::Day(d)) => app.edit(d, None, None),
                Some(h @ (Hit::Item(..) | Hit::Span(..) | Hit::End(..))) => if let Some((e, d)) = app.entry(h) { app.edit(d, Some(&e.key()), None) },
                // The second of two quick clicks on a button
                _ => app.press(x, y),
            }
        }
        // The right button that ended dragging opens no menu
        WM_RBUTTONUP => if !app.quiet.take() { let (x, y) = point(l); app.menu(app.hit(x, y)) },
        WM_NCRBUTTONDOWN => app.quiet.set(false),
        WM_NCRBUTTONUP => if !app.quiet.take() { app.menu(None) },
        WM_MOUSEWHEEL => {
            let turned = app.wheel.get() + (w.0 >> 16) as i16 as i32;
            app.wheel.set(turned % 120);
            let steps = -(turned / 120);
            if steps != 0 {
                if w.0 & 0x8 != 0 { app.set_text((app.view.get().text as i32 - steps * 5).max(0) as u32) } else { app.scroll(steps.signum()) }
            }
        }
        WM_KEYDOWN if w.0 == VK_ESCAPE.0 as usize => app.cancel(),
        WM_KEYDOWN if GetKeyState(VK_CONTROL.0 as i32) < 0 => match VIRTUAL_KEY(w.0 as u16) { VK_Z => app.undo(false), VK_Y => app.undo(true), _ => {} },
        // Alt+F4 hides the calendar, it is closed from the menu
        WM_CLOSE => app.set_visible(false),
        _ => return other(),
    }
    LRESULT(0)
} }
