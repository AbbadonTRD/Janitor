//! What a report about a problem says about this PC, and the address that opens it on GitHub.
//! Everything in it can be read by anyone later, so nothing here may name a program or a person.

use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use regex::Regex;
use std::sync::LazyLock;
use windows_registry::LOCAL_MACHINE;

const NEW_ISSUE: &str = "https://github.com/AbbadonTRD/Janitor/issues/new";
/// Measured in December 2026: from 7000 on GitHub answers with an error. Whoever has to sign in first comes back
/// through an address that has this one in it, encoded once more, and near 7700 that way forgets the report.
pub const LONGEST: usize = 6_700;
/// What comes after the words of the person may not push them out.
const REST: usize = 3_800;
const CUT: &str = "\n\n[shortened]\n";
const PLAIN: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'_').remove(b'.').remove(b'~');

fn encode(text: &str) -> String {
    utf8_percent_encode(text, PLAIN).to_string().replace("%20", "+")
}

/// How long it gets on the way through signing in.
fn length(encoded: &str) -> usize {
    utf8_percent_encode(encoded, PLAIN).map(str::len).sum()
}

/// `text`, encoded and shortened at its end so that its `length` is at most `room`.
fn fit(text: &str, room: usize) -> String {
    let whole = encode(text);
    if length(&whole) <= room {
        return whole;
    }
    let cut = encode(CUT);
    let mut left = room.saturating_sub(length(&cut));
    let mut out = String::new();
    for c in text.chars() {
        let next = encode(c.encode_utf8(&mut [0; 4]));
        let Some(rest) = left.checked_sub(length(&next)) else { break };
        left = rest;
        out += &next;
    }
    out + &cut
}

/// A new issue with everything filled in. The person reads it on GitHub once more and sends it there.
/// `rest` follows the words of the person. When it gets too long, their end is cut, not the details.
pub fn issue_url(title: &str, text: &str, rest: &str) -> String {
    let title: String = title.trim().chars().take(120).collect();
    let title = if title.is_empty() { "Problem in Janitor" } else { &title };
    let head = format!("{NEW_ISSUE}?title={}&body=", encode(title));
    let rest = fit(rest, REST);
    let text = fit(text, LONGEST.saturating_sub(length(&head) + length(&rest)));
    head + &text + &rest
}

/// Takes out the folder of this account, and the name in the folder of any other one.
pub fn without_names(text: &str, profile: Option<&str>) -> String {
    static OTHERS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)([a-z]:[\\/]users[\\/])[^\\/\s"'%]+"#).unwrap());
    let own = profile.map(|p| p.trim_end_matches('\\')).filter(|p| p.len() > 3);
    let own = own.and_then(|p| Regex::new(&format!("(?i){}", regex::escape(p))).ok());
    let text = own.map_or(text.into(), |own| own.replace_all(text, "%USERPROFILE%"));
    OTHERS.replace_all(&text, "${1}…").into_owned()
}

/// The version of Windows, as people name it.
pub fn windows() -> String {
    let Ok(key) = LOCAL_MACHINE.open(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion") else { return describe("", None, "") };
    let text = |name| key.get_string(name).unwrap_or_default();
    describe(&text("CurrentBuild"), key.get_u32("UBR").ok(), &text("DisplayVersion"))
}

/// The name in the registry still says Windows 10 on Windows 11, so the build decides.
fn describe(build: &str, patch: Option<u32>, version: &str) -> String {
    let Ok(number) = build.parse::<u32>() else { return "Windows".into() };
    let name = if number >= 22_000 { "Windows 11" } else { "Windows 10" };
    let space = if version.is_empty() { "" } else { " " };
    let patch = patch.map(|p| format!(".{p}")).unwrap_or_default();
    format!("{name}{space}{version} ({build}{patch})")
}

/// The last lines of `helper.log`, with the time of day in UTC. The ids in it would name programs.
pub fn log_lines(log: &str, most: usize) -> Vec<String> {
    static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#" \{ id: ".*?" \}"#).unwrap());
    static QUOTED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"".*""#).unwrap());
    let line = |line: &str| {
        let (time, what) = line.split_once(' ')?;
        let second = time.parse::<u64>().ok()? % 86_400;
        let what = ID.replace_all(what, "");
        let what = QUOTED.replace_all(&what, "…");
        Some(format!("{:02}:{:02}:{:02} {what}", second / 3600, second / 60 % 60, second % 60))
    };
    let all: Vec<_> = log.lines().filter_map(line).collect();
    all[all.len().saturating_sub(most)..].to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;
    use percent_encoding::percent_decode_str;

    fn body(url: &str) -> String {
        percent_decode_str(&url.split_once("&body=").unwrap().1.replace('+', " ")).decode_utf8().unwrap().into_owned()
    }

    /// Whoever is not signed in to GitHub yet comes back through an address that has all of this in it, encoded again.
    fn signing_in(url: &str) -> usize {
        utf8_percent_encode(url, PLAIN).to_string().len()
    }

    #[test]
    fn the_report_opens_a_new_issue_with_everything_filled_in() {
        let url = issue_url("Fehler beim Öffnen", "Was?\n1 & 2 # 3", "\n\n### Technical details\nJanitor 0.3.0");
        assert!(url.starts_with("https://github.com/AbbadonTRD/Janitor/issues/new?title=Fehler+beim+%C3%96ffnen&body="));
        assert_eq!(body(&url), "Was?\n1 & 2 # 3\n\n### Technical details\nJanitor 0.3.0");
        // Nothing in the text may end the address or add to it.
        assert_eq!(url.matches(['&', '#', ' ', '"', '\n']).count(), 1);
    }

    #[test]
    fn a_report_without_a_title_still_gets_one() {
        assert!(issue_url("  ", "x", "").contains("?title=Problem+in+Janitor&"));
        assert!(issue_url(&"a".repeat(500), "x", "").contains(&format!("?title={}&", "a".repeat(120))));
    }

    #[test]
    fn a_long_text_is_shortened_and_the_details_stay() {
        for text in ["a".repeat(20_000), "ä".repeat(5_000), "😀".repeat(3_000), "\n".repeat(9_000)] {
            let url = issue_url("t", &text, "\n\n### Technical details\nJanitor 0.3.0");
            assert!(signing_in(&url) <= LONGEST, "{}", signing_in(&url));
            assert!(signing_in(&url) > LONGEST - 40, "{}", signing_in(&url));
            assert!(body(&url).ends_with("[shortened]\n\n\n### Technical details\nJanitor 0.3.0"));
        }
        // Even the details cannot get longer than that.
        let url = issue_url("t", "What the person wrote", &"b".repeat(20_000));
        assert!(signing_in(&url) <= LONGEST);
        assert!(body(&url).starts_with("What the person wrote"));
    }

    #[test]
    fn a_plus_stays_a_plus() {
        assert_eq!(body(&issue_url("t", "C++ 100% + 1", "")), "C++ 100% + 1");
    }

    #[test]
    fn a_text_that_just_fits_is_left_alone() {
        let room = LONGEST - signing_in(&format!("{NEW_ISSUE}?title=t&body="));
        assert!(!body(&issue_url("t", &"a".repeat(room), "")).contains("shortened"));
        assert!(body(&issue_url("t", &"a".repeat(room + 1), "")).contains("shortened"));
    }

    #[test]
    fn nobody_is_named_by_a_folder() {
        let own = Some(r"C:\Users\Max Muster");
        assert_eq!(without_names(r"No access to c:\users\max muster\AppData\x.db", own), r"No access to %USERPROFILE%\AppData\x.db");
        assert_eq!(without_names(r"D:\Users\anna\x and C:/Users/anna/y", own), r"D:\Users\…\x and C:/Users/…/y");
        assert_eq!(without_names("nothing to hide", None), "nothing to hide");
        // Lower case letters can be longer than their capitals.
        assert_eq!(without_names(r"İ C:\USERS\MAX MUSTER\x", own), r"İ %USERPROFILE%\x");
        // Whoever wants an answer gives an address, and that must arrive whole.
        assert_eq!(without_names("max.muster@example.org", Some(r"C:\Users\max.muster")), "max.muster@example.org");
        // Half a name would leave the rest behind.
        assert_eq!(without_names("x", Some("")), "x");
    }

    #[test]
    fn windows_is_named_by_its_build() {
        assert_eq!(describe("26100", Some(2314), "24H2"), "Windows 11 24H2 (26100.2314)");
        assert_eq!(describe("19045", None, "22H2"), "Windows 10 22H2 (19045)");
        assert_eq!(describe("", None, ""), "Windows");
        assert!(windows().starts_with("Windows 1"), "{}", windows());
    }

    #[test]
    fn the_log_tells_what_happened_but_not_to_which_program() {
        let log = "1798142204 Remove { id: \"hklm64:{30CA2173}\" }: started\n\
                   1798142210 Windows asks, Janitor in front: false\n\
                   broken\n\
                   1798142215 Install { id: \"KeePassXCTeam.KeePassXC\" }: NotMine(\"a \\\" b\")\n";
        assert_eq!(
            log_lines(log, 9),
            ["19:56:44 Remove: started", "19:56:50 Windows asks, Janitor in front: false", "19:56:55 Install: NotMine(…)"]
        );
        assert_eq!(log_lines(log, 1), ["19:56:55 Install: NotMine(…)"]);
        assert!(log_lines("", 5).is_empty());
    }
}
