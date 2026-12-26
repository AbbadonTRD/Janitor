//! Small requests over the HTTP of Windows, with its certificates and its proxy.

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::*;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("not a valid address")]
    Address,
    #[error("the answer is too large")]
    TooLarge,
    #[error("stopped")]
    Stopped,
    #[error("{0}")]
    Windows(#[from] windows::core::Error),
}

pub struct Answer {
    pub status: u32,
    pub body: Vec<u8>,
}

struct Handle(*mut core::ffi::c_void);

impl Handle {
    fn new(raw: *mut core::ffi::c_void) -> Result<Self, Error> {
        if raw.is_null() {
            Err(windows::core::Error::from_thread().into())
        } else {
            Ok(Self(raw))
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle is ours and closed once.
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

const MOST: usize = 8 * 1024 * 1024;

/// `body` makes it a POST with JSON. Plain HTTP only goes to this PC itself.
/// The headers may hold a key, so they never appear in an error.
pub fn request(url: &str, headers: &[(&str, &str)], body: Option<&[u8]>, seconds: i32) -> Result<Answer, Error> {
    let mut all = Vec::new();
    let status = go(url, headers, body, seconds, &mut |part, _| {
        all.extend_from_slice(part);
        if all.len() > MOST { Err(Error::TooLarge) } else { Ok(()) }
    })?;
    Ok(Answer { status, body: all })
}

/// Gets a file of any size. `part` receives each piece, how much there is by now and how much there will be, 0 if
/// nobody says. It ends the download by returning `false`.
pub fn download(url: &str, part: &mut dyn FnMut(&[u8], u64, u64) -> bool) -> Result<u32, Error> {
    let mut done = 0;
    go(url, &[], None, 30, &mut |piece, total| {
        done += piece.len() as u64;
        if part(piece, done, total) { Ok(()) } else { Err(Error::Stopped) }
    })
}

type Take<'a> = &'a mut dyn FnMut(&[u8], u64) -> Result<(), Error>;

fn go(url: &str, headers: &[(&str, &str)], body: Option<&[u8]>, seconds: i32, take: Take) -> Result<u32, Error> {
    let (host, port, path, secure) = parts(url).ok_or(Error::Address)?;
    if headers.iter().any(|(k, v)| [k, v].iter().any(|t| t.contains(['\r', '\n']))) {
        return Err(Error::Address);
    }
    let mut head: String = headers.iter().map(|(k, v)| format!("{k}: {v}\r\n")).collect();
    if body.is_some() {
        head += "Content-Type: application/json\r\n";
    }
    let method = HSTRING::from(if body.is_some() { "POST" } else { "GET" });
    let (agent, host, path) = (HSTRING::from("Janitor"), HSTRING::from(host), HSTRING::from(path));
    let proxy = if secure { WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY } else { WINHTTP_ACCESS_TYPE_NO_PROXY };
    // SAFETY: every text and buffer lives until the end of the block, the handles close themselves in reverse order.
    unsafe {
        let session = Handle::new(WinHttpOpen(&agent, proxy, PCWSTR::null(), PCWSTR::null(), 0))?;
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 30_000, seconds * 1000)?;
        let connection = Handle::new(WinHttpConnect(session.0, &host, port, 0))?;
        let flags = if secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
        let (version, referrer) = (PCWSTR::null(), PCWSTR::null());
        let request =
            Handle::new(WinHttpOpenRequest(connection.0, &method, &path, version, referrer, std::ptr::null(), flags))?;
        // A key must never travel on to another address.
        if !headers.is_empty() {
            let never = WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes();
            WinHttpSetOption(Some(request.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&never))?;
        }
        let head: Vec<u16> = head.encode_utf16().collect();
        let data = body.filter(|b| !b.is_empty()).map(|b| b.as_ptr().cast());
        let length = body.map_or(0, <[u8]>::len) as u32;
        WinHttpSendRequest(request.0, (!head.is_empty()).then_some(&head[..]), data, length, length, 0)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())?;
        let (mut status, mut size) = (0u32, 4u32);
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status).cast()),
            &mut size,
            std::ptr::null_mut(),
        )?;
        let (mut total, mut size) = (0u64, 8u32);
        // Many answers do not say how long they are.
        let _ = WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER64,
            PCWSTR::null(),
            Some((&raw mut total).cast()),
            &mut size,
            std::ptr::null_mut(),
        );
        let mut buffer = vec![0u8; 64 * 1024];
        loop {
            let mut read = 0;
            WinHttpReadData(request.0, buffer.as_mut_ptr().cast(), buffer.len() as u32, &mut read)?;
            if read == 0 {
                return Ok(status);
            }
            take(&buffer[..read as usize], total)?;
        }
    }
}

/// Sends JSON to one address. The status and the body of the answer, or nothing if there was none.
pub fn post(url: &str, body: &[u8]) -> Option<(u32, Vec<u8>)> {
    // With a header of its own the request never follows a redirect, see above.
    let answer = request(url, &[("Accept", "application/json")], Some(body), 30).ok()?;
    Some((answer.status, answer.body))
}

/// Host, port, path and whether it is encrypted.
fn parts(url: &str) -> Option<(String, u16, String, bool)> {
    let (secure, rest) = match url.strip_prefix("https://") {
        Some(rest) => (true, rest),
        None => (false, url.strip_prefix("http://")?),
    };
    let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let (host, port) = match host.split_once(':') {
        Some((host, port)) => (host, port.parse().ok()?),
        None => (host, if secure { 443 } else { 80 }),
    };
    let named = !host.is_empty() && host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
    let allowed = secure || matches!(host, "127.0.0.1" | "localhost");
    let clean = path.bytes().all(|b| (0x21..0x7f).contains(&b));
    let path = if path.is_empty() { "/" } else { path };
    (named && allowed && clean).then(|| (host.into(), port, path.into(), secure))
}

#[cfg(test)]
mod tests {
    use super::{download, parts, post, Error};
    use std::io::{ErrorKind, Read, Write};
    use std::net::TcpListener;
    use std::thread::JoinHandle;

    /// Answers a single visitor on this PC. Afterwards it tells its address, what the visitor said, and who else came.
    fn answers(answer: &str) -> (String, JoinHandle<(String, bool)>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/send.php", listener.local_addr().unwrap());
        let answer = answer.replace("{url}", &url);
        let visit = std::thread::spawn(move || {
            let mut line = listener.accept().unwrap().0;
            let (mut said, mut part) = (Vec::new(), [0; 4096]);
            let complete = |said: &[u8]| {
                let text = String::from_utf8_lossy(said);
                let Some((head, body)) = text.split_once("\r\n\r\n") else { return false };
                let length = head.lines().find_map(|l| l.strip_prefix("Content-Length: ")?.parse().ok());
                body.len() >= length.unwrap_or(0)
            };
            while !complete(&said) {
                let count = line.read(&mut part).unwrap();
                said.extend_from_slice(&part[..count]);
            }
            line.write_all(answer.as_bytes()).unwrap();
            drop(line);
            std::thread::sleep(std::time::Duration::from_millis(300));
            listener.set_nonblocking(true).unwrap();
            let another = !matches!(listener.accept(), Err(e) if e.kind() == ErrorKind::WouldBlock);
            (String::from_utf8(said).unwrap(), another)
        });
        (url, visit)
    }

    #[test]
    fn json_arrives_as_it_was_and_the_answer_comes_back() {
        let (url, visit) = answers("HTTP/1.1 429 Slow\r\nContent-Length: 3\r\nConnection: close\r\n\r\nyes");
        assert_eq!(post(&url, "{\"ä\":\"\\n😀\"}".as_bytes()), Some((429, b"yes".to_vec())));
        let (said, _) = visit.join().unwrap();
        let (head, body) = said.split_once("\r\n\r\n").unwrap();
        assert!(head.starts_with("POST /send.php HTTP/1.1\r\n"), "{head}");
        assert!(head.contains("\r\nContent-Type: application/json"), "{head}");
        assert_eq!(body, "{\"ä\":\"\\n😀\"}");
    }

    #[test]
    fn what_is_sent_never_goes_on_to_another_address() {
        let moved = "HTTP/1.1 307 Moved\r\nLocation: {url}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        let (url, visit) = answers(moved);
        assert_eq!(post(&url, b"{}"), Some((307, Vec::new())));
        assert!(!visit.join().unwrap().1);
    }

    #[test]
    fn a_download_comes_in_pieces_and_can_be_stopped() {
        let file = "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello";
        let (url, visit) = answers(file);
        let (mut all, mut last) = (Vec::new(), (0, 0));
        let status = download(&url, &mut |part, done, total| {
            all.extend_from_slice(part);
            last = (done, total);
            true
        });
        assert_eq!((status.unwrap(), all.as_slice(), last), (200, &b"hello"[..], (5, 5)));
        assert!(visit.join().unwrap().0.starts_with("GET /send.php HTTP/1.1\r\n"));
        let (url, visit) = answers(file);
        assert!(matches!(download(&url, &mut |_, _, _| false), Err(Error::Stopped)));
        visit.join().unwrap();
    }

    #[test]
    fn without_an_answer_there_is_nothing() {
        let nobody = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        assert_eq!(post(&format!("http://{nobody}/"), b"{}"), None);
        assert_eq!(post("http://a.example/", b"{}"), None);
    }

    #[test]
    fn plain_http_stays_on_this_pc() {
        assert_eq!(parts("https://a.b/c?d").unwrap(), ("a.b".into(), 443, "/c?d".into(), true));
        assert_eq!(parts("http://127.0.0.1:11434").unwrap(), ("127.0.0.1".into(), 11434, "/".into(), false));
        for bad in ["http://a.b/", "http://localhost.evil.com/", "https://a@b/", "https:///x", "ftp://a", "https://a/b c"] {
            assert!(parts(bad).is_none(), "{bad}");
        }
    }
}
