//! Fetches the files of a free typeface once it was chosen.
use crate::{google::sha256, web::Net};
use playvas_calendar_core::typeface::{File, SOURCE, TYPEFACES};
use playvas_calendar_store::sync::google::{Ask, Web};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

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
        let all = || -> Result<(), String> {
            std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
            let net = Net::new().map_err(|e| e.to_string())?;
            for f in TYPEFACES[n].files {
                let to = folder.join(f.name());
                if std::fs::metadata(&to).is_ok_and(|m| m.len() == f.size as u64) { continue }
                let data = get(&net, f)?;
                // Only what is known to be that file
                if data.len() != f.size as usize || hex(&data) != f.sha256 { return Err("another file came".into()) }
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

fn get(net: &Net, f: &File) -> Result<Vec<u8>, String> {
    let r = net.ask(&Ask { method: "GET", url: &format!("https://{SOURCE}/{}", f.at), token: None, kind: None, body: &[], most: f.size as u64 })?;
    if r.status == 200 { Ok(r.body) } else { Err(format!("status {}", r.status)) }
}
fn hex(data: &[u8]) -> String { sha256(data).map_or(String::new(), |h| h.iter().map(|b| format!("{b:02x}")).collect()) }
