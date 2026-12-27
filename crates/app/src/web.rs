//! What this program asks for over the network: only encrypted, and it never follows to another address.
//! It is used when a free typeface was chosen that is not here yet, and for Google Drive once the user has signed in.
use playvas_calendar_store::sync::google::{Ask, Reply, Web};
use std::ffi::c_void;
use windows::Win32::Foundation::*;
use windows::Win32::Networking::WinHttp::*;
use windows::core::*;

/// Only in a program that was built for a test: a server on this computer that stands for all others.
pub const TEST: Option<&str> = option_env!("PLAYVAS_CALENDAR_TEST_SERVER");
/// Bytes that are sent or read at once. Each of these parts has its own time to arrive.
const PART: usize = 64 << 10;

struct Handle(*mut c_void);
impl Handle { fn new(h: *mut c_void) -> Result<Handle> { if h.is_null() { Err(Error::from_thread()) } else { Ok(Handle(h)) } } }
impl Drop for Handle { fn drop(&mut self) { unsafe { let _ = WinHttpCloseHandle(self.0); } } }

/// Keeps the line open from one request to the next. For one thread.
pub struct Net(Handle);
impl Net {
    pub fn new() -> Result<Net> { unsafe {
        let session = Handle::new(WinHttpOpen(w!("PlayvasCalendar"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        WinHttpSetTimeouts(session.0, 15_000, 15_000, 15_000, 20_000)?;
        Ok(Net(session))
    } }
    fn send(&self, a: &Ask) -> Result<Reply> { unsafe {
        let wrong = |why: &str| Error::new(E_FAIL, why);
        let (host, path) = a.url.strip_prefix("https://").and_then(|u| u.split_once('/')).ok_or_else(|| wrong("no address"))?;
        let (host, port, path, flags) = match TEST.and_then(|t| t.split_once(':')) {
            Some((h, p)) => (h, p.parse().map_err(|_| wrong("no port"))?, format!("/{host}/{path}"), WINHTTP_OPEN_REQUEST_FLAGS(0)),
            None => (host, INTERNET_DEFAULT_HTTPS_PORT, format!("/{path}"), WINHTTP_FLAG_SECURE),
        };
        let server = Handle::new(WinHttpConnect(self.0.0, &HSTRING::from(host), port, 0))?;
        let request = Handle::new(WinHttpOpenRequest(server.0, &HSTRING::from(a.method), &HSTRING::from(path), None, None, std::ptr::null(), flags))?;
        WinHttpSetOption(Some(request.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_le_bytes()))?;
        let mut heads = String::new();
        for (name, value) in [("Authorization: Bearer ", a.token), ("Content-Type: ", a.kind)] {
            let Some(v) = value else { continue };
            if v.chars().any(char::is_control) { return Err(wrong("no header")) }
            heads += &format!("{name}{v}\r\n");
        }
        let heads: Vec<u16> = heads.encode_utf16().collect();
        WinHttpSendRequest(request.0, (!heads.is_empty()).then_some(&heads[..]), None, 0, a.body.len() as u32, 0)?;
        for part in a.body.chunks(PART) {
            let mut left = part;
            while !left.is_empty() {
                let mut n = 0;
                WinHttpWriteData(request.0, Some(left.as_ptr().cast()), left.len() as u32, &mut n)?;
                if n == 0 { return Err(wrong("nothing was sent")) }
                left = &left[n as usize..];
            }
        }
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())?;
        let number = |what: u32| -> Result<u32> {
            let (mut v, mut size) = (0u32, 4u32);
            WinHttpQueryHeaders(request.0, what | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut v as *mut _ as *mut c_void), &mut size, std::ptr::null_mut())?;
            Ok(v)
        };
        let status = number(WINHTTP_QUERY_STATUS_CODE)? as u16;
        let whole = number(WINHTTP_QUERY_CONTENT_LENGTH).ok();
        let mut location = [0u16; 4096];
        let mut size = size_of_val(&location) as u32;
        let location = WinHttpQueryHeaders(request.0, WINHTTP_QUERY_LOCATION, None, Some(location.as_mut_ptr().cast()), &mut size, std::ptr::null_mut()).ok().map(|_| String::from_utf16_lossy(&location[..size as usize / 2]));
        // One byte more than was wanted shows that it is too long
        let most = a.most as usize + 1;
        let mut body = Vec::new();
        while body.len() < most {
            let at = body.len();
            body.resize((at + PART).min(most), 0);
            let mut n = 0;
            WinHttpReadData(request.0, body[at..].as_mut_ptr().cast(), (body.len() - at) as u32, &mut n)?;
            body.truncate(at + n as usize);
            if n == 0 { break }
        }
        if body.len() < most && whole.is_some_and(|w| w as usize != body.len()) && a.method != "HEAD" && status != 204 { return Err(wrong("it was cut off")) }
        Ok(Reply { status, location, body })
    } }
}
impl Web for Net { fn ask(&self, a: &Ask) -> std::result::Result<Reply, String> { self.send(a).map_err(|e| format!("{:08x}", e.code().0)) } }
