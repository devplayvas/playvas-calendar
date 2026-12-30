//! The calendar window and everything it reacts to.
//!
//! Two windows: `hub` is never shown and owns the notification area icon and the clock,
//! `calendar` is the visible one. Nothing runs between events, and no picture is kept after it was handed to Windows.
use crate::{corner, editor, fetch, files, looks::{self, About}, maker, mine::Mine, months, peek, quick, search, settings, slip, sticker, sync::{self, Sync}, system::*, toast::*};
use playvas_calendar_core::{date::{Date, days_in_month}, day, duty::Duties, form::{self, At}, ics, table, holiday, hotkey::{self, HOTKEYS}, layout::*, lunar, note::{self, Line, Near}, place::{self, Area, Edge, Preset}, panel::{self, Shade}, remind, sticker::{Group, PAPERS}, style::{self, Style}, settings::{self as shown, AGAIN, Act, Letters, PART, SIZE_NAMES, Service, State, WEEKS}, theme::{Family, THEMES, Theme}, tone::{self, Choice, Seen}, typeface::{self, Chosen, Stored, TYPEFACES}};
use playvas_calendar_render::*;
use playvas_calendar_store::{Due, Entry, Key, Scope, Store, Todo};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::{LibraryLoader::GetModuleHandleW, Shutdown::*, SystemInformation::GetTickCount64, Threading::*};
use windows::Win32::UI::{Accessibility::*, Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};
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
/// A day that was looked for stays framed for a moment.
const MARK: usize = 6;
/// The desktop may have another picture.
const BEHIND: usize = 7;
/// The mouse rests on a day.
const PEEK: usize = 8;
/// Milliseconds until such a day is shown as a whole.
const RESTS: u32 = 400;
/// Reminders this many minutes late were missed, for example while the computer was off.
const LATE: i64 = 5;
/// Missed reminders older than this many days are left out.
const OLDEST: i64 = 7;
/// Settings with the size and the typeface of each of `PARTS`.
const SIZE_KEYS: [&str; 3] = ["text_month", "text_day", "text_body"];
const FACE_KEYS: [&str; 3] = ["font_month", "font_day", "font_body"];
/// `MK_LBUTTON`
const LEFT_HELD: usize = 1;
/// `MK_CONTROL`
const CONTROL_HELD: usize = 8;
/// Looks at the desktop taken every 60 ms after it came to the front.
const LOOKS: u32 = 15;
pub const SCOPES: [Scope; 3] = [Scope::This, Scope::Later, Scope::All];
pub const SCOPE_NAMES: [&str; 3] = ["이 일정", "이후 모두", "전체"];
const COLOR_NAMES: [&str; 7] = ["빨강", "주황", "초록", "청록", "파랑", "보라", "회색"];

#[derive(Clone, Copy)]
struct View {
    year: i32,
    month: u32,
    skip: Option<u32>,
    /// First visible day and number of weeks, after turning by weeks.
    start: Option<(Date, u32)>,
    today: Date,
    theme: usize,
    /// Text size in percent, and that of each of `PARTS` on top of it
    text: u32,
    sizes: [u32; 3],
    locked: bool,
    lunar: Moon,
    terms: bool,
    dim_past: bool,
    week_numbers: bool,
    ddays: bool,
    duties: bool,
    saturday_blue: bool,
    week_start: u32,
    /// 0 = as many as the month has
    weeks: u32,
    /// The colours follow the desktop
    follow: bool,
    /// Position in `tone::ACCENTS`
    accent: Option<usize>,
    /// In percent, 0 = as the theme needs it
    opacity: u32,
    remind: bool,
    /// Minutes until a reminder comes again
    again: u32,
    /// The wheel turns by weeks, and by months with Ctrl. Otherwise the other way round.
    by_weeks: bool,
    one_click: bool,
    peek: bool,
    tray_date: bool,
    /// A click on the notification area icon opens the small calendar.
    tray_opens: bool,
    /// Titles are hidden.
    veil: bool,
    /// Pictures of the screen show nothing of the calendar.
    shield: bool,
    /// A day that was looked for
    marked: Option<Date>,
    /// The sticker with what is to be done is there.
    todos: bool,
    /// What was not done is also shown today.
    overdue: bool,
}

#[derive(Clone)]
enum Grab {
    /// An entry, taken on this day, and where that was seen
    Move(Entry, Date, Date),
    /// The first (`false`) or last (`true`) day of an entry over several days
    End(Entry, bool),
    /// Several days for a new entry, beginning here
    New(Date),
    /// A to-do that gets a day
    Plan(Todo),
}
/// What is being dragged, with the mouse in window coordinates.
struct Carry { grab: Grab, at: (i32, i32) }
impl Grab {
    /// The days it would cover when it is dropped on `d`. `None` = nothing changes.
    fn days(&self, d: Date) -> Option<(Date, Date)> {
        let days = match self {
            // What is late is also seen today, and not moved by being put back there
            Grab::Move(_, from, seen) if from != seen && d == *seen => return None,
            Grab::Move(e, from, _) => { let n = d.days_since(*from); (e.date.add(n), e.last().add(n)) }
            Grab::End(e, false) => (d.min(e.last()), d.max(e.last())),
            Grab::End(e, true) => (d.min(e.date), d.max(e.date)),
            Grab::New(from) => (d.min(*from), d.max(*from)),
            Grab::Plan(_) => return Some((d, d)),
        };
        let same = match self { Grab::Move(e, ..) | Grab::End(e, _) => (e.date, e.last()), Grab::New(d) => (*d, *d), Grab::Plan(_) => (d, d) };
        (days != same && days.1.days_since(days.0) < note::LONGEST).then_some(days)
    }
}
/// What is known about the visible days of a month.
pub struct Loaded {
    pub content: Content,
    /// Entries of one day, those over several days, and those that days are counted to, in the order of `content`
    pub entries: HashMap<Date, Vec<Entry>>, pub spans: Vec<Entry>, pub ddays: Vec<Entry>,
    /// Nothing was ever written.
    none: bool,
}
impl Loaded {
    fn empty(year: i32, month: u32, today: Date) -> Loaded { Loaded { content: Content { year, month, today, info: HashMap::new(), items: HashMap::new(), spans: Vec::new(), ddays: Vec::new() }, entries: HashMap::new(), spans: Vec::new(), ddays: Vec::new(), none: false } }
    /// The entry at a place, and the day it was pointed at.
    pub fn entry(&self, h: Hit) -> Option<(Entry, Date)> {
        match h {
            // What is late belongs to its own day
            Hit::Item(d, n) | Hit::Check(d, n) => { let e = self.entries.get(&d)?.get(n)?.clone(); let d = if e.line.span.is_none() { e.date } else { e.last().min(d) }; Some((e, d)) }
            Hit::Span(d, n) | Hit::SpanCheck(d, n) => Some((self.spans.get(n)?.clone(), d)),
            Hit::End(n, last) => { let e = self.spans.get(n)?.clone(); let d = if last { e.last() } else { e.date }; Some((e, d)) }
            Hit::Dday(n) => { let e = self.ddays.get(n)?.clone(); let d = e.date; Some((e, d)) }
            _ => None,
        }
    }
    fn at(&self, key: &Key) -> Option<At> {
        if let Some(n) = self.spans.iter().position(|e| e.key() == *key) { return Some(At::Span(n)) }
        self.entries.iter().find_map(|(d, l)| Some(At::Day(*d, l.iter().position(|e| e.key() == *key && e.date == *d)?)))
    }
}
/// An entry in one of the small lists, on the day `d`.
pub fn listed(e: &Entry, d: Date) -> panel::Entry {
    let time = e.line.time.filter(|_| e.date == d).map(|(h, m)| format!("{h:02}:{m:02}"));
    let late = Some(d.days_since(e.last())).filter(|n| *n > 0).map(late);
    panel::Entry { when: late.or(until(e.last(), d)).or(time).unwrap_or_default(), title: e.line.title.clone(), color: e.color, style: e.more.style, done: e.line.done, note: String::new() }
}
/// When something on the sticker is to be done.
pub fn listed_when(e: &Entry, group: Group, today: Date) -> String {
    let time = e.line.time.map(|(h, m)| format!("{h:02}:{m:02}"));
    match group {
        Group::Late => late(today.days_since(e.last())),
        Group::Today => until(e.last(), today).or(time.filter(|_| e.date == today)).unwrap_or_default(),
        Group::Week | Group::Next => [Some(WEEKDAYS[e.date.weekday() as usize].to_string()), time].into_iter().flatten().collect::<Vec<_>>().join(" "),
    }
}

/// What the small calendars of the settings depend on.
pub type Dress = (u32, Option<Seen>, Option<Theme>, bool, Option<usize>, bool, (u32, bool, u32), f32);
fn short(d: Date) -> String { let (_, m, k) = d.ymd(); format!("{m}/{k}") }

pub struct App {
    pub hub: HWND,
    pub calendar: Cell<HWND>,
    pub store: RefCell<Store>,
    pub fonts: Fonts,
    pub canvas: Canvas,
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
    pub data: RefCell<Loaded>,
    /// How often `data` was replaced.
    loaded: Cell<u32>,
    duties: RefCell<Duties>,
    layout: RefCell<Option<Layout>>,
    drawn: Cell<(i32, i32)>,
    /// The desktop behind the calendar: what it is made of, and its colours.
    behind: RefCell<Option<Behind>>,
    seen: Cell<Option<Seen>>,
    /// The colours of Windows, while it shows high contrast.
    plain: Cell<Option<Theme>>,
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
    /// Not at the bottom: above the desktop while Windows shows it (Win+D), or in front.
    raised: Cell<bool>,
    /// The window that was used before the calendar was brought in front of it.
    front: Cell<Option<HWND>>,
    /// It was hidden before that.
    hidden: Cell<bool>,
    /// The window of another program that was used last.
    used: Cell<HWND>,
    /// When that was, in milliseconds since Windows started.
    brought: Cell<u64>,
    /// The mouse is in the window, and on this day.
    near: Cell<bool>,
    over: Cell<Option<Date>>,
    /// Something else was done since it came there, so that it has to rest again.
    interrupted: Cell<bool>,
    /// The choice of a month was open when a button was pressed.
    chose: Cell<bool>,
    /// Where it was last, `None` over the header or an edge.
    mouse: Cell<Option<(i32, i32)>>,
    /// Driven by a test with messages only, so the real mouse says nothing about the calendar.
    pub tested: bool,
    /// The keys that work in every program, and whether another one has them.
    keys: Cell<[(Option<hotkey::Key>, bool); 4]>,
    looks: Cell<u32>,
    /// Entries that were picked with Ctrl.
    picked: RefCell<Vec<Key>>,
    /// Ctrl is held down: what is dragged is copied.
    copies: Cell<bool>,
    startup: Startup,
    taskbar: u32,
    /// For each of `PARTS`
    faces: RefCell<[Chosen; 3]>,
    /// How often one of them was changed.
    worn: Cell<u32>,
    pub mine: Mine,
    pub sync: Sync,
    typefaces: PathBuf,
    /// Where the free ones are, once the settings were open.
    stored: RefCell<Vec<Stored>>,
    /// What is used as soon as it has come, and for which part (0 = all).
    awaited: Cell<Option<(usize, usize)>>,
    fetched: fetch::Results,
}

thread_local! { static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) }; }
pub fn app() -> Option<Rc<App>> { APP.with(|a| a.borrow().clone()) }

pub fn main() {
    // For the installer: the calendar of the user stores what is being written and leaves. Fails if it is still there
    if std::env::args().any(|a| a == "--quit") { std::process::exit(if quit() { 0 } else { 1 }) }
    if let Err(e) = run() { message(None, &format!("시작 실패\n{e}")) }
}

/// The folder of the user, and what the window that belongs to a folder is called.
fn usual() -> Option<PathBuf> { Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Playvas").join("Calendar")) }
fn called(folder: &std::path::Path) -> HSTRING { HSTRING::from(folder.to_string_lossy().to_lowercase().as_str()) }
fn quit() -> bool { unsafe { usual().is_none_or(|f| FindWindowW(HUB, &called(&f)).map_or(true, end)) } }

fn run() -> std::result::Result<(), Box<dyn std::error::Error>> { unsafe {
    let args: Vec<String> = std::env::args().collect();
    // Another folder can be given, so that tests never touch real entries.
    let other = args.iter().any(|a| a == "--data");
    let folder = match args.iter().position(|a| a == "--data").and_then(|i| args.get(i + 1)) {
        Some(f) => PathBuf::from(f),
        None => usual().ok_or("LOCALAPPDATA")?,
    };
    std::fs::create_dir_all(&folder)?;
    let title = called(&folder);
    let mutex = HSTRING::from(format!("PlayvasCalendar-{}", title.to_string().replace(['\\', '/'], "|")));
    let only = CreateMutexW(None, false, &mutex)?;
    // Another one that is just starting has no window yet
    for tries in 0.. {
        if let Ok(other) = FindWindowW(HUB, &title) {
            // A newer version takes the place of the one that runs
            if !(is_older(other) && end(other)) { PostMessageW(Some(other), SHOW, WPARAM(0), LPARAM(0))?; return Ok(()) }
        } else if matches!(WaitForSingleObject(only, 100), WAIT_OBJECT_0 | WAIT_ABANDONED) { break } else if tries == 100 { return Ok(()) }
    }

    init()?;
    let mut store = Store::open(&folder.join("calendar.db")).map_err(|e| format!("일정 파일을 열 수 없음\n{}\n{e}", folder.join("calendar.db").display()))?;
    let (today, _) = now();
    let backup = store.backup(today, false);
    let setting = |key: &str| store.setting(key).ok().flatten();
    let number = |key: &str| setting(key).and_then(|v| v.parse::<u32>().ok());
    let (year, month, _) = today.ymd();
    let view = View { year, month, skip: None, start: None, today, by_weeks: number("by_weeks") != Some(0), one_click: number("one_click") == Some(1), peek: number("peek") != Some(0), tray_date: number("tray_date") != Some(0), tray_opens: number("tray_opens") != Some(0), veil: number("veil") == Some(1), shield: number("shield") == Some(1), theme: number("theme").map(|n| n as usize).filter(|n| *n < THEMES.len()).unwrap_or(0), text: number("text").unwrap_or(100).clamp(80, 160), sizes: SIZE_KEYS.map(|k| number(k).filter(|n| (PART.0..=PART.1).contains(n)).unwrap_or(100)), locked: number("locked") == Some(1), lunar: moon(number("lunar").unwrap_or(1)), dim_past: number("dim_past") != Some(0), week_numbers: number("week_numbers") == Some(1), follow: number("follow") != Some(0), accent: number("accent").and_then(|n| (n as usize).checked_sub(1)).filter(|n| *n < tone::ACCENTS.len()), terms: number("terms") != Some(0),
        ddays: number("ddays") != Some(0), duties: number("duties") != Some(0), saturday_blue: number("saturday_blue") == Some(1), week_start: number("week_start").unwrap_or(0).min(1), weeks: number("weeks").filter(|n| WEEKS.contains(n)).unwrap_or(0),
        opacity: number("opacity").filter(|n| (30..=100).contains(n)).unwrap_or(0), remind: number("remind") != Some(0), again: number("again").filter(|n| AGAIN.contains(n)).unwrap_or(10), marked: None, todos: setting("todos").is_some_and(|v| v != "0"), overdue: number("overdue") == Some(1) };
    // Before there was a sticker, the calendar was that much wider to its left and right
    let wider = setting("todos").and_then(|v| { let (l, r) = v.split_once(',')?; Some((l.parse::<i32>().ok()?, r.parse::<i32>().ok()?)) });
    let keys = HOTKEYS.map(|(_, name, usual)| (setting(name).and_then(|k| hotkey::Key::read(&k)).unwrap_or(Some(usual)), false));
    let duties = duties(&store);
    let faces = FACE_KEYS.map(|k| Chosen::read(&setting(k).unwrap_or_default()));
    let color = number("color").filter(|c| *c < 7);
    let saved: Option<Vec<i32>> = setting("place").and_then(|v| v.split(',').map(|n| n.parse().ok()).collect());

    let instance = GetModuleHandleW(None)?.into();
    let class = |name, style, f: WNDPROC| RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, style, lpfnWndProc: f, hInstance: instance, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), lpszClassName: name, ..Default::default() });
    class(HUB, Default::default(), Some(hub_proc));
    class(CLASS, CS_DBLCLKS, Some(calendar_proc));
    editor::register(instance);
    search::register(instance);
    settings::register(instance);
    for register in [slip::register, corner::register, months::register, peek::register, looks::register, quick::register, sticker::register, maker::register] { register(instance) }
    let hub = CreateWindowExW(WS_EX_TOOLWINDOW, HUB, &title, WS_POPUP, 0, 0, 0, 0, None, None, Some(instance), None)?;
    number_window(hub);
    let reminded = setting("reminded").and_then(|v| v.parse().ok()).unwrap_or(minute().0);
    if let Some(c) = color { store.color = c as u8 }
    let app = Rc::new(App {
        toasts: Toasts::new(hub, if other { "Playvas.Calendar.Other" } else { "Playvas.Calendar" }, folder.join("icon.png")), reminded: Cell::new(reminded), front: Default::default(), hidden: Default::default(), used: Cell::new(GetForegroundWindow()), brought: Default::default(), near: Default::default(), over: Default::default(), interrupted: Default::default(), chose: Default::default(), mouse: Default::default(), tested: other, keys: Cell::new(keys), duties: RefCell::new(duties),
        hub, calendar: Default::default(), store: RefCell::new(store), fonts: Fonts::new()?, canvas: Canvas::new()?, tray: Tray::new(hub), view: Cell::new(view),
        wanted: Cell::new((Area { x: 0, y: 0, w: 0, h: 0 }, 96)), dragging: Default::default(), placing: Default::default(), edited: Default::default(), data: RefCell::new(Loaded::empty(year, month, today)),
        loaded: Default::default(), layout: Default::default(), drawn: Default::default(), behind: Default::default(), seen: Default::default(), plain: Default::default(), pressed: Default::default(), pressed_at: Default::default(), carry: Default::default(), turning: Default::default(), turns: Default::default(), quiet: Default::default(), wheel: Default::default(), raised: Default::default(), looks: Default::default(), picked: Default::default(), copies: Default::default(),
        taskbar: RegisterWindowMessageW(w!("TaskbarCreated")), startup: Startup::new(&folder, other)?, faces: RefCell::new(faces), worn: Default::default(), typefaces: folder.join("fonts"), mine: Mine::new(folder.join("photos")), sync: Sync::new(&folder), stored: Default::default(), awaited: Default::default(), fetched: Default::default(),
    });
    app.startup.keep();
    for part in 0..3 { app.load_face(part); }
    app.read_mine(true);
    APP.with(|a| *a.borrow_mut() = Some(app.clone()));

    let work = work_areas();
    let mut place = place::first(&work, GetDpiForSystem() as f32 / 96.0);
    if let Some([x, y, w, h, ..]) = saved.as_deref() { place = Area { x: *x, y: *y, w: *w, h: *h } }
    let dpi = saved.as_deref().and_then(|s| s.get(4).copied()).filter(|d| *d > 0).unwrap_or(GetDpiForSystem() as i32);
    if let Some(by) = wider { place = place::narrow(place, by, dpi as f32 / 96.0) }
    let style = WS_EX_LAYERED | WS_EX_TOOLWINDOW | if view.locked { WS_EX_TRANSPARENT } else { Default::default() };
    let shown = place::reachable(place, &work, 1.0);
    let calendar = CreateWindowExW(style, CLASS, w!("Playvas Calendar"), WS_POPUP, shown.x, shown.y, shown.w, shown.h, None, None, Some(instance), None)?;
    app.calendar.set(calendar);
    app.guard(calendar);
    app.wanted.set((place, dpi));
    app.put_back();
    app.look_behind();
    app.empty_trash();
    app.turn_theme(today);
    app.reload();
    let _ = ShowWindow(calendar, SW_SHOWNOACTIVATE);
    if wider.is_some() && app.save("todos", "1") { app.save("place", &format!("{},{},{},{},{dpi}", place.x, place.y, place.w, place.h)); }
    if view.todos { app.stick() }
    app.show_tray();
    app.take_keys();
    if backup.is_err() { app.tray.notify("Playvas Calendar", "백업 실패", true) }
    app.wait_for_tomorrow();
    app.begin_sync();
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

unsafe extern "system" fn windows_changed(_: HWINEVENTHOOK, event: u32, hwnd: HWND, _: i32, _: i32, _: u32, _: u32) {
    let Some(app) = app() else { return };
    if event == EVENT_SYSTEM_FOREGROUND && !is_own(hwnd) && !is_taskbar(hwnd) { app.used.set(hwnd) }
    app.follow_desktop();
    // The message comes before the desktop is in front, so it is looked at again for a moment
    if is_desktop(unsafe { GetForegroundWindow() }) {
        app.looks.set(LOOKS);
        unsafe { SetTimer(Some(app.hub), DESKTOP, 60, None); SetTimer(Some(app.hub), BEHIND, 700, None); }
    }
}

fn moon(n: u32) -> Moon { match n { 0 => Moon::Off, 2 => Moon::All, _ => Moon::Main } }

/// Stored duties.
fn duties(store: &Store) -> Duties {
    let read = |key| store.setting(key).ok().flatten().unwrap_or_default();
    Duties::from_code(&read("duty_order"), &read("duty_colors"))
}

/// The desktop itself: icons and wallpaper.
fn class_of(hwnd: HWND) -> String { let mut name = [0u16; 64]; let n = unsafe { GetClassNameW(hwnd, &mut name) } as usize; String::from_utf16_lossy(&name[..n]) }
fn is_desktop(hwnd: HWND) -> bool { matches!(class_of(hwnd).as_str(), "Progman" | "WorkerW") }
/// The taskbar and the windows with more of its icons.
fn is_taskbar(hwnd: HWND) -> bool { matches!(class_of(hwnd).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "NotifyIconOverflowWindow" | "TopLevelWindowForOverflowXamlIsland") }
fn is_own(hwnd: HWND) -> bool { let mut process = 0; unsafe { GetWindowThreadProcessId(hwnd, Some(&mut process)); process == GetCurrentProcessId() } }

impl App {
    pub fn scale(&self) -> f32 { unsafe { GetDpiForWindow(self.calendar.get()).max(96) as f32 / 96.0 } }
    pub fn place(&self) -> Area { let mut r = RECT::default(); unsafe { let _ = GetWindowRect(self.calendar.get(), &mut r); } area(&r) }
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
        // Not at once: Windows refuses to be asked while a message of another program is answered
        unsafe { SetTimer(Some(self.hub), BEHIND, 30, None); }
    }
    /// Looks at the desktop behind the calendar. Returns whether its colours are different now.
    fn look_behind(&self) -> bool {
        let before = (self.seen.get(), self.plain.replace(high_contrast()));
        match Behind::new(self.place()) {
            Ok(now) => if self.behind.borrow().as_ref() != Some(&now) {
                self.seen.set(now.look(&self.canvas));
                self.behind.replace(Some(now));
            },
            // The colours stay as they are
            Err(e) => eprintln!("desktop not read: {e}"),
        }
        before != (self.seen.get(), self.plain.get())
    }
    fn follow_behind(&self) { if self.look_behind() { self.redraw(None); settings::refresh(self); maker::refresh(self) } }
    /// The chosen theme without anything shining through.
    pub fn solid(&self) -> Theme { let t = self.seen_theme(true).unwrap_or_else(|| self.dressed(self.view.get().theme, 100)); Theme { sheet: (t.sheet.0, 1.0), ..t } }
    /// The one that the user made, unless Windows shows high contrast.
    fn seen_theme(&self, solid: bool) -> Option<Theme> { self.own_colors(solid).filter(|_| self.plain.get().is_none()).map(|t| self.with_faces(t)) }
    pub fn with_faces(&self, t: Theme) -> Theme { t.with(self.families()) }
    /// What the desktop looks like behind the calendar.
    pub fn desktop(&self) -> Option<Seen> { self.seen.get() }
    /// Pictures of the themes in the settings are not the same any more.
    pub fn dress_changed(&self) { self.worn.set(self.worn.get().wrapping_add(1)) }
    pub fn high_contrast(&self) -> Option<Theme> { self.plain.get() }
    pub fn theme_number(&self) -> usize { self.view.get().theme }
    /// Everything in the colours of another theme.
    pub fn recolor(&self) { self.redraw(None); corner::refresh(self); sticker::refresh(self); settings::refresh(self) }
    /// An opacity was chosen for a theme, not for all.
    pub fn set_theme(&self, n: usize) {
        if n != self.view.get().theme { self.save("opacity", "0"); self.save("theme", &n.to_string()); self.view.set(View { theme: n, opacity: 0, ..self.view.get() }) }
        self.recolor();
    }
    pub fn dressed(&self, theme: usize, opacity: u32) -> Theme {
        let v = self.view.get();
        self.plain.get().unwrap_or_else(|| tone::dress(Choice { theme, follow: v.follow, accent: v.accent, opacity }, self.seen.get().as_ref())).with(self.families())
    }
    fn families(&self) -> [Option<Family>; 3] {
        let faces = self.faces.borrow();
        std::array::from_fn(|i| match &faces[i] { Chosen::Theme => None, Chosen::Pretendard => Some(Family::Pretendard), _ => self.fonts.chose(i).then_some(Family::Chosen(i as u8)) })
    }
    /// Colours of the sticker with the typeface of the entries.
    pub fn on_paper(&self, c: &Shade) -> Theme { c.theme().with([None, None, self.families()[typeface::BODY]]) }
    /// Loads the typeface that was chosen for a part. `false` = it cannot be used now.
    fn load_face(&self, part: usize) -> bool {
        let chosen = self.faces.borrow()[part].clone();
        let r = match &chosen {
            Chosen::Theme | Chosen::Pretendard => self.fonts.choose(part, None),
            Chosen::Free(n) => self.fonts.choose(part, Some(Source::Files(&fetch::paths(&self.typefaces, *n)))),
            Chosen::Windows(n) => self.fonts.choose(part, Some(Source::Windows(n))),
        };
        self.worn.set(self.worn.get().wrapping_add(1));
        r.inspect_err(|e| eprintln!("typeface not loaded: {e}")).is_ok()
    }
    /// Uses a typeface for a part (0 = all), or fetches it first.
    pub fn choose_face(&self, part: usize, c: Chosen) {
        self.awaited.set(None);
        if let Chosen::Free(n) = c && !fetch::is_here(&self.typefaces, n) {
            self.awaited.set(Some((part, n)));
            let coming = self.stored.borrow().get(n) == Some(&Stored::Coming);
            let now = if coming || fetch::begin(self.typefaces.clone(), n, self.fetched.clone(), self.hub) { Stored::Coming } else { Stored::Failed };
            if let Some(s) = self.stored.borrow_mut().get_mut(n) { *s = now }
            return settings::refresh(self);
        }
        let mut done = true;
        for i in (0..3).filter(|i| part == 0 || part == i + 1) {
            self.faces.borrow_mut()[i] = c.clone();
            self.save(FACE_KEYS[i], &c.code());
            done &= self.load_face(i);
        }
        self.redraw(None);
        corner::refresh(self);
        sticker::refresh(self);
        settings::refresh(self);
        if !done { message(None, "글꼴을 열 수 없음") }
    }
    /// Files of typefaces have come, or have not.
    fn fetched(&self) {
        for (n, done) in self.fetched.take() {
            if let Some(s) = self.stored.borrow_mut().get_mut(n) { *s = if done { Stored::Here } else { Stored::Failed } }
            if done && let Some((part, _)) = self.awaited.get().filter(|a| a.1 == n) { self.choose_face(part, Chosen::Free(n)) }
        }
        settings::refresh(self);
    }
    /// Looks which of the free typefaces are here, when the list is opened.
    pub fn look_for_faces(&self) {
        let before = self.stored.take();
        self.stored.replace((0..TYPEFACES.len()).map(|n| if fetch::is_here(&self.typefaces, n) { Stored::Here } else { before.get(n).copied().filter(|s| *s == Stored::Coming).unwrap_or_default() }).collect());
    }
    /// The typeface of the entries for a text control: its name, its files, and how much larger its letters have to be.
    pub fn written_in(&self) -> Option<(String, Vec<PathBuf>, f32)> {
        if !self.fonts.chose(typeface::BODY) { return None }
        let (files, by) = (match &self.faces.borrow()[typeface::BODY] { Chosen::Free(n) => fetch::paths(&self.typefaces, *n), _ => Vec::new() }, self.fonts.by(typeface::BODY));
        Some((self.fonts.family(typeface::BODY)?, files, by))
    }
    pub fn theme(&self) -> Theme { let v = self.view.get(); self.seen_theme(false).unwrap_or_else(|| self.dressed(v.theme, v.opacity)) }
    /// Colours of the other windows.
    pub fn shade(&self) -> &'static Shade { panel::shade(self.theme().dark()) }
    pub fn dress(&self, scale: f32) -> Dress { let v = self.view.get(); (self.worn.get(), self.seen.get(), self.plain.get(), v.follow, v.accent, v.dim_past, (v.week_start, v.saturday_blue, self.loaded.get()), scale) }
    pub fn options(&self, theme: &Theme) -> Options {
        let v = self.view.get();
        let [month, day, body] = v.sizes.map(|n| n as f32 / 100.0);
        Options {
            sizes: Sizes { month, day, body }, lunar: v.lunar, dim_past: v.dim_past, week_numbers: v.week_numbers, look: theme.look, skip: v.skip, start: v.start, list_from: None, veil: v.veil, lit: v.todos, week_start: v.week_start, weeks: Some(v.weeks).filter(|n| *n > 0), saturday_blue: v.saturday_blue,
            // The cloud is only there when something is wrong. It takes the place of the search, so that nothing else moves or goes
            icons: match (v.locked, self.sync.warns()) {
                (true, false) => &[Icon::Sticker, Icon::Search, Icon::Lock, Icon::Settings, Icon::More], (false, false) => &[Icon::Sticker, Icon::Search, Icon::Unlock, Icon::Settings, Icon::More],
                (true, true) => &[Icon::Sticker, Icon::Sync, Icon::Lock, Icon::Settings, Icon::More], (false, true) => &[Icon::Sticker, Icon::Sync, Icon::Unlock, Icon::Settings, Icon::More],
            },
        }
    }
    pub fn save(&self, key: &str, value: &str) -> bool {
        let r = self.store.borrow().set_setting(key, value);
        if let Err(e) = &r { message(None, &format!("설정 저장 실패\n{e}")) }
        if key == "memo" || key.starts_with("duty_") { self.sync_soon() }
        r.is_ok()
    }
    /// Windows brings the desktop in front of all windows on Win+D. The calendar then moves just above it,
    /// and back to the bottom as soon as another window is used.
    fn follow_desktop(&self) { unsafe {
        let me = self.calendar.get();
        let front = GetForegroundWindow();
        // Own windows, menus and messages change nothing
        if is_own(front) { return }
        // News from before it was brought to the front
        if self.front.get().is_some() && GetTickCount64().saturating_sub(self.brought.get()) < 300 { return }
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
        } else if !self.raised.get() || self.front.get().is_some() || !is_desktop(front) {
            // Also when it was not raised: a window that was minimized went below the calendar and may be back
            self.raised.set(false);
            self.front.set(None);
            let _ = SetWindowPos(me, Some(HWND_BOTTOM), 0, 0, 0, 0, flags);
            if self.hidden.get() { self.set_visible(false) }
        }
        sticker::settle();
    } }

    /// In front of all windows until another one is used, or back.
    fn bring(&self) { unsafe {
        let me = self.calendar.get();
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        if let Some(before) = self.front.take() {
            self.raised.set(false);
            let _ = SetWindowPos(me, Some(HWND_BOTTOM), 0, 0, 0, 0, flags);
            if IsWindow(Some(before)).as_bool() { let _ = SetForegroundWindow(before); }
            sticker::settle();
            if self.hidden.get() { self.set_visible(false) }
            return;
        }
        let hidden = !self.visible();
        self.set_visible(true);
        self.hidden.set(hidden);
        self.front.set(Some(self.before()));
        self.brought.set(GetTickCount64());
        self.raised.set(true);
        let _ = SetWindowPos(me, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
        let _ = SetWindowPos(me, Some(HWND_NOTOPMOST), 0, 0, 0, 0, flags);
        sticker::settle();
        let _ = SetForegroundWindow(me);
    } }
    /// The window to go back to. A menu of the calendar and the taskbar are only in front in between.
    pub fn before(&self) -> HWND { let front = unsafe { GetForegroundWindow() }; if front == self.hub || is_taskbar(front) { self.used.get() } else { front } }
    pub fn leave_keys(&self) { for i in 0..HOTKEYS.len() { unsafe { let _ = UnregisterHotKey(Some(self.hub), i as i32 + 1); } } }
    /// Asks Windows for the keys that work in every program.
    pub fn take_keys(&self) {
        self.leave_keys();
        let mut keys = self.keys.get();
        for (i, (key, taken)) in keys.iter_mut().enumerate() {
            let held = |k: &hotkey::Key| [(k.control, MOD_CONTROL), (k.alt, MOD_ALT), (k.shift, MOD_SHIFT)].iter().filter(|h| h.0).fold(MOD_NOREPEAT, |all, h| all | h.1);
            *taken = key.is_some_and(|k| unsafe { RegisterHotKey(Some(self.hub), i as i32 + 1, held(&k), k.code as u32).is_err() });
        }
        self.keys.set(keys);
    }
    fn hotkey(&self, n: usize) {
        match n {
            hotkey::QUICK => self.quick(),
            hotkey::SHOW => self.set_visible(!self.visible()),
            hotkey::FRONT => self.bring(),
            hotkey::VEIL => self.set_veil(!self.view.get().veil),
            _ => {}
        }
    }
    fn show_tray(&self) { let v = self.view.get(); let _ = self.tray.show(&self.canvas, &self.fonts, v.today, v.tray_date); }

    fn wait_for_tomorrow(&self) { unsafe { SetTimer(Some(self.hub), MIDNIGHT, now().1 + 500, None); } }
    fn check_day(&self) {
        let (today, _) = now();
        let mut v = self.view.get();
        if today != v.today {
            // Someone looking at the current month goes on looking at it
            if (v.year, v.month) == (v.today.ymd().0, v.today.month()) { (v.year, v.month, _) = today.ymd(); (v.skip, v.start) = (None, None) }
            v.today = today;
            self.view.set(v);
            let backup = self.store.borrow().backup(today, false).is_err();
            self.empty_trash();
            self.turn_theme(today);
            self.reload();
            self.show_tray();
            settings::refresh(self);
            maker::refresh(self);
            if backup { self.tray.notify("Playvas Calendar", "백업 실패", true) }
        }
        self.wait_for_tomorrow();
        self.remind();
    }

    /// Shows the reminders that are due and waits for the next one.
    pub fn remind(&self) {
        // It is called again when they need not wait any longer
        if self.sync.holds() { unsafe { let _ = KillTimer(Some(self.hub), REMIND); } return }
        let now = minute().0;
        // The clock may have been set back
        let last = self.reminded.get().clamp(now - OLDEST * 1440, now);
        let due = self.store.borrow().due(last, now);
        if let Ok(due) = due {
            if self.reminded.replace(now) != now {
                let store = self.store.borrow();
                let _ = store.set_setting("reminded", &now.to_string()).and_then(|_| store.forget_snoozed(now));
            }
            let due = if self.view.get().remind { due } else { Vec::new() };
            // The last one of each entry
            let last_of = |i: usize, d: &Due| !due[i + 1..].iter().any(|o| o.entry.key() == d.entry.key());
            let (late, mut fresh): (Vec<Due>, Vec<Due>) = due.iter().enumerate().filter(|(i, d)| last_of(*i, d)).map(|(_, d)| d.clone()).partition(|d| d.at + LATE <= now);
            let when = |d: &Due| remind::when(&d.entry.line, d.entry.date, now);
            if late.len() > 1 {
                let mut lines: Vec<String> = late.iter().rev().take(if late.len() > 4 { 3 } else { 4 }).map(|d| format!("{} · {}", self.spoken(&d.entry), when(d))).collect();
                if late.len() > 4 { lines.push(format!("외 {}개", late.len() - 3)) }
                self.tell(&format!("놓친 알림 {}개", late.len()), &lines.join("\n"), None, false, false);
            } else { fresh.splice(0..0, late); }
            for d in fresh { self.tell(&self.spoken(&d.entry), &when(&d), Some(d.entry.key()), d.entry.line.done.is_some(), false) }
        }
        self.wait_for_reminder();
    }
    /// The title for a notification, which others may see as well.
    fn spoken(&self, e: &Entry) -> String { if !self.view.get().veil { e.line.title.clone() } else if e.line.done.is_some() { "할 일".into() } else { "일정".into() } }
    fn tell(&self, title: &str, text: &str, about: Option<Key>, todo: bool, quiet: bool) {
        let draw = |to: &std::path::Path| self.canvas.save(&self.canvas.day_icon(128, None, &self.fonts)?, to);
        // Notifications of programs can be switched off in Windows
        if self.toasts.show(title, text, about, todo, quiet, draw).is_err() { self.tray.notify(title, text, false) }
    }
    /// Looks up the next reminder of today. Those of tomorrow are looked up at midnight.
    pub fn wait_for_reminder(&self) {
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
                (Answer::Later | Answer::Hour | Answer::Tomorrow, Some(e)) => {
                    let after = match answer { Answer::Hour => 60, Answer::Tomorrow => 1440, _ => self.view.get().again as i64 };
                    let r = self.store.borrow().snooze(&e.key(), minute().0 + after);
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
        // Not inside the match: the store must be free while the message is open
        let read = self.read(v.year, v.month, v.start.map(|s| s.0));
        match read { Ok(d) => { self.data.replace(d); } Err(e) => { self.cancel(); message(None, &format!("일정을 읽을 수 없음\n{e}")); return } }
        self.loaded.set(self.loaded.get().wrapping_add(1));
        // Entries that are gone are not picked any more
        { let store = self.store.borrow(); self.picked.borrow_mut().retain(|k| store.find(k).is_ok_and(|e| e.is_some())) }
        peek::hide();
        self.redraw(None);
        corner::refresh(self);
        sticker::refresh(self);
        self.sync_soon();
    }
    /// What was removed long ago goes for good.
    /// A file with the entries of some days, and a name for it. `span` = position in `SPANS`.
    pub fn export(&self, span: usize, csv: bool) -> playvas_calendar_store::Result<Option<(String, String)>> {
        let (y, m, k) = self.view.get().today.ymd();
        let store = self.store.borrow();
        let Some((first, last)) = store.extent()?.or_else(|| Some((Date::new(y, 1, 1)?, Date::new(y, 12, 31)?))) else { return Ok(None) };
        // A table has a row for every day, so what repeats without an end is written for a year from now
        let all = (first, last.max(self.view.get().today.add(366)));
        let (from, to) = match span {
            1 => Date::new(y, 1, 1).zip(Date::new(y, 12, 31)).unwrap_or(all),
            2 => Date::new(y, m, 1).zip(Date::new(y, m, days_in_month(y, m))).unwrap_or(all),
            _ => all,
        };
        let (entries, loose) = store.give_out(from, to)?;
        if entries.is_empty() && loose.is_empty() { return Ok(None) }
        let text = if csv { table::write(&store.range(from, to)?.into_iter().map(|e| (e.date, e.line, e.more)).collect::<Vec<_>>(), &loose) } else { ics::write(&entries, &loose, &files::stamp()) };
        Ok(Some((format!("달력 {y:04}-{m:02}-{k:02}.{}", if csv { "csv" } else { "ics" }), text)))
    }
    fn empty_trash(&self) { let r = self.store.borrow_mut().clear_trash(false); if let Err(e) = r { eprintln!("trash not emptied: {e}") } }
    /// Reads a month. `first` = the first visible day, when it is not in the week of the 1st.
    pub fn read(&self, year: i32, month: u32, first: Option<Date>) -> playvas_calendar_store::Result<Loaded> {
        let v = self.view.get();
        let Some(begin) = Date::new(year, month, 1) else { return Ok(Loaded::empty(year, month, v.today)) };
        // The grid starts up to six days earlier, the list below it reaches two months ahead
        let (from, to) = (begin.add(-7).min(first.unwrap_or(begin)), begin.add(100));
        let store = self.store.borrow();
        let mut entries: HashMap<Date, Vec<Entry>> = HashMap::new();
        let (several, single): (Vec<Entry>, Vec<Entry>) = store.range(from, to)?.into_iter().partition(|e| e.line.span.is_some());
        for e in single { entries.entry(e.date).or_default().push(e) }
        if v.overdue && from <= v.today && v.today <= to {
            let late = store.late(v.today)?;
            if !late.is_empty() { entries.entry(v.today).or_default().splice(0..0, late); }
        }
        let decors = store.decors(from, to)?;
        let ddays = if v.ddays { store.ddays(v.today).unwrap_or_else(|e| { eprintln!("days left: {e}"); Vec::new() }) } else { Vec::new() };
        let duties = self.duties.borrow();
        let kind = |e: &Entry| e.line.done.map_or(Kind::Event, |done| Kind::Todo { done });
        let spans = several.iter().map(|e| { let mut s = Span::new(&e.line.title, e.date, e.last(), e.color); (s.time, s.kind, s.sign, s.style) = (e.line.time, kind(e), e.more.sign, e.more.style); s }).collect();
        let items = entries.iter().map(|(d, l)| (*d, l.iter().map(|e| { let late = d.days_since(e.last()).max(0); Item { title: e.line.title.clone(), time: e.line.time.filter(|_| late == 0), kind: kind(e), color: e.color, sign: e.more.sign, note: if late == 0 { e.more.note().into() } else { String::new() }, style: e.more.style, late } }).collect())).collect();
        let info = (0..=to.days_since(from)).map(|i| from.add(i)).map(|d| (d, DayInfo {
            holiday: holiday::name_of(d),
            term: lunar::term(d).filter(|_| v.terms).map(Into::into),
            lunar: lunar::of(d).map(|l| l.to_string()),
            duty: duties.shown(d).filter(|_| v.duties),
            wash: decors.get(&d).and_then(|k| k.0.wash), sticker: decors.get(&d).map_or(String::new(), |k| k.0.sticker.clone()),
        })).collect();
        let content = Content { year, month, today: v.today, info, items, spans, ddays: ddays.iter().map(|(e, n)| (e.line.title.clone(), *n)).collect() };
        Ok(Loaded { content, entries, spans: several, ddays: ddays.into_iter().map(|d| d.0).collect(), none: store.is_empty()? })
    }

    /// Draws the window, at a new place if one is given. Place and picture change in one step.
    pub fn redraw(&self, to: Option<Area>) {
        let a = to.unwrap_or_else(|| self.place());
        let v = self.view.get();
        self.drawn.set((a.w, a.h));
        let frame = Frame { w: a.w, h: a.h, scale: self.scale(), text: v.text as f32 / 100.0 };
        let theme = self.theme();
        let fonts = self.fonts.of(&theme);
        let edited = editor::preview();
        let (written, decor) = (edited.as_ref().and_then(|(_, key, d)| Some((key, d.as_ref()?))), editor::decor());
        let mut l = if written.is_none() && decor.is_none() { compose(frame, &self.data.borrow().content, &self.options(&theme), &fonts) } else {
            // What is being written or put on a day is shown before it is stored
            let data = self.data.borrow();
            let mut c = data.content.clone();
            if let Some((d, k)) = decor { let i = c.info.entry(d).or_default(); (i.wash, i.sticker) = (k.wash, k.sticker) }
            if let Some((key, d)) = written { form::preview(&mut c, key.as_ref().and_then(|k| data.at(k)), key.is_none(), d) }
            compose(frame, &c, &self.options(&theme), &fonts)
        };
        if !self.picked.borrow().is_empty() && !matches!(edited, Some((.., Some(_)))) {
            let (data, picked) = (self.data.borrow(), self.picked.borrow());
            l.pick(|h| matches!(h, Hit::Item(..) | Hit::Span(..)) && data.entry(h).is_some_and(|e| picked.contains(&e.0.key())), frame.scale);
        }
        if edited.is_none() && self.data.borrow().none { l.invite(v.today, frame.scale, &fonts) }
        if !self.near.get() { l.rest(&theme.look, frame.scale) } else if self.carry.borrow().is_none() {
            // Another day may have come under the mouse
            let day = self.mouse.get().and_then(|(x, y)| Some(l.day_at(x as f32 + 0.5, y as f32 + 0.5)?.date));
            if self.over.replace(day) != day { peek::hide(); self.wait_to_show() }
            if let Some(d) = self.over.get() { l.point_at(d, frame.scale) }
        }
        if let Some(d) = v.marked.or(edited.map(|e| e.0)) { l.mark(d, frame.scale) }
        if let Some(c) = &*self.carry.borrow() {
            let to = self.goal(&l, c);
            let days = to.map(|(a, b)| format!("{}~{}", short(a), short(b)));
            let label = match &c.grab {
                Grab::Move(e, ..) => Some((format!("{}{}", if self.copies.get() { "+ " } else { "" }, self.spoken(e)), e.more.style.solid(e.color))),
                Grab::Plan(t) => Some((if v.veil { "할 일".into() } else { t.title.clone() }, t.style.solid(t.color.unwrap_or(self.store.borrow().color)))),
                Grab::End(e, _) => Some((days.unwrap_or(self.spoken(e)), e.more.style.solid(e.color))),
                Grab::New(_) => days.map(|d| (d, Style::default().solid(self.store.borrow().color))),
            };
            if let Some((text, color)) = label { l.carry(frame, &fonts, &text, color, (c.at.0 as f32, c.at.1 as f32), to) }
        }
        let done = self.canvas.draw(&l, &self.fonts, &theme, frame).and_then(|p| self.present(&p, a));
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

    pub fn show_month(&self, year: i32, month: u32, skip: Option<u32>) {
        if !(1900..=2100).contains(&year) { return }
        // What cannot be seen is not picked
        self.picked.take();
        self.view.set(View { year, month, skip, start: None, marked: None, ..self.view.get() });
        self.reload();
    }
    /// Shows a day and frames it for a moment.
    pub fn go(&self, d: Date) {
        self.set_visible(true);
        self.show_day(d);
        self.frame(d);
    }
    pub fn frame(&self, d: Date) {
        self.view.set(View { marked: Some(d), ..self.view.get() });
        self.redraw(None);
        unsafe { SetTimer(Some(self.hub), MARK, 2500, None); }
    }
    fn turn(&self, months: i32, skip: Option<u32>) {
        let v = self.view.get();
        let n = v.year * 12 + v.month as i32 - 1 + months;
        self.show_month(n.div_euclid(12), n.rem_euclid(12) as u32 + 1, skip);
    }
    pub fn show_day(&self, d: Date) {
        let (y, m, _) = d.ymd();
        // The week of today is chosen by itself. Any other is asked for, as a small calendar does not show all weeks.
        let week = Date::new(y, m, 1).map(|first| (d.days_since(first.week_start(self.view.get().week_start)) / 7) as u32);
        self.show_month(y, m, week.filter(|_| d != self.view.get().today));
    }
    /// Moves the visible weeks. Their number stays, and the month is the one in their middle.
    fn turn_weeks(&self, weeks: i32) {
        let Some((first, rows, want)) = self.layout.borrow().as_ref().and_then(|l| Some((l.days.first()?.date, l.weeks as i32, l.want))) else { return };
        let first = first.add(weeks * 7);
        let (year, month, _) = first.add(rows * 7 / 2).ymd();
        if !(1900..=2100).contains(&year) { return }
        self.picked.take();
        self.view.set(View { year, month, skip: None, start: Some((first, want)), marked: None, ..self.view.get() });
        self.reload();
    }
    /// Changes one of the settings, stores it and shows it.
    fn set(&self, key: &str, value: u32, f: impl FnOnce(&mut View)) {
        let mut v = self.view.get();
        f(&mut v);
        self.view.set(v);
        self.reload();
        self.save(key, &value.to_string());
        settings::refresh(self);
    }
    /// Keeps a window out of pictures of the screen, if that was chosen.
    pub fn guard(&self, hwnd: HWND) { if self.view.get().shield && let Err(e) = shield(hwnd, true) { eprintln!("window not kept out of pictures: {e}") } }
    fn set_veil(&self, on: bool) {
        // What is being written is stored
        if on { editor::close_soon(); slip::close(); looks::close(); }
        self.set("veil", on as u32, |v| v.veil = on);
        quick::refresh(self);
        search::refresh(self);
        if !on { return }
        // Notifications wait for an answer with the title on them
        let now = minute().0;
        for (about, title) in self.toasts.take() {
            let Some(key) = about else { self.tell(&title, "", None, false, true); continue };
            let entry = self.store.borrow().find(&key).ok().flatten();
            if let Some(e) = entry { self.tell(&self.spoken(&e), &remind::when(&e.line, e.date, now), Some(key), e.line.done.is_some(), true) }
        }
    }

    pub fn tray_icon(&self) -> HICON { self.tray.icon() }
    /// The order of duties used today, as text.
    pub fn order(&self) -> String { let v = self.view.get(); self.duties.borrow().rota(v.today).map_or(String::new(), |r| r.order.join(" ")) }
    /// What the settings show. `order` = the one in their text control.
    pub fn state(&self, order: &[String], ask: Option<Act>) -> State {
        let v = self.view.get();
        let store = self.store.borrow();
        let theme = self.theme();
        let duties = self.duties.borrow().clone();
        let now = duties.rota(v.today);
        let new = now.map_or(&[][..], |r| &r.order) != order;
        let several = duties.rotas.len() > 1;
        let usable = (new || (duties.rotas.len() > 1 && !order.is_empty()), new && now.is_some());
        State {
            today: v.today, start: self.startup.is_on(), visible: self.visible(), locked: v.locked, week_start: v.week_start, text: v.text, letters: Letters { sizes: v.sizes, chosen: self.faces.borrow().clone(), stored: self.stored.borrow().clone(), ..Letters::default() }, weeks: v.weeks, dim_past: v.dim_past, lunar: v.lunar as u32, terms: v.terms, week_numbers: v.week_numbers, ddays: v.ddays, saturday_blue: v.saturday_blue,
            theme: v.theme, themes: self.themes(), follow: v.follow, accent: v.accent, opacity: v.opacity, dense: (theme.sheet.1 * 100.0).round() as u32, least: THEMES[v.theme].least_opacity(), dark: theme.dark(), desktop: self.seen.get().map_or(0x5b6b7c, |s| tone::oklch(s.light, s.chroma, s.hue)), color: store.color, duties, duties_on: v.duties, usable, remind: v.remind, again: v.again, todos: v.todos, overdue: v.overdue, by_weeks: v.by_weeks, one_click: v.one_click, peek: v.peek, tray_date: v.tray_date, tray_opens: v.tray_opens, keys: self.keys.get(), listens: None, shield: v.shield, several, backups: store.backups().into_iter().map(|c| shown::Backup { day: c.day, before: c.before, file: c.file.to_string_lossy().into() }).collect(), file: None, span: 0,
            sync: self.together(&store),
            trash: store.trash().unwrap_or_else(|e| { eprintln!("trash not read: {e}"); Vec::new() }).into_iter().map(|t| shown::Gone { id: t.id, title: if !v.veil { t.title } else if t.date.is_some() { "일정".into() } else { "할 일".into() }, date: t.date, repeats: t.repeats, left: t.left }).collect(), ask, version: env!("CARGO_PKG_VERSION").into(),
        }
    }
    /// A click in the settings.
    pub fn act(&self, a: Act) {
        match a {
            Act::Start(on) => if let Err(e) = self.startup.set(on) { message(None, &format!("자동 실행 변경 실패\n{e}")) },
            Act::Visible(on) => self.set_visible(on),
            Act::Locked(on) => self.set_locked(on),
            Act::WeekStart(n) => self.set("week_start", n, |v| (v.week_start, v.skip, v.start) = (n, None, None)),
            Act::Size(n) => self.resize(n),
            Act::Text(n) => self.set("text", n, |v| v.text = n),
            Act::MonthText(n) => self.set(SIZE_KEYS[0], n, |v| v.sizes[0] = n),
            Act::DayText(n) => self.set(SIZE_KEYS[1], n, |v| v.sizes[1] = n),
            Act::BodyText(n) => self.set(SIZE_KEYS[2], n, |v| v.sizes[2] = n),
            Act::Weeks(n) => self.set("weeks", n, |v| (v.weeks, v.skip, v.start) = (n, None, None)),
            Act::DimPast(on) => self.set("dim_past", on as u32, |v| v.dim_past = on),
            Act::Lunar(n) => self.set("lunar", n, |v| v.lunar = moon(n)),
            Act::WeekNumbers(on) => self.set("week_numbers", on as u32, |v| v.week_numbers = on),
            Act::Terms(on) => self.set("terms", on as u32, |v| v.terms = on),
            Act::Ddays(on) => self.set("ddays", on as u32, |v| v.ddays = on),
            Act::SaturdayBlue(on) => self.set("saturday_blue", on as u32, |v| v.saturday_blue = on),
            Act::Theme(n) => self.wear(n),
            Act::Own(id) => self.wear_own(&id),
            Act::Daily(on) => { self.set_daily(on, self.view.get().today); settings::refresh(self) }
            Act::Follow(on) => self.set("follow", on as u32, |v| v.follow = on),
            Act::Accent(n) => self.set("accent", n.map_or(0, |n| n as u32 + 1), |v| v.accent = n),
            Act::Opacity(n) => self.set("opacity", n, |v| v.opacity = n),
            Act::Color(c) => { self.store.borrow_mut().color = c; self.save("color", &c.to_string()); }
            Act::Duties(on) => self.set("duties", on as u32, |v| v.duties = on),
            Act::Align(n) => self.set_duties(|d, today| d.align(today, n)),
            Act::DutyColor(name, c) => self.set_duties(|d, _| d.paint(&name, c)),
            Act::Remind(on) => self.set("remind", on as u32, |v| v.remind = on),
            Act::Todos(on) => self.set_todos(on),
            Act::Overdue(on) => self.set("overdue", on as u32, |v| v.overdue = on),
            Act::Again(n) => self.set("again", n, |v| v.again = n),
            // Other windows are closed while the settings are used, and follow when they open
            Act::Shield(on) => match shield(self.calendar.get(), on) { Ok(_) => { settings::guard(on); sticker::guard(on); self.set("shield", on as u32, |v| v.shield = on) } Err(_) => message(None, "이 Windows에서 지원하지 않음") },
            Act::ByWeeks(on) => self.set("by_weeks", on as u32, |v| v.by_weeks = on),
            Act::OneClick(on) => self.set("one_click", on as u32, |v| v.one_click = on),
            Act::Peek(on) => self.set("peek", on as u32, |v| v.peek = on),
            Act::TrayDate(on) => { self.set("tray_date", on as u32, |v| v.tray_date = on); self.show_tray() }
            Act::TrayOpens(on) => self.set("tray_opens", on as u32, |v| v.tray_opens = on),
            Act::Key(n, key) => {
                let mut keys = self.keys.get();
                keys[n].0 = key;
                self.keys.set(keys);
                self.save(HOTKEYS[n].1, &hotkey::Key::stored(key));
                self.take_keys();
            }
            Act::Sync(Service::Google) if !self.sync.has_account() => self.sign_in(),
            Act::Sync(service) => self.sync_with(service),
            Act::SignIn => self.sign_in(),
            Act::SignStop => self.sign_stop(),
            Act::SignOut => self.sign_out(),
            Act::SyncNow => self.sync_now(true),
            Act::SyncAuto(on) => self.sync_auto(on),
            Act::SyncBattery(on) => self.sync_battery(on),
            Act::BackUp => {
                let r = self.store.borrow().backup(self.view.get().today, true).map_err(|e| e.to_string());
                match r { Ok(true) => {} Ok(false) => message(None, "일정 없음"), Err(e) => message(None, &format!("백업 실패\n{e}")) }
            }
            Act::Folder => {
                let folder = self.store.borrow().backup_folder();
                let _ = std::fs::create_dir_all(&folder);
                if !show(&folder.to_string_lossy()) { message(None, "폴더를 열 수 없음") }
            }
            Act::BringBack(id) => {
                let gone = self.store.borrow().trash().ok().and_then(|l| l.into_iter().find(|t| t.id == id));
                if let Some(t) = gone { self.change(|s| s.bring_back(&t)); }
            }
            Act::EmptyTrash => { self.change(|s| s.clear_trash(true)); }
            Act::Source => { show(env!("CARGO_PKG_REPOSITORY")); }
            Act::Themes(_) | Act::SyncFolder | Act::NewTheme | Act::PhotoTheme | Act::EditTheme | Act::TakeTheme | Act::DropTheme(_) | Act::Part(_) | Act::Kind(_) | Act::Face(_) | Act::Page(_) | Act::Close | Act::Order { .. } | Act::Ask(_) | Act::Restore(_) | Act::Listen(_) | Act::Import | Act::TakeIn | Act::Leave | Act::Span(_) | Act::Export { .. } => {}
        }
    }
    /// Shows a value of a slider without storing it. Returns whether it is another one.
    pub fn try_out(&self, a: &Act) -> bool {
        let before = self.view.get();
        let mut v = before;
        match a { Act::Opacity(n) => v.opacity = *n, Act::Text(n) => v.text = *n, Act::MonthText(n) => v.sizes[0] = *n, Act::DayText(n) => v.sizes[1] = *n, Act::BodyText(n) => v.sizes[2] = *n, _ => {} }
        let other = (v.opacity, v.text, v.sizes) != (before.opacity, before.text, before.sizes);
        if other { self.view.set(v); self.redraw(None) }
        other
    }
    /// Stores what was tried out.
    pub fn keep(&self) { let v = self.view.get(); self.save("opacity", &v.opacity.to_string()); self.save("text", &v.text.to_string()); for (key, n) in SIZE_KEYS.iter().zip(v.sizes) { self.save(key, &n.to_string()); } }
    pub fn is_dragging(&self) -> bool { self.dragging.get() || self.carry.borrow().is_some() }
    pub fn today(&self) -> Date { self.view.get().today }
    pub fn read_duties(&self) { *self.duties.borrow_mut() = duties(&self.store.borrow()); }
    fn set_duties(&self, f: impl FnOnce(&mut Duties, Date)) {
        let (order, colors) = {
            let mut d = self.duties.borrow_mut();
            f(&mut d, self.view.get().today);
            (d.code(), d.color_code())
        };
        self.save("duty_order", &order);
        self.save("duty_colors", &colors);
        self.reload();
    }
    pub fn use_order(&self, order: Vec<String>, all: bool) {
        self.set_duties(|d, today| d.set(order, today, (!all).then_some(today)));
        // Whoever writes one down wants to see it
        if !self.view.get().duties { self.act(Act::Duties(true)) }
    }
    /// Takes the entries and duties of a copy.
    pub fn restore(&self, file: &str) {
        if !editor::close() { return }
        let r = self.store.borrow_mut().restore(std::path::Path::new(file), minute().0, |key| !key.starts_with("duty_") && key != "memo").map_err(|e| e.to_string());
        self.read_duties();
        self.read_mine(true);
        self.reload();
        self.wait_for_reminder();
        if let Err(e) = r { let lost = self.store.borrow().lost();
            message(None, &format!("복원 실패{}\n{e}", if lost { " · 다시 시작 필요" } else { "" })) }
    }
    fn resize(&self, n: usize) {
        let p = [Preset::Small, Preset::Medium, Preset::Large, Preset::Full][n];
        self.move_to(place::preset(p, self.place(), &work_areas(), self.scale()));
        self.remember_place();
    }
    /// Lays the sticker on the desktop, or takes it away.
    pub fn set_todos(&self, on: bool) {
        if on == self.view.get().todos || !slip::close() || !editor::close() { return }
        self.view.set(View { todos: on, ..self.view.get() });
        self.save("todos", if on { "1" } else { "0" });
        if on { if !self.visible() { self.set_visible(true) } self.stick() } else { sticker::close() }
        self.redraw(None);
        settings::refresh(self);
    }
    fn stick(&self) { if let Err(e) = sticker::open(self) { message(None, &format!("할 일 스티커를 열 수 없음\n{e}")) } }
    /// Stores what was written on the sticker.
    pub fn write_down(&self, what: &slip::What, was: &str, text: &str) -> bool {
        // Another computer may have changed it while it was written
        match what {
            slip::What::New => self.change(|s| s.add_todo(text, None)).is_some(),
            slip::What::Title(id) => self.change(|s| if s.has_todo(id)? { s.rename_todo(id, text) } else { s.add_todo(text, None) }).is_some(),
            slip::What::Memo => { let now = self.store.borrow().setting("memo").ok().flatten().unwrap_or_default(); let done = self.save("memo", &note::merged(was, &now, text)); if done { self.reload() } done }
        }
    }
    /// A quick entry that names no day goes on the sticker, while that is there.
    pub fn sticks(&self, q: &note::Quick) -> bool {
        self.view.get().todos && q.date.is_none() && Line { title: String::new(), done: None, ..q.line.clone() } == Line::default()
    }
    pub fn stick_on(&self, title: &str, color: u8) -> bool {
        let color = Some(color).filter(|c| *c != self.store.borrow().color);
        self.change(|s| s.add_todo(title, color)).is_some()
    }
    fn search(&self) {
        let a = self.place();
        let below = match self.button(Hit::Icon(Icon::Search)).filter(|_| self.visible()) { Some(b) => b, None => Area { x: a.right() - 40, y: a.y, w: 34, h: 34 } };
        if let Err(e) = search::open(self, below, self.scale(), self.view.get().today) { message(None, &format!("검색을 열 수 없음\n{e}")) }
    }
    /// Where a button of the calendar is on the screen.
    fn button(&self, h: Hit) -> Option<Area> { let r = self.layout.borrow().as_ref()?.button(h)?; Some(self.on_screen(r)) }
    fn on_screen(&self, r: Rect) -> Area { let a = self.place(); Area { x: a.x + r.x as i32, y: a.y + r.y as i32, w: r.w as i32, h: r.h as i32 } }
    fn quick(&self) { if let Err(e) = quick::open(self) { message(None, &format!("입력 창을 열 수 없음\n{e}")) } }
    /// What words for days count from.
    pub fn count(&self) -> Near { let v = self.view.get(); Near { today: v.today } }
    pub fn veiled(&self) -> bool { self.view.get().veil }
    /// Adds an entry that was written next to the calendar, and frames its day if it is visible. Returns whether it was stored.
    pub fn add(&self, d: Date, line: Line, color: Option<u8>) -> bool {
        // A rule begins on the first day it gives
        let day = line.repeat.as_ref().and_then(|r| r.first(d)).unwrap_or(d);
        let stored = self.change(|s| s.add(d, line, color)).is_some();
        if stored && self.layout.borrow().as_ref().is_some_and(|l| l.days.iter().any(|p| p.date == day)) { self.frame(day) }
        stored
    }
    /// A click on the icon in the notification area.
    fn tray_click(&self) {
        if !self.view.get().tray_opens { return self.set_visible(!self.visible()) }
        // The click that closed it does not open it again
        if corner::just_closed() { return }
        let at = self.tray.place().unwrap_or_else(|| { let mut p = POINT::default(); unsafe { let _ = GetCursorPos(&mut p); } Area { x: p.x, y: p.y, w: 1, h: 1 } });
        if let Err(e) = corner::open(self, at) { message(None, &format!("달력을 열 수 없음\n{e}")) }
    }

    /// The mouse moved without a button. `None` = over the header or an edge.
    fn hover(&self, at: Option<(i32, i32)>) {
        if !self.tested { unsafe { let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: if at.is_some() { TME_LEAVE } else { TME_LEAVE | TME_NONCLIENT }, hwndTrack: self.calendar.get(), dwHoverTime: 0 }); } }
        self.mouse.set(at);
        let day = at.and_then(|(x, y)| Some(self.layout.borrow().as_ref()?.day_at(x as f32 + 0.5, y as f32 + 0.5)?.date));
        if self.near.replace(true) && self.over.get() == day { if self.interrupted.take() { self.wait_to_show() } return }
        self.point_at(day);
    }
    fn point_at(&self, day: Option<Date>) {
        self.over.set(day);
        peek::hide();
        self.wait_to_show();
        self.redraw(None);
    }
    /// The whole day is shown when the mouse has rested on it.
    fn wait_to_show(&self) {
        self.interrupted.set(false);
        unsafe { if self.over.get().is_some() && self.view.get().peek { SetTimer(Some(self.calendar.get()), PEEK, RESTS, None); } else { let _ = KillTimer(Some(self.calendar.get()), PEEK); } }
    }
    /// The mouse may have left the window. It also leaves the days for the header.
    fn check_mouse(&self) {
        if !self.near.get() { return }
        let mut p = POINT::default();
        let inside = !self.tested && unsafe { let _ = GetCursorPos(&mut p); WindowFromPoint(p) == self.calendar.get() };
        if !inside { self.near.set(false); self.mouse.set(None); self.point_at(None) }
    }
    /// Shows the day under the mouse as a whole, if some of it cannot be read.
    fn show_whole(&self) {
        unsafe { let _ = KillTimer(Some(self.calendar.get()), PEEK); }
        let Some(d) = self.over.get().filter(|_| self.carry.borrow().is_none() && !editor::is_open() && !slip::is_open() && !months::is_open()) else { return };
        let data = self.data.borrow();
        let Some((cell, dots)) = self.layout.borrow().as_ref().filter(|l| l.hides(d, &data.content)).and_then(|l| Some((l.days.iter().find(|p| p.date == d)?.rect, l.detail == Detail::Dots))) else { return };
        let mut entries: Vec<&Entry> = data.spans.iter().filter(|e| e.date <= d && d <= e.last()).chain(data.entries.get(&d).into_iter().flatten()).collect();
        entries.sort_by_key(|e| e.line.done == Some(true));
        let day = self.day(d, entries.into_iter().map(|e| listed(e, d)).collect());
        let cell = self.on_screen(cell);
        if let Err(e) = peek::show(self, day, cell, dots, self.scale()) { eprintln!("day not shown: {e}") }
    }
    /// What the small windows show of a day.
    pub fn day(&self, d: Date, entries: Vec<panel::Entry>) -> panel::Day {
        let v = self.view.get();
        let holiday = holiday::name_of(d).unwrap_or_default();
        let duty = self.duties.borrow().shown(d).filter(|_| v.duties).map(|d| d.name.clone());
        panel::Day {
            number: d.day().to_string(), weekday: if d == v.today { "오늘" } else { WEEKDAYS[d.weekday() as usize] }.into(), red: !holiday.is_empty() || d.weekday() == 0 || (d.weekday() == 6 && !v.saturday_blue), holiday,
            words: lunar::term(d).filter(|_| v.terms).map(String::from).into_iter().chain(duty).collect::<Vec<_>>().join(" "),
            lunar: lunar::of(d).map(|l| l.to_string()).filter(|_| v.lunar != Moon::Off).map_or(String::new(), |l| if l.starts_with('음') { l } else { format!("음 {l}") }), entries,
        }
    }
    pub fn week_start(&self) -> u32 { self.view.get().week_start }
    pub fn settings(&self) { if maker::raise() { return } if let Err(e) = settings::open(self, self.place(), self.scale()) { message(None, &format!("설정을 열 수 없음\n{e}")) } }
    /// Clicks pass through a locked calendar. It is unlocked from the notification area.
    fn set_locked(&self, locked: bool) { unsafe {
        self.view.set(View { locked, ..self.view.get() });
        // Nothing is heard of the mouse any more
        if locked { self.near.set(false); self.mouse.set(None); self.point_at(None) }
        self.save("locked", if locked { "1" } else { "0" });
        let h = self.calendar.get();
        let style = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let bit = WS_EX_TRANSPARENT.0 as isize;
        SetWindowLongPtrW(h, GWL_EXSTYLE, if locked { style | bit } else { style & !bit });
        self.redraw(None);
        settings::refresh(self);
    } }
    pub fn set_visible(&self, on: bool) { unsafe {
        self.hidden.set(false);
        if !on { self.cancel(); self.front.set(None); self.near.set(false); self.mouse.set(None); self.point_at(None) }
        let _ = ShowWindow(self.calendar.get(), if on { SW_SHOWNOACTIVATE } else { SW_HIDE });
        sticker::show(on);
        if on { self.follow_desktop() }
        settings::refresh(self);
    } }
    pub fn visible(&self) -> bool { unsafe { IsWindowVisible(self.calendar.get()).as_bool() } }

    /// Runs a change of the entries and shows the result.
    pub fn change<T>(&self, f: impl FnOnce(&mut Store) -> playvas_calendar_store::Result<T>) -> Option<T> {
        // What is written now for a time that has passed is not due
        self.remind();
        let r = f(&mut self.store.borrow_mut());
        match r {
            Ok(v) => { self.reload(); self.wait_for_reminder(); settings::changed(self); Some(v) }
            Err(e) => { self.redraw(None); message(None, &format!("저장 실패\n{e}")); None }
        }
    }
    /// A key with Ctrl.
    pub fn typed(&self, key: VIRTUAL_KEY) { match key { VK_Z => self.undo(false), VK_Y => self.undo(true), VK_F => self.search(), _ => {} } }
    /// Back behind the other windows, if it was brought in front of them.
    /// `Esc`: ends dragging, or puts the calendar back behind the other windows.
    pub fn step_back(&self) { if self.carry.borrow().is_some() { self.cancel() } else if self.unpick() {} else if self.front.get().is_some() { self.bring() } }
    /// The user moves a window, which stays where it is until then.
    pub fn moves(&self, on: bool) { self.dragging.set(on) }
    pub fn locked(&self) -> bool { self.view.get().locked }
    /// Size of the text, 1 = 100%.
    pub fn text(&self) -> f32 { self.view.get().text as f32 / 100.0 }
    /// Size of the entries, within the same limits as in the calendar.
    pub fn body(&self) -> f32 { (self.text() * self.view.get().sizes[typeface::BODY] as f32 / 100.0).clamp(0.5, 2.4) }
    fn undo(&self, redo: bool) {
        let day = self.change(|s| if redo { s.redo() } else { s.undo() }).flatten();
        if let Some(d) = day && !self.layout.borrow().as_ref().is_some_and(|l| l.days.iter().any(|p| p.date == d)) { self.show_day(d) }
    }
    fn entry(&self, h: Hit) -> Option<(Entry, Date)> { self.data.borrow().entry(h) }

    fn hit(&self, x: i32, y: i32) -> Option<Hit> { self.layout.borrow().as_ref()?.hit(x as f32 + 0.5, y as f32 + 0.5) }
    /// What is under the mouse, together with the entry it belongs to.
    fn target(&self, x: i32, y: i32) -> Option<(Hit, Option<Key>)> {
        let h = self.hit(x, y)?;
        Some((h, self.entry(h).map(|e| e.0.key())))
    }
    fn press(&self, x: i32, y: i32) {
        self.hide_whole();
        // Before the mouse is looked at: what is being written may be shown at another place than it is stored
        if !editor::close() { return }
        self.chose.set(months::just_open());
        // The click that closed the entry window may have moved the entries under the mouse
        let moved = unsafe { GetTickCount64() }.saturating_sub(self.edited.get()) < 400;
        *self.pressed.borrow_mut() = self.target(x, y).filter(|t| !(moved && matches!(t.0, Hit::Check(..) | Hit::SpanCheck(..))));
        self.pressed_at.set((x, y));
        // Entries and days can be dragged, also with the mouse outside the window
        if self.pressed.borrow().as_ref().is_some_and(|p| p.1.is_some() || matches!(p.0, Hit::Day(_) | Hit::Month)) { unsafe { SetCapture(self.calendar.get()); } }
    }
    pub fn hide_whole(&self) { self.interrupted.set(true); peek::hide(); unsafe { let _ = KillTimer(Some(self.calendar.get()), PEEK); } }
    /// The days a dragged entry would go to.
    fn goal(&self, l: &Layout, c: &Carry) -> Option<(Date, Date)> {
        c.grab.days(self.day_under(l, c.at)?)
    }
    /// The day that is seen there. The sticker may lie above it.
    fn day_under(&self, l: &Layout, (x, y): (i32, i32)) -> Option<Date> {
        let a = self.place();
        if sticker::covers(a.x + x, a.y + y) { return None }
        Some(l.day_at(x as f32 + 0.5, y as f32 + 0.5)?.date)
    }
    /// The mouse moved with the button held down.
    fn drag(&self, x: i32, y: i32, copies: bool) {
        let mut carry = self.carry.borrow_mut();
        if let Some(c) = &mut *carry {
            if c.at == (x, y) && self.copies.get() == copies { return }
            c.at = (x, y);
        } else {
            let Some((hit, key)) = self.pressed.borrow().clone() else { return };
            let dpi = (self.scale() * 96.0) as u32;
            let near = |from: i32, to: i32, side| (to - from).abs() < unsafe { GetSystemMetricsForDpi(side, dpi) };
            let from = self.pressed_at.get();
            if near(from.0, x, SM_CXDRAG) && near(from.1, y, SM_CYDRAG) { return }
            let seen = match hit { Hit::Item(d, _) | Hit::Check(d, _) => Some(d), _ => None };
            let grab = match (hit, self.entry(hit).filter(|e| Some(e.0.key()) == key)) {
                (Hit::Dday(_), _) => return,
                // The window can be moved by the name of the month as by the rest of the header
                (Hit::Month, _) => { drop(carry); return self.move_window() }
                (Hit::Day(d), _) => Grab::New(d),
                (Hit::End(_, last), Some((e, _))) => Grab::End(e, last),
                (_, Some((e, d))) => Grab::Move(e, d, seen.unwrap_or(d)),
                _ => return,
            };
            *carry = Some(Carry { grab, at: (x, y) });
        }
        drop(carry);
        self.copies.set(copies);
        // Coming back later is not a click any more
        if self.target(x, y) != *self.pressed.borrow() { self.pressed.take(); }
        let button = match self.hit(x, y) { Some(Hit::Icon(i @ (Icon::Prev | Icon::Next))) => Some(i), _ => None };
        if self.turning.replace(button) != button { unsafe {
            let _ = KillTimer(Some(self.calendar.get()), TURN);
            self.turns.set(12);
            if button.is_some() { SetTimer(Some(self.calendar.get()), TURN, 600, None); }
        } }
        let day = self.layout.borrow().as_ref().is_some_and(|l| self.day_under(l, (x, y)).is_some());
        let end = self.carry.borrow().as_ref().is_some_and(|c| matches!(c.grab, Grab::End(..)));
        unsafe { SetCursor(LoadCursorW(None, if !day && button.is_none() { IDC_NO } else if end { IDC_SIZEWE } else { IDC_ARROW }).ok()); }
        self.redraw(None);
    }
    /// Something was dragged off the sticker, with the mouse at a place of the screen. From here on the calendar follows it.
    pub fn take_over(&self, todo: Option<Todo>, entry: Option<Entry>, at: (i32, i32)) -> bool {
        let Some(grab) = todo.map(Grab::Plan).or(entry.map(|e| { let d = e.date; Grab::Move(e, d, d) })) else { return false };
        unsafe { SetCapture(self.calendar.get()); }
        let a = self.place();
        self.carry.replace(Some(Carry { grab, at: (at.0 - a.x, at.1 - a.y) }));
        self.redraw(None);
        true
    }
    fn move_window(&self) { unsafe {
        self.pressed.take();
        let _ = ReleaseCapture();
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        SendMessageW(self.calendar.get(), WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(LPARAM(((p.y as u16 as isize) << 16) | p.x as u16 as isize)));
    } }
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
    fn release(&self, x: i32, y: i32, copies: bool) {
        let pressed = self.pressed.take();
        if let Some(c) = &mut *self.carry.borrow_mut() { c.at = (x, y) }
        let dropped = self.drop_carry();
        unsafe { let _ = ReleaseCapture(); }
        match dropped {
            Some((Grab::Move(e, ..), Some((to, _)))) => { let days = to.days_since(e.date); self.change(|s| if copies { s.copy_by(&e, days) } else { s.move_by(&e, days) }); return }
            Some((Grab::Plan(t), Some((to, _)))) => { self.change(|s| s.plan(&t.id, to)); return }
            Some((Grab::End(e, _), Some((from, to)))) => { self.change(|s| s.set_span(&e, from, to)); return }
            Some((Grab::New(_), Some((from, to)))) => { self.redraw(None); self.edit(from, None, Some((from, to))); return }
            Some(_) => self.redraw(None),
            None => {}
        }
        if let Some(p) = pressed && self.target(x, y).as_ref() == Some(&p) {
            match p { (Hit::Item(..) | Hit::Check(..) | Hit::Span(..) | Hit::SpanCheck(..) | Hit::End(..), Some(key)) if copies => self.pick(key), p => { self.unpick(); self.click(p.0) } }
        } else { self.unpick(); }
        self.check_mouse();
    }
    /// Adds an entry to those that are changed together, or takes it out.
    fn pick(&self, key: Key) {
        { let mut all = self.picked.borrow_mut(); match all.iter().position(|k| *k == key) { Some(n) => { all.remove(n); } None => all.push(key) } }
        self.redraw(None)
    }
    fn unpick(&self) -> bool { let some = !self.picked.take().is_empty(); if some { self.redraw(None) } some }
    /// Looks that were used last, the newest first.
    pub fn recent(&self) -> Vec<Style> { self.store.borrow().setting("styles").ok().flatten().map_or(Vec::new(), |s| s.lines().map(Style::from_code).filter(|s| *s != Style::default()).collect()) }
    pub fn used(&self, s: Style) {
        let (was, now) = { let l = self.recent(); let n = style::used(&l, s); (l, n) };
        if now != was { self.save("styles", &now.iter().map(Style::code).collect::<Vec<_>>().join("\n")); }
    }
    /// Opens the window of Windows for pictures that are written, at the control that is used now.
    pub fn show_emoji(&self) {
        if self.tested { return }
        let key = |k: VIRTUAL_KEY, up: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, ..Default::default() } } };
        unsafe { SendInput(&[key(VK_LWIN, false), key(VK_OEM_PERIOD, false), key(VK_OEM_PERIOD, true), key(VK_LWIN, true)], size_of::<INPUT>() as i32); }
    }
    /// Asks for a colour that is not among those of the lists.
    pub fn pick_color(&self, owner: HWND, now: Option<u32>) -> Option<u32> {
        let mut own = [0xffffff; 16];
        let was = self.store.borrow().setting("own_colors").ok().flatten().unwrap_or_default();
        for (to, c) in own.iter_mut().zip(was.split(',').filter_map(|c| u32::from_str_radix(c, 16).ok())) { *to = c & 0xffffff }
        let color = choose_color(owner, now.unwrap_or(0xffffff), &mut own);
        let all = own.map(|c| format!("{c:06x}")).join(",");
        if all != was && (color.is_some() || !was.is_empty() || own != [0xffffff; 16]) { self.save("own_colors", &all); }
        color
    }
    fn click(&self, h: Hit) {
        match h {
            Hit::Icon(Icon::Prev) => self.turn(-1, None),
            Hit::Icon(Icon::Next) => self.turn(1, None),
            Hit::Icon(Icon::Lock | Icon::Unlock) => self.set_locked(!self.view.get().locked),
            Hit::Icon(Icon::Search) => self.search(),
            Hit::Icon(Icon::Sync) => { self.settings(); settings::show(self, shown::SYNC) }
            Hit::Icon(Icon::Sticker) => self.set_todos(!self.view.get().todos),
            Hit::Icon(Icon::Settings) => self.settings(),
            Hit::Icon(_) => self.menu(None),
            Hit::Add(d) => self.edit(d, None, None),
            // The click that closed it does not open it again
            Hit::Month if self.chose.get() => months::close(),
            Hit::Month => if let Some(b) = self.button(h) {
                let v = self.view.get();
                if let Err(e) = months::open(self, b, self.scale(), (v.year, v.month), v.today) { eprintln!("months not shown: {e}") }
            },
            Hit::Day(d) if self.view.get().one_click => self.edit(d, None, None),
            Hit::Dday(_) => if let Some((_, d)) = self.entry(h) { self.go(d) },
            Hit::Today => self.show_day(self.view.get().today),
            Hit::Check(..) | Hit::SpanCheck(..) => if let Some((e, _)) = self.entry(h) { self.change(|s| s.set_done(&e, e.line.done != Some(true))); },
            Hit::Day(_) | Hit::Item(..) | Hit::Span(..) | Hit::End(..) => {}
        }
    }
    /// Opens the window of a day, at an entry or for a new one. `days` = those it covers.
    fn edit(&self, d: Date, at: Option<&Key>, days: Option<(Date, Date)>) {
        self.edit_at(d, at, days, self.cell(d))
    }
    /// The same next to another place.
    pub fn edit_at(&self, d: Date, at: Option<&Key>, days: Option<(Date, Date)>, cell: Area) {
        self.hide_whole();
        self.unpick();
        if let Err(e) = editor::open(self, d, at, days, cell, false) { message(None, &format!("날짜 창을 열 수 없음\n{e}")) }
    }
    /// Where a day is on the screen, or the whole calendar when it is not visible.
    fn cell(&self, d: Date) -> Area {
        let r = self.layout.borrow().as_ref().and_then(|l| l.days.iter().find(|p| p.date == d).or(l.agenda.iter().find(|p| p.date == d)).map(|p| p.rect));
        r.map_or(self.place(), |r| self.on_screen(r))
    }

    /// Menu at the mouse. `at` = the day or entry that was clicked.
    fn menu(&self, at: Option<Hit>) {
        if !editor::close() { return }
        let entry = at.and_then(|h| self.entry(h));
        let day = match at { Some(Hit::Day(d) | Hit::Item(d, _) | Hit::Check(d, _)) => Some(d), _ => entry.as_ref().map(|e| e.1) };
        self.menu_of(entry, day, None, None)
    }
    /// `paper` = the colour of the sticker, for its own menu.
    pub fn menu_of(&self, entry: Option<(Entry, Date)>, day: Option<Date>, todo: Option<Todo>, paper: Option<usize>) {
        self.hide_whole();
        let several = self.picked.borrow().len() > 1 && entry.as_ref().is_some_and(|e| self.picked.borrow().contains(&e.0.key()));
        if !several { self.unpick(); }
        let v = self.view.get();
        let keys = self.keys.get().map(|k| k.0.filter(|_| !k.1).map_or(String::new(), |k| format!("\t{}", k.name().replace(" + ", "+"))));
        let (undo, redo) = { let s = self.store.borrow(); (s.can_undo(), s.can_redo()) };
        let Ok(m) = Menu::new() else { return };
        let strings = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        if several {
            m.add(0, &format!("{}개 선택", self.picked.borrow().len()), false, false);
            m.add(56, "모양", true, false);
            m.list("색", 40, &strings(&COLOR_NAMES), None);
            m.add(51, "삭제", true, false);
        } else if let Some((e, _)) = &entry {
            m.add(55, "편집", true, false);
            m.add(56, "모양", true, false);
            m.list("색", 40, &strings(&COLOR_NAMES), Some(e.color as usize).filter(|_| e.more.style.back.is_none()));
            m.add(54, "D-day", true, e.line.dday);
            if e.origin.is_some() { m.list("삭제", 51, &strings(&SCOPE_NAMES), None) } else { m.add(51, "삭제", true, false) }
        }
        if day.is_some() && !several { m.add(50, "추가", true, false); m.add(58, "칸 꾸미기", true, false) }
        if let Some(t) = &todo {
            m.add(69, "모양", true, false);
            m.list("색", 60, &strings(&COLOR_NAMES).into_iter().chain(["없음".into()]).collect::<Vec<_>>(), Some(t.color.map_or(7, |c| c as usize)).filter(|_| t.style.back.is_none()));
            m.add(68, "삭제", true, false);
        }
        if entry.is_some() || day.is_some() || todo.is_some() { m.line() }
        m.add(3, "실행 취소\tCtrl+Z", undo, false);
        m.add(4, "다시 실행\tCtrl+Y", redo, false);
        m.line();
        if let Some(c) = paper {
            m.list("스티커 색", 70, &strings(&PAPERS.each_ref().map(|p| p.0)), Some(c));
            m.add(8, "설정", true, false);
            m.add(15, "할 일 스티커", true, true);
        } else {
        m.add(9, &format!("빠른 입력{}", keys[hotkey::QUICK]), true, false);
        m.add(7, "검색\tCtrl+F", true, false);
        m.add(15, "할 일 스티커", true, v.todos);
        m.list("크기", 10, &strings(&SIZE_NAMES), None);
        m.add(8, "설정", true, false);
        if let Some(w) = self.sync.why() { m.add(17, w, true, false) }
        if self.sync.is_on() { m.add(16, "지금 동기화", !self.sync.is_busy(), false) }
        m.line();
        m.add(1, &format!("{}{}", if self.visible() { "달력 숨기기" } else { "달력 표시" }, keys[hotkey::SHOW]), true, false);
        m.add(5, &format!("앞으로 가져오기{}", keys[hotkey::FRONT]), true, self.front.get().is_some());
        m.add(14, &format!("가리기{}", keys[hotkey::VEIL]), true, v.veil);
        m.add(2, "잠금", true, v.locked);
        m.line();
        m.add(6, "종료", true, false);
        }
        let mut p = POINT::default();
        let id = unsafe {
            let _ = GetCursorPos(&mut p);
            // Without these two calls the menu does not close on a click elsewhere
            let _ = SetForegroundWindow(self.hub);
            let id = m.show(self.hub, p, false);
            let _ = PostMessageW(Some(self.hub), WM_NULL, WPARAM(0), LPARAM(0));
            id
        };
        match (id, todo) {
            (60..=67, Some(t)) => { self.change(|s| s.paint_todo(&t.id, u8::try_from(id - 60).ok().filter(|c| *c < 7))); }
            (69, Some(t)) => { let looks = day::Looks { style: t.style, color: t.color.unwrap_or(self.store.borrow().color), event: false, several: false, recent: &[] }; self.dress_up(About::Todo(t.id), looks, p) }
            (68, Some(t)) => { self.change(|s| s.remove_todo(&t.id)); }
            (70..=79, _) => sticker::paint(self, id - 70),
            (40..=46 | 51 | 56, _) if several => {
                let keys = self.picked.borrow().clone();
                let all: Vec<Entry> = { let s = self.store.borrow(); keys.iter().filter_map(|k| s.find(k).ok().flatten()).collect() };
                match (id, all.first()) {
                    (_, None) => {}
                    (51, _) => { if self.change(|s| s.remove_all(&all)).is_some() { self.unpick(); } }
                    (56, Some(e)) => { let looks = day::Looks { style: e.more.style, color: e.color, event: e.line.done.is_none(), several: all.iter().all(|e| e.line.span.is_some()), recent: &[] }; self.dress_up(About::Entries(keys), looks, p) }
                    _ => { self.change(|s| s.color_all(&all, (id - 40) as u8)); }
                }
            }
            (56, _) => if let Some((e, _)) = entry { let looks = day::Looks { style: e.more.style, color: e.color, event: e.line.done.is_none(), several: e.line.span.is_some(), recent: &[] }; self.dress_up(About::Entries(vec![e.key()]), looks, p) },
            _ => { let day = day.or(entry.as_ref().map(|e| e.1)); self.command(id, day, entry) }
        }
    }
    fn dress_up(&self, about: About, looks: day::Looks, at: POINT) { if let Err(e) = looks::open(self, about, looks, at, self.scale()) { message(None, &format!("모양을 열 수 없음\n{e}")) } }
    fn command(&self, id: usize, day: Option<Date>, at: Option<(Entry, Date)>) {
        let entry = at.as_ref().map(|e| e.0.clone());
        match id {
            1 => self.set_visible(!self.visible()),
            2 => self.set_locked(!self.view.get().locked),
            3 | 4 => self.undo(id == 4),
            5 => self.bring(),
            6 => if editor::close() && slip::close() && looks::close() && maker::leave(self) { self.sync_note(); search::close(); settings::close(); quick::close(false); corner::close(); months::close(); peek::hide(); sticker::close(); unsafe { let _ = DestroyWindow(self.calendar.get()); let _ = DestroyWindow(self.hub); } },
            7 => self.search(),
            8 => self.settings(),
            9 => self.quick(),
            15 => self.set_todos(!self.view.get().todos),
            16 => self.sync_now(true),
            17 => { self.settings(); settings::show(self, shown::SYNC) }
            14 => self.set_veil(!self.view.get().veil),
            10..=13 => self.resize(id - 10),
            40..=46 => if let Some(e) = entry { self.change(|s| s.set_color(&e, (id - 40) as u8)); },
            50 => if let Some(d) = day { self.edit(d, None, None) },
            51..=53 => if let Some(e) = entry { self.change(|s| s.remove(&e, SCOPES[id - 51])); },
            54 => if let Some(e) = entry { self.change(|s| s.set_dday(&e, !e.line.dday)); },
            // What is late is changed on its own day, next to where it was seen
            55 => if let (Some((e, own)), Some(d)) = (at, day) { self.edit_at(own, Some(&e.key()), None, self.cell(d)) },
            58 => if let Some(d) = day { self.unpick(); if let Err(e) = editor::open(self, d, None, None, self.cell(d), true) { message(None, &format!("날짜 창을 열 수 없음\n{e}")) } },
            _ => {}
        }
    }
}

pub fn point(l: LPARAM) -> (i32, i32) { (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32) }

unsafe extern "system" fn hub_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    if msg == WM_DESTROY { PostQuitMessage(0); return LRESULT(0) }
    let Some(app) = app() else { return DefWindowProcW(hwnd, msg, w, l) };
    match msg {
        TRAY => match l.0 as u32 {
            WM_LBUTTONDOWN => corner::pressed(),
            WM_LBUTTONUP => app.tray_click(),
            WM_RBUTTONUP => app.menu(None),
            _ => {}
        },
        SHOW => app.set_visible(true),
        WM_TIMER if w.0 == MIDNIGHT => app.check_day(),
        WM_TIMER if w.0 == REMIND => app.remind(),
        ANSWER => app.answer(),
        fetch::FETCHED => app.fetched(),
        sync::SYNCED => app.synced(),
        sync::SIGNED => app.signed(),
        WM_TIMER if w.0 == sync::HELD => app.sync_let_go(),
        WM_TIMER if w.0 == sync::LATER => { let _ = KillTimer(Some(hwnd), sync::LATER); app.synced() }
        WM_TIMER if w.0 == sync::TIMER => app.sync_now(false),
        WM_HOTKEY => app.hotkey((w.0 as usize).wrapping_sub(1)),
        WM_TIMER if w.0 == DESKTOP => {
            app.follow_desktop();
            app.looks.set(app.looks.get().saturating_sub(1));
            if app.looks.get() == 0 || app.raised.get() { let _ = KillTimer(Some(hwnd), DESKTOP); }
        }
        WM_TIMER if w.0 == MARK => { let _ = KillTimer(Some(hwnd), MARK); app.view.set(View { marked: None, ..app.view.get() }); app.redraw(None) }
        WM_TIMER if w.0 == MONITORS => if !app.dragging.get() { let _ = KillTimer(Some(hwnd), MONITORS); app.put_back(); sticker::put_back(); app.follow_behind() },
        WM_TIMER if w.0 == BEHIND => { let _ = KillTimer(Some(hwnd), BEHIND); if !app.dragging.get() { app.follow_behind() } }
        WM_TIMECHANGE | WM_POWERBROADCAST => {
            if msg == WM_POWERBROADCAST && w.0 as u32 == PBT_APMRESUMEAUTOMATIC { app.sync_first() }
            app.check_day();
            return LRESULT(1);
        }
        // Windows moves windows around for a moment after monitors changed
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE => { SetTimer(Some(hwnd), MONITORS, 1500, None); }
        WM_QUERYENDSESSION => {
            quick::close(true);
            // Looks are stored when they are chosen
            if editor::leave() && slip::close() { app.sync_note(); return LRESULT(1) }
            let _ = ShutdownBlockReasonCreate(app.calendar.get(), w!("저장 실패"));
            return LRESULT(0);
        }
        // The process ends right after this
        WM_ENDSESSION if w.0 != 0 => app.toasts.clear(),
        WM_ENDSESSION => { let _ = ShutdownBlockReasonDestroy(app.calendar.get()); }
        m if m == app.taskbar => app.show_tray(),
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
        WM_WINDOWPOSCHANGED => {
            // The sticker stays above it, also when a click has brought it to the front
            if !(*(l.0 as *const WINDOWPOS)).flags.contains(SWP_NOZORDER) { sticker::settle() }
            return other();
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
            let button = matches!(hit, Some(Hit::Icon(_) | Hit::Today | Hit::Month | Hit::Add(_) | Hit::Dday(_) | Hit::Check(..) | Hit::SpanCheck(..)));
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
        WM_LBUTTONUP => { let (x, y) = point(l); app.release(x, y, w.0 & CONTROL_HELD != 0) }
        WM_MOUSEMOVE => if w.0 & LEFT_HELD != 0 { let (x, y) = point(l); app.drag(x, y, w.0 & CONTROL_HELD != 0) } else { app.cancel(); app.hover(Some(point(l))) },
        WM_NCMOUSEMOVE => { app.hover(None); return other() }
        WM_MOUSELEAVE | WM_NCMOUSELEAVE => app.check_mouse(),
        WM_TIMER if w.0 == PEEK => app.show_whole(),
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
                _ if w.0 & CONTROL_HELD != 0 => app.press(x, y),
                Some(Hit::Day(d)) => app.edit(d, None, None),
                Some(h @ Hit::Item(seen, _)) => if let Some((e, d)) = app.entry(h) { app.edit_at(d, Some(&e.key()), None, app.cell(seen)) },
                Some(h @ (Hit::Span(..) | Hit::End(..))) => if let Some((e, d)) = app.entry(h) { app.edit(d, Some(&e.key()), None) },
                Some(Hit::Check(..) | Hit::SpanCheck(..)) => { app.pressed.take(); }
                // The second of two quick clicks on a button
                _ => app.press(x, y),
            }
        }
        // The right button that ended dragging opens no menu
        WM_RBUTTONUP => if !app.quiet.take() { let (x, y) = point(l); if editor::close() { app.menu(app.hit(x, y)) } },
        WM_NCRBUTTONDOWN => app.quiet.set(false),
        WM_NCRBUTTONUP => if !app.quiet.take() { app.menu(None) },
        WM_MOUSEWHEEL => {
            let turned = app.wheel.get() + (w.0 >> 16) as i16 as i32;
            app.wheel.set(turned % 120);
            let steps = -(turned / 120);
            if steps != 0 {
                app.hide_whole();
                // With Ctrl the other way round
                if app.view.get().by_weeks != (w.0 & 0x8 != 0) { app.turn_weeks(steps) } else { app.turn(steps, None) }
            }
        }
        WM_KEYDOWN | WM_KEYUP if w.0 == VK_CONTROL.0 as usize => { let on = msg == WM_KEYDOWN; let at = app.carry.borrow().as_ref().map(|c| c.at); if let Some((x, y)) = at { app.drag(x, y, on) } }
        WM_KEYDOWN if w.0 == VK_ESCAPE.0 as usize => app.step_back(),
        WM_KEYDOWN if GetKeyState(VK_CONTROL.0 as i32) < 0 => app.typed(VIRTUAL_KEY(w.0 as u16)),
        // Alt+F4 hides the calendar, it is closed from the menu
        WM_CLOSE => app.set_visible(false),
        _ => return other(),
    }
    LRESULT(0)
} }
