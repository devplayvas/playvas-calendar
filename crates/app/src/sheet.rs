//! What the search and the settings have in common: a drawn window with one text control.
use crate::{app::App, system::*};
use playvas_calendar_core::{layout::{Rect, Shape}, panel::Shade, theme::Theme};
use playvas_calendar_render::{FONT_BOLD, FONT_REGULAR, Picture};
use std::cell::Cell;
use std::path::PathBuf;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Dwm::*, Gdi::*};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::{Controls::*, Input::Ime::*, WindowsAndMessaging::*};
use windows::core::*;

pub fn register(instance: HINSTANCE, class: PCWSTR, f: WNDPROC) { unsafe {
    RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: f, hInstance: instance, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), lpszClassName: class, ..Default::default() });
} }

/// Creates a window without a frame of its own. It is not shown yet.
pub fn window(class: PCWSTR, title: PCWSTR, style: WINDOW_EX_STYLE, x: i32, y: i32, w: i32, h: i32) -> Result<HWND> { unsafe {
    let hwnd = CreateWindowExW(style, class, title, WS_POPUP | WS_CLIPCHILDREN, x, y, w, h, None, None, Some(GetModuleHandleW(None)?.into()), None)?;
    let corner = DWMWCP_ROUND;
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as *const _, size_of_val(&corner) as u32);
    if let Some(app) = crate::app::app() { app.guard(hwnd) }
    Ok(hwnd)
} }

/// A text control.
pub struct Field { pub hwnd: HWND, /// It handles its own messages here.
    pub before: WNDPROC, /// Height of the letters at 100%.
    px: f32, weight: i32, font: Cell<HFONT>, loaded: HANDLE,
    /// Another typeface than usual: its name, its files, and how much larger its letters are.
    face: Option<(String, Vec<PathBuf>, f32)> }
impl Field {
    pub fn new(parent: HWND, text: &str, px: f32, scale: f32, f: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT) -> Result<Field> {
        Field::with(parent, text, px, 400, false, 500, scale, f)
    }
    /// `limit` = letters it takes at most.
    #[allow(clippy::too_many_arguments)]
    pub fn with(parent: HWND, text: &str, px: f32, weight: i32, lines: bool, limit: usize, scale: f32, f: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT) -> Result<Field> { Field::in_face(parent, text, px, weight, lines, limit, scale, None, f) }
    #[allow(clippy::too_many_arguments)]
    pub fn in_face(parent: HWND, text: &str, px: f32, weight: i32, lines: bool, limit: usize, scale: f32, face: Option<(String, Vec<PathBuf>, f32)>, f: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT) -> Result<Field> { unsafe {
        let style = if lines { ES_MULTILINE | ES_AUTOVSCROLL } else { ES_AUTOHSCROLL };
        let hwnd = CreateWindowExW(Default::default(), w!("EDIT"), &HSTRING::from(text), WS_CHILD | WINDOW_STYLE(style as u32), 0, 0, 10, 10, Some(parent), None, Some(GetModuleHandleW(None)?.into()), None)?;
        SendMessageW(hwnd, EM_LIMITTEXT, Some(WPARAM(limit)), None);
        let mut field = Field { hwnd, before: None, px, weight, font: Default::default(), loaded: load_font(if weight > 400 { FONT_BOLD } else { FONT_REGULAR }), face };
        // Only for this program
        for file in field.files() { AddFontResourceExW(&HSTRING::from(file.as_os_str()), FR_PRIVATE, None); }
        field.scale(scale);
        // Last, because `f` knows nothing of the control before the window is ready
        field.before = std::mem::transmute::<isize, WNDPROC>(SetWindowLongPtrW(hwnd, GWLP_WNDPROC, f as *const () as isize));
        Ok(field)
    } }
    /// Gives the messages back to the control, so that it can clean up when it is destroyed.
    pub fn release(&self) { unsafe { SetWindowLongPtrW(self.hwnd, GWLP_WNDPROC, std::mem::transmute::<WNDPROC, isize>(self.before)); } }
    pub fn scale(&self, scale: f32) { unsafe {
        let (name, by) = self.face.as_ref().map_or(("Pretendard", 1.0), |f| (&f.0, f.2));
        let old = self.font.replace(font(name, (self.px * scale * by).round() as i32, self.weight));
        SendMessageW(self.hwnd, WM_SETFONT, Some(WPARAM(self.font.get().0 as usize)), Some(LPARAM(1)));
        if !old.is_invalid() { let _ = DeleteObject(old.into()); }
    } }
    fn files(&self) -> &[PathBuf] { self.face.as_ref().map_or(&[], |f| &f.1) }
    /// Moves it, or hides it.
    pub fn place(&self, to: Option<Rect>) { unsafe {
        let Some(r) = to else { let _ = ShowWindow(self.hwnd, SW_HIDE); return };
        let new = RECT { left: r.x as i32, top: r.y as i32, right: r.right() as i32, bottom: r.bottom() as i32 };
        let _ = SetWindowPos(self.hwnd, None, new.left, new.top, new.right - new.left, new.bottom - new.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW);
    } }
    pub fn text(&self) -> String { unsafe {
        let mut buffer = vec![0u16; GetWindowTextLengthW(self.hwnd) as usize + 1];
        let n = GetWindowTextW(self.hwnd, &mut buffer) as usize;
        String::from_utf16_lossy(&buffer[..n])
    } }
    pub fn set(&self, text: &str) { unsafe { let _ = SetWindowTextW(self.hwnd, &HSTRING::from(text)); } }
    /// A Korean syllable may still be in composition.
    pub fn finish_syllable(&self) { finish_syllable(self.hwnd) }
}
impl Drop for Field {
    fn drop(&mut self) { unsafe { let _ = DeleteObject(self.font.get().into()); let _ = RemoveFontMemResourceEx(self.loaded); for file in self.files() { let _ = RemoveFontResourceExW(&HSTRING::from(file.as_os_str()), FR_PRIVATE.0, None); } } }
}
pub fn finish_syllable(text: HWND) { unsafe {
    let ime = ImmGetContext(text);
    if !ime.is_invalid() { let _ = ImmNotifyIME(ime, NI_COMPOSITIONSTR, CPS_COMPLETE, 0); let _ = ImmReleaseContext(text, ime); }
} }

/// Answers `WM_PAINT`.
pub fn paint(app: &App, hwnd: HWND, shapes: &[Shape], pictures: &[Picture], theme: &Theme, scale: f32) { unsafe {
    let mut r = RECT::default();
    let _ = GetClientRect(hwnd, &mut r);
    let mut ps = PAINTSTRUCT::default();
    let screen = BeginPaint(hwnd, &mut ps);
    let drawn = app.canvas.shapes(shapes, pictures, &app.fonts, theme, r.right.max(1) as u32, r.bottom.max(1) as u32, scale).and_then(|p| bitmap(&p));
    match drawn {
        Ok(b) => {
            let dc = CreateCompatibleDC(Some(screen));
            let old = SelectObject(dc, b.into());
            let _ = BitBlt(screen, 0, 0, r.right, r.bottom, Some(dc), 0, 0, SRCCOPY);
            SelectObject(dc, old);
            let _ = DeleteDC(dc);
            let _ = DeleteObject(b.into());
        }
        Err(e) => eprintln!("drawing failed: {e}"),
    }
    let _ = EndPaint(hwnd, &ps);
} }

/// The mouse in a window.
pub fn mouse(hwnd: HWND) -> (f32, f32) { unsafe {
    let mut p = POINT::default();
    let _ = GetCursorPos(&mut p);
    let _ = ScreenToClient(hwnd, &mut p);
    (p.x as f32 + 0.5, p.y as f32 + 0.5)
} }
/// Answers `WM_CTLCOLOREDIT`.
pub fn field_colors(w: WPARAM, shade: &Shade) -> LRESULT { colors(w, shade.ink, shade.back) }
pub fn colors(w: WPARAM, ink: u32, back: u32) -> LRESULT { unsafe {
    let bgr = |c: u32| COLORREF((c & 0xff) << 16 | (c & 0xff00) | c >> 16);
    let dc = HDC(w.0 as *mut _);
    SetTextColor(dc, bgr(ink));
    SetBkColor(dc, bgr(back));
    SetDCBrushColor(dc, bgr(back));
    LRESULT(GetStockObject(DC_BRUSH).0 as isize)
} }
