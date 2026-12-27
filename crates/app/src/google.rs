//! Signing in to Google with the browser, and keeping what comes of it on this computer only.
use crate::web::{self, Net};
use playvas_calendar_store::sync::{Fail, Reach, google::*};
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Security::Cryptography::*;
use windows::core::*;

/// How long the browser may take. The user may have to look for a telephone.
const PATIENCE: Duration = Duration::from_secs(10 * 60);
/// Longer requests are not from there.
const LONGEST: usize = 16 << 10;
/// Connections that are open at once. Browsers open some without asking for anything.
const LINES: usize = 16;

/// What Google knows this program by. It comes from the one who builds it. Without it there is no Google Drive.
pub fn client() -> Option<Client> {
    let (id, secret) = (option_env!("PLAYVAS_CALENDAR_GOOGLE_CLIENT_ID")?, option_env!("PLAYVAS_CALENDAR_GOOGLE_CLIENT_SECRET")?);
    (!id.is_empty() && !secret.is_empty()).then(|| Client { id: id.into(), secret: secret.into() })
}
pub fn sha256(data: &[u8]) -> Result<[u8; 32]> { let mut out = [0u8; 32]; unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut out) }.ok()?; Ok(out) }

/// The file of the account. Only this user of this computer can read it.
fn file(folder: &Path) -> PathBuf { folder.join("google.bin") }
const MARK: &[u8] = b"Playvas Calendar, Google Drive";
fn guard(data: &[u8], shut: bool) -> Result<Vec<u8>> { unsafe {
    let blob = |b: &[u8]| CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr().cast_mut() };
    let (from, mark, mut to) = (blob(data), blob(MARK), CRYPT_INTEGER_BLOB::default());
    if shut { CryptProtectData(&from, None, Some(&mark), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to)? }
    else { CryptUnprotectData(&from, None, Some(&mark), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to)? }
    let out = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
    std::ptr::write_bytes(to.pbData, 0, to.cbData as usize);
    LocalFree(Some(HLOCAL(to.pbData.cast())));
    Ok(out)
} }
pub fn read(folder: &Path) -> Option<Account> { Account::from_bytes(&guard(&std::fs::read(file(folder)).ok()?, false).inspect_err(|e| eprintln!("account not read: {e}")).ok()?) }
pub fn keep(folder: &Path, a: &Account) -> std::result::Result<(), String> {
    let data = guard(&a.to_bytes(), true).map_err(|e| e.to_string())?;
    let part = file(folder).with_extension("part");
    std::fs::write(&part, data).and_then(|_| std::fs::rename(&part, file(folder))).map_err(|e| { let _ = std::fs::remove_file(&part); e.to_string() })
}
/// Whether it is gone afterwards.
pub fn forget(folder: &Path) -> bool { match std::fs::remove_file(file(folder)) { Ok(()) => true, Err(e) => e.kind() == ErrorKind::NotFound } }

/// `None` = the user did not go on with it.
pub type Signed = Option<Reach<Account>>;
/// Someone is about to sign in with the browser.
pub struct Signing { stop: Arc<AtomicBool>, answer: Arc<Mutex<Option<Signed>>> }
impl Signing {
    /// Opens the browser with `show`, and waits for it on another thread. `ready` is called there. `fits` = whether it may be this account.
    pub fn begin(client: Client, email: Option<&str>, fits: impl Fn(&Account) -> bool + Send + 'static, show: impl FnOnce(&str) -> bool, ready: impl FnOnce() + Send + 'static) -> std::result::Result<Signing, String> {
        let line = TcpListener::bind(("127.0.0.1", 0)).and_then(|l| { l.set_nonblocking(true)?; Ok(l) }).map_err(|e| e.to_string())?;
        let port = line.local_addr().map_err(|e| e.to_string())?.port();
        let mut random = [0u8; 64];
        unsafe { BCryptGenRandom(None, &mut random, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok().map_err(|e| e.to_string())?;
        let attempt = Attempt::new(&random, port);
        // Without it nobody could be sure who answers
        sha256(b"").map_err(|e| e.to_string())?;
        let address = attempt.address(&client, |v| sha256(v).unwrap_or_default(), email);
        let (stop, answer) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(None)));
        let s = Signing { stop: stop.clone(), answer: answer.clone() };
        let test = web::TEST.is_some().then(|| address.clone());
        std::thread::Builder::new().name("sign in".into()).spawn(move || {
            // No browser is needed for a test
            if let Some(a) = test { std::thread::spawn(move || Net::new().map(|n| n.ask(&Ask { method: "GET", url: &a, token: None, kind: None, body: &[], most: 1 << 16 }).map(|_| ()))); }
            let r = wait(&line, &attempt, &client, &fits, &stop);
            if let Ok(mut a) = answer.lock() { *a = Some(r) }
            ready();
        }).map_err(|e| e.to_string())?;
        if web::TEST.is_none() && !show(&address) { s.stop(); return Err("브라우저를 열 수 없음".into()) }
        Ok(s)
    }
    pub fn stop(&self) { self.stop.store(true, Ordering::Relaxed) }
    pub fn answer(&self) -> Option<Signed> { self.answer.lock().ok()?.take() }
}
fn wait(line: &TcpListener, attempt: &Attempt, client: &Client, fits: &dyn Fn(&Account) -> bool, stop: &AtomicBool) -> Signed {
    let begun = Instant::now();
    let mut open: Vec<(TcpStream, Vec<u8>)> = Vec::new();
    while !stop.load(Ordering::Relaxed) && begun.elapsed() < PATIENCE {
        while let Ok((s, _)) = line.accept() { if s.set_nonblocking(true).is_ok() { if open.len() == LINES { open.remove(0); } open.push((s, Vec::new())) } }
        let mut n = 0;
        while n < open.len() {
            let (s, have) = &mut open[n];
            let mut part = [0u8; 4096];
            let ended = match s.read(&mut part) { Ok(0) => true, Ok(l) => { have.extend_from_slice(&part[..l]); have.len() > LONGEST } Err(e) => e.kind() != ErrorKind::WouldBlock };
            if ended { open.remove(n); continue }
            if !have.windows(4).any(|w| w == b"\r\n\r\n") { n += 1; continue }
            let (mut s, have) = open.remove(n);
            match attempt.read(&String::from_utf8_lossy(&have)) {
                None => say(&mut s, "404 Not Found", ""),
                Some(Come::Refused) => { say(&mut s, "200 OK", "연결 안 됨"); return None }
                Some(Come::Code(code)) => {
                    let r = Net::new().map_err(|e| Fail::Away(e.to_string())).and_then(|n| attempt.finish(&n, client, &code));
                    // It was given up meanwhile
                    if stop.load(Ordering::Relaxed) { say(&mut s, "200 OK", "연결 안 됨"); return None }
                    say(&mut s, "200 OK", if r.as_ref().is_ok_and(fits) { "연결됨" } else { "연결 안 됨" });
                    return Some(r);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    None
}
/// Shows a word in the browser.
fn say(s: &mut TcpStream, status: &str, word: &str) {
    let page = if word.is_empty() { String::new() } else { format!("<!doctype html><html lang=ko><meta charset=utf-8><meta name=viewport content='width=device-width'><title>Playvas Calendar</title><style>body{{margin:0;height:100vh;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:8px;font:15px 'Segoe UI','Malgun Gothic',sans-serif;background:#f4f6f8;color:#5b6670}}b{{font-size:28px;color:#17202a}}</style><b>{word}</b>Playvas Calendar") };
    let _ = s.set_nonblocking(false);
    let _ = s.set_write_timeout(Some(Duration::from_secs(2)));
    let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'\r\nConnection: close\r\n\r\n{page}", page.len());
    let _ = s.flush();
}
