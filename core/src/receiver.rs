//! The way of a report that needs no account: over HTTPS to whoever builds this Janitor. A bot makes it public there,
//! without the picture and the contact.
//! The address comes in when Janitor is built. Without one there is no such way, and the pages do not offer it.

use serde::{Deserialize, Serialize};
use std::sync::mpsc;
use std::time::Duration;

/// The same as in reports/shared.php.
const LARGEST: usize = 6 << 20;
/// Long enough for a picture over a slow line, short enough to wait for.
const PATIENCE: Duration = Duration::from_secs(30);

pub fn address() -> Option<&'static str> {
    secure(option_env!("JANITOR_REPORTS"))
}

fn secure(address: Option<&str>) -> Option<&str> {
    address.filter(|a| a.starts_with("https://"))
}

/// The name of this app in reports/apps.php. The receiver takes reports from several apps, and this says whose it is.
pub const APP: &str = "janitor";

/// Everything that leaves this PC, and nothing else does.
#[derive(Serialize)]
pub struct Letter {
    pub app: &'static str,
    pub title: String,
    pub text: String,
    pub rest: String,
    /// Empty when the person wants no answer.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub contact: String,
    /// The page has said that everybody will be able to read the words and the details.
    pub public: bool,
    /// A PNG in Base64.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
}

/// Sends JSON to an address. The status and the body of the answer, or nothing without one.
pub type Post = fn(&str, &[u8]) -> Option<(u32, Vec<u8>)>;

impl Letter {
    /// The number the receiver gave it, otherwise `offline`, `tooLarge`, `busy` or `server`.
    pub fn send(&self, to: &str, post: Post) -> Result<String, &'static str> {
        let body = serde_json::to_vec(self).map_err(|_| "server")?;
        if body.len() > LARGEST {
            return Err("tooLarge");
        }
        let to = to.to_string();
        let (status, answer) = within(PATIENCE, move || post(&to, &body)).flatten().ok_or("offline")?;
        number(status, &answer)
    }
}

/// Windows counts every step of a connection on its own, a person counts all of them together.
fn within<T: Send + 'static>(limit: Duration, work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tell, told) = mpsc::channel();
    std::thread::spawn(move || tell.send(work()));
    told.recv_timeout(limit).ok()
}

fn number(status: u32, answer: &[u8]) -> Result<String, &'static str> {
    #[derive(Deserialize)]
    struct Received {
        number: String,
    }
    match status {
        200 => {}
        413 => return Err("tooLarge"),
        429 => return Err("busy"),
        _ => return Err("server"),
    }
    let Received { number } = serde_json::from_slice(answer).map_err(|_| "server")?;
    let short = (1..=12).contains(&number.len()) && number.bytes().all(|b| b.is_ascii_digit());
    short.then_some(number).ok_or("server")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::issue_url;
    use std::path::Path;

    const PIXEL: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

    fn letter() -> Letter {
        Letter {
            app: APP,
            title: "Die Liste bleibt leer & \"weiss\"".into(),
            text: format!("### What happened\nDie Liste bleibt leer.\n<b>1 + 1</b> 100 % 😀\\\n{}", "Ä b\n".repeat(900)),
            rest: "\n\n### Technical details\n```\nJanitor 0.3.0, installed\nWindows 11 25H2 (26300.1)\n```\n".into(),
            contact: "somebody@example.org".into(),
            public: true,
            picture: Some(PIXEL.into()),
        }
    }

    #[test]
    fn only_an_encrypted_address_counts() {
        assert_eq!(secure(Some("https://a.example/send.php")), Some("https://a.example/send.php"));
        for bad in [None, Some(""), Some("http://a.example/send.php"), Some("a.example"), Some("HTTPS//x")] {
            assert_eq!(secure(bad), None);
        }
    }

    #[test]
    fn the_answer_is_a_number_or_a_reason() {
        assert_eq!(number(200, br#"{"number":"17"}"#), Ok("17".into()));
        assert_eq!(number(413, b""), Err("tooLarge"));
        assert_eq!(number(429, br#"{"number":"17"}"#), Err("busy"));
        for status in [0, 201, 301, 302, 400, 404, 500, 503, 507] {
            assert_eq!(number(status, br#"{"number":"17"}"#), Err("server"), "{status}");
        }
        // Somebody else can answer as well, for example the page of a hotel where people have to sign in first.
        for other in ["", "<html>", "{}", r#"{"number":17}"#, r#"{"number":""}"#, r#"{"number":"<b>"}"#, r#"{"number":"1234567890123"}"#] {
            assert_eq!(number(200, other.as_bytes()), Err("server"), "{other}");
        }
    }

    #[test]
    fn what_is_empty_is_not_even_named() {
        let plain = Letter { contact: String::new(), picture: None, ..letter() };
        let sent = serde_json::to_value(&plain).unwrap();
        assert_eq!(sent["app"], "janitor");
        assert_eq!(sent.as_object().unwrap().keys().collect::<Vec<_>>(), ["app", "public", "rest", "text", "title"]);
    }

    #[test]
    fn a_letter_that_is_too_large_does_not_even_leave() {
        let large = Letter { picture: Some("i".repeat(LARGEST)), ..letter() };
        assert_eq!(large.send("https://a.example", |_, _| panic!("nothing may be sent")), Err("tooLarge"));
    }

    #[test]
    fn nobody_waits_forever() {
        let slow = || std::thread::sleep(Duration::from_secs(5));
        assert_eq!(within(Duration::from_millis(50), slow), None);
        assert_eq!(within(Duration::from_secs(5), || 7), Some(7));
        assert_eq!(letter().send("https://a.example", |_, _| None), Err("offline"));
        // Whatever goes wrong while it is sent, the page gets an answer.
        assert_eq!(letter().send("https://a.example", |_, _| panic!("on purpose")), Err("offline"));
    }

    /// The tests of the receiver send exactly these bytes, and it has to build exactly this address.
    /// After a change on purpose: JANITOR_WRITE=1 cargo test -p janitor-core receiver
    #[test]
    fn the_receiver_is_tested_with_what_really_leaves() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../reports/tests");
        let Letter { title, text, rest, .. } = &letter();
        let ours = [
            ("from-app.json", serde_json::to_vec(&letter()).unwrap()),
            ("issue.txt", issue_url(title, text, rest).into_bytes()),
        ];
        for (name, bytes) in ours {
            if std::env::var_os("JANITOR_WRITE").is_some() {
                std::fs::write(folder.join(name), &bytes).unwrap();
            }
            assert!(std::fs::read(folder.join(name)).unwrap() == bytes, "{name} is not what Janitor sends");
        }
    }
}
