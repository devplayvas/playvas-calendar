//! The settings. Every change takes effect at once.
use crate::{app::{App, Dress, app}, files, sheet::{self, Field}, system::{message, shield, work_areas}};
use playvas_calendar_core::{duty, ics::Read, hotkey::Key, panel::{Panel, SETTINGS, TOP}, own::{Base, Cells, Own}, place::{self, Area}, settings::{self, Act, DUTY, LETTERS, LOOKS, Service, Taken}, theme::KINDS, typeface::Installed};
use playvas_calendar_render::Picture;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::{Controls::EM_SETSEL, HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};
use windows::core::*;

const CLASS: PCWSTR = w!("PlayvasCalendarSettings");

struct Settings {
    hwnd: HWND, field: Field, /// Searches in the typefaces.
    find: Field, scale: Cell<f32>,
    page: Cell<usize>, scrolled: Cell<f32>,
    /// What waits for a confirmation.
    ask: RefCell<Option<Act>>,
    panel: RefCell<Option<Panel<Act>>>,
    /// Small calendars in every theme, and what they were drawn for.
    pictures: RefCell<(Option<Dress>, Vec<Picture>)>,
    /// The slider that is being dragged.
    slide: Cell<Option<usize>>,
    /// The next keys that are pressed are for this one of `HOTKEYS`.
    listens: Cell<Option<usize>>,
    /// The file that was chosen, until it is taken.
    file: RefCell<Option<(Read, Taken)>>,
    /// Position in `SPANS`
    span: Cell<usize>,
    /// Which part a typeface is for, and which kinds are listed.
    part: Cell<usize>, kind: Cell<usize>, /// Position in `theme::KINDS`
    themes: Cell<usize>,
    /// The typefaces of the computer, once the list was opened.
    installed: RefCell<Option<Rc<Vec<Installed>>>>,
}
thread_local! { static OPEN: RefCell<Option<Rc<Settings>>> = const { RefCell::new(None) }; }
fn current() -> Option<Rc<Settings>> { OPEN.with(|o| o.borrow().clone()) }

pub fn register(instance: HINSTANCE) { sheet::register(instance, CLASS, Some(settings_proc)) }

/// Opens in the middle of the monitor with the calendar, or comes to the front.
pub fn open(app: &App, calendar: Area, scale: f32) -> Result<()> { unsafe {
    if let Some(s) = current() { let _ = SetForegroundWindow(s.hwnd); return Ok(()) }
    let work = place::home(calendar, &work_areas());
    let (w, h) = size(scale, work);
    let hwnd = sheet::window(CLASS, w!("Playvas Calendar"), WS_EX_APPWINDOW, (work.x + (work.w - w) / 2).max(work.x), (work.y + (work.h - h) / 2).max(work.y), w, h)?;
    let field = Field::new(hwnd, &app.order(), 14.0, scale, field_proc).inspect_err(|_| { let _ = DestroyWindow(hwnd); })?;
    let find = Field::new(hwnd, "", 14.0, scale, field_proc).inspect_err(|_| { let _ = DestroyWindow(hwnd); })?;
    let s = Rc::new(Settings { hwnd, field, find, scale: Cell::new(scale), page: Default::default(), scrolled: Default::default(), ask: Default::default(), panel: Default::default(), pictures: Default::default(), slide: Default::default(), themes: Default::default(), listens: Default::default(), file: Default::default(), span: Default::default(), part: Default::default(), kind: Default::default(), installed: Default::default() });
    OPEN.with(|o| *o.borrow_mut() = Some(s.clone()));
    s.arrange(app);
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = SetForegroundWindow(hwnd);
    Ok(())
} }
pub fn close() {
    let s = OPEN.with(|o| o.borrow_mut().take());
    if let Some(s) = s {
        // Closed while a slider is being dragged
        if s.slide.take().is_some() && let Some(app) = app() { app.keep() }
        if s.listens.take().is_some() && let Some(app) = app() { app.take_keys() }
        s.field.release(); s.find.release(); unsafe { let _ = DestroyWindow(s.hwnd); }
        if let Some(app) = app() { app.fonts.show_names(false) }
    }
}
/// Size in pixels. A low screen gets a lower window, which can be scrolled.
fn size(scale: f32, work: Area) -> (i32, i32) { ((SETTINGS.0 * scale).round() as i32, ((SETTINGS.1 * scale).round() as i32).min(work.h)) }
/// Opens with the themes, or with only those that the user made.
pub fn show_themes(app: &App, own: bool) {
    app.settings();
    if let Some(s) = current() { s.act(app, Act::Page(LOOKS)); s.act(app, Act::Themes(if own { KINDS.len() - 1 } else { 0 })) }
}
/// The order of the shifts was changed on another computer. What the user is writing stays.
pub fn reorder(app: &App, was: &str) { if let Some(s) = current() && s.field.text() == was { s.field.set(&app.order()) } }
/// Goes to a page.
pub fn show(app: &App, page: usize) { if let Some(s) = current() { s.act(app, Act::Page(page)) } }
/// Shows what was changed elsewhere, for example in the menu.
pub fn refresh(app: &App) { if let Some(s) = current() { s.arrange(app) } }
/// The entries were changed: a question about the trash was about another list.
pub fn changed(app: &App) { if let Some(s) = current() { s.ask.borrow_mut().take_if(|a| *a == Act::EmptyTrash); s.arrange(app) } }
/// Leaves this window out of pictures of the screen as well, or not.
pub fn guard(on: bool) { if let Some(s) = current() && let Err(e) = shield(s.hwnd, on) { eprintln!("window not kept out of pictures: {e}") } }

impl Settings {
    fn arrange(&self, app: &App) {
        let mut state = app.state(&duty::read(&self.field.text()), self.ask.borrow().clone());
        state.listens = self.listens.get();
        if self.page.get() == LETTERS {
            let l = &mut state.letters;
            (l.part, l.kind, l.search) = (self.part.get(), self.kind.get(), self.find.text());
            l.installed = self.installed.borrow_mut().get_or_insert_with(|| app.fonts.installed().into()).clone();
        }
        state.themes.kind = self.themes.get();
        state.span = self.span.get();
        state.file = self.file.borrow().as_ref().map(|f| f.1.clone());
        if app.veiled() && let Some(f) = &mut state.file { for l in f.left.iter_mut().chain(&mut f.altered) { l.title = "일정".into() } }
        let mut r = RECT::default();
        let _ = unsafe { GetClientRect(self.hwnd, &mut r) };
        let p = settings::compose_in(r.bottom as f32, self.scale.get(), &app.fonts, &state, self.page.get(), self.scrolled.get());
        let dress = app.dress(self.scale.get());
        if self.page.get() == LOOKS && self.pictures.borrow().0.as_ref() != Some(&dress) { let drawn = app.pictures(self.scale.get()); self.pictures.replace((Some(dress), drawn)); }
        self.scrolled.set(self.scrolled.get().clamp(0.0, p.most));
        let page = self.page.get();
        self.field.place(p.field.filter(|_| page == DUTY));
        self.find.place(p.field.filter(|_| page == LETTERS));
        self.panel.replace(Some(p));
        unsafe {
            SendMessageW(self.hwnd, WM_SETICON, Some(WPARAM(ICON_SMALL as usize)), Some(LPARAM(app.tray_icon().0 as isize)));
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }
    fn act(&self, app: &App, a: Act) {
        let asked = self.ask.take();
        let listened = self.listens.take().is_some();
        self.field.finish_syllable();
        self.find.finish_syllable();
        match a {
            Act::Close => { if listened { app.take_keys() } return close() }
            Act::Page(n) => {
                self.page.set(n);
                self.file.take();
                self.scrolled.set(0.0);
                if n == LETTERS { app.look_for_faces() }
                app.fonts.show_names(n == LETTERS);
                unsafe { let _ = SetFocus(Some(if n == LETTERS { self.find.hwnd } else { self.hwnd })); }
            }
            Act::Ask(what) => *self.ask.borrow_mut() = what.map(|a| *a),
            Act::Restore(file) => if asked == Some(Act::Restore(file.clone())) { app.restore(&file); self.field.set(&app.order()) },
            Act::Order { all } => { app.use_order(duty::read(&self.field.text()), all); self.field.set(&app.order()) }
            Act::Import => {
                let read = match files::ask_open(self.hwnd, files::Kind::Calendar) {
                    // What was asked before is gone also then
                    Ok(None) => return if current().is_some() { self.arrange(app) },
                    Ok(Some(path)) => files::read(&path).and_then(|r| {
                        let n = app.store.borrow().count_new(&r.entries, &r.loose).map_err(|e| format!("일정을 읽을 수 없음\n{e}"))?;
                        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                        let t = Taken { name, new: n.new, known: n.known, days: r.range(), left: r.left.clone(), altered: r.altered.clone(), done: false };
                        Ok((r, t))
                    }),
                    Err(e) => Err(format!("파일을 고를 수 없음\n{e}")),
                };
                self.file.take();
                match read { Ok(f) => { self.file.replace(Some(f)); } Err(e) => message(Some(self.hwnd), &e) }
                self.scrolled.set(0.0);
            }
            // Without a folder it is asked for
            Act::SyncFolder => self.join(app),
            Act::Sync(Service::Folder) if !app.sync.has_folder() => self.join(app),
            Act::TakeIn => {
                let file = self.file.take();
                if let Some((r, t)) = file {
                    let done = app.change(|s| s.take_in(&r.entries, &r.loose)).is_some();
                    self.file.replace(Some(if done { (Read::default(), Taken { done, ..t }) } else { (r, t) }));
                }
            }
            Act::Leave => { self.file.take(); }
            Act::Span(n) => self.span.set(n),
            Act::Part(n) => self.part.set(n),
            Act::Kind(n) => { self.kind.set(n); self.scrolled.set(0.0) }
            Act::Face(c) => app.choose_face(self.part.get(), c),
            Act::Themes(n) => { self.themes.set(n); self.scrolled.set(0.0) }
            // This window is closed by them
            Act::NewTheme => return app.make_theme(Own::default(), None, None),
            Act::EditTheme => if let Some((id, name, own)) = app.worn_own() { return app.make_theme(own, Some((id, name)), None) },
            Act::PhotoTheme => match self.pick(files::Kind::Picture) {
                Some(path) => match app.new_photo(&path) {
                    Ok(photo) => { let file = photo.0.clone(); return app.make_theme(Own { base: Base::Photo, photo: Some(photo), cells: Cells::Cards, ..Own::default() }, None, Some(file)) }
                    Err(e) => message(Some(self.hwnd), &e),
                },
                None => {}
            },
            Act::TakeTheme => if let Some(path) = self.pick(files::Kind::Theme) {
                match app.take_own(&path) { Ok(()) => { self.themes.set(KINDS.len() - 1); self.scrolled.set(0.0) } Err(e) => message(Some(self.hwnd), &e) }
            },
            Act::DropTheme(id) => if asked == Some(Act::DropTheme(id.clone())) { app.drop_own(&id) },
            Act::Export { csv } => {
                let done = match app.export(self.span.get(), csv) {
                    Ok(None) => Err("일정 없음".into()),
                    Ok(Some((name, text))) => files::ask_save(self.hwnd, &name, if csv { files::Kind::Csv } else { files::Kind::Ics }).map_err(|e| e.to_string()).and_then(|p| p.map_or(Ok(()), |p| files::write(&p, &text).map_err(|e| e.to_string()))).map_err(|e| format!("내보내기 실패\n{e}")),
                    Err(e) => Err(format!("일정을 읽을 수 없음\n{e}")),
                };
                if let Err(e) = done { message(Some(self.hwnd), &e) }
            }
            Act::EmptyTrash => if asked == Some(Act::EmptyTrash) { app.act(a) },
            // Keys that are in use already would not arrive here
            Act::Listen(Some(n)) => { app.leave_keys(); self.listens.set(Some(n)); unsafe { let _ = SetFocus(Some(self.hwnd)); } }
            Act::Listen(None) => {}
            a => app.act(a),
        }
        if listened && self.listens.get().is_none() { app.take_keys() }
        // It may have been closed by a message in between
        if current().is_some() { self.arrange(app) }
    }
    /// Asks for the folder that other computers have too.
    fn join(&self, app: &App) {
        // Not while the browser may still answer
        app.sign_stop();
        match files::ask_folder(self.hwnd) {
            Ok(Some(path)) => app.sync_folder(path),
            Ok(None) => {}
            Err(e) => message(Some(self.hwnd), &format!("폴더를 고를 수 없음\n{e}")),
        }
    }
    fn pick(&self, kind: files::Kind) -> Option<std::path::PathBuf> {
        match files::ask_open(self.hwnd, kind) { Ok(p) => p.filter(|_| current().is_some()), Err(e) => { message(Some(self.hwnd), &format!("파일을 고를 수 없음\n{e}")); None } }
    }
    /// What the slider means that is being dragged, with the mouse at `x`.
    fn slid(&self, x: f32) -> Option<Act> { Some(self.panel.borrow().as_ref()?.slides().get(self.slide.get()?)?.at(x)) }
    fn scroll(&self, app: &App, by: f32) { self.scrolled.set(self.scrolled.get() + by * self.scale.get()); self.arrange(app) }
    fn hit(&self, (x, y): (f32, f32)) -> Option<Act> { self.panel.borrow().as_ref()?.hit(x, y) }
}

unsafe extern "system" fn settings_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let other = || DefWindowProcW(hwnd, msg, w, l);
    let (Some(s), Some(app)) = (current().filter(|s| s.hwnd == hwnd), app()) else { return other() };
    match msg {
        WM_PAINT => { let p = s.panel.borrow(); if let Some(p) = &*p { sheet::paint(&app, hwnd, &p.shapes, &s.pictures.borrow().1, &app.shade().theme(), s.scale.get()) } else { return other() } }
        WM_ERASEBKGND => return LRESULT(1),
        WM_CTLCOLOREDIT => return sheet::field_colors(w, app.shade()),
        WM_COMMAND if (w.0 >> 16) as u32 == EN_CHANGE => { s.ask.take(); if HWND(l.0 as *mut _) == s.find.hwnd { s.scrolled.set(0.0) } s.arrange(&app) }
        // The window is moved by its header
        WM_NCHITTEST => { let (x, y) = sheet::mouse(hwnd); return LRESULT(if y < TOP * s.scale.get() && s.hit((x, y)).is_none() { HTCAPTION } else { HTCLIENT } as isize) }
        WM_LBUTTONDOWN => {
            let at = ((l.0 as i16) as f32 + 0.5, ((l.0 >> 16) as i16) as f32 + 0.5);
            s.slide.set(s.panel.borrow().as_ref().and_then(|p| p.slide(at.0, at.1)));
            if s.slide.get().is_some() { SetCapture(hwnd); if let Some(a) = s.slid(at.0) { app.try_out(&a); s.arrange(&app) } }
            else if let Some(a) = s.hit(at) { s.act(&app, a) }
        }
        WM_MOUSEMOVE => if let Some(a) = s.slid((l.0 as i16) as f32 + 0.5) && app.try_out(&a) { s.arrange(&app) },
        // Stored when it is let go
        WM_LBUTTONUP => if let Some(a) = s.slid((l.0 as i16) as f32 + 0.5) { s.slide.set(None); let _ = ReleaseCapture(); s.act(&app, a) },
        WM_CAPTURECHANGED => if s.slide.take().is_some() { app.keep() },
        WM_SETCURSOR if HWND(w.0 as *mut _) == hwnd && (l.0 & 0xffff) as u32 == HTCLIENT => { let at = sheet::mouse(hwnd);
            let on = s.hit(at).is_some() || s.panel.borrow().as_ref().is_some_and(|p| p.slide(at.0, at.1).is_some());
            SetCursor(LoadCursorW(None, if on { IDC_HAND } else { IDC_ARROW }).ok()); return LRESULT(1) }
        WM_MOUSEWHEEL => s.scroll(&app, -((w.0 >> 16) as i16 as f32) / 120.0 * 60.0),
        WM_KEYDOWN | WM_SYSKEYDOWN if s.listens.get().is_some() => {
            let held = |k: VIRTUAL_KEY| GetKeyState(k.0 as i32) < 0;
            let key = Key { control: held(VK_CONTROL), alt: held(VK_MENU), shift: held(VK_SHIFT), code: w.0 as u16 };
            if w.0 as u16 == VK_ESCAPE.0 { s.act(&app, Act::Listen(None)) } else if key.usable() && let Some(n) = s.listens.get() { s.act(&app, Act::Key(n, Some(key))) }
        }
        // Would only beep
        WM_SYSCHAR => {}
        WM_ACTIVATE if w.0 & 0xffff == 0 && s.listens.get().is_some() => s.act(&app, Act::Listen(None)),
        WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) { VK_ESCAPE => close(), VK_NEXT => s.scroll(&app, 300.0), VK_PRIOR => s.scroll(&app, -300.0), _ => {} },
        WM_DPICHANGED => {
            let r = &*(l.0 as *const RECT);
            s.scale.set(GetDpiForWindow(hwnd).max(96) as f32 / 96.0);
            s.field.scale(s.scale.get());
            s.find.scale(s.scale.get());
            let work = place::home(Area { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top }, &work_areas());
            let (w, h) = size(s.scale.get(), work);
            let _ = SetWindowPos(hwnd, None, r.left, r.top.min(work.y + work.h - h).max(work.y), w, h, SWP_NOZORDER | SWP_NOACTIVATE);
            s.arrange(&app);
        }
        WM_CLOSE => close(),
        _ => return other(),
    }
    LRESULT(0)
} }
unsafe extern "system" fn field_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let (Some(s), Some(app)) = (current().filter(|s| s.field.hwnd == hwnd || s.find.hwnd == hwnd), app()) else { return DefWindowProcW(hwnd, msg, w, l) };
    match msg {
        WM_KEYDOWN => match VIRTUAL_KEY(w.0 as u16) {
            VK_ESCAPE => { let _ = PostMessageW(Some(s.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)); return LRESULT(0) }
            // As a click on the first typeface that was found
            VK_RETURN if hwnd == s.find.hwnd => {
                s.find.finish_syllable();
                let first = s.panel.borrow().as_ref().and_then(|p| p.hits().iter().find(|h| matches!(h.1, Act::Face(_))).map(|h| h.1.clone()));
                if !s.find.text().trim().is_empty() && let Some(a) = first { s.act(&app, a) }
                return LRESULT(0);
            }
            VK_NEXT | VK_PRIOR => return SendMessageW(s.hwnd, msg, Some(w), Some(l)),
            // As the button for all days, if it can be used without a question
            VK_RETURN => {
                s.ask.take();
                s.field.finish_syllable();
                s.arrange(&app);
                let on = s.panel.borrow().as_ref().is_some_and(|p| p.hits().iter().any(|h| h.1 == Act::Order { all: true }));
                if on { s.act(&app, Act::Order { all: true }) }
                return LRESULT(0);
            }
            VK_A if GetKeyState(VK_CONTROL.0 as i32) < 0 => { SendMessageW(hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1))); return LRESULT(0) }
            _ => {}
        },
        WM_CHAR if matches!(w.0, 1 | 13 | 27) => return LRESULT(0),
        WM_MOUSEWHEEL => return SendMessageW(s.hwnd, msg, Some(w), Some(l)),
        _ => {}
    }
    CallWindowProcW(if hwnd == s.find.hwnd { s.find.before } else { s.field.before }, hwnd, msg, w, l)
} }
