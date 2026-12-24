//! Small requests over the HTTP of Windows, with its certificates and its proxy.

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::*;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("not a valid address")]
    Address,
    #[error("the answer is too large")]
    TooLarge,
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
        let mut all = Vec::new();
        let mut buffer = vec![0u8; 64 * 1024];
        loop {
            let mut read = 0;
            WinHttpReadData(request.0, buffer.as_mut_ptr().cast(), buffer.len() as u32, &mut read)?;
            if read == 0 {
                return Ok(Answer { status, body: all });
            }
            all.extend_from_slice(&buffer[..read as usize]);
            if all.len() > MOST {
                return Err(Error::TooLarge);
            }
        }
    }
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
    use super::parts;

    #[test]
    fn plain_http_stays_on_this_pc() {
        assert_eq!(parts("https://a.b/c?d").unwrap(), ("a.b".into(), 443, "/c?d".into(), true));
        assert_eq!(parts("http://127.0.0.1:11434").unwrap(), ("127.0.0.1".into(), 11434, "/".into(), false));
        for bad in ["http://a.b/", "http://localhost.evil.com/", "https://a@b/", "https:///x", "ftp://a", "https://a/b c"] {
            assert!(parts(bad).is_none(), "{bad}");
        }
    }
}
