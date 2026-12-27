//! The folder in Google Drive, with a Google that is only made up.
use playvas_calendar_core::{date::Date, note};
use playvas_calendar_store::{Scope, Store, sync::{*, google::*}};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

const START: i64 = 1_800_000_000_000;
#[derive(Clone)]
struct File { id: String, name: String, data: Vec<u8>, /// Requests until it is in the list.
    late: u32 }
/// Checks everything that it is asked, and goes wrong now and then.
#[derive(Default)]
struct Google {
    files: RefCell<Vec<File>>, x: Cell<u64>, /// One in so many goes wrong. 0 = none.
    bad: Cell<u64>, count: Cell<u64>, /// What lets somebody in now.
    access: RefCell<String>, gone: Cell<bool>, full: Cell<bool>, page: Cell<usize>, late: Cell<u32>,
    /// Bodies that came for a file that is sent in two steps.
    waiting: RefCell<HashMap<String, String>>, /// Where such a file is to be sent.
    at: RefCell<String>, waited: Cell<u64>, asked: RefCell<Vec<String>>,
    /// The scope that the user allowed.
    scope: RefCell<String>, broken: RefCell<Option<(u16, String)>>,
}
fn google() -> Google { let g = Google::default(); g.x.set(88_172_645_463_325_252); g.page.set(1000); *g.scope.borrow_mut() = format!("openid {SCOPE}"); *g.at.borrow_mut() = "https://www.googleapis.com/upload/drive/v3/files?upload_id=".into(); g }
fn reply(status: u16, body: impl Into<Vec<u8>>) -> Reply { Reply { status, body: body.into(), location: None } }
fn refusal(status: u16, reason: &str) -> Reply { reply(status, format!(r#"{{"error":{{"errors":[{{"domain":"x","reason":"{reason}","message":"m"}}],"code":{status},"message":"m"}}}}"#)) }
impl Google {
    fn pick(&self, n: u64) -> u64 { let mut x = self.x.get(); x ^= x << 13; x ^= x >> 7; x ^= x << 17; self.x.set(x); x % n }
    fn fails(&self) -> bool { self.bad.get() > 0 && self.pick(self.bad.get()) == 0 }
    fn next(&self) -> u64 { self.count.set(self.count.get() + 1); self.count.get() }
    fn keep(&self, about: &str, data: &[u8]) -> String {
        let v: serde_json::Value = serde_json::from_str(about).unwrap();
        assert_eq!(v["parents"], serde_json::json!(["appDataFolder"]));
        let id = format!("id-{}_x", self.next());
        self.files.borrow_mut().push(File { id: id.clone(), name: v["name"].as_str().unwrap().into(), data: data.into(), late: self.late.get() });
        format!(r#"{{"id":"{id}"}}"#)
    }
    fn names(&self) -> Vec<String> { self.files.borrow().iter().map(|f| f.name.clone()).collect() }
}
fn field<'a>(all: &'a str, name: &str) -> Option<&'a str> { all.split('&').find_map(|p| p.strip_prefix(name)?.strip_prefix('=')) }
impl Web for Google {
    fn wait(&self, ms: u64) { self.waited.set(self.waited.get() + ms) }
    fn ask(&self, a: &Ask) -> Result<Reply, String> {
        self.asked.borrow_mut().push(format!("{} {}", a.method, a.url));
        if self.fails() { return Err("no connection".into()) }
        if self.fails() { return Ok(reply(503, "<html>busy</html>")) }
        if self.fails() { return Ok(refusal(403, "userRateLimitExceeded")) }
        if let Some((status, body)) = self.broken.borrow().clone() { return Ok(reply(status, body)) }
        let (path, rest) = a.url.split_once('?').unwrap_or((a.url, ""));
        if path == "https://oauth2.googleapis.com/token" {
            assert_eq!((a.method, a.token, a.kind), ("POST", None, Some("application/x-www-form-urlencoded")));
            let body = std::str::from_utf8(a.body).unwrap();
            assert_eq!((field(body, "client_id"), field(body, "client_secret")), (Some("me.example"), Some("s%20s")));
            if self.gone.get() { return Ok(reply(400, r#"{"error":"invalid_grant","error_description":"Token has been expired or revoked."}"#)) }
            *self.access.borrow_mut() = format!("access{}", self.next());
            let more = match field(body, "grant_type").unwrap() {
                "refresh_token" => { assert_eq!(field(body, "refresh_token"), Some("1%2F%2Fstay")); "" }
                "authorization_code" => {
                    assert_eq!((field(body, "code"), field(body, "redirect_uri"), field(body, "code_verifier").map(str::len)), (Some("4%2Fcode"), Some("http%3A%2F%2F127.0.0.1%3A4711"), Some(43)));
                    r#","refresh_token":"1//stay""#
                }
                _ => panic!(),
            };
            return Ok(reply(200, format!(r#"{{"access_token":"{}","expires_in":3599,"scope":"{}","token_type":"Bearer"{more}}}"#, self.access.borrow(), self.scope.borrow())))
        }
        assert!(a.url.starts_with("https://www.googleapis.com/"), "{}", a.url);
        // It ends earlier than it should
        if self.fails() { self.access.borrow_mut().clear() }
        if a.token != Some(self.access.borrow().as_str()) || self.gone.get() { return Ok(refusal(401, "authError")) }
        for f in self.files.borrow_mut().iter_mut() { f.late = f.late.saturating_sub(1) }
        let file = path.strip_prefix("https://www.googleapis.com/drive/v3/files/");
        Ok(match (a.method, path, file) {
            ("GET", "https://www.googleapis.com/drive/v3/about", _) => reply(200, r#"{"user":{"emailAddress":"a@example.com","permissionId":"0123"}}"#),
            ("GET", "https://www.googleapis.com/drive/v3/files", _) => {
                assert_eq!((field(rest, "spaces"), field(rest, "pageSize")), (Some("appDataFolder"), Some("1000")));
                let from: usize = field(rest, "pageToken").map_or(0, |t| t.strip_prefix("p%20").unwrap().parse().unwrap());
                let all = self.files.borrow();
                let here: Vec<_> = all.iter().filter(|f| f.late == 0).collect();
                let files: Vec<_> = here.iter().skip(from).take(self.page.get()).map(|f| serde_json::json!({ "id": f.id, "name": f.name })).collect();
                let mut v = serde_json::json!({ "incompleteSearch": false, "files": files });
                if from + self.page.get() < here.len() { v["nextPageToken"] = format!("p {}", from + self.page.get()).into() }
                reply(200, v.to_string())
            }
            ("GET", _, Some(id)) => { assert_eq!(rest, "alt=media"); match self.files.borrow().iter().find(|f| f.id == id) { Some(f) => reply(200, f.data.clone()), None => refusal(404, "notFound") } }
            ("DELETE", _, Some(id)) => {
                let mut all = self.files.borrow_mut();
                let n = all.len();
                all.retain(|f| f.id != id);
                if all.len() < n { reply(204, "") } else { refusal(404, "notFound") }
            }
            ("POST" | "PUT", "https://www.googleapis.com/upload/drive/v3/files", _) if self.full.get() => refusal(403, "storageQuotaExceeded"),
            ("POST", "https://www.googleapis.com/upload/drive/v3/files", _) if rest.starts_with("uploadType=multipart") => {
                let line = a.kind.unwrap().strip_prefix("multipart/related; boundary=").unwrap();
                let start = format!("--{line}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n");
                let body = a.body.strip_prefix(start.as_bytes()).unwrap();
                let at = body.windows(2).position(|w| w == b"\r\n").unwrap();
                let about = std::str::from_utf8(&body[..at]).unwrap();
                let data = body[at..].strip_prefix(format!("\r\n--{line}\r\nContent-Type: application/octet-stream\r\n\r\n").as_bytes()).unwrap();
                let data = data.strip_suffix(format!("\r\n--{line}--\r\n").as_bytes()).unwrap();
                assert!(!data.windows(line.len()).any(|w| w == line.as_bytes()));
                let id = self.keep(about, data);
                // It was kept, but nobody hears of it: it is sent again
                if self.fails() { return Ok(reply(502, "")) }
                reply(200, id)
            }
            ("POST", "https://www.googleapis.com/upload/drive/v3/files", _) => {
                assert!(rest.starts_with("uploadType=resumable"));
                let n = self.next().to_string();
                self.waiting.borrow_mut().insert(n.clone(), String::from_utf8(a.body.into()).unwrap());
                Reply { status: 200, location: Some(format!("{}{n}", self.at.borrow())), body: Vec::new() }
            }
            ("PUT", "https://www.googleapis.com/upload/drive/v3/files", _) => { let about = self.waiting.borrow_mut().remove(field(rest, "upload_id").unwrap()).unwrap(); reply(201, self.keep(&about, a.body)) }
            other => panic!("{other:?}"),
        })
    }
}
fn client() -> Client { Client { id: "me.example".into(), secret: "s s".into() } }
fn account() -> Account { Account::from_bytes(br#"{"email":"a@example.com","id":"0123","refresh":"1//stay"}"#).unwrap() }
fn session() -> Session { Session::new(client(), account()) }
const LOG: &str = "0123456789abcdef/00000001-89abcdef.log";
const PICTURE: &str = "photos/0123456789abcdef0123456789abcdef.jpg";

#[test]
fn files_are_written_found_read_and_removed() {
    let (g, s) = (google(), session());
    let drive = Drive::new(&g, &s);
    assert_eq!(drive.list(), Ok(vec![]));
    assert_eq!(drive.get(LOG), Ok(None));
    // What stands between the parts is in the file as well
    let data = b"\r\n--playvas-00000000\r\n\0\xff playvas-00000001".to_vec();
    drive.put(LOG, &data).unwrap();
    let large: Vec<u8> = (0..6_000_000u32).map(|n| n as u8).collect();
    drive.put(PICTURE, &large).unwrap();
    assert_eq!(drive.get(LOG), Ok(Some(data.clone())));
    assert!(drive.put(LOG, b"").is_err() && drive.put("../x", b"").is_err() && drive.put("a.log", b"").is_err());
    // Somebody else, who gets it in many parts
    let other = session();
    let drive = Drive::new(&g, &other);
    g.page.set(1);
    let mut names = drive.list().unwrap();
    names.sort();
    assert_eq!(names, [LOG, PICTURE]);
    assert_eq!(drive.get(LOG), Ok(Some(data)));
    assert_eq!(drive.get(PICTURE).unwrap().unwrap(), large);
    drive.remove(LOG).unwrap();
    drive.remove(LOG).unwrap();
    assert_eq!(g.names(), [PICTURE]);
    // The first one does not know yet that it is gone
    let drive = Drive::new(&g, &s);
    assert_eq!(drive.get(LOG), Ok(None));
    drive.remove(LOG).unwrap();
}
#[test]
fn two_files_with_one_name_are_one() {
    let (g, s) = (google(), session());
    for _ in 0..2 { g.keep(&format!(r#"{{"name":"{LOG}","parents":["appDataFolder"]}}"#), b"x"); }
    for name in ["other", "0123456789abcdef/x", "photos/x.jpg"] { g.keep(&format!(r#"{{"name":"{name}","parents":["appDataFolder"]}}"#), b"x"); }
    let drive = Drive::new(&g, &s);
    assert_eq!(drive.list().unwrap(), [LOG]);
    assert_eq!(drive.get(LOG), Ok(Some(b"x".to_vec())));
    // One of them was removed meanwhile
    g.files.borrow_mut().remove(0);
    assert_eq!(drive.get(LOG), Ok(Some(b"x".to_vec())));
    drive.remove(LOG).unwrap();
    // What this program does not know stays
    assert_eq!(g.names(), ["other", "0123456789abcdef/x", "photos/x.jpg"]);
}
#[test]
fn what_goes_wrong_is_told_apart() {
    let (g, s) = (google(), session());
    let drive = Drive::new(&g, &s);
    drive.put(LOG, b"x").unwrap();
    // What lets the program in has ended: it gets another one by itself
    g.access.borrow_mut().clear();
    assert_eq!(drive.list().unwrap().len(), 1);
    g.full.set(true);
    assert_eq!(drive.put(PICTURE, b"x"), Err(Fail::Full));
    assert_eq!(drive.put(PICTURE, &vec![0; 6_000_000]), Err(Fail::Full));
    g.full.set(false);
    // Another place than Google is told nothing
    *g.at.borrow_mut() = "https://www.googleapis.com.example/upload?upload_id=".into();
    let n = g.asked.borrow().len();
    assert!(matches!(drive.put(PICTURE, &vec![0; 6_000_000]), Err(Fail::Away(_))));
    assert_eq!(g.asked.borrow().len(), n + 1);
    // Busy: it waits, longer every time, and then gives up for now
    for (status, reason) in [(429, "rateLimitExceeded"), (403, "userRateLimitExceeded"), (403, "rateLimitExceeded"), (500, "backendError"), (503, "")] {
        *g.broken.borrow_mut() = Some((status, String::from_utf8(refusal(status, reason).body).unwrap()));
        g.waited.set(0);
        assert!(matches!(drive.list(), Err(Fail::Away(_))), "{status}");
        assert_eq!(g.waited.get(), 7000);
    }
    // What is no list must not look like an empty one
    for body in ["", "<html>", "[]", "{}", r#"{"files":[],"incompleteSearch":true}"#, r#"{"files":[],"nextPageToken":"again"}"#] {
        *g.broken.borrow_mut() = Some((200, body.into()));
        assert!(matches!(drive.list(), Err(Fail::Away(_))), "{body}");
    }
    for (status, reason, fail) in [(403, "insufficientPermissions", Fail::SignIn), (403, "accessNotConfigured", Fail::Away("403 accessNotConfigured".into())), (400, "x\"<\n", Fail::Away("400 x".into()))] {
        *g.broken.borrow_mut() = Some((status, serde_json::json!({ "error": { "errors": [{ "reason": reason }] } }).to_string()));
        assert_eq!(drive.list(), Err(fail));
    }
    // One file that cannot be had does not keep the others from being read
    *g.broken.borrow_mut() = Some((403, String::from_utf8(refusal(403, "cannotDownloadFile").body).unwrap()));
    assert_eq!(drive.get(LOG), Ok(None));
    *g.broken.borrow_mut() = None;
    // The user has taken the program out of the account
    g.gone.set(true);
    assert_eq!(drive.list(), Err(Fail::SignIn));
    g.gone.set(false);
    assert_eq!(drive.list().unwrap().len(), 1);
    // A program that Google knows by another name cannot go on with what this one was given
    g.access.borrow_mut().clear();
    let other = session();
    *g.broken.borrow_mut() = Some((401, r#"{"error":"unauthorized_client","error_description":"Unauthorized"}"#.into()));
    assert_eq!(Drive::new(&g, &other).list(), Err(Fail::SignIn));
}
#[test]
fn signing_in() {
    let g = google();
    let random: [u8; 64] = std::array::from_fn(|n| n as u8);
    let a = Attempt::new(&random, 4711);
    let address = a.address(&client(), |v| { assert_eq!(v.len(), 43); [7; 32] }, Some("a@example.com"));
    let (page, all) = address.split_once('?').unwrap();
    assert_eq!(page, "https://accounts.google.com/o/oauth2/v2/auth");
    let state = field(all, "state").unwrap();
    assert_eq!(state, "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8");
    for (k, v) in [("client_id", "me.example"), ("redirect_uri", "http%3A%2F%2F127.0.0.1%3A4711"), ("response_type", "code"), ("scope", "https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fdrive.appdata"), ("code_challenge", "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc"), ("code_challenge_method", "S256"), ("login_hint", "a%40example.com")] { assert_eq!(field(all, k), Some(v), "{k}") }
    // Neither what is secret nor what is checked later is told
    assert!(!address.contains("s%20s") && !address.contains("ICEiIyQl"));
    let ask = |path: &str| a.read(&format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:4711\r\n\r\n"));
    assert_eq!(ask(&format!("/?state={state}&code=4%2Fcode&scope=x")), Some(Come::Code("4/code".into())));
    assert_eq!(ask(&format!("/?error=access_denied&state={state}")), Some(Come::Refused));
    assert_eq!(ask(&format!("/?state={state}")), Some(Come::Refused));
    // Anybody on this computer can ask, also through a page in the browser
    for path in ["/", "/favicon.ico", "/?code=4%2Fcode", "/?code=4%2Fcode&state=", &format!("/x?state={state}&code=1"), &format!("/?state={state}x&code=1"), &format!("/?state=%zz{state}&code=1")] { assert_eq!(ask(path), None, "{path}") }
    for all in ["", "GET", "POST /?state=x HTTP/1.1", "\r\n\r\n"] { assert_eq!(a.read(all), None) }

    let who = a.finish(&g, &client(), "4/code").unwrap_or_else(|e| panic!("{e:?}"));
    assert!(who == account() && who.email == "a@example.com");
    assert!(Account::from_bytes(&who.to_bytes()) == Some(who));
    for b in [&b""[..], b"{}", br#"{"email":"","id":"","refresh":"x"}"#, br#"{"email":"","id":"x","refresh":""}"#] { assert!(Account::from_bytes(b).is_none()) }
    // The user has signed in but not allowed it
    *g.scope.borrow_mut() = "openid https://www.googleapis.com/auth/drive.appdata.readonly".into();
    assert!(matches!(a.finish(&g, &client(), "4/code"), Err(Fail::SignIn)));
}

#[test]
fn removing_does_not_hold_everything_up() {
    let (g, s) = (google(), session());
    let names: Vec<String> = (1..=64).map(|n| format!("0123456789abcdef/{n:08}-89abcdef.log")).collect();
    let drive = Drive::new(&g, &s);
    for n in &names { drive.put(n, b"x").unwrap() }
    *g.broken.borrow_mut() = Some((503, String::new()));
    assert!(names.iter().all(|n| drive.remove(n).is_err()));
    // Waited for the first one only
    assert_eq!(g.waited.get(), 7000);
    *g.broken.borrow_mut() = None;
    // One that may not be removed does not keep the others from it
    let drive = Drive::new(&g, &s);
    *g.broken.borrow_mut() = Some((403, "{}".into()));
    assert!(drive.remove(&names[0]).is_err());
    *g.broken.borrow_mut() = None;
    for n in &names { drive.remove(n).unwrap() }
    assert!(g.names().is_empty());
}

/// Sets the clock of a computer.
fn at(s: &mut Store, now: i64) { s.ahead = now - SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64 }
/// Three computers on a bad line. In the end all show the same, and nothing is left behind.
#[test]
fn three_computers() {
    let from: u64 = std::env::var("FROM").ok().and_then(|s| s.parse().ok()).unwrap_or(1);
    let seeds: u64 = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(24);
    std::thread::scope(|t| for part in 0..8 { t.spawn(move || for seed in (from..from + seeds).filter(|s| s % 8 == part) {
        let g = google();
        g.x.set(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        g.page.set([1000, 3, 7][seed as usize % 3]);
        let day = |n: u64| Date::from_number(START.div_euclid(86_400_000) as i32 + n as i32);
        let mut all: Vec<(Store, Session)> = (0..3).map(|n| { let mut s = Store::open(std::path::Path::new(":memory:")).unwrap(); s.join(&format!("pc{n}"), "google|0123").unwrap(); (s, session()) }).collect();
        let bring = |s: &mut Store, session: &Session, now: i64| -> Reach<bool> {
            at(s, now);
            let drive = Drive::new(&g, session);
            let step = s.merge(fetch(&drive, &s.known().unwrap())?, "PC").unwrap();
            send(&drive, &step)?;
            s.sent(&step).unwrap();
            Ok(step.changed || !step.is_empty())
        };
        for step in 0..120 {
            let (n, now) = (g.pick(3) as usize, START + step * 60_000);
            g.bad.set([0, 4, 15][g.pick(3) as usize]);
            g.late.set(g.pick(6) as u32);
            let (s, session) = &mut all[n];
            at(s, now);
            for _ in 0..g.pick(3) {
                let shown = s.range(day(0), day(20)).unwrap();
                if shown.is_empty() || g.pick(3) == 0 { s.add(day(g.pick(20)), note::parse(&format!("일정{step}"), day(0)).unwrap(), None).unwrap(); continue }
                let e = &shown[g.pick(shown.len() as u64) as usize];
                match g.pick(4) { 0 => s.move_by(e, 1).unwrap(), 1 => s.set_color(e, g.pick(5) as u8).unwrap(), 2 => s.remove(e, Scope::This).map(|_| true).unwrap(), _ => s.set_setting("memo", &format!("메모{step}")).map(|_| true).unwrap() };
            }
            // The program was ended meanwhile
            if g.pick(10) == 0 { *session = crate::session() }
            let _ = bring(s, session, now);
        }
        g.bad.set(0);
        g.late.set(0);
        for f in g.files.borrow_mut().iter_mut() { f.late = 0 }
        let mut round = 0;
        while { let mut any = false; for (s, session) in &mut all { any |= bring(s, session, START + 200 * 60_000 + round * 1000).unwrap() } any } { round += 1; assert!(round < 12, "seed {seed}: no end") }
        let seen = |s: &Store| (s.range(day(0), day(200)).unwrap().into_iter().map(|e| (e.id, e.date.number(), e.line.title, e.color)).collect::<Vec<_>>(), s.setting("memo").unwrap());
        assert!(seen(&all[0].0) == seen(&all[1].0) && seen(&all[1].0) == seen(&all[2].0), "seed {seed}");
        assert!(!seen(&all[0].0).0.is_empty());
    }); });
}
