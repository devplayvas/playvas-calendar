//! Fetches the files of a free typeface once it was chosen. This is the only time that the program uses the network.
use playvas_calendar_core::typeface::{File, SOURCE, TYPEFACES};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::*;
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::Security::Cryptography::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

/// Sent to the hidden window when one has come, or has not.
pub const FETCHED: u32 = WM_APP + 5;

/// What became of the typefaces that were asked for, by their position in `TYPEFACES`.
#[derive(Clone, Default)]
pub struct Results(Arc<Mutex<Vec<(usize, bool)>>>);
impl Results { pub fn take(&self) -> Vec<(usize, bool)> { self.0.lock().map(|mut l| std::mem::take(&mut *l)).unwrap_or_default() } }

pub fn paths(folder: &Path, n: usize) -> Vec<PathBuf> { TYPEFACES[n].files.iter().map(|f| folder.join(f.name())).collect() }
/// Whether all its files are there. What they hold was checked when they came.
pub fn is_here(folder: &Path, n: usize) -> bool { TYPEFACES[n].files.iter().all(|f| std::fs::metadata(folder.join(f.name())).is_ok_and(|m| m.len() == f.size as u64)) }

/// Fetches one on a thread of its own.
pub fn begin(folder: PathBuf, n: usize, results: Results, hub: HWND) -> bool {
    let hub = hub.0 as usize;
    std::thread::Builder::new().name("fetch".into()).spawn(move || {
        let all = || -> std::result::Result<(), String> {
            std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
            for f in TYPEFACES[n].files {
                let to = folder.join(f.name());
                if std::fs::metadata(&to).is_ok_and(|m| m.len() == f.size as u64) { continue }
                let data = get(f).map_err(|e| e.to_string())?;
                // Only what is known to be that file
                if data.len() != f.size as usize || sha256(&data) != f.sha256 { return Err("another file came".into()) }
                let part = to.with_extension("part");
                std::fs::write(&part, &data).and_then(|_| std::fs::rename(&part, &to)).map_err(|e| e.to_string())?;
            }
            Ok(())
        };
        let done = all().inspect_err(|e| eprintln!("typeface not fetched: {e}")).is_ok();
        if let Ok(mut l) = results.0.lock() { l.push((n, done)) }
        unsafe { let _ = PostMessageW(Some(HWND(hub as *mut c_void)), FETCHED, WPARAM(0), LPARAM(0)); }
    }).is_ok()
}

fn sha256(data: &[u8]) -> String {
    let mut out = [0u8; 32];
    if unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut out) }.is_err() { return String::new() }
    out.iter().map(|b| format!("{b:02x}")).collect()
}

struct Handle(*mut c_void);
impl Handle { fn new(h: *mut c_void) -> Result<Handle> { if h.is_null() { Err(Error::from_thread()) } else { Ok(Handle(h)) } } }
impl Drop for Handle { fn drop(&mut self) { unsafe { let _ = WinHttpCloseHandle(self.0); } } }

fn get(f: &File) -> Result<Vec<u8>> { unsafe {
    let session = Handle::new(WinHttpOpen(w!("PlayvasCalendar"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
    WinHttpSetTimeouts(session.0, 15_000, 15_000, 15_000, 20_000)?;
    let server = Handle::new(WinHttpConnect(session.0, &HSTRING::from(SOURCE), INTERNET_DEFAULT_HTTPS_PORT, 0))?;
    let request = Handle::new(WinHttpOpenRequest(server.0, w!("GET"), &HSTRING::from(format!("/{}", f.at)), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
    WinHttpSetOption(Some(request.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_le_bytes()))?;
    WinHttpSendRequest(request.0, None, None, 0, 0, 0)?;
    WinHttpReceiveResponse(request.0, std::ptr::null_mut())?;
    let (mut status, mut size) = (0u32, 4u32);
    WinHttpQueryHeaders(request.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut status as *mut _ as *mut c_void), &mut size, std::ptr::null_mut())?;
    if status != 200 { return Err(Error::new(E_FAIL, format!("status {status}"))) }
    let mut data = vec![0u8; f.size as usize + 1];
    let mut n = 0;
    // One byte more than there should be shows that it is too long
    while n < data.len() {
        let mut read = 0;
        WinHttpReadData(request.0, data[n..].as_mut_ptr().cast(), (data.len() - n) as u32, &mut read)?;
        if read == 0 { break }
        n += read as usize;
    }
    data.truncate(n);
    Ok(data)
} }
