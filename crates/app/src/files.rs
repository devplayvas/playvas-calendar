//! Reading and writing files of other calendars.
use playvas_calendar_core::{date::Date, ics, table};
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::{MB_ERR_INVALID_CHARS, MultiByteToWideChar};
use windows::Win32::System::{Com::*, SystemInformation::GetSystemTime, Time::*};
use windows::Win32::UI::Shell::{Common::COMDLG_FILTERSPEC, *};
use windows::core::*;

/// Larger files are no calendars and no themes.
const LARGEST: u64 = 20 << 20;

fn chosen(d: &IFileDialog, owner: HWND) -> Result<Option<PathBuf>> { unsafe {
    match d.Show(Some(owner)) {
        Err(e) if e.code() == HRESULT::from_win32(ERROR_CANCELLED.0) => return Ok(None),
        r => r?,
    }
    let name = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
    let path = name.to_string();
    CoTaskMemFree(Some(name.0.cast()));
    Ok(path.ok().map(PathBuf::from))
} }
/// What a file is for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind { Calendar, Ics, Csv, Theme, Picture }
impl Kind {
    /// Name, pattern and usual ending.
    fn names(self) -> (PCWSTR, PCWSTR, PCWSTR) {
        match self {
            Kind::Calendar => (w!("달력 (*.ics, *.csv)"), w!("*.ics;*.csv"), w!("ics")),
            Kind::Ics => (w!("ICS (*.ics)"), w!("*.ics"), w!("ics")),
            Kind::Csv => (w!("CSV (*.csv)"), w!("*.csv"), w!("csv")),
            Kind::Theme => (w!("테마 (*.pvtheme)"), w!("*.pvtheme"), w!("pvtheme")),
            Kind::Picture => (w!("사진"), w!("*.jpg;*.jpeg;*.png;*.bmp;*.webp;*.heic;*.gif;*.tif;*.tiff"), w!("jpg")),
        }
    }
}
/// Asks which file to read.
pub fn ask_open(owner: HWND, kind: Kind) -> Result<Option<PathBuf>> { unsafe {
    let d: IFileDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
    let (name, pattern, _) = kind.names();
    d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: name, pszSpec: pattern }, COMDLG_FILTERSPEC { pszName: w!("모든 파일"), pszSpec: w!("*.*") }])?;
    d.SetOptions(d.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST | FOS_DONTADDTORECENT)?;
    chosen(&d, owner)
} }
/// Asks for a folder.
pub fn ask_folder(owner: HWND) -> Result<Option<PathBuf>> { unsafe {
    let d: IFileDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
    d.SetOptions(d.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_DONTADDTORECENT)?;
    chosen(&d, owner)
} }
/// Asks where to write to. Windows asks before an existing file is replaced.
pub fn ask_save(owner: HWND, name: &str, kind: Kind) -> Result<Option<PathBuf>> { unsafe {
    let d: IFileDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
    let (title, pattern, ending) = kind.names();
    d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: title, pszSpec: pattern }])?;
    d.SetDefaultExtension(ending)?;
    d.SetFileName(&HSTRING::from(name))?;
    d.SetOptions(d.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_OVERWRITEPROMPT | FOS_DONTADDTORECENT)?;
    chosen(&d, owner)
} }

/// Text of a file. Tables of older programs are not in Unicode, but in the code page for Korean.
fn text(bytes: &[u8]) -> Option<String> {
    let wide = |read: fn([u8; 2]) -> u16| String::from_utf16(&bytes[2..].chunks_exact(2).map(|b| read([b[0], b[1]])).collect::<Vec<_>>()).ok();
    match bytes {
        [0xff, 0xfe, ..] => return wide(u16::from_le_bytes),
        [0xfe, 0xff, ..] => return wide(u16::from_be_bytes),
        _ => {}
    }
    if let Ok(t) = std::str::from_utf8(bytes) { return Some(t.trim_start_matches('\u{feff}').into()) }
    unsafe {
        let n = MultiByteToWideChar(949, MB_ERR_INVALID_CHARS, bytes, None);
        let mut out = vec![0; n.max(0) as usize];
        let n = MultiByteToWideChar(949, MB_ERR_INVALID_CHARS, bytes, Some(&mut out));
        (n > 0).then(|| String::from_utf16_lossy(&out[..n as usize]))
    }
}
/// Day and minute of the day here, for a minute in UTC since 1970.
pub fn when(utc: i64) -> (Date, i64) { let m = local(utc); (Date::from_number(m.div_euclid(1440) as i32), m.rem_euclid(1440)) }
/// Local time of a minute in UTC, both counted from 1970, as it was or will be on that day.
fn local(utc: i64) -> i64 { unsafe {
    const TICKS: i64 = 600_000_000;
    const FROM_1601: i64 = 194_074_560;
    let turn = || -> Result<i64> {
        let ticks = ((utc + FROM_1601) * TICKS) as u64;
        let (mut there, mut here, mut time) = (SYSTEMTIME::default(), SYSTEMTIME::default(), FILETIME::default());
        FileTimeToSystemTime(&FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 }, &mut there)?;
        SystemTimeToTzSpecificLocalTimeEx(None, &there, &mut here)?;
        SystemTimeToFileTime(&here, &mut time)?;
        Ok((((time.dwHighDateTime as u64) << 32 | time.dwLowDateTime as u64) as i64).div_euclid(TICKS) - FROM_1601)
    };
    turn().unwrap_or(utc)
} }

/// All of a file, or why not.
pub fn bytes(path: &Path) -> std::result::Result<Vec<u8>, String> {
    let open = |e: std::io::Error| format!("파일을 열 수 없음\n{e}");
    if std::fs::metadata(path).map_err(open)?.len() > LARGEST { return Err("파일이 너무 큼".into()) }
    std::fs::read(path).map_err(open)
}
/// Reads a file, or says why not.
pub fn read(path: &Path) -> std::result::Result<ics::Read, String> {
    let bytes = bytes(path)?;
    // What it is counts, not its name
    text(&bytes).and_then(|t| ics::read(&t, &local).or_else(|| table::read(&t))).filter(|r| !r.is_empty()).ok_or("일정을 찾을 수 없음".into())
}
/// Now in UTC, as it is written into a file.
pub fn stamp() -> String { let t = unsafe { GetSystemTime() }; format!("{:04}{:02}{:02}T{:02}{:02}{:02}Z", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond) }
/// Writes next to the file first, so that a full disk leaves the old one as it is.
pub fn write(path: &Path, text: impl AsRef<[u8]>) -> std::io::Result<()> {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    let new = path.with_file_name(name);
    let done = std::fs::write(&new, text).and_then(|_| std::fs::rename(&new, path));
    if done.is_err() { let _ = std::fs::remove_file(&new); }
    done
}
