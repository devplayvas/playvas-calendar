//! Brings this calendar together with those of other computers: when it is done, and what is shown of it.
//! The place is a folder that the user chose, or Google Drive.
//! Files are read and written on another thread. The entries themselves are only touched here.
use crate::{app::App, files, google::{self, Signing}, maker, settings, system::{message, minute, show}, web::Net};
use playvas_calendar_core::{ics, settings::{Service, Together}};
use playvas_calendar_store::{Store, sync::{*, google::{Account, Drive, Session}}};
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::*;
use windows::Win32::System::{Power::*, Registry::*, SystemInformation::GetTickCount};
use windows::Win32::UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*};
use windows::core::*;

/// Sent to the hidden window when the other thread is ready.
pub const SYNCED: u32 = WM_APP + 6;
/// Sent to it when somebody has signed in with the browser, or has not.
pub const SIGNED: u32 = WM_APP + 7;
pub const TIMER: usize = 20;
/// Seconds after the program has begun, after a change, while the computer is used, and while it is not.
const BEGIN: u32 = 20;
const CHANGED: u32 = 5;
const USED: u32 = 5 * 60;
const UNUSED: i64 = 29 * 60;
/// Seconds that reminders wait for it at most, after the program has begun.
const HOLD: u32 = 60;
/// Seconds without a key or the mouse until the computer counts as not used.
const AWAY: u32 = 10 * 60;
/// So many times it waits for a full screen. It is little work, and some use a full screen all day.
const WAITS: u32 = 6;
const DAY: i64 = 86_400_000;

enum Answer { Found(Reach<Found>), /// Whether pictures have come.
    Sent(Reach<Reach<bool>>) }
#[derive(Default)]
pub struct Sync {
    service: Cell<Service>, /// These are kept while another one is used, or none.
    folder: RefCell<Option<PathBuf>>, session: RefCell<Option<Arc<Session>>>, auto: Cell<bool>, battery: Cell<bool>,
    /// Some place was used once, and may be used again. Until then it does not matter when things were changed.
    used: Cell<bool>,
    /// The browser is open for it.
    signing: RefCell<Option<Signing>>,
    /// Folder of the entries, where the account is kept too.
    home: PathBuf,
    /// This computer and this file, which is another one after it was copied.
    machine: String,
    busy: Cell<bool>,
    /// The place was changed meanwhile: what comes is about another one.
    stale: Cell<bool>,
    /// Times in a row that it could not be done, and why.
    failed: Cell<u32>, trouble: RefCell<Option<Fail>>, newer: Cell<bool>,
    /// When it was done last, in milliseconds since 1970. When it was switched on, until then.
    last: Cell<i64>, done: Cell<bool>,
    /// State of the store that was sent.
    sent: Cell<u64>, /// State of the store in which it was taken down when things were changed.
    dated: Cell<u64>, /// Something was changed while it was done.
    again: Cell<bool>, /// When the time was stored.
    noted: Cell<i64>, /// Times in a row that it had to wait.
    waited: Cell<u32>,
    /// Reminders wait: what is late may be done or gone on another computer.
    held: Cell<bool>,
    /// Whether the calendar shows that something is wrong, and when it was looked for last.
    drawn: Cell<bool>, looked: Cell<i64>,
    /// The file of the entries cannot be read or written.
    broken: Cell<bool>,
    step: RefCell<Option<Step>>,
    answer: Arc<Mutex<Option<Answer>>>,
}
fn now() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64) }

impl Sync {
    pub fn new(folder: &Path) -> Sync {
        let mut id = [0u16; 64];
        let mut size = size_of_val(&id) as u32;
        let _ = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, w!("SOFTWARE\\Microsoft\\Cryptography"), w!("MachineGuid"), RRF_RT_REG_SZ, None, Some(id.as_mut_ptr().cast()), Some(&mut size)) };
        // Only a number made from it is kept
        Sync { machine: ics::id(&["computer", &String::from_utf16_lossy(&id), &name(), &folder.to_string_lossy().to_lowercase()]), home: folder.into(), ..Sync::default() }
    }
    pub fn is_on(&self) -> bool { self.service.get() != Service::Off }
    pub fn is_busy(&self) -> bool { self.busy.get() }
    pub fn has_folder(&self) -> bool { self.folder.borrow().is_some() }
    pub fn has_account(&self) -> bool { self.session.borrow().is_some() }
    /// Something is wrong that the user should know: at once when only they can help, otherwise after a day.
    pub fn warns(&self) -> bool {
        self.is_on() && (self.newer.get() || self.broken.get() || match &*self.trouble.borrow() { None => false, Some(Fail::SignIn | Fail::Full) => true, Some(Fail::Away(_)) => now() - self.last.get() > DAY })
    }
    pub fn holds(&self) -> bool { self.held.get() }
    pub fn why(&self) -> Option<&'static str> {
        if !self.is_on() { return None }
        if self.broken.get() { return Some("저장 실패") }
        match &*self.trouble.borrow() { Some(Fail::Away(_)) => Some(if self.service.get() == Service::Google { "연결 안 됨" } else { "폴더 연결 안 됨" }), Some(Fail::SignIn) => Some("로그인 필요"), Some(Fail::Full) => Some("저장 공간 부족"), None => self.newer.get().then_some("새 버전 필요") }
    }
}
/// Names the account without telling whose it is.
fn place_of(a: &Account) -> String { format!("google|{}", ics::id(&["account", &a.id])) }
/// Name of the computer.
fn name() -> String { std::env::var("COMPUTERNAME").unwrap_or_else(|_| "PC".into()) }
/// Seconds since a key or the mouse was used.
fn rested() -> u32 { let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 }; unsafe { if GetLastInputInfo(&mut i).as_bool() { GetTickCount().wrapping_sub(i.dwTime) / 1000 } else { 0 } } }
/// A game, a film or a talk fills the screen, or it is locked.
fn is_taken() -> bool { matches!(unsafe { SHQueryUserNotificationState() }, Ok(QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE | QUNS_NOT_PRESENT)) }
fn on_battery() -> bool { let mut s = SYSTEM_POWER_STATUS::default(); unsafe { GetSystemPowerStatus(&mut s) }.is_ok() && s.ACLineStatus == 0 }

impl App {
    pub fn begin_sync(&self) {
        let read = |key: &str| self.store.borrow().setting(key).ok().flatten().unwrap_or_default();
        let s = &self.sync;
        s.folder.replace(Some(PathBuf::from(read("sync_folder"))).filter(|p| !p.as_os_str().is_empty()));
        s.auto.set(read("sync_auto") != "0");
        s.battery.set(read("sync_battery") != "0");
        s.done.set(read("synced").parse::<i64>().is_ok_and(|n| n > 0));
        s.last.set(read("synced").parse().ok().filter(|n| *n > 0).unwrap_or_else(now));
        s.session.replace(google::client().and_then(|c| Some(Arc::new(Session::new(c, google::read(&s.home)?)))));
        s.service.set(match read("sync").as_str() { "folder" if s.has_folder() => Service::Folder, "google" if google::client().is_some() => Service::Google, _ => Service::Off });
        if self.join().is_none() { s.service.set(Service::Off) }
        s.used.set(!matches!(self.store.borrow().place(), Ok(None)));
        self.sync_first();
    }
    /// After the program has begun, or the computer was asleep.
    pub fn sync_first(&self) {
        let s = &self.sync;
        if !s.is_on() || !s.auto.get() || s.held.replace(true) { return }
        self.sync_in(BEGIN);
        unsafe { SetTimer(Some(self.hub), HELD, HOLD * 1000, None); }
    }
    /// Reminders need not wait any longer.
    pub fn sync_let_go(&self) { unsafe { let _ = KillTimer(Some(self.hub), HELD); } if self.sync.held.take() { self.remind() } }
    /// Tells the store which place is used.
    /// Returns whether it is another one than before. `None` = it could not be done.
    fn join(&self) -> Option<bool> {
        let s = &self.sync;
        let place = match s.service.get() {
            Service::Off => return Some(false),
            Service::Folder => format!("folder|{}", s.folder.borrow().as_ref().map_or(String::new(), |f| f.to_string_lossy().to_lowercase())),
            // Until somebody signs in again it stays what it was
            Service::Google => match &*s.session.borrow() { Some(s) => place_of(&s.account), None => return Some(false) },
        };
        let other = self.store.borrow_mut().join(&s.machine, &place).inspect_err(|e| eprintln!("sync not begun: {e}")).ok();
        if other.is_some() { s.used.set(true) }
        other
    }
    pub fn sync_folder(&self, folder: PathBuf) {
        self.sign_stop();
        let f = playvas_calendar_store::sync::Folder::meant(folder);
        self.save("sync_folder", &f.to_string_lossy());
        self.sync.folder.replace(Some(f));
        self.sync_begin(Service::Folder);
    }
    /// Opens the browser, where the user signs in.
    pub fn sign_in(&self) {
        let Some(client) = google::client() else { return };
        self.sign_stop();
        let hub = self.hub.0 as usize;
        let email = self.sync.session.borrow().as_ref().map(|s| s.account.email.clone()).filter(|e| !e.is_empty());
        let r = Signing::begin(client, email.as_deref(), self.fits(), show, move || unsafe { let _ = PostMessageW(Some(HWND(hub as *mut c_void)), SIGNED, WPARAM(0), LPARAM(0)); });
        match r { Ok(s) => { self.sync.signing.replace(Some(s)); } Err(e) => message(None, &format!("로그인 실패\n{e}")) }
        settings::refresh(self);
    }
    /// While Google Drive is used it has to stay the same account.
    fn fits(&self) -> impl Fn(&Account) -> bool + Send + 'static {
        let place = self.store.borrow().place().ok().flatten().filter(|p| self.sync.service.get() == Service::Google && p.starts_with("google|"));
        move |a| place.as_ref().is_none_or(|p| *p == place_of(a))
    }
    pub fn sign_stop(&self) { if let Some(s) = self.sync.signing.take() { s.stop() } }
    /// The browser has answered, or nobody waits for it any longer.
    pub fn signed(&self) {
        let s = &self.sync;
        // One that was given up says so too
        let Some(answer) = s.signing.borrow().as_ref().and_then(|s| s.answer()) else { return };
        s.signing.take();
        match answer {
            None => {}
            Some(Err(Fail::SignIn)) => message(None, "Google Drive 권한 없음"),
            Some(Err(e)) => { eprintln!("not signed in: {e:?}"); message(None, "로그인 실패\n연결 안 됨") }
            Some(Ok(account)) => {
                // Whoever signs in again is asked for the same account: two calendars that were brought together cannot be taken apart
                if !self.fits()(&account) { settings::refresh(self); return message(None, "로그인 실패\n다른 계정") }
                // Otherwise the next start would go on with somebody else
                if let Err(e) = google::keep(&s.home, &account) { settings::refresh(self); return message(None, &format!("로그인 정보 저장 실패\n{e}")) }
                if let Some(c) = google::client() { s.session.replace(Some(Arc::new(Session::new(c, account)))); self.sync_begin(Service::Google) }
            }
        }
        settings::refresh(self);
    }
    /// Forgets the account on this computer. Other computers stay signed in: Google can only shut out all of them at once.
    pub fn sign_out(&self) {
        self.sign_stop();
        if self.sync.service.get() == Service::Google { self.sync_with(Service::Off) }
        if !google::forget(&self.sync.home) { return message(None, "로그인 정보 삭제 실패") }
        self.sync.session.take();
        settings::refresh(self);
    }
    /// Uses another service, or none.
    pub fn sync_with(&self, service: Service) { self.sign_stop(); if service != self.sync.service.get() { self.sync_begin(service) } }
    fn sync_begin(&self, service: Service) {
        let s = &self.sync;
        self.sync_note();
        unsafe { let _ = KillTimer(Some(self.hub), TIMER); }
        if s.busy.get() { s.stale.set(true) }
        s.failed.set(0);
        s.trouble.replace(None);
        s.newer.set(false);
        if service != Service::Off {
            // As it was before anything is brought in
            let r = self.store.borrow().copy_before(minute().0).map_err(|e| e.to_string());
            if let Err(e) = r { s.service.set(Service::Off); self.save("sync", ""); return message(None, &format!("백업 실패\n{e}")) }
            s.last.set(now());
        }
        s.service.set(service);
        match self.join() {
            None => { s.service.set(Service::Off); message(None, "동기화 시작 실패") }
            Some(true) => { s.done.set(false); s.noted.set(0); self.save("synced", "0"); }
            Some(false) => {}
        }
        s.broken.set(false);
        self.save("sync", match s.service.get() { Service::Off => "", Service::Folder => "folder", Service::Google => "google" });
        s.drawn.set(false);
        self.redraw(None);
        self.sync_let_go();
        self.sync_now(true);
    }
    pub fn sync_auto(&self, on: bool) { self.sync.auto.set(on); self.save("sync_auto", if on { "1" } else { "0" }); self.sync_in(CHANGED) }
    pub fn sync_battery(&self, on: bool) { self.sync.battery.set(on); self.save("sync_battery", if on { "1" } else { "0" }); }
    /// After so many seconds, unless it is asked for.
    pub fn sync_in(&self, seconds: u32) { if self.sync.is_on() && self.sync.auto.get() { unsafe { SetTimer(Some(self.hub), TIMER, seconds * 1000, None); } } }
    /// Something may have been changed.
    pub fn sync_soon(&self) {
        let s = &self.sync;
        // Also while it is switched off, as it may be switched on again
        if !s.used.get() || self.store.borrow().changes() == s.sent.get() { return }
        // Also when it is not brought together by itself: it has to be known when it was changed
        if s.busy.get() { s.again.set(true) } else { unsafe { SetTimer(Some(self.hub), TIMER, CHANGED * 1000, None); } }
    }
    /// Takes down that things were changed now. The place may be out of reach for days.
    pub fn sync_note(&self) {
        let s = &self.sync;
        let changes = self.store.borrow().changes();
        if !s.used.get() || changes == s.sent.get() || changes == s.dated.get() { return }
        let r = self.store.borrow_mut().note();
        if let Err(e) = r { return eprintln!("not taken down: {e}") }
        s.dated.set(self.store.borrow().changes());
    }

    /// `asked` = the user wants it, so nothing is a reason to wait.
    pub fn sync_now(&self, asked: bool) {
        let s = &self.sync;
        unsafe { let _ = KillTimer(Some(self.hub), TIMER); }
        if s.busy.get() { return }
        self.sync_note();
        if !s.is_on() { return }
        if !asked && !s.auto.get() { return }
        let changed = self.store.borrow().changes() != s.sent.get();
        // Nobody is here to see it. That someone has come back is noticed without looking at the place
        if !asked && !changed && s.failed.get() == 0 && rested() > AWAY && now() - s.looked.get() < UNUSED * 1000 { self.sync_let_go(); return self.sync_in(USED) }
        if !asked {
            let taken = !self.tested && is_taken() && s.waited.get() < WAITS;
            if taken { s.waited.set(s.waited.get() + 1) }
            if taken || (!s.battery.get() && on_battery()) { self.sync_let_go(); return self.sync_in(USED) }
        }
        s.waited.set(0);
        let known = match self.store.borrow().known() { Ok(k) => k, Err(e) => return self.failed_here(&e.to_string()) };
        s.looked.set(now());
        s.sent.set(self.store.borrow().changes());
        self.elsewhere(move |place| Answer::Found(fetch(place, &known)));
        settings::refresh(self);
    }
    fn elsewhere(&self, f: impl FnOnce(&dyn Place) -> Answer + Send + 'static) {
        let s = &self.sync;
        let (folder, session) = (s.folder.borrow().clone().filter(|_| s.service.get() == Service::Folder), s.session.borrow().clone().filter(|_| s.service.get() == Service::Google));
        if folder.is_none() && session.is_none() { return self.ended(Some(Fail::SignIn)) }
        let (answer, hub) = (self.sync.answer.clone(), self.hub.0 as usize);
        let run = move || {
            let wrong = |e: Fail| Answer::Sent(Err(e));
            let a = match (&folder, &session) {
                (Some(p), _) => f(&playvas_calendar_store::sync::Folder::new(p)),
                (_, Some(session)) => match Net::new() { Ok(net) => f(&Drive::new(&net, session)), Err(e) => wrong(Fail::Away(e.to_string())) },
                _ => wrong(Fail::SignIn),
            };
            if let Ok(mut l) = answer.lock() { *l = Some(a) }
            unsafe { let _ = PostMessageW(Some(HWND(hub as *mut c_void)), SYNCED, WPARAM(0), LPARAM(0)); }
        };
        self.sync.busy.set(true);
        if let Err(e) = std::thread::Builder::new().name("sync".into()).spawn(run) { self.ended(Some(Fail::Away(e.to_string()))) }
    }
    /// The other thread is ready.
    pub fn synced(&self) {
        let s = &self.sync;
        // Not while an entry is being dragged: it is looked for again in a moment
        if self.is_dragging() { unsafe { SetTimer(Some(self.hub), LATER, 500, None); } return }
        let Some(a) = s.answer.lock().ok().and_then(|mut l| l.take()) else { return };
        if s.stale.take() { s.busy.set(false); s.step.take(); return if s.is_on() { self.sync_now(true) } else { settings::refresh(self) } }
        match a {
            Answer::Found(Err(e)) | Answer::Sent(Err(e)) => self.ended(Some(e)),
            Answer::Found(Ok(found)) => {
                // What is written now for a time that has passed is not due
                if !found.is_empty() { self.remind() }
                let r = self.store.borrow_mut().merge(found, &name());
                let step = match r { Ok(step) => step, Err(e) => return self.failed_here(&e.to_string()) };
                s.sent.set(self.store.borrow().changes());
                if step.unread > 0 { eprintln!("sync: {} files not read", step.unread) }
                s.newer.set(step.newer);
                if step.changed { let again = s.again.get(); self.brought(); s.again.set(again) }
                let (folder, used) = self.photos();
                s.step.replace(Some(step.clone()));
                self.elsewhere(move |place| Answer::Sent(send(place, &step).map(|_| exchange(place, &step, &used, &folder))));
            }
            Answer::Sent(Ok(come)) => {
                let step = s.step.take();
                if let Some(step) = step { let r = self.store.borrow_mut().sent(&step); if let Err(e) = r { return self.failed_here(&e.to_string()) } }
                s.broken.set(false);
                // The entries are there, also when a picture is not
                let come = match come { Ok(come) => come, Err(e) => return self.ended(Some(e)) };
                if come { self.read_mine(false); self.redraw(None) }
                self.ended(None);
            }
        }
    }
    /// Shows what other computers have changed.
    fn brought(&self) {
        let order = self.order();
        self.read_duties();
        settings::reorder(self, &order);
        self.read_mine(false);
        self.reload();
        self.wait_for_reminder();
        settings::changed(self);
        maker::refresh(self);
    }
    /// It is not the place that is wrong.
    fn failed_here(&self, why: &str) { self.sync.broken.set(true); self.ended(Some(Fail::Away(why.into()))) }
    fn ended(&self, trouble: Option<Fail>) {
        let s = &self.sync;
        s.busy.set(false);
        match &trouble {
            Some(e) => { eprintln!("sync: {e:?}"); s.failed.set(s.failed.get() + 1) }
            None => {
                s.failed.set(0);
                s.done.set(true);
                s.last.set(now());
                // Not every time, so that a quiet calendar does not keep the disk awake
                if s.last.get() - s.noted.get() > DAY / 24 { s.noted.set(s.last.get()); self.save("synced", &s.last.get().to_string()); }
            }
        }
        s.trouble.replace(trouble);
        let again = s.again.take();
        if again { self.sync_note() }
        s.sent.set(self.store.borrow().changes());
        // To see that the network is back costs little
        let longest = if s.service.get() == Service::Google && matches!(*s.trouble.borrow(), Some(Fail::Away(_))) { USED } else { 3600 };
        self.sync_in(if again { CHANGED } else { match s.failed.get() { 0 => USED, n => (60 << (n - 1).min(6)).min(longest) } });
        if s.drawn.replace(s.warns()) != s.warns() { self.redraw(None) }
        self.sync_let_go();
        settings::refresh(self);
    }
    /// What the settings show.
    pub fn together(&self, store: &Store) -> Together {
        let s = &self.sync;
        let today = self.today();
        let when = |ms: i64| { let (d, m) = files::when(ms / 60_000); let (_, month, day) = d.ymd(); format!("{} {:02}:{:02}", if d == today { "오늘".to_string() } else { format!("{month}월 {day}일") }, m / 60, m % 60) };
        Together {
            service: s.service.get(), google: google::client().is_some(), signing: s.signing.borrow().is_some(), again: matches!(*s.trouble.borrow(), Some(Fail::SignIn)),
            account: s.session.borrow().as_ref().map_or(String::new(), |s| if s.account.email.is_empty() { "로그인됨".into() } else { s.account.email.clone() }),
            folder: s.folder.borrow().as_ref().map_or(String::new(), |f| f.to_string_lossy().into_owned()), auto: s.auto.get(), battery: s.battery.get(),
            last: if s.done.get() { when(s.last.get()) } else { "없음".into() }, busy: s.busy.get(), trouble: s.why(),
            devices: if s.is_on() { store.devices().unwrap_or_default().into_iter().map(|d| (d.name, if d.here { "현재 기기".into() } else { when(d.at) })).collect() } else { Vec::new() },
        }
    }
}
/// Timer after which an answer that had to wait is looked at.
pub const LATER: usize = 21;
/// Timer after which reminders are shown, whether it was done or not.
pub const HELD: usize = 22;
