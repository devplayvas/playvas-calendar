//! The folder in Google Drive that only this program sees, and how the user lets the program in.
//! The user signs in with a browser, so the program never sees a password. What it gets is good for that folder only.
//! `Web` does what goes over the network. Nothing here writes anything secret down.
use super::*;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Only the folder of this program. No other file in the drive can be seen.
pub const SCOPE: &str = "https://www.googleapis.com/auth/drive.appdata";
const SIGN_IN: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN: &str = "https://oauth2.googleapis.com/token";
const API: &str = "https://www.googleapis.com/";
const FILES: &str = "https://www.googleapis.com/drive/v3/files";
const UPLOAD: &str = "https://www.googleapis.com/upload/drive/v3/files";
const ABOUT: &str = "https://www.googleapis.com/drive/v3/about?fields=user(emailAddress,permissionId)";
/// Larger ones are sent in two steps.
const SMALL: usize = 5_000_000;
/// Answers that are not files are not longer than this.
const TEXT: u64 = 8 << 20;
/// So many times something is tried again when Google is busy.
const TRIES: u32 = 3;
/// Pages of the list, with a thousand files each.
const PAGES: usize = 50;

pub struct Ask<'a> { pub method: &'static str, pub url: &'a str, pub token: Option<&'a str>, /// Type of the body.
    pub kind: Option<&'a str>, pub body: &'a [u8], /// Bytes of the answer that are wanted.
    pub most: u64 }
/// `body` has one byte more than was wanted when there is more.
#[derive(Default)]
pub struct Reply { pub status: u16, pub location: Option<String>, pub body: Vec<u8> }
pub trait Web {
    /// Only what never arrived is an error. An answer that was cut off is one too.
    fn ask(&self, a: &Ask) -> std::result::Result<Reply, String>;
    fn wait(&self, ms: u64) { std::thread::sleep(Duration::from_millis(ms)) }
}
/// What Google knows the program by. For programs on a computer the second part is not a secret.
#[derive(Clone)]
pub struct Client { pub id: String, pub secret: String }

/// Who has signed in.
#[derive(Clone, PartialEq, Eq)]
pub struct Account { pub email: String, /// Stays the same when the address is changed.
    pub id: String, refresh: String }
impl Account {
    /// To be kept, but never as it is.
    pub fn to_bytes(&self) -> Vec<u8> { json!({ "email": self.email, "id": self.id, "refresh": self.refresh }).to_string().into_bytes() }
    pub fn from_bytes(b: &[u8]) -> Option<Account> {
        let v: Value = serde_json::from_slice(b).ok()?;
        let s = |k: &str| v[k].as_str().map(String::from);
        Some(Account { email: s("email")?, id: s("id").filter(|i| !i.is_empty())?, refresh: s("refresh").filter(|r| !r.is_empty())? })
    }
}

/// One attempt to sign in. Whoever answers has to know `state`, and only the one who asked knows `verifier`.
pub struct Attempt { state: String, verifier: String, port: u16 }
#[derive(Debug, PartialEq, Eq)]
pub enum Come { Code(String), Refused }
impl Attempt {
    pub fn new(random: &[u8; 64], port: u16) -> Attempt { Attempt { state: base64(&random[..32]), verifier: base64(&random[32..]), port } }
    fn back(&self) -> String { format!("http://127.0.0.1:{}", self.port) }
    /// What the browser opens. `email` = who signed in before.
    pub fn address(&self, client: &Client, sha256: impl Fn(&[u8]) -> [u8; 32], email: Option<&str>) -> String {
        let challenge = base64(&sha256(self.verifier.as_bytes()));
        let back = self.back();
        let mut all = vec![("client_id", client.id.as_str()), ("redirect_uri", &back), ("response_type", "code"), ("scope", SCOPE), ("code_challenge", &challenge), ("code_challenge_method", "S256"), ("state", &self.state)];
        if let Some(e) = email { all.push(("login_hint", e)) }
        format!("{SIGN_IN}?{}", form(&all))
    }
    /// Reads what the browser asks this computer for. `None` = it has nothing to do with this attempt.
    pub fn read(&self, request: &str) -> Option<Come> {
        let path = request.lines().next()?.strip_prefix("GET ")?.strip_suffix(" HTTP/1.1")?;
        let all: HashMap<String, String> = path.strip_prefix("/?")?.split('&').filter_map(|p| { let (k, v) = p.split_once('=')?; Some((plain(k)?, plain(v)?)) }).collect();
        if all.get("state") != Some(&self.state) { return None }
        match (all.get("code"), all.contains_key("error")) { (Some(c), false) if !c.is_empty() => Some(Come::Code(c.clone())), _ => Some(Come::Refused) }
    }
    /// Turns the code into an account. `SignIn` = the user did not allow what is needed.
    pub fn finish(&self, web: &dyn Web, client: &Client, code: &str) -> Reach<Account> {
        let v = token(web, &[("client_id", &client.id), ("client_secret", &client.secret), ("code", code), ("code_verifier", &self.verifier), ("grant_type", "authorization_code"), ("redirect_uri", &self.back())])?;
        // The user can leave it out
        if !v["scope"].as_str().is_some_and(|s| s.split(' ').any(|s| s == SCOPE)) { return Err(Fail::SignIn) }
        let (Some(access), Some(refresh)) = (v["access_token"].as_str(), v["refresh_token"].as_str()) else { return Err(Fail::Away("nothing to stay signed in with".into())) };
        let r = web.ask(&Ask { method: "GET", url: ABOUT, token: Some(access), kind: None, body: &[], most: TEXT }).map_err(Fail::Away)?;
        if r.status != 200 { return Err(wrong(&r)) }
        let v: Value = serde_json::from_slice(&r.body).unwrap_or_default();
        let s = |k: &str| v["user"][k].as_str().unwrap_or_default().to_string();
        Some(Account { email: s("emailAddress"), id: s("permissionId"), refresh: refresh.into() }).filter(|a| !a.id.is_empty()).ok_or_else(|| Fail::Away("nobody has signed in".into()))
    }
}
/// Asks for something to get in with.
fn token(web: &dyn Web, all: &[(&str, &str)]) -> Reach<Value> {
    let body = form(all);
    let mut turn = 0;
    loop {
        let r = web.ask(&Ask { method: "POST", url: TOKEN, token: None, kind: Some("application/x-www-form-urlencoded"), body: body.as_bytes(), most: TEXT }).map_err(Fail::Away)?;
        let v: Value = serde_json::from_slice(&r.body).unwrap_or_default();
        match (r.status, v["error"].as_str()) {
            (200, _) => return Ok(v),
            (_, Some("invalid_grant" | "admin_policy_enforced" | "unauthorized_client")) => return Err(Fail::SignIn),
            (429 | 500.., _) if turn < TRIES => { web.wait(1000 << turn); turn += 1 }
            (status, why) => return Err(Fail::Away(format!("signing in: {status} {}", word(why.unwrap_or_default())))),
        }
    }
}

/// An account that is used. What is kept here is gone when the program ends.
pub struct Session { client: Client, pub account: Account, access: Mutex<Option<(String, Instant)>>, /// The files by their names. Two can have the same one.
    ids: Mutex<HashMap<String, Vec<String>>> }
fn open<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
impl Session {
    pub fn new(client: Client, account: Account) -> Session { Session { client, account, access: Mutex::default(), ids: Mutex::default() } }
    fn access(&self, web: &dyn Web) -> Reach<String> {
        let mut a = open(&self.access);
        if let Some((t, until)) = &*a && Instant::now() < *until { return Ok(t.clone()) }
        *a = None;
        let v = token(web, &[("client_id", &self.client.id), ("client_secret", &self.client.secret), ("grant_type", "refresh_token"), ("refresh_token", &self.account.refresh)])?;
        let t = v["access_token"].as_str().ok_or_else(|| Fail::Away("nothing to get in with".into()))?;
        // A little earlier than it ends
        let lasts = Duration::from_secs(v["expires_in"].as_u64().unwrap_or(0).min(86_400).saturating_sub(60));
        *a = Some((t.into(), Instant::now() + lasts));
        Ok(t.into())
    }
}

/// For one time that everything is brought together.
pub struct Drive<'a> { web: &'a dyn Web, session: &'a Session, /// Removing can wait. Once it has not worked nothing more is removed.
    tired: std::cell::Cell<bool> }
impl<'a> Drive<'a> {
    pub fn new(web: &'a dyn Web, session: &'a Session) -> Drive<'a> { Drive { web, session, tired: Default::default() } }
    /// Answers that say that something is wrong with this one file are left to the caller.
    fn ask(&self, method: &'static str, url: &str, kind: Option<&str>, body: &[u8], most: u64) -> Reach<Reply> {
        let (mut turn, mut renewed) = (0, false);
        loop {
            let access = self.session.access(self.web)?;
            let r = self.web.ask(&Ask { method, url, token: Some(&access), kind, body, most }).map_err(Fail::Away)?;
            if r.status == 401 {
                if renewed { return Err(Fail::SignIn) }
                renewed = true;
                *open(&self.session.access) = None;
                continue;
            }
            let why = reason(&r);
            if r.status == 429 || r.status >= 500 || matches!(why.as_str(), "rateLimitExceeded" | "userRateLimitExceeded") {
                if turn == TRIES { return Err(wrong(&r)) }
                self.web.wait(1000 << turn);
                turn += 1;
                continue;
            }
            return match wrong(&r) { e @ (Fail::SignIn | Fail::Full) => Err(e), _ => Ok(r) };
        }
    }
    fn ids(&self, name: &str) -> Vec<String> { open(&self.session.ids).get(name).cloned().unwrap_or_default() }
}
impl Place for Drive<'_> {
    fn list(&self) -> Reach<Vec<String>> {
        let mut ids: HashMap<String, Vec<String>> = HashMap::new();
        let mut page = String::new();
        for _ in 0..PAGES {
            let mut url = format!("{FILES}?spaces=appDataFolder&pageSize=1000&fields=nextPageToken,incompleteSearch,files(id,name)");
            if !page.is_empty() { url += &format!("&{}", form(&[("pageToken", &page)])) }
            let r = self.ask("GET", &url, None, &[], TEXT)?;
            if r.status != 200 { return Err(wrong(&r)) }
            // A part of the list must not look like all of it
            let v: Value = serde_json::from_slice(&r.body).map_err(|_| Fail::Away("the list cannot be read".into()))?;
            let Some(files) = v["files"].as_array().filter(|_| v["incompleteSearch"] != json!(true)) else { return Err(Fail::Away("the list is not complete".into())) };
            for f in files {
                let (Some(id), Some(name)) = (f["id"].as_str().filter(|i| is_id(i)), f["name"].as_str()) else { continue };
                if parse(name).is_some() || is_picture(name) { let all = ids.entry(name.into()).or_default(); if !all.iter().any(|i| i == id) { all.push(id.into()) } }
            }
            match v["nextPageToken"].as_str() {
                Some(p) if !p.is_empty() => page = p.into(),
                _ => { let names = ids.keys().cloned().collect(); *open(&self.session.ids) = ids; return Ok(names) }
            }
        }
        Err(Fail::Away("the list does not end".into()))
    }
    fn get(&self, name: &str) -> Reach<Option<Vec<u8>>> {
        for id in self.ids(name) {
            let r = self.ask("GET", &format!("{FILES}/{id}?alt=media"), None, &[], LARGEST)?;
            if r.status == 200 { return Ok(Some(r.body).filter(|b| b.len() as u64 <= LARGEST)) }
            eprintln!("{name}: {}", r.status);
        }
        Ok(None)
    }
    fn put(&self, name: &str, data: &[u8]) -> Reach<()> {
        if parse(name).is_none() && !is_picture(name) { return Err(Fail::Away(format!("not a name: {name}"))) }
        if !self.ids(name).is_empty() { return Err(Fail::Away("there is one with this name".into())) }
        const JSON: &str = "application/json; charset=UTF-8";
        let about = json!({ "name": name, "parents": ["appDataFolder"] }).to_string();
        let r = if data.len() < SMALL {
            // Something that is not in the file
            let line = (0..).map(|n| format!("playvas-{n:08}")).find(|l| !data.windows(l.len()).any(|w| w == l.as_bytes())).unwrap_or_default();
            let mut body = format!("--{line}\r\nContent-Type: {JSON}\r\n\r\n{about}\r\n--{line}\r\nContent-Type: application/octet-stream\r\n\r\n").into_bytes();
            body.extend_from_slice(data);
            body.extend_from_slice(format!("\r\n--{line}--\r\n").as_bytes());
            self.ask("POST", &format!("{UPLOAD}?uploadType=multipart&fields=id"), Some(&format!("multipart/related; boundary={line}")), &body, TEXT)?
        } else {
            let r = self.ask("POST", &format!("{UPLOAD}?uploadType=resumable&fields=id"), Some(JSON), about.as_bytes(), TEXT)?;
            if r.status != 200 { return Err(wrong(&r)) }
            // What lets the program in goes to nobody else
            let to = r.location.filter(|l| l.starts_with(API)).ok_or_else(|| Fail::Away("no place to send it to".into()))?;
            self.ask("PUT", &to, Some("application/octet-stream"), data, TEXT)?
        };
        if !matches!(r.status, 200 | 201) { return Err(wrong(&r)) }
        let v: Value = serde_json::from_slice(&r.body).unwrap_or_default();
        if let Some(id) = v["id"].as_str().filter(|i| is_id(i)) { open(&self.session.ids).insert(name.into(), vec![id.into()]); }
        Ok(())
    }
    fn remove(&self, name: &str) -> Reach<()> {
        if self.tired.get() { return Err(Fail::Away("later".into())) }
        for id in self.ids(name) {
            let r = self.ask("DELETE", &format!("{FILES}/{id}"), None, &[], TEXT).inspect_err(|_| self.tired.set(true))?;
            if !matches!(r.status, 200..=299 | 404) { return Err(wrong(&r)) }
        }
        open(&self.session.ids).remove(name);
        Ok(())
    }
}

/// Why something was refused, in a word.
fn reason(r: &Reply) -> String {
    if r.status < 400 { return String::new() }
    let v: Value = serde_json::from_slice(&r.body).unwrap_or_default();
    word(v["error"]["errors"][0]["reason"].as_str().or(v["error"]["status"].as_str()).unwrap_or_default())
}
fn wrong(r: &Reply) -> Fail {
    let why = reason(r);
    match (r.status, why.as_str()) {
        (401, _) | (403, "insufficientPermissions" | "authError" | "domainPolicy") => Fail::SignIn,
        (403, "storageQuotaExceeded") => Fail::Full,
        _ => Fail::Away(format!("{} {why}", r.status)),
    }
}
/// Only what can be a word, so that nothing else gets into a message.
fn word(s: &str) -> String { s.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(60).collect() }
fn is_id(s: &str) -> bool { !s.is_empty() && s.len() <= 200 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') }

/// For addresses, without what would fill it up.
fn base64(b: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    b.chunks(3).flat_map(|c| {
        let n = c.iter().fold(0u32, |n, b| n << 8 | *b as u32) << (8 * (3 - c.len()));
        (0..=c.len()).map(move |i| SIGNS[(n >> (18 - 6 * i) & 63) as usize] as char)
    }).collect()
}
fn form(all: &[(&str, &str)]) -> String {
    let coded = |s: &str| s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>();
    all.iter().map(|(k, v)| format!("{k}={}", coded(v))).collect::<Vec<_>>().join("&")
}
/// The other way round. `None` = it is not text.
fn plain(s: &str) -> Option<String> {
    let mut out = Vec::new();
    let mut b = s.bytes();
    while let Some(c) = b.next() {
        out.push(match c { b'+' => b' ', b'%' => { let mut hex = || (b.next()? as char).to_digit(16); (hex()? * 16 + hex()?) as u8 } c => c })
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn words_for_addresses() {
        for (a, b) in [("", ""), ("f", "Zg"), ("fo", "Zm8"), ("foo", "Zm9v"), ("foob", "Zm9vYg"), ("fooba", "Zm9vYmE"), ("foobar", "Zm9vYmFy")] { assert_eq!(base64(a.as_bytes()), b) }
        assert_eq!(base64(&[0xfb, 0xff, 0xfe]), "-__-");
        // The example of RFC 7636
        assert_eq!(base64(&[19, 211, 30, 150, 26, 26, 216, 236, 47, 22, 177, 12, 76, 152, 46, 8, 118, 168, 120, 173, 109, 241, 68, 86, 110, 225, 137, 74, 203, 112, 249, 195]), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert_eq!(form(&[("a", "가 &=/~"), ("b", "")]), "a=%EA%B0%80%20%26%3D%2F~&b=");
        for t in ["가 &=/~+%", "", "4/0Ab_x-y"] { assert_eq!(plain(&form(&[("", t)])[1..]).as_deref(), Some(t)) }
        for t in ["%", "%4", "%zz", "%ff", "%+1"] { assert_eq!(plain(t), None, "{t}") }
    }
}
