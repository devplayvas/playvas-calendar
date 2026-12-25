//! Reminders as Windows notifications with buttons.
use playvas_calendar_store::Key;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::sync::Mutex;
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

/// The user has answered a notification, see `Toasts::answers`.
pub const ANSWER: u32 = WM_APP + 4;
/// Windows reports answers on threads of its own.
static ANSWERS: Mutex<Vec<(u32, String)>> = Mutex::new(Vec::new());
/// Notifications that can still be answered.
const KEPT: usize = 40;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Answer { Open, /// After the time that was chosen for it.
    Later, Hour, Tomorrow, Done }

struct Shown { number: u32, about: Option<Key>, title: String, toast: ToastNotification }
pub struct Toasts {
    hub: HWND,
    /// Name under which Windows knows the program
    id: HSTRING,
    icon: PathBuf,
    notifier: RefCell<Option<ToastNotifier>>,
    shown: RefCell<Vec<Shown>>,
    count: Cell<u32>,
}

fn escape(s: &str) -> String {
    s.chars().filter(|c| !c.is_control() || *c == '\n').map(|c| match c { '&' => "&amp;".into(), '<' => "&lt;".into(), '>' => "&gt;".into(), '"' => "&quot;".into(), c => c.to_string() }).collect()
}

impl Toasts {
    pub fn new(hub: HWND, id: &str, icon: PathBuf) -> Toasts { Toasts { hub, id: id.into(), icon, notifier: Default::default(), shown: Default::default(), count: Default::default() } }

    /// Registers the name and the picture, once and not before the first notification: this loads a part of Windows.
    fn notifier(&self, draw: impl FnOnce(&std::path::Path) -> Result<()>) -> Result<ToastNotifier> {
        if let Some(n) = &*self.notifier.borrow() { return Ok(n.clone()) }
        let key = HSTRING::from(format!("Software\\Classes\\AppUserModelId\\{}", self.id));
        let set = |name: PCWSTR, value: &str| unsafe {
            let v = crate::system::wide(value);
            RegSetKeyValueW(HKEY_CURRENT_USER, &key, name, REG_SZ.0, Some(v.as_ptr().cast()), v.len() as u32 * 2).ok()
        };
        set(w!("DisplayName"), "Playvas Calendar")?;
        if draw(&self.icon).is_ok() { set(w!("IconUri"), &self.icon.to_string_lossy())? }
        // Nobody would answer the ones from before a crash
        if let Ok(h) = ToastNotificationManager::History() { let _ = h.ClearWithId(&self.id); }
        let n = ToastNotificationManager::CreateToastNotifierWithId(&self.id)?;
        *self.notifier.borrow_mut() = Some(n.clone());
        Ok(n)
    }

    /// `about` = the entry, which gets a button to be reminded again. A `todo` can be checked off, or put off. `quiet` = without a sound.
    pub fn show(&self, title: &str, text: &str, about: Option<Key>, todo: bool, quiet: bool, draw: impl FnOnce(&std::path::Path) -> Result<()>) -> Result<()> {
        let notifier = self.notifier(draw)?;
        let button = |name: &str, does: &str| format!("<action content=\"{name}\" arguments=\"{does}\"/>");
        let actions = if todo { button("완료", "done") + &button("1시간 뒤", "hour") + &button("내일", "tomorrow") } else { (if about.is_some() { button("다시 알림", "later") } else { String::new() }) + "<action content=\"확인\" arguments=\"dismiss\" activationType=\"system\"/>" };
        let sound = if quiet { "<audio silent=\"true\"/>" } else { "" };
        // Reminders stay on the screen until they are answered
        let xml = XmlDocument::new()?;
        xml.LoadXml(&HSTRING::from(format!("<toast launch=\"open\" scenario=\"reminder\"><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual><actions>{actions}</actions>{sound}</toast>", escape(title), escape(text))))?;
        let toast = ToastNotification::CreateToastNotification(&xml)?;
        let number = self.count.get() + 1;
        self.count.set(number);
        let hub = self.hub.0 as isize;
        toast.Activated(&TypedEventHandler::new(move |_, e: Ref<IInspectable>| {
            let words = e.as_ref().and_then(|e| e.cast::<ToastActivatedEventArgs>().ok()).and_then(|e| e.Arguments().ok()).unwrap_or_default();
            if let Ok(mut a) = ANSWERS.lock() { a.push((number, words.to_string())) }
            unsafe { PostMessageW(Some(HWND(hub as *mut _)), ANSWER, WPARAM(0), LPARAM(0)) }
        }))?;
        let _ = toast.SetExpiresOnReboot(true);
        // One notification for an entry at a time
        if let Some(k) = &about { self.withdraw(|s| s == k) }
        notifier.Show(&toast)?;
        let mut shown = self.shown.borrow_mut();
        shown.push(Shown { number, about, title: title.into(), toast });
        if shown.len() > KEPT { shown.remove(0); }
        Ok(())
    }
    /// What the user has chosen since the last call.
    pub fn answers(&self) -> Vec<(Option<Key>, Answer)> {
        let all = ANSWERS.lock().map(|mut a| std::mem::take(&mut *a)).unwrap_or_default();
        let mut shown = self.shown.borrow_mut();
        all.into_iter().filter_map(|(number, words)| {
            let at = shown.iter().position(|s| s.number == number)?;
            Some((shown.remove(at).about, match words.as_str() { "later" => Answer::Later, "hour" => Answer::Hour, "tomorrow" => Answer::Tomorrow, "done" => Answer::Done, _ => Answer::Open }))
        }).collect()
    }
    /// Entries of the notifications that can still be answered.
    pub fn open(&self) -> Vec<Key> { self.shown.borrow().iter().filter_map(|s| s.about.clone()).collect() }
    pub fn withdraw(&self, which: impl Fn(&Key) -> bool) {
        let gone: Vec<Shown> = self.shown.borrow_mut().extract_if(.., |s| s.about.as_ref().is_some_and(&which)).collect();
        if let Some(n) = &*self.notifier.borrow() { for s in gone { let _ = n.Hide(&s.toast); } }
    }
    /// Takes back all that can still be answered, to show them in other words.
    pub fn take(&self) -> Vec<(Option<Key>, String)> {
        let all = self.shown.take();
        if let Some(n) = &*self.notifier.borrow() { for s in &all { let _ = n.Hide(&s.toast); } }
        all.into_iter().map(|s| (s.about, s.title)).collect()
    }
    /// Without the program nobody answers them.
    pub fn clear(&self) {
        self.shown.borrow_mut().clear();
        if self.notifier.take().is_some() && let Ok(h) = ToastNotificationManager::History() { let _ = h.ClearWithId(&self.id); }
    }
}
