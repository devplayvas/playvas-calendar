//! Entry window of one day: one line per entry, saved when it closes.
use crate::app::{App, app};
use playvas_calendar_core::{date::Date, note, place::{self, Area}};
use playvas_calendar_render::{FONT_BOLD, FONT_REGULAR, PALETTE};
use playvas_calendar_store::{COLOR, Entry, match_lines};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Dwm::*, Gdi::*};
use windows::Win32::System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetTickCount64};
use windows::Win32::UI::{Controls::*, Input::Ime::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*};
use windows::core::*;

const CLASS: PCWSTR = w!("PlayvasCalendarEditor");
const DONE: u32 = WM_APP + 3;
const SIZE: (f32, f32) = (392.0, 224.0);
const HEAD: f32 = 30.0;
const FOOT: f32 = 34.0;
/// Column with what was recognised in each line.
const SIDE: f32 = 84.0;
const INK: u32 = 0x1c2430;
const SUB: u32 = 0x64707f;
const ACCENT: u32 = 0x0b7a63;
const WEEKDAYS: [&str; 7] = ["일", "월", "화", "수", "목", "금", "토"];

struct Editor {
    hwnd: HWND,
    text: HWND,
    date: Date,
    scale: f32,
    /// Entries as they were last saved, to find the colour of a line
    saved: RefCell<Vec<Entry>>,
    closing: Cell<bool>,
    /// The text control handles its own messages here
    before: WNDPROC,
    loaded: [HANDLE; 2],
    font: HFONT, bold: HFONT, small: HFONT, symbols: HFONT, cross: HFONT,
}
thread_local! { static OPEN: RefCell<Option<Rc<Editor>>> = const { RefCell::new(None) }; }
fn current() -> Option<Rc<Editor>> { OPEN.with(|o| o.borrow().clone()) }

#[derive(Clone, Copy, PartialEq)]
enum Part { Close, Todo, Remove, Color(u8) }

pub fn register(instance: HINSTANCE) { unsafe {
    RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(editor_proc), hInstance: instance, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), lpszClassName: CLASS, ..Default::default() });
} }

/// Opens next to the cell. `line` = the entry the cursor goes to, otherwise a new line at the end.
pub fn open(app: &App, date: Date, line: Option<usize>, cell: Area, scale: f32) -> Result<()> { unsafe {
    if !close() { return Ok(()) }
    let saved = app.store.borrow().range(date, date).map_err(|e| Error::new(E_FAIL, e.to_string()))?;
    let px = |v: f32| (v * scale).round() as i32;
    let (w, h) = (px(SIZE.0), px(SIZE.1));
    let gap = px(4.0);
    let work = place::home(cell, &crate::system::work_areas());
    // To the right of the cell, or to the left when there is no room
    let x = if cell.right() + gap + w <= work.right() { cell.right() + gap } else { cell.x - gap - w };
    let x = x.min(work.right() - w).max(work.x);
    let y = cell.y.min(work.bottom() - h).max(work.y);
    let instance = GetModuleHandleW(None)?.into();
    let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, CLASS, w!("Playvas Calendar"), WS_POPUP | WS_CLIPCHILDREN, x, y, w, h, None, None, Some(instance), None)?;
    let corner = DWMWCP_ROUND;
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as *const _, size_of_val(&corner) as u32);
    let style = WS_CHILD | WS_VISIBLE | WINDOW_STYLE((ES_MULTILINE | ES_AUTOVSCROLL) as u32);
    let mut lines: Vec<String> = saved.iter().map(|s| note::format(&s.line)).collect();
    let line = line.filter(|n| *n < lines.len());
    if line.is_none() && !lines.is_empty() { lines.push(String::new()) }
    // A window that is not filled in must never be saved: it is only registered below, once it has its text
    let text = CreateWindowExW(Default::default(), w!("EDIT"), None, style, px(11.0), px(HEAD + 8.0), px(SIZE.0 - 11.0 - SIDE - 14.0), px(SIZE.1 - HEAD - FOOT - 14.0), Some(hwnd), None, Some(instance), None)
        .and_then(|t| SetWindowTextW(t, &HSTRING::from(lines.join("\r\n"))).map(|_| t))
        .inspect_err(|_| { let _ = DestroyWindow(hwnd); })?;
    let load = |data: &[u8]| { let n = 0u32; AddFontMemResourceEx(data.as_ptr().cast(), data.len() as u32, None, &n) };
    let loaded = [load(FONT_REGULAR), load(FONT_BOLD)];
    let font = |name: &str, size: f32, weight: i32| {
        let mut f = LOGFONTW { lfHeight: -px(size), lfWeight: weight, lfCharSet: DEFAULT_CHARSET, lfQuality: CLEARTYPE_QUALITY, ..Default::default() };
        for (to, from) in f.lfFaceName.iter_mut().zip(name.encode_utf16()) { *to = from }
        CreateFontIndirectW(&f)
    };
    let before = std::mem::transmute::<isize, WNDPROC>(SetWindowLongPtrW(text, GWLP_WNDPROC, text_proc as *const () as isize));
    let e = Rc::new(Editor {
        hwnd, text, date, scale, saved: RefCell::new(saved), closing: Cell::new(false), before, loaded,
        font: font("Pretendard", 14.0, 400), bold: font("Pretendard", 12.0, 700), small: font("Pretendard", 11.0, 400), symbols: font(&app.symbols(), 14.0, 400), cross: font(&app.symbols(), 10.0, 400),
    });
    OPEN.with(|o| *o.borrow_mut() = Some(e.clone()));
    e.send(WM_SETFONT, e.font.0 as usize, 0);
    e.send(EM_LIMITTEXT, 20_000, 0);
    let upto = line.map_or(lines.len(), |n| n + 1);
    let end = lines[..upto].iter().map(|l| l.encode_utf16().count() + 2).sum::<usize>().saturating_sub(2);
    e.send(EM_SETSEL, end, end as isize);
    e.send(EM_SCROLLCARET, 0, 0);
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = SetForegroundWindow(hwnd);
    let _ = SetFocus(Some(text));
    Ok(())
} }

/// Saves and closes. `false` when saving failed; the window then stays open with its text.
pub fn close() -> bool {
    let Some(e) = current() else { return true };
    if e.closing.replace(true) { return false }
    if !e.save() { e.closing.set(false); return false }
    OPEN.with(|o| o.borrow_mut().take());
    unsafe {
        let _ = DestroyWindow(e.hwnd);
        for f in [e.font, e.bold, e.small, e.symbols, e.cross] { let _ = DeleteObject(f.into()); }
        for f in e.loaded { let _ = RemoveFontMemResourceEx(f); }
    }
    true
}

impl Editor {
    fn px(&self, v: f32) -> i32 { (v * self.scale).round() as i32 }
    fn send(&self, msg: u32, w: usize, l: isize) -> isize { unsafe { SendMessageW(self.text, msg, Some(WPARAM(w)), Some(LPARAM(l))).0 } }
    fn content(&self) -> Vec<u16> { unsafe {
        let mut buffer = vec![0u16; GetWindowTextLengthW(self.text) as usize + 1];
        let n = GetWindowTextW(self.text, &mut buffer) as usize;
        buffer.truncate(n);
        buffer
    } }
    /// Position of the first character and text of every line.
    fn lines(&self) -> Vec<(usize, String)> {
        let mut at = 0;
        self.content().split(|c| *c == 10).map(|l| {
            let start = at;
            at += l.len() + 1;
            (start, String::from_utf16_lossy(l.strip_suffix(&[13]).unwrap_or(l)))
        }).collect()
    }
    fn cursor(&self) -> usize {
        let mut from = 0u32;
        self.send(EM_GETSEL, &mut from as *mut _ as usize, 0);
        from as usize
    }
    /// Line of the cursor.
    fn line(&self) -> Option<(usize, String)> { let at = self.cursor(); self.lines().into_iter().rev().find(|l| l.0 <= at) }
    /// Position of the cursor's line among the lines that become entries.
    fn entry(&self) -> Option<usize> {
        let at = self.cursor();
        let lines = self.lines();
        let n = lines.iter().rposition(|l| l.0 <= at)?;
        note::parse(&lines[n].1)?;
        Some(lines[..n].iter().filter(|l| note::parse(&l.1).is_some()).count())
    }
    fn parsed(&self) -> Vec<note::Line> { self.lines().iter().filter_map(|l| note::parse(&l.1)).collect() }
    fn color(&self) -> Option<u8> {
        let n = self.entry()?;
        let saved = self.saved.borrow();
        Some(match_lines(&saved, &self.parsed())[n].map_or(COLOR, |k| saved[k].color))
    }

    /// A Korean syllable may still be in composition.
    fn finish_syllable(&self) { unsafe {
        let ime = ImmGetContext(self.text);
        if !ime.is_invalid() { let _ = ImmNotifyIME(ime, NI_COMPOSITIONSTR, CPS_COMPLETE, 0); let _ = ImmReleaseContext(self.text, ime); }
    } }
    fn save(&self) -> bool {
        self.finish_syllable();
        if self.content().is_empty() && unsafe { GetWindowTextLengthW(self.text) } > 0 { return false }
        let Some(app) = app() else { return false };
        let lines = self.parsed();
        let ok = app.change(|s| { let changed = s.set_day(self.date, &self.saved.borrow(), &lines)?; Ok((changed, s.range(self.date, self.date)?)) });
        let Some((changed, now)) = ok else { return false };
        *self.saved.borrow_mut() = now;
        if changed { app.edited.set(unsafe { GetTickCount64() }) }
        true
    }
    fn replace(&self, from: usize, to: usize, with: &str) {
        let with = crate::system::wide(with);
        self.send(EM_SETSEL, from, to as isize);
        self.send(EM_REPLACESEL, 1, with.as_ptr() as isize);
    }

    fn parts(&self) -> Vec<(Part, RECT)> {
        let (w, h) = (self.px(SIZE.0), self.px(SIZE.1));
        let head = self.px(HEAD);
        let foot = self.px(FOOT);
        let mut all = vec![(Part::Close, RECT { left: w - self.px(34.0), top: 0, right: w, bottom: head })];
        for (i, p) in [Part::Todo, Part::Remove].into_iter().enumerate() {
            let left = self.px(6.0 + 29.0 * i as f32);
            all.push((p, RECT { left, top: h - foot, right: left + self.px(29.0), bottom: h }));
        }
        let step = self.px(19.0);
        for i in 0..7 {
            let left = w - self.px(9.0) - step * (7 - i);
            all.push((Part::Color(i as u8), RECT { left, top: h - foot, right: left + step, bottom: h }));
        }
        all
    }
    fn part(&self, x: i32, y: i32) -> Option<Part> { self.parts().into_iter().find(|(_, r)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|p| p.0) }
    fn press(&self, p: Part) {
        self.finish_syllable();
        match p {
            Part::Close => { close(); }
            Part::Todo => if let Some((at, text)) = self.line() {
                let new = note::toggle_box(&text);
                self.replace(at, at + text.encode_utf16().count(), &new);
            },
            Part::Remove => if let Some((at, text)) = self.line() {
                let end = at + text.encode_utf16().count();
                let all = self.content().len();
                // The line break after it goes too, or the one before it on the last line
                let (from, to) = if end + 2 <= all { (at, end + 2) } else { (at.saturating_sub(2), end) };
                self.replace(from, to, "");
            },
            Part::Color(c) => {
                let n = self.entry();
                if let Some(n) = n && self.save() && let Some(app) = app() {
                    let id = self.saved.borrow().get(n).map(|e| e.id.clone());
                    if let Some(id) = id && let Some(now) = app.change(|s| { s.set_color(&id, c)?; s.range(self.date, self.date) }) { *self.saved.borrow_mut() = now }
                }
            }
        }
        self.refresh();
    }
    fn refresh(&self) { unsafe { let _ = InvalidateRect(Some(self.hwnd), None, false); } }

    fn paint(&self) { unsafe {
        let mut ps = PAINTSTRUCT::default();
        let screen = BeginPaint(self.hwnd, &mut ps);
        let (w, h) = (self.px(SIZE.0), self.px(SIZE.1));
        // Drawn off screen first, so that it does not flicker while typing
        let dc = CreateCompatibleDC(Some(screen));
        let sheet = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(dc, sheet.into());
        let bgr = |c: u32| COLORREF((c & 0xff) << 16 | (c & 0xff00) | c >> 16);
        let fill = |r: RECT, c: u32| { let b = CreateSolidBrush(bgr(c)); FillRect(dc, &r, b); let _ = DeleteObject(b.into()); };
        let frame = |r: RECT, back: u32, line: u32, round: f32| {
            let (b, p) = (CreateSolidBrush(bgr(back)), CreatePen(PS_SOLID, self.px(1.0).max(1), bgr(line)));
            let (ob, op) = (SelectObject(dc, b.into()), SelectObject(dc, p.into()));
            let _ = RoundRect(dc, r.left, r.top, r.right, r.bottom, self.px(round), self.px(round));
            SelectObject(dc, ob); SelectObject(dc, op);
            let _ = DeleteObject(b.into()); let _ = DeleteObject(p.into());
        };
        let write = |text: &str, mut r: RECT, font: HFONT, c: u32, how: DRAW_TEXT_FORMAT| -> i32 {
            let mut t: Vec<u16> = text.encode_utf16().collect();
            SelectObject(dc, font.into());
            SetTextColor(dc, bgr(c));
            let mut size = r;
            DrawTextW(dc, &mut t, &mut size, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
            DrawTextW(dc, &mut t, &mut r, how | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
            size.right - size.left
        };
        SetBkMode(dc, TRANSPARENT);
        fill(RECT { left: 0, top: 0, right: w, bottom: h }, 0xffffff);
        let head = RECT { left: 0, top: 0, right: w, bottom: self.px(HEAD) };
        fill(head, 0xeef1f5);
        fill(RECT { left: 0, top: h - self.px(FOOT), right: w, bottom: h - self.px(FOOT) + self.px(1.0).max(1) }, 0xe3e7ec);
        let (_, m, d) = self.date.ymd();
        let holiday = playvas_calendar_core::holiday::name_of(self.date);
        let red = holiday.is_some() || self.date.is_weekend();
        let mut r = RECT { left: self.px(11.0), ..head };
        r.left += write(&format!("{m}월 {d}일 {}", WEEKDAYS[self.date.weekday() as usize]), r, self.bold, if red { 0xc0301f } else { INK }, DT_LEFT) + self.px(7.0);
        if let Some(name) = holiday { write(&name, RECT { right: w - self.px(36.0), ..r }, self.small, 0xc0301f, DT_LEFT | DT_END_ELLIPSIS); }
        let color = self.color();
        for (p, r) in self.parts() {
            match p {
                Part::Close => { write("\u{E8BB}", r, self.cross, SUB, DT_CENTER); }
                Part::Todo => { write("\u{E73A}", r, self.symbols, SUB, DT_CENTER); }
                Part::Remove => { write("\u{E74D}", r, self.symbols, SUB, DT_CENTER); }
                Part::Color(c) => {
                    let k = self.px(13.0);
                    let (x, y) = ((r.left + r.right - k) / 2, (r.top + r.bottom - k) / 2);
                    let around = self.px(3.0);
                    if color == Some(c) { frame(RECT { left: x - around, top: y - around, right: x + k + around, bottom: y + k + around }, 0xffffff, INK, 5.0) }
                    frame(RECT { left: x, top: y, right: x + k, bottom: y + k }, PALETTE[c as usize], PALETTE[c as usize], 4.0);
                }
            }
        }
        // What was recognised, next to its line
        let (top, bottom) = (self.px(HEAD), h - self.px(FOOT));
        for (at, text) in self.lines() {
            let Some(l) = note::parse(&text) else { continue };
            let mut name = l.time.map(|(h, m)| format!("{h:02}:{m:02}")).unwrap_or_default();
            if l.done.is_some() { name = if name.is_empty() { "할 일".into() } else { format!("할 일 {name}") } }
            if name.is_empty() { continue }
            let y = (self.send(EM_POSFROMCHAR, at, 0) >> 16) as i16 as i32 + self.px(HEAD + 8.0) + self.px(1.0);
            let r = RECT { left: 0, top: y, right: w - self.px(11.0), bottom: y + self.px(15.0) };
            if r.top < top || r.bottom > bottom { continue }
            let mut size = RECT::default();
            let mut t: Vec<u16> = name.encode_utf16().collect();
            SelectObject(dc, self.small.into());
            DrawTextW(dc, &mut t, &mut size, DT_CALCRECT | DT_SINGLELINE);
            let r = RECT { left: r.right - size.right - self.px(14.0), ..r };
            frame(r, 0xe0f3ee, 0xe0f3ee, 5.0);
            write(&name, r, self.small, ACCENT, DT_CENTER);
        }
        let _ = BitBlt(screen, 0, 0, w, h, Some(dc), 0, 0, SRCCOPY);
        SelectObject(dc, GetStockObject(SYSTEM_FONT));
        SelectObject(dc, old);
        let _ = DeleteObject(sheet.into());
        let _ = DeleteDC(dc);
        let _ = EndPaint(self.hwnd, &ps);
    } }
}

unsafe extern "system" fn editor_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let other = || DefWindowProcW(hwnd, msg, w, l);
    let Some(e) = current().filter(|e| e.hwnd == hwnd) else { return other() };
    let point = (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32);
    match msg {
        WM_PAINT => e.paint(),
        WM_ERASEBKGND => return LRESULT(1),
        WM_CTLCOLOREDIT => {
            let dc = HDC(w.0 as *mut _);
            SetTextColor(dc, COLORREF((INK & 0xff) << 16 | (INK & 0xff00) | INK >> 16));
            return LRESULT(GetStockObject(WHITE_BRUSH).0 as isize);
        }
        WM_COMMAND if matches!((w.0 >> 16) as u32, EN_CHANGE | EN_VSCROLL) => e.refresh(),
        // The left button must not take the focus from the text
        WM_LBUTTONDOWN => if let Some(p) = e.part(point.0, point.1) { e.press(p) },
        WM_SETCURSOR if HWND(w.0 as *mut _) == hwnd => {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let _ = ScreenToClient(hwnd, &mut p);
            SetCursor(LoadCursorW(None, if e.part(p.x, p.y).is_some() { IDC_HAND } else { IDC_ARROW }).ok());
            return LRESULT(1);
        }
        WM_SETFOCUS => { let _ = SetFocus(Some(e.text)); }
        WM_ACTIVATE if w.0 & 0xffff == 0 && !e.closing.get() => { let _ = PostMessageW(Some(hwnd), DONE, WPARAM(0), LPARAM(0)); }
        DONE | WM_CLOSE => { close(); }
        _ => return other(),
    }
    LRESULT(0)
} }

unsafe extern "system" fn text_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let Some(e) = current().filter(|e| e.text == hwnd) else { return DefWindowProcW(hwnd, msg, w, l) };
    let control = || GetKeyState(VK_CONTROL.0 as i32) < 0;
    let key = VIRTUAL_KEY(w.0 as u16);
    match msg {
        WM_KEYDOWN if key == VK_ESCAPE || (key == VK_RETURN && control()) => { let _ = PostMessageW(Some(e.hwnd), DONE, WPARAM(0), LPARAM(0)); return LRESULT(0) }
        WM_KEYDOWN if key == VK_A && control() => { e.send(EM_SETSEL, 0, -1); return LRESULT(0) }
        // Characters of the keys above, which would only beep
        WM_CHAR if matches!(w.0, 1 | 27) || (w.0 == 10 && control()) => return LRESULT(0),
        _ => {}
    }
    let r = CallWindowProcW(e.before, hwnd, msg, w, l);
    // The chosen colour belongs to the line of the cursor
    if matches!(msg, WM_KEYUP | WM_LBUTTONUP | WM_MOUSEWHEEL) { e.refresh() }
    r
} }
