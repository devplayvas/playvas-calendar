//! Clock, monitors, the notification area and starting with Windows.
use playvas_calendar_core::{date::Date, place::Area, theme::Theme, tone::{self, Fit, Plain, Seen}};
use playvas_calendar_render::{Canvas, Fonts, Picture};
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::{Com::*, Registry::*, SystemInformation::GetLocalTime, Threading::*};
use windows::Win32::UI::{Accessibility::*, HiDpi::*, Shell::*, WindowsAndMessaging::*};
use windows::core::*;

pub const TRAY: u32 = WM_APP + 1;

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

pub fn message(owner: Option<HWND>, text: &str) {
    unsafe { MessageBoxW(owner, &HSTRING::from(text), w!("Playvas Calendar"), MB_OK | MB_ICONWARNING); }
}

/// The window of Windows for a colour. `own` = those that the user made in it.
pub fn choose_color(owner: HWND, now: u32, own: &mut [u32; 16]) -> Option<u32> {
    use windows::Win32::UI::Controls::Dialogs::*;
    let swap = |c: u32| (c & 0xff) << 16 | (c & 0xff00) | (c >> 16 & 0xff);
    let mut kept = own.map(|c| COLORREF(swap(c)));
    let mut c = CHOOSECOLORW { lStructSize: size_of::<CHOOSECOLORW>() as u32, hwndOwner: owner, rgbResult: COLORREF(swap(now)), lpCustColors: kept.as_mut_ptr(), Flags: CC_RGBINIT | CC_FULLOPEN | CC_ANYCOLOR, ..Default::default() };
    let done = unsafe { ChooseColorW(&mut c) }.as_bool();
    *own = kept.map(|c| swap(c.0));
    done.then(|| swap(c.rgbResult.0))
}

/// Today, and the milliseconds until tomorrow.
pub fn now() -> (Date, u32) {
    let t = unsafe { GetLocalTime() };
    let today = Date::new(t.wYear as i32, t.wMonth as u32, t.wDay as u32).unwrap_or(Date::from_number(0));
    let passed = ((t.wHour as u32 * 60 + t.wMinute as u32) * 60 + t.wSecond as u32) * 1000 + t.wMilliseconds as u32;
    (today, 86_400_000u32.saturating_sub(passed))
}

/// Minutes since 1970 in local time, and the milliseconds of the current one that have passed.
pub fn minute() -> (i64, u32) {
    let (today, left) = now();
    let passed = 86_400_000 - left;
    (today.number() as i64 * 1440 + (passed / 60_000) as i64, passed % 60_000)
}

/// A menu that returns the number of the chosen item.
pub struct Menu(HMENU);
impl Menu {
    pub fn new() -> Result<Menu> { Ok(Menu(unsafe { CreatePopupMenu()? })) }
    pub fn add(&self, id: usize, name: &str, on: bool, checked: bool) {
        let flags = MF_STRING | if on { MF_ENABLED } else { MF_GRAYED } | if checked { MF_CHECKED } else { MF_UNCHECKED };
        unsafe { let _ = AppendMenuW(self.0, flags, id, &HSTRING::from(name)); }
    }
    pub fn line(&self) { unsafe { let _ = AppendMenuW(self.0, MF_SEPARATOR, 0, PCWSTR::null()); } }
    pub fn sub(&self, name: &str, on: bool, fill: impl FnOnce(&Menu)) {
        if let Ok(s) = Menu::new() {
            fill(&s);
            unsafe { let _ = AppendMenuW(self.0, MF_POPUP | if on { MF_ENABLED } else { MF_GRAYED }, s.0.0 as usize, &HSTRING::from(name)); }
        }
    }
    /// Items `first`, `first + 1` and so on.
    pub fn list(&self, name: &str, first: usize, names: &[String], chosen: Option<usize>) {
        self.sub(name, true, |s| for (i, n) in names.iter().enumerate() { s.add(first + i, n, true, chosen == Some(i)) });
    }
    /// Waits for a choice, 0 = none. `up` = the menu ends at the point.
    pub fn show(self, owner: HWND, at: POINT, up: bool) -> usize { unsafe {
        let flags = TPM_RETURNCMD | TPM_RIGHTBUTTON | if up { TPM_BOTTOMALIGN } else { TPM_TOPALIGN };
        let id = TrackPopupMenuEx(self.0, flags.0, at.x, at.y, owner, None).0 as usize;
        let _ = DestroyMenu(self.0);
        id
    } }
}

pub fn area(r: &RECT) -> Area { Area { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top } }

pub fn load_font(data: &[u8]) -> HANDLE { unsafe { let n = 0u32; AddFontMemResourceEx(data.as_ptr().cast(), data.len() as u32, None, &n) } }
/// `px` = height of the letters.
pub fn font(name: &str, px: i32, weight: i32) -> HFONT {
    let mut f = LOGFONTW { lfHeight: -px, lfWeight: weight, lfCharSet: DEFAULT_CHARSET, lfQuality: CLEARTYPE_QUALITY, ..Default::default() };
    for (to, from) in f.lfFaceName.iter_mut().zip(name.encode_utf16()) { *to = from }
    unsafe { CreateFontIndirectW(&f) }
}
/// Opens a folder or a page with the program that Windows has for it.
pub fn show(what: &str) -> bool { unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(what), None, None, SW_SHOWNORMAL).0 as usize > 32 } }

/// Leaves a window out of pictures and videos of the screen, or not.
pub fn shield(hwnd: HWND, on: bool) -> Result<()> { unsafe { SetWindowDisplayAffinity(hwnd, if on { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE }) } }

/// Work areas of all monitors, the primary one first.
pub fn work_areas() -> Vec<Area> {
    unsafe extern "system" fn add(m: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> BOOL { unsafe {
        let list = &mut *(list.0 as *mut Vec<(bool, Area)>);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(m, &mut info).as_bool() { list.push((info.dwFlags & MONITORINFOF_PRIMARY == 0, area(&info.rcWork))) }
        true.into()
    } }
    let mut list: Vec<(bool, Area)> = Vec::new();
    unsafe { let _ = EnumDisplayMonitors(None, None, Some(add), LPARAM(&mut list as *mut _ as isize)); }
    list.sort_by_key(|m| m.0);
    list.into_iter().map(|m| m.1).collect()
}

/// Top-down 32-bit bitmap filled with the picture.
pub fn bitmap(p: &Picture) -> Result<HBITMAP> { unsafe {
    let head = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: p.w as i32, biHeight: -(p.h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut bits = std::ptr::null_mut();
    let b = CreateDIBSection(None, &head, DIB_RGB_COLORS, &mut bits, None, 0)?;
    if let Err(e) = p.copy_to(std::slice::from_raw_parts_mut(bits.cast(), (p.w * p.h * 4) as usize)) {
        let _ = DeleteObject(b.into());
        return Err(e);
    }
    Ok(b)
} }

pub struct Tray { hwnd: HWND, icon: std::cell::Cell<HICON> }
impl Tray {
    pub fn new(hwnd: HWND) -> Tray { Tray { hwnd, icon: Default::default() } }
    fn data(&self) -> NOTIFYICONDATAW { NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: self.hwnd, uID: 1, ..Default::default() } }
    pub fn icon(&self) -> HICON { self.icon.get() }
    /// Adds the icon, or updates it. `dated` = with the number of the day.
    pub fn show(&self, canvas: &Canvas, fonts: &Fonts, today: Date, dated: bool) -> Result<()> { unsafe {
        let px = GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem()).max(16) as u32;
        let color = bitmap(&canvas.day_icon(px, dated.then_some(today.day()), fonts)?)?;
        let mask = CreateBitmap(px as i32, px as i32, 1, 1, Some(vec![0u8; (px.div_ceil(16) * 2 * px) as usize].as_ptr().cast()));
        let icon = CreateIconIndirect(&ICONINFO { fIcon: true.into(), hbmColor: color, hbmMask: mask, ..Default::default() });
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mask.into());
        let icon = icon?;
        let mut d = self.data();
        d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        d.uCallbackMessage = TRAY;
        d.hIcon = icon;
        let (y, m, day) = today.ymd();
        for (to, from) in d.szTip.iter_mut().zip(wide(&format!("Playvas Calendar\n{y}-{m:02}-{day:02}"))) { *to = from }
        if !Shell_NotifyIconW(NIM_MODIFY, &d).as_bool() { let _ = Shell_NotifyIconW(NIM_ADD, &d); }
        let old = self.icon.replace(icon);
        if !old.is_invalid() { let _ = DestroyIcon(old); }
        Ok(())
    } }
    /// Where the icon is on the screen.
    pub fn place(&self) -> Option<Area> { unsafe {
        let id = NOTIFYICONIDENTIFIER { cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32, hWnd: self.hwnd, uID: 1, ..Default::default() };
        Shell_NotifyIconGetRect(&id).ok().map(|r| area(&r)).filter(|a| a.w > 0)
    } }
    /// Short message next to the notification area.
    pub fn notify(&self, title: &str, text: &str, warning: bool) { unsafe {
        let mut d = self.data();
        d.uFlags = NIF_INFO;
        d.dwInfoFlags = if warning { NIIF_WARNING } else { NIIF_INFO };
        for (to, from) in d.szInfoTitle.iter_mut().zip(wide(title).into_iter().take(63)) { *to = from }
        for (to, from) in d.szInfo.iter_mut().zip(wide(text).into_iter().take(255)) { *to = from }
        let _ = Shell_NotifyIconW(NIM_MODIFY, &d);
    } }
    pub fn remove(&self) { unsafe { let _ = Shell_NotifyIconW(NIM_DELETE, &self.data()); } }
}

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
/// Task Manager keeps its own on/off state here. An odd first byte means off.
const APPROVED: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");

/// Starting with Windows. The entry is that of the task manager and of the settings of Windows, where it can be turned off as well.
pub struct Startup { name: HSTRING, /// What Windows starts.
    program: PathBuf, arguments: String }
impl Startup {
    /// `other` = with a folder of its own, next to the calendar of the user.
    pub fn new(folder: &Path, other: bool) -> Result<Startup> {
        let program = std::env::current_exe().map_err(|_| Error::empty())?;
        // Another drive may be missing when Windows starts, or be ready too late. A copy next to the entries is used then.
        let near = program.components().next() == folder.components().next();
        Ok(Startup {
            name: HSTRING::from(if other { "PlayvasCalendar.Other" } else { "PlayvasCalendar" }), program: if near { program } else { folder.join("PlayvasCalendar.exe") },
            arguments: if other { format!(" --data \"{}\"", folder.display()) } else { String::new() },
        })
    }
    fn command(&self) -> Vec<u16> { wide(&format!("\"{}\"{}", self.program.display(), self.arguments)) }
    fn entered(&self) -> Option<Vec<u16>> { unsafe {
        let mut text = [0u16; 2048];
        let mut size = size_of_val(&text) as u32;
        RegGetValueW(HKEY_CURRENT_USER, RUN, &self.name, RRF_RT_REG_SZ, None, Some(text.as_mut_ptr().cast()), Some(&mut size)).is_ok().then(|| text[..(size as usize / 2).min(text.len())].to_vec())
    } }
    fn enter(&self) -> Result<()> { unsafe {
        let c = self.command();
        RegSetKeyValueW(HKEY_CURRENT_USER, RUN, &self.name, REG_SZ.0, Some(c.as_ptr().cast()), c.len() as u32 * 2).ok()
    } }
    /// Brings the copy up to date, if one is used.
    fn copy(&self) -> std::io::Result<()> {
        let from = std::env::current_exe()?;
        if from == self.program { return Ok(()) }
        // Drives do not all keep the time to the same fraction
        let same = |a: std::fs::Metadata, b: std::fs::Metadata| Ok::<_, std::io::Error>(a.len() == b.len() && { let (a, b) = (a.modified()?, b.modified()?); a.max(b).duration_since(a.min(b)).is_ok_and(|d| d.as_secs() < 3) });
        if let Ok(b) = self.program.metadata() && same(from.metadata()?, b)? { return Ok(()) }
        // Under another name first, so that there is never half a program
        let part = self.program.with_extension("new");
        std::fs::copy(&from, &part).and_then(|_| std::fs::rename(&part, &self.program)).inspect_err(|_| { let _ = std::fs::remove_file(&part); })
    }
    pub fn is_on(&self) -> bool { unsafe {
        let mut state = [0u8; 12];
        let mut size = 12;
        let off = RegGetValueW(HKEY_CURRENT_USER, APPROVED, &self.name, RRF_RT_REG_BINARY, None, Some(state.as_mut_ptr().cast()), Some(&mut size)).is_ok() && state[0] & 1 == 1;
        !off && self.entered().is_some_and(|e| e == self.command())
    } }
    pub fn set(&self, on: bool) -> std::result::Result<(), String> { unsafe {
        if on {
            self.copy().map_err(|e| e.to_string())?;
            self.enter().map_err(|e| e.to_string())?;
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, APPROVED, &self.name);
            Ok(())
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, &self.name).ok().map_err(|e| e.to_string())
        }
    } }
    /// A newer version may be in another place than the one that was entered. Whether it is turned off stays as it is.
    pub fn keep(&self) {
        let Some(now) = self.entered() else { return };
        if self.copy().is_ok() && now != self.command() { let _ = self.enter(); }
    }
}

/// What the desktop behind a place is made of. It is only read again when this changes.
#[derive(Clone, PartialEq, Debug)]
pub struct Behind { file: Option<std::path::PathBuf>, changed: Option<std::time::SystemTime>, fit: Fit, color: u32, monitor: Area, place: Area }
impl Behind {
    pub fn new(place: Area) -> Result<Behind> { unsafe {
        let desktop: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        let take = |s: PWSTR| { let text = s.to_string().unwrap_or_default(); CoTaskMemFree(Some(s.0 as *const _)); text };
        let mut monitors = Vec::new();
        for i in 0..desktop.GetMonitorDevicePathCount()? {
            let name = HSTRING::from(take(desktop.GetMonitorDevicePathAt(i)?));
            // Fails for a monitor that is known but not connected
            if let Ok(r) = desktop.GetMonitorRECT(&name) && r.right > r.left { monitors.push((name, area(&r))) }
        }
        let shared = |a: &Area| (a.right().min(place.right()) - a.x.max(place.x)).max(0) as i64 * (a.bottom().min(place.bottom()) - a.y.max(place.y)).max(0) as i64;
        let (name, monitor) = monitors.iter().max_by_key(|m| shared(&m.1)).ok_or_else(Error::empty)?;
        let fit = match desktop.GetPosition()? { DWPOS_CENTER => Fit::Center, DWPOS_TILE => Fit::Tile, DWPOS_STRETCH => Fit::Stretch, DWPOS_FIT => Fit::Fit, DWPOS_SPAN => Fit::Span, _ => Fit::Fill };
        let monitor = if fit == Fit::Span {
            let (x, y) = (monitors.iter().map(|m| m.1.x).min().unwrap_or(0), monitors.iter().map(|m| m.1.y).min().unwrap_or(0));
            Area { x, y, w: monitors.iter().map(|m| m.1.right()).max().unwrap_or(0) - x, h: monitors.iter().map(|m| m.1.bottom()).max().unwrap_or(0) - y }
        } else { *monitor };
        let file = Some(take(desktop.GetWallpaper(name)?)).filter(|f| !f.is_empty()).map(std::path::PathBuf::from);
        let changed = file.as_ref().and_then(|f| f.metadata().ok()?.modified().ok());
        Ok(Behind { file, changed, fit, color: rgb(desktop.GetBackgroundColor()?.0), monitor, place })
    } }
    /// The colours behind the place. `None` if the picture cannot be read.
    pub fn look(&self, canvas: &Canvas) -> Option<Seen> {
        let Some(file) = &self.file else { return tone::look(&[self.color]) };
        let picture = canvas.small(file, 256).inspect_err(|e| eprintln!("desktop picture not read: {e}")).ok()?;
        const N: i32 = 48;
        let at = |i: i32, from: i32, size: i32| from as f32 + size as f32 * (i as f32 + 0.5) / N as f32;
        tone::look(&(0..N * N).map(|i| {
            let (x, y) = (at(i % N, self.place.x, self.place.w), at(i / N, self.place.y, self.place.h));
            tone::source(self.fit, picture.real, self.monitor, x, y).map_or(self.color, |p| picture.at(p))
        }).collect::<Vec<_>>())
    }
}
fn rgb(bgr: u32) -> u32 { (bgr & 0xff) << 16 | (bgr & 0xff00) | (bgr >> 16 & 0xff) }

/// The colours of Windows while it shows high contrast.
pub fn high_contrast() -> Option<Theme> { unsafe {
    let mut h = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    SystemParametersInfoW(SPI_GETHIGHCONTRAST, h.cbSize, Some(&mut h as *mut _ as *mut _), Default::default()).ok()?;
    if (h.dwFlags & HCF_HIGHCONTRASTON).0 == 0 { return None }
    let c = |n| rgb(GetSysColor(n));
    Some(tone::plain(&Plain { back: c(COLOR_WINDOW), ink: c(COLOR_WINDOWTEXT), sub: c(COLOR_WINDOWTEXT), mark: c(COLOR_HIGHLIGHT), on_mark: c(COLOR_HIGHLIGHTTEXT) }))
} }

/// The program that a window belongs to.
fn owner(hwnd: HWND, rights: PROCESS_ACCESS_RIGHTS) -> Result<Owned<HANDLE>> { unsafe {
    let mut id = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut id));
    Ok(Owned::new(OpenProcess(rights, false, id)?))
} }
const VERSION: PCWSTR = w!("PlayvasCalendarVersion");
/// The number of this version, larger for later ones.
fn version() -> usize { [env!("CARGO_PKG_VERSION_MAJOR"), env!("CARGO_PKG_VERSION_MINOR"), env!("CARGO_PKG_VERSION_PATCH")].iter().fold(0, |n, p| n * 1000 + p.parse::<usize>().unwrap_or(0)) }
/// Lets later ones know which version runs.
pub fn number_window(hub: HWND) { unsafe { let _ = SetPropW(hub, VERSION, Some(HANDLE(version() as *mut _))); } }
/// Whether a calendar that runs is an older version than this one. Of the same version the later file is the newer one: files keep their time when they are copied.
pub fn is_older(hub: HWND) -> bool {
    let runs = unsafe { GetPropW(hub, VERSION) }.0 as usize;
    if runs != version() { return runs < version() }
    let file = || unsafe {
        let mut name = [0u16; 1024];
        let mut n = name.len() as u32;
        QueryFullProcessImageNameW(*owner(hub, PROCESS_QUERY_LIMITED_INFORMATION).ok()?, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut n).ok()?;
        Some(PathBuf::from(String::from_utf16_lossy(&name[..n as usize])))
    };
    let time = |p: PathBuf| p.metadata().and_then(|m| m.modified()).ok();
    // Drives do not all keep the time to the same fraction
    match (file().and_then(time), std::env::current_exe().ok().and_then(time)) { (Some(a), Some(b)) => b.duration_since(a).is_ok_and(|d| d.as_secs() >= 3), _ => false }
}
/// Asks a calendar to store what is being written and to leave, as Windows does when it shuts down. Returns whether it has left.
pub fn end(hub: HWND) -> bool { unsafe {
    let Ok(program) = owner(hub, PROCESS_SYNCHRONIZE) else { return false };
    let mut ready = 0;
    let answered = SendMessageTimeoutW(hub, WM_QUERYENDSESSION, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 5000, Some(&mut ready)).0 != 0;
    if !answered || ready == 0 { let _ = PostMessageW(Some(hub), WM_ENDSESSION, WPARAM(0), LPARAM(0)); return false }
    PostMessageW(Some(hub), WM_CLOSE, WPARAM(0), LPARAM(0)).is_ok() && WaitForSingleObject(*program, 10_000) == WAIT_OBJECT_0
} }
