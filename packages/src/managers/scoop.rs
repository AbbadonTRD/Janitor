//! Scoop keeps everything in folders of the account, so Janitor reads those. Its own commands take seconds for it.

use super::read::{Installed, Newer};
use super::web::Hit;
use super::Manager;
use crate::version;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

/// The installer of Scoop, <https://github.com/ScoopInstaller/Install>, released into the public domain (Unlicense).
/// This is `install.ps1` of commit e983215f03f87e63e341337fe106fb5fc9c35bd1, unchanged. There is neither a checksum nor
/// a signature for it at its maker, so Janitor brings along one that was read and does not fetch any other.
pub const SCRIPT: &[u8] = include_bytes!("../../../rules/scoop-install.ps1");

#[derive(Deserialize)]
struct Manifest {
    version: String,
    #[serde(default)]
    description: Text,
    #[serde(default)]
    homepage: Text,
}

/// Some write a list of lines.
#[derive(Deserialize)]
#[serde(untagged)]
enum Text {
    One(String),
    Many(Vec<String>),
    Other(serde::de::IgnoredAny),
}

impl Default for Text {
    fn default() -> Self {
        Self::One(String::new())
    }
}

impl From<Text> for String {
    fn from(text: Text) -> Self {
        match text {
            Text::One(one) => one,
            Text::Many(all) => all.join(" "),
            Text::Other(_) => Self::new(),
        }
    }
}

#[derive(Deserialize, Default)]
struct Kept {
    bucket: Option<String>,
    /// The person wants this version and no other.
    #[serde(default)]
    hold: bool,
}

fn json<T: DeserializeOwned>(file: &Path) -> Option<T> {
    let bytes = std::fs::read(file).ok()?;
    serde_json::from_str(super::ask::text(&bytes).trim()).ok()
}

/// What Scoop keeps about an app. Since September 2026 these files begin with `scoop-`, and older ones stay as they are.
fn kept<T: DeserializeOwned>(root: &Path, name: &str, file: &str) -> Option<T> {
    let current = root.join("apps").join(name).join("current");
    json(&current.join(format!("scoop-{file}"))).or_else(|| json(&current.join(file)))
}

fn names(folder: &Path) -> Vec<String> {
    folder.read_dir().into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()
}

pub fn installed(root: &Path) -> Vec<Installed> {
    let apps = root.join("apps");
    let one = |name: String| {
        // It stands in the list like an app, but it is the manager itself.
        if name.eq_ignore_ascii_case("scoop") {
            let there = root.join(r"shims\scoop.cmd").is_file();
            return there.then(|| Installed { name: "scoop".into(), version: String::new(), foreign: true });
        }
        let version = kept::<Manifest>(root, &name, "manifest.json")?.version;
        let from: Kept = kept(root, &name, "install.json")?;
        Manager::Scoop.allows(&name).then(|| Installed { name, version, foreign: from.bucket.is_none() })
    };
    let mut all: Vec<_> = names(&apps).into_iter().filter_map(one).collect();
    all.sort_by_key(|p| p.name.to_lowercase());
    all
}

/// What the collections have in a newer version. They have to be up to date for that.
pub fn newer(root: &Path, known: &[Installed]) -> Vec<Newer> {
    let one = |p: &Installed| {
        let from: Kept = kept(root, &p.name, "install.json")?;
        if p.foreign || from.hold || p.version == "nightly" {
            return None;
        }
        let to = json::<Manifest>(&manifests(root, &from.bucket?).join(format!("{}.json", p.name)))?.version;
        // Some versions are words or dates that nobody can compare. The collection only ever goes forward.
        let is_newer = version::order(&to, &p.version).map_or(to != p.version, |o| o.is_gt());
        is_newer.then(|| Newer { name: p.name.clone(), from: p.version.clone(), to })
    };
    known.iter().filter_map(one).collect()
}

fn manifests(root: &Path, bucket: &str) -> PathBuf {
    let folder = root.join("buckets").join(bucket);
    let inner = folder.join("bucket");
    if inner.is_dir() { inner } else { folder }
}

/// Everything in all collections. The one that comes with Scoop goes first, as it does when Scoop looks for a name.
pub fn all(root: &Path) -> Vec<Hit> {
    let mut buckets = names(&root.join("buckets"));
    buckets.sort_by_key(|b| (b != "main", b != "extras", b.clone()));
    let mut found: Vec<Hit> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for bucket in &buckets {
        let folder = manifests(root, bucket);
        for file in names(&folder) {
            let Some(name) = file.strip_suffix(".json").filter(|n| Manager::Scoop.allows(n)) else { continue };
            if !seen.insert(name.to_lowercase()) {
                continue;
            }
            let Some(m) = json::<Manifest>(&folder.join(&file)) else { continue };
            let page: String = m.homepage.into();
            found.push(Hit {
                name: name.into(),
                version: m.version,
                text: String::from(m.description).split_whitespace().collect::<Vec<_>>().join(" "),
                maker: None,
                loads: None,
                page: if page.starts_with("https://") { page } else { "https://scoop.sh".into() },
            });
        }
    }
    found
}

/// The same for one search. Reading thousands of small files takes a while, so they stay known until a collection changes.
pub fn search_in(root: &Path, query: &str) -> Vec<Hit> {
    type Seen = (PathBuf, Vec<(String, Option<SystemTime>)>, Vec<Hit>);
    static LAST: Mutex<Option<Seen>> = Mutex::new(None);
    let state = names(&root.join("buckets")).into_iter().map(|b| {
        let changed = std::fs::metadata(manifests(root, &b)).and_then(|m| m.modified()).ok();
        (b, changed)
    });
    let state: Vec<_> = state.collect();
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if !last.as_ref().is_some_and(|(r, s, _)| r == root && *s == state) {
        *last = Some((root.into(), state, all(root)));
    }
    last.as_ref().map(|(_, _, all)| search(all, query)).unwrap_or_default()
}

/// Names that begin with it first, then those that have it in them, then those that only write about it.
pub fn search(all: &[Hit], query: &str) -> Vec<Hit> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return vec![];
    }
    let rank = |h: &Hit| {
        let name = h.name.to_lowercase();
        if name == query {
            Some(0)
        } else if name.starts_with(&query) {
            Some(1)
        } else if name.contains(&query) {
            Some(2)
        } else {
            h.text.to_lowercase().contains(&query).then_some(3)
        }
    };
    let mut found: Vec<_> = all.iter().filter_map(|h| Some((rank(h)?, h))).collect();
    found.sort_by(|(a, x), (b, y)| (a, x.name.len(), &x.name).cmp(&(b, y.name.len(), &y.name)));
    found.into_iter().take(20).map(|(_, h)| h.clone()).collect()
}

/// Its installer refuses a folder that is not empty, also if a download that broke off left something in it. Takes
/// that away, and nothing if there is anything else in the folder.
pub fn clear_half(root: &Path) {
    let only = |folder: &Path, allowed: &[&str]| names(folder).iter().all(|n| allowed.contains(&n.as_str()));
    let half = !root.join(r"shims\scoop.cmd").exists()
        && only(root, &["apps", "buckets", "shims"])
        && only(&root.join("apps"), &["scoop"])
        && only(&root.join("buckets"), &["main"])
        && only(&root.join("shims"), &["scoop", "scoop.ps1"]);
    if half && root.is_dir() {
        let _ = std::fs::remove_dir_all(root);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    fn folder(files: &[(&str, &str)]) -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        for (file, text) in files {
            let at = folder.path().join(file);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, text).unwrap();
        }
        folder
    }

    /// If somebody changes it, they have to read it again and write down the new one here.
    #[test]
    fn the_script_is_the_one_that_was_read() {
        let hash: String = Sha256::digest(SCRIPT).iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hash, "4d2e09ddc6deba5268dc8125f5234c16327cc3f39b104172e91fe3838ac9c639");
    }

    #[test]
    fn reads_what_is_there_and_what_is_newer() {
        let f = folder(&[
            (r"shims\scoop.cmd", "x"),
            (r"apps\scoop\current\bin\scoop.ps1", "x"),
            (r"apps\jq\current\manifest.json", r#"{"version":"1.7"}"#),
            (r"apps\jq\current\install.json", r#"{"bucket":"main","architecture":"64bit"}"#),
            (r"apps\held\current\manifest.json", r#"{"version":"1.0"}"#),
            (r"apps\held\current\install.json", r#"{"bucket":"main","hold":true}"#),
            (r"apps\own\current\manifest.json", "\u{feff}{\"version\":\"1.0\"}"),
            (r"apps\own\current\install.json", r#"{"url":"C:\\own.json"}"#),
            (r"apps\dated\current\manifest.json", r#"{"version":"r12b"}"#),
            (r"apps\dated\current\install.json", r#"{"bucket":"extras"}"#),
            (r"apps\ahead\current\manifest.json", r#"{"version":"3.0"}"#),
            (r"apps\ahead\current\install.json", r#"{"bucket":"extras"}"#),
            // Installing broke off, and Scoop itself says that it failed.
            (r"apps\half\current\manifest.json", r#"{"version":"1.0"}"#),
            (r"apps\broken\current\manifest.json", "{"),
            (r"buckets\main\bucket\jq.json", r#"{"version":"1.8.1","description":"JSON","homepage":"https://jqlang.org"}"#),
            (r"buckets\main\bucket\held.json", r#"{"version":"2.0"}"#),
            (r"buckets\main\bucket\own.json", r#"{"version":"2.0"}"#),
            (r"buckets\extras\dated.json", r#"{"version":"r13","description":["one","two"],"homepage":"javascript:x"}"#),
            (r"buckets\extras\ahead.json", r#"{"version":"2.9"}"#),
            (r"buckets\extras\jq.json", r#"{"version":"0.1"}"#),
            (r"buckets\extras\bad.json", "nothing"),
            (r"buckets\extras\README.md", "x"),
        ]);
        let known = installed(f.path());
        let shown: Vec<_> = known.iter().map(|p| (p.name.as_str(), p.version.as_str(), p.foreign)).collect();
        assert_eq!(shown, [("ahead", "3.0", false), ("dated", "r12b", false), ("held", "1.0", false), ("jq", "1.7", false), ("own", "1.0", true), ("scoop", "", true)]);
        let newer: Vec<_> = newer(f.path(), &known).into_iter().map(|n| (n.name, n.to)).collect();
        assert_eq!(newer, [("dated".to_string(), "r13".to_string()), ("jq".into(), "1.8.1".into())]);
        let all = all(f.path());
        assert_eq!(all.iter().filter(|h| h.name == "jq").map(|h| h.version.as_str()).collect::<Vec<_>>(), ["1.8.1"]);
        let dated = all.iter().find(|h| h.name == "dated").unwrap();
        assert_eq!((dated.text.as_str(), dated.page.as_str()), ("one two", "https://scoop.sh"));
        assert_eq!(all.len(), 5);
    }

    /// Since September 2026 its files begin with `scoop-`. What was there before keeps the old names.
    #[test]
    fn reads_the_files_under_their_new_names_too() {
        let f = folder(&[
            (r"apps\hexyl\current\scoop-manifest.json", r#"{"version":"0.14.0"}"#),
            (r"apps\hexyl\current\scoop-install.json", r#"{"bucket":"main","architecture":"64bit"}"#),
            // An app may bring files that are called like the old ones, and a new one counts more.
            (r"apps\hexyl\current\manifest.json", r#"{"version":"9.9"}"#),
            (r"apps\held\current\scoop-manifest.json", r#"{"version":"1.0"}"#),
            (r"apps\held\current\scoop-install.json", r#"{"bucket":"main","hold":true}"#),
            // Held after Scoop itself was updated: only one of the two is new then.
            (r"apps\mixed\current\manifest.json", r#"{"version":"1.0"}"#),
            (r"apps\mixed\current\install.json", r#"{"bucket":"main"}"#),
            (r"apps\mixed\current\scoop-install.json", r#"{"bucket":"main","hold":true}"#),
            (r"buckets\main\bucket\hexyl.json", r#"{"version":"0.17.0"}"#),
            (r"buckets\main\bucket\held.json", r#"{"version":"2.0"}"#),
            (r"buckets\main\bucket\mixed.json", r#"{"version":"2.0"}"#),
        ]);
        let known = installed(f.path());
        let shown: Vec<_> = known.iter().map(|p| (p.name.as_str(), p.version.as_str(), p.foreign)).collect();
        assert_eq!(shown, [("held", "1.0", false), ("hexyl", "0.14.0", false), ("mixed", "1.0", false)]);
        let newer: Vec<_> = newer(f.path(), &known).into_iter().map(|n| (n.name, n.to)).collect();
        assert_eq!(newer, [("hexyl".to_string(), "0.17.0".to_string())]);
    }

    #[test]
    fn without_scoop_nothing_is_there() {
        let f = folder(&[(r"apps\scoop\current\scoop.zip", "half")]);
        assert_eq!((installed(f.path()).len(), all(f.path()).len()), (0, 0));
        assert_eq!(installed(&f.path().join("gone")).len(), 0);
    }

    #[test]
    fn the_name_counts_more_than_the_text() {
        let hit = |name: &str, text: &str| Hit { name: name.into(), version: "1".into(), text: text.into(), maker: None, loads: None, page: String::new() };
        let all = [hit("other", "works with GREP"), hit("ripgrep", ""), hit("grepcidr", ""), hit("grep", ""), hit("none", "")];
        let names = |q: &str| search(&all, q).into_iter().map(|h| h.name).collect::<Vec<_>>();
        assert_eq!(names(" Grep "), ["grep", "grepcidr", "ripgrep", "other"]);
        assert_eq!((names("").len(), names("zzz").len()), (0, 0));
    }

    #[test]
    fn a_collection_that_changed_is_read_again() {
        let f = folder(&[(r"buckets\main\bucket\jq.json", r#"{"version":"1.7"}"#)]);
        let seen = || search_in(f.path(), "jq").into_iter().map(|h| h.name).collect::<Vec<_>>();
        assert_eq!((seen(), seen()), (vec!["jq".to_string()], vec!["jq".to_string()]));
        std::thread::sleep(std::time::Duration::from_millis(30));
        std::fs::write(f.path().join(r"buckets\main\bucket\jqp.json"), r#"{"version":"1"}"#).unwrap();
        assert_eq!(seen(), ["jq", "jqp"]);
    }

    #[test]
    fn half_an_installation_does_not_stay_in_the_way() {
        let f = folder(&[(r"s\apps\scoop\current\scoop.zip", "half"), (r"s\buckets\main\x.zip", "half")]);
        clear_half(&f.path().join("s"));
        assert!(!f.path().join("s").exists());
        for (other, _) in [(r"s\apps\jq\current\jq.exe", ""), (r"s\persist\x", ""), (r"s\my file.txt", ""), (r"s\shims\scoop.cmd", ""), (r"s\buckets\extras\x", "")] {
            let f = folder(&[(r"s\apps\scoop\current\scoop.zip", "half"), (other, "mine")]);
            clear_half(&f.path().join("s"));
            assert!(f.path().join(other).exists(), "{other}");
        }
        clear_half(&f.path().join("gone"));
    }
}
