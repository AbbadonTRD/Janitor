//! Reads what a package manager answers. What cannot be read is an error and never an empty list.

use super::ask::Answer;
use super::Manager;
use crate::version;
use regex::Regex;
use serde::Deserialize;
use serde_json::{Map, Value};
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub name: String,
    pub version: String,
    /// It came from a folder, a link or a repository. The one of the same name in the registry may be something else.
    pub foreign: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Newer {
    pub name: String,
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the answer makes no sense: {0}")]
pub struct Unreadable(pub String);

/// The questions after what is installed, the best one first. Older versions of a manager do not know all of them.
pub fn installed_lines(manager: Manager) -> &'static [&'static str] {
    match manager {
        Manager::Npm => &["ls -g --json --depth=0"],
        Manager::Pnpm => &["ls -g --json --depth=0"],
        Manager::Bun => &["pm ls -g"],
        Manager::Pip => &["-m pip list --format json --disable-pip-version-check"],
        Manager::Uv => &["tool list"],
        Manager::Dotnet => &["tool list -g --format json", "tool list -g"],
        Manager::Cargo => &["install --list"],
        // Before 2.0 it listed everything there is if it was not told to stay here. Later ones refuse the word.
        Manager::Choco => &["list -r --local-only", "list -r"],
        Manager::Vcpkg => &["list"],
        _ => &[],
    }
}

/// Nothing for managers that cannot say it. There Janitor asks the registry.
pub fn newer_line(manager: Manager) -> Option<&'static str> {
    Some(match manager {
        Manager::Npm => "outdated -g --json",
        Manager::Pnpm => "outdated -g --format json",
        Manager::Bun => "outdated -g",
        Manager::Pip => "-m pip list --outdated --format json --disable-pip-version-check",
        Manager::Uv => "tool list --outdated",
        // Only the place that Janitor installs from, see `COMMUNITY`.
        Manager::Choco => "outdated -r --source https://community.chocolatey.org/api/v2/",
        _ => return None,
    })
}

pub fn installed(manager: Manager, answer: &Answer) -> Result<Vec<Installed>, Unreadable> {
    let out = answer.out.trim();
    let mut all = match manager {
        Manager::Npm => dependencies(&object(answer)?),
        Manager::Pnpm if nothing_yet(answer) => vec![],
        Manager::Pnpm => json::<Vec<Map<String, Value>>>(answer)?.iter().flat_map(dependencies).collect(),
        Manager::Bun if nothing_yet(answer) => vec![],
        Manager::Bun => {
            fine(answer)?;
            out.lines().filter_map(|l| l.trim_start().strip_prefix(['├', '└', '|', '`'])).filter_map(bun).collect()
        }
        Manager::Pip => {
            #[derive(Deserialize)]
            struct One {
                name: String,
                version: String,
                editable_project_location: Option<String>,
            }
            let all = json::<Vec<One>>(answer)?;
            all.into_iter().map(|p| Installed { name: p.name, version: p.version, foreign: p.editable_project_location.is_some() }).collect()
        }
        Manager::Dotnet if out.starts_with('{') => {
            #[derive(Deserialize)]
            #[serde(rename_all = "camelCase")]
            struct One {
                package_id: String,
                version: String,
            }
            #[derive(Deserialize)]
            struct All {
                data: Vec<One>,
            }
            json::<All>(answer)?.data.into_iter().map(|p| plain(&p.package_id, &p.version)).collect()
        }
        Manager::Dotnet => {
            fine(answer)?;
            // A line of dashes stands between the heading, which is in the language of the person, and the tools.
            let mut lines = out.lines().skip_while(|l| !l.starts_with("---"));
            lines.next().ok_or_else(|| unreadable(answer))?;
            lines.filter_map(columns).collect()
        }
        Manager::Uv => {
            fine(answer)?;
            out.lines().filter(|l| !l.starts_with(['-', ' '])).filter_map(columns).filter(|p| starts_with_number(&p.version)).collect()
        }
        Manager::Cargo => {
            fine(answer)?;
            // The programs of each package stand below it, a little further in.
            let packages = out.lines().filter(|l| !l.starts_with(' ') && l.ends_with(':'));
            packages.filter_map(|l| columns(l.trim_end_matches(':')).map(|p| Installed { foreign: l.contains('('), ..p })).collect()
        }
        Manager::Choco => {
            fine(answer)?;
            out.lines().filter_map(|l| l.split_once('|')).filter(|(_, v)| !v.contains('|')).map(|(n, v)| plain(n, v)).collect()
        }
        Manager::Vcpkg => {
            fine(answer)?;
            // A line with brackets is a part of the one before.
            out.lines().filter(|l| l.contains(':') && !l.contains('[')).filter_map(columns).collect()
        }
        _ => return Err(unreadable(answer)),
    };
    all.retain(|p: &Installed| manager.allows(&p.name));
    all.sort_by_key(|p| p.name.to_lowercase());
    all.dedup_by(|a, b| a.name == b.name);
    Ok(all)
}

pub fn newer(manager: Manager, answer: &Answer) -> Result<Vec<Newer>, Unreadable> {
    let out = answer.out.trim();
    let one = |name: &str, from: &str, to: &str| Newer { name: name.trim().into(), from: from.trim().into(), to: to.trim().into() };
    let mut all: Vec<Newer> = match manager {
        Manager::Pnpm | Manager::Bun if nothing_yet(answer) => vec![],
        // They say with their code that there is something, so it does not count as a failure.
        Manager::Npm | Manager::Pnpm if out.is_empty() && answer.code == 0 => vec![],
        Manager::Npm | Manager::Pnpm => {
            let text = |v: &Value, key: &str| v.get(key).and_then(Value::as_str).map(str::to_string);
            let all = object(answer)?;
            // The same one can be there for several others. They then stand in a list.
            let each = all.iter().filter_map(|(n, v)| Some((n, v.as_array().map_or(Some(v), |a| a.first())?)));
            // An own version can be ahead of the one that is offered to everybody.
            each.filter_map(|(n, v)| Some(one(n, &text(v, "current")?, &text(v, "latest")?))).filter(|p| version::newer(&p.to, &p.from)).collect()
        }
        Manager::Bun => {
            fine(answer)?;
            let rows = out.lines().map(|l| l.split(['|', '│']).map(str::trim).filter(|c| !c.is_empty()).collect::<Vec<_>>());
            // Behind the name it says what kind of dependency it is, if it is not a normal one.
            let named = |c: &str| c.split_whitespace().next().unwrap_or("").to_string();
            rows.filter(|c| c.len() >= 4).map(|c| one(&named(c[0]), c[1], c[3])).filter(|p| version::newer(&p.to, &p.from)).collect()
        }
        Manager::Pip => {
            #[derive(Deserialize)]
            struct One {
                name: String,
                version: String,
                latest_version: String,
                editable_project_location: Option<String>,
            }
            let all = json::<Vec<One>>(answer)?;
            all.iter().filter(|p| p.editable_project_location.is_none()).map(|p| one(&p.name, &p.version, &p.latest_version)).collect()
        }
        Manager::Uv => {
            fine(answer)?;
            let latest = |l: &str| Some(l.split_once("[latest: ")?.1.split(']').next()?.to_string());
            out.lines().filter_map(|l| Some((columns(l)?, latest(l)?))).map(|(p, to)| one(&p.name, &p.version, &to)).collect()
        }
        Manager::Choco => {
            // 2 means that there is something, in versions that were told to say so.
            if answer.code != 2 {
                fine(answer)?;
            }
            let rows = out.lines().map(|l| l.split('|').collect::<Vec<_>>());
            // The last one says whether the person holds this version on purpose.
            rows.filter(|c| c.len() == 4 && !c[3].eq_ignore_ascii_case("true")).map(|c| one(c[0], c[1], c[2])).collect()
        }
        _ => return Err(unreadable(answer)),
    };
    all.retain(|p| manager.allows(&p.name) && !version::same(&p.to, &p.from));
    all.sort_by_key(|p| p.name.to_lowercase());
    all.dedup_by(|a, b| a.name == b.name);
    Ok(all)
}

/// What uv wrote down when it installed a tool: whether it came from elsewhere, and whether somebody wants one certain version.
pub fn receipt(text: &str) -> (bool, bool) {
    static FIRST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"requirements\s*=\s*\[\s*\{([^}]*)\}").expect("it is tested"));
    static KEY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|,)\s*([a-z]+)\s*=").expect("it is tested"));
    // The first one is the tool itself, the others are what somebody added.
    let Some(own) = FIRST.captures(text) else { return (false, false) };
    let has = |keys: &[&str]| KEY.captures_iter(&own[1]).any(|k| keys.contains(&&k[1]));
    (has(&["git", "url", "path", "directory", "editable", "index"]), has(&["specifier"]))
}

/// What `pip freeze` says about packages that did not come from a registry: `name @ address`.
pub fn from_elsewhere(frozen: &str) -> Vec<&str> {
    frozen.lines().filter_map(|l| l.split_once(" @ ")).map(|(name, _)| name.trim()).collect()
}

/// Whether Chocolatey also gets packages from somewhere else: name, address and whether it is switched off.
pub fn other_places(answer: &Answer) -> bool {
    let rows = answer.out.lines().map(|l| l.split('|').collect::<Vec<_>>()).filter(|c| c.len() > 2);
    let other = |c: &Vec<&str>| !c[2].eq_ignore_ascii_case("true") && c[1].trim_end_matches('/') != super::COMMUNITY.trim_end_matches('/');
    answer.code != 0 || rows.into_iter().any(|c| other(&c))
}

/// What `vcpkg search` lists. A line with brackets is only a part of another one.
pub fn ports(out: &str) -> Vec<super::web::Hit> {
    let one = |line: &str| {
        let p = columns(line)?;
        let text = line.split_once(&p.version)?.1.trim().to_string();
        let page = format!("https://vcpkg.io/en/package/{}", p.name);
        Manager::Vcpkg.allows(&p.name).then_some(super::web::Hit { name: p.name, version: p.version, text, maker: None, loads: None, page })
    };
    out.lines().filter(|l| !l.starts_with(' ')).filter_map(one).filter(|h| starts_with_number(&h.version)).take(20).collect()
}

fn unreadable(answer: &Answer) -> Unreadable {
    let line = [&answer.err, &answer.out].iter().flat_map(|t| t.lines()).map(str::trim).find(|l| !l.is_empty()).unwrap_or("nothing");
    Unreadable(line.chars().take(200).collect())
}

fn fine(answer: &Answer) -> Result<(), Unreadable> {
    if answer.code == 0 { Ok(()) } else { Err(unreadable(answer)) }
}

/// Some print a hint before the answer.
fn json<'a, T: Deserialize<'a>>(answer: &'a Answer) -> Result<T, Unreadable> {
    let starts = std::iter::once(0).chain(answer.out.match_indices('\n').map(|(i, _)| i + 1));
    let mut found = starts.map(|i| &answer.out[i..]).filter(|t| t.trim_start().starts_with(['{', '[']));
    found.find_map(|t| serde_json::Deserializer::from_str(t).into_iter::<T>().next()?.ok()).ok_or_else(|| unreadable(answer))
}

/// npm and pnpm also put what went wrong into the same form.
fn object(answer: &Answer) -> Result<Map<String, Value>, Unreadable> {
    let all: Map<String, Value> = json(answer)?;
    match all.get("error") {
        Some(e) if e.get("code").is_some() || e.get("summary").is_some() => {
            let said = ["summary", "message", "code"].iter().find_map(|k| e.get(k)?.as_str()).unwrap_or("error");
            Err(Unreadable(said.trim().chars().take(200).collect()))
        }
        _ => Ok(all),
    }
}

/// They want a folder of their own before they say anything. Without it nothing was ever installed.
fn nothing_yet(answer: &Answer) -> bool {
    let all = format!("{}{}", answer.out, answer.err);
    answer.code != 0
        && ["ERR_PNPM_NO_GLOBAL_BIN_DIR", "ERR_PNPM_NO_IMPORTER_MANIFEST_FOUND", "No package.json was found", "Lockfile not found", "missing lockfile"]
            .iter()
            .any(|w| all.contains(w))
}

fn dependencies(of: &Map<String, Value>) -> Vec<Installed> {
    let all = of.get("dependencies").and_then(Value::as_object).into_iter().flatten();
    all.filter_map(|(name, v)| {
        let text = |key: &str| v.get(key).and_then(Value::as_str);
        let (version, from) = (text("version")?, text("resolved").unwrap_or(""));
        let elsewhere = |t: &str| ["file:", "link:", "git"].iter().any(|s| t.starts_with(s));
        Some(Installed { foreign: elsewhere(from) || elsewhere(version) || !starts_with_number(version), ..plain(name, version) })
    })
    .collect()
}

/// `── cowsay@1.5.0`, also with a scope before the name.
fn bun(line: &str) -> Option<Installed> {
    let line = line.trim_start_matches(['─', '-', ' ']).trim();
    let at = line.char_indices().skip(1).find(|(_, c)| *c == '@')?.0;
    let version = &line[at + 1..];
    Some(Installed { foreign: !starts_with_number(version), ..plain(&line[..at], version) })
}

fn plain(name: &str, version: &str) -> Installed {
    let version = version.trim();
    Installed { name: name.trim().into(), version: version.strip_prefix('v').unwrap_or(version).into(), foreign: false }
}

/// The first two words of a line.
fn columns(line: &str) -> Option<Installed> {
    let mut words = line.split_whitespace();
    Some(plain(words.next()?, words.next()?))
}

fn starts_with_number(version: &str) -> bool {
    version.strip_prefix('v').unwrap_or(version).starts_with(|c: char| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;
    use Manager::*;

    macro_rules! sample {
        ($name:literal) => {
            include_str!(concat!("../../tests/samples/", $name))
        };
    }

    fn said(code: u32, out: &str) -> Answer {
        Answer { code, out: out.into(), err: String::new() }
    }

    fn failed(code: u32, err: &str) -> Answer {
        Answer { code, out: String::new(), err: err.into() }
    }

    fn have(m: Manager, code: u32, out: &str) -> Vec<String> {
        let show = |p: Installed| format!("{} {}{}", p.name, p.version, if p.foreign { " foreign" } else { "" });
        installed(m, &said(code, out)).unwrap().into_iter().map(show).collect()
    }

    fn get(m: Manager, code: u32, out: &str) -> Vec<String> {
        newer(m, &said(code, out)).unwrap().into_iter().map(|p| format!("{} {} {}", p.name, p.from, p.to)).collect()
    }

    /// All of these are real answers.
    #[test]
    fn reads_what_is_installed() {
        assert_eq!(
            have(Npm, 0, sample!("npm-list.txt")),
            ["@bazel/bazelisk 1.28.1", "cowsay 1.5.0", "grunt-cli 1.5.0", "gulp-cli 3.1.0", "lerna 10.1.3", "newman 6.2.3", "yarn 1.22.22"]
        );
        assert_eq!(have(Pnpm, 0, sample!("pnpm-list.txt")), ["cowsay 1.5.0"]);
        assert_eq!(have(Bun, 0, sample!("bun-list.txt")), ["cowsay 1.5.0"]);
        assert!(have(Pip, 0, sample!("pip-list.txt")).contains(&"cowsay 5.0".to_string()));
        assert_eq!(have(Uv, 0, sample!("uv-list.txt")), ["pycowsay 0.0.0.1"]);
        for text in [sample!("dotnet-list.txt"), sample!("dotnet-old.txt")] {
            assert_eq!(have(Dotnet, 0, text), ["dotnetsay 2.1.4", "nbgv 3.10.94"]);
        }
        assert_eq!(have(Cargo, 0, sample!("cargo-list.txt")), ["hexyl 0.14.0"]);
        let choco = have(Choco, 0, sample!("choco-list.txt"));
        assert!(choco.contains(&"InnoSetup 6.7.1".to_string()) && choco.contains(&"7zip.install 26.6.0".to_string()));
        assert_eq!(have(Vcpkg, 0, "zlib:x64-windows   1.3.1   A library\ncurl:x64-windows   8.1#2   A tool\ncurl[ssl]:x64-windows   Default SSL\n"), ["curl:x64-windows 8.1#2", "zlib:x64-windows 1.3.1"]);
    }

    #[test]
    fn reads_what_is_newer() {
        // The first one there is called v1.28.1 and 1.28.1, which is the same.
        assert_eq!(get(Npm, 1, sample!("npm-outdated.txt")), ["cowsay 1.5.0 1.6.0"]);
        assert_eq!(get(Pnpm, 1, sample!("pnpm-outdated.txt")), ["cowsay 1.5.0 1.6.0"]);
        assert_eq!(get(Bun, 0, sample!("bun-outdated.txt")), ["cowsay 1.5.0 1.6.0"]);
        assert_eq!(get(Bun, 0, &sample!("bun-outdated.txt").replace('|', "│").replace("cowsay  ", "cowsay (dev)")), ["cowsay 1.5.0 1.6.0"]);
        assert!(get(Pip, 0, sample!("pip-outdated.txt")).contains(&"cowsay 5.0 6.1".to_string()));
        assert_eq!(get(Uv, 0, sample!("uv-outdated.txt")), ["pycowsay 0.0.0.1 0.0.0.2"]);
        assert_eq!(get(Choco, 0, sample!("choco-outdated.txt")).len(), 13);
        assert_eq!(get(Choco, 2, "a|1.0|1.1|true\nb|1.0|1.1|false\n"), ["b 1.0 1.1"]);
    }

    #[test]
    fn nothing_installed_is_an_empty_list_and_no_error() {
        assert_eq!(have(Npm, 0, r#"{"name": "npm"}"#).len(), 0);
        assert_eq!(have(Pnpm, 0, "[]").len() + have(Pnpm, 0, r#"[{"path":"x","private":true}]"#).len(), 0);
        for (m, err) in [
            (Pnpm, "ERR_PNPM_NO_GLOBAL_BIN_DIR  Unable to find the global bin directory"),
            (Bun, "error: No package.json was found for directory \"C:\\x\""),
            (Bun, "error: Lockfile not found"),
        ] {
            assert_eq!(installed(m, &failed(1, err)), Ok(vec![]), "{err}");
            assert_eq!(newer(m, &failed(1, err)), Ok(vec![]), "{err}");
        }
        assert_eq!(have(Pip, 0, "[]").len(), 0);
        assert_eq!(installed(Uv, &failed(0, "No tools installed")), Ok(vec![]));
        assert_eq!(have(Dotnet, 0, r#"{"version":1,"data":[]}"#).len(), 0);
        assert_eq!(have(Dotnet, 0, "Paket-ID      Version      Befehle\n----------------------------------\n").len(), 0);
        assert_eq!(have(Cargo, 0, "").len(), 0);
        assert_eq!(have(Vcpkg, 0, sample!("vcpkg-list.txt")).len(), 0);
        for (m, out) in [(Npm, "{}"), (Npm, ""), (Pnpm, "{}"), (Pnpm, ""), (Pip, "[]"), (Uv, ""), (Choco, ""), (Bun, "bun outdated v1.5.0 (9749a871a)")] {
            assert_eq!(get(m, 0, out).len(), 0, "{m:?} {out}");
        }
    }

    #[test]
    fn an_answer_nobody_knows_is_an_error_and_never_an_empty_list() {
        for m in Manager::ALL {
            for bad in [failed(1, "something broke"), failed(0xC000_0005, ""), failed(9009, "'npm' is not recognized")] {
                assert!(installed(m, &bad).is_err(), "{m:?} {bad:?}");
                assert!(newer(m, &bad).is_err(), "{m:?} {bad:?}");
            }
        }
        for m in [Npm, Pnpm, Pip, Dotnet] {
            assert!(installed(m, &said(0, "hello")).is_err(), "{m:?}");
        }
        let npm = said(1, "{\n \"error\": {\"code\": \"ENOTFOUND\", \"summary\": \"request to https://registry.npmjs.org/cowsay failed\"}\n}");
        assert_eq!(newer(Npm, &npm), Err(Unreadable("request to https://registry.npmjs.org/cowsay failed".into())));
        // There is a package with that name too.
        assert_eq!(have(Npm, 0, r#"{"dependencies":{"error":{"version":"10.4.0"}}}"#), ["error 10.4.0"]);
        assert_eq!(get(Npm, 1, r#"{"error":{"current":"10.3.0","latest":"10.4.0"}}"#), ["error 10.3.0 10.4.0"]);
        assert_eq!(installed(Cargo, &failed(101, "error: failed to parse\nmore")), Err(Unreadable("error: failed to parse".into())));
    }

    #[test]
    fn what_comes_from_a_folder_or_git_is_never_updated() {
        let npm = r#"{"dependencies":{"a":{"version":"1.0.0","resolved":"file:../../a"},"b":{"version":"1.0.0","resolved":"git+ssh://git@github.com/b/b.git#1"},"c":{"version":"1.0.0","resolved":"https://registry.npmjs.org/c/-/c-1.0.0.tgz"},"d":{"missing":true}}}"#;
        assert_eq!(have(Npm, 1, npm), ["a 1.0.0 foreign", "b 1.0.0 foreign", "c 1.0.0"]);
        assert_eq!(have(Pnpm, 0, r#"[{"dependencies":{"a":{"version":"link:../a"}}}]"#), ["a link:../a foreign"]);
        assert_eq!(have(Bun, 0, "C:\\x node_modules (2)\n├── @a/b@github:a/b#1\n└── @c/d@2.0.0"), ["@a/b github:a/b#1 foreign", "@c/d 2.0.0"]);
        assert_eq!(have(Pip, 0, r#"[{"name":"a","version":"1.0","editable_project_location":"C:\\a"}]"#), ["a 1.0 foreign"]);
        assert_eq!(get(Pip, 0, r#"[{"name":"a","version":"1.0","latest_version":"2.0","editable_project_location":"C:\\a"}]"#).len(), 0);
        assert_eq!(have(Cargo, 0, "a v1.0.0 (C:\\a):\n    a.exe\nb v2.0.0 (https://github.com/b/b#123):\n    b.exe\nc v3.0.0:\n    c.exe"), ["a 1.0.0 foreign", "b 2.0.0 foreign", "c 3.0.0"]);
        // What is offered can be older, if somebody took one that is still in the making.
        assert_eq!(get(Npm, 1, r#"{"a":{"current":"2.0.0-beta.1","latest":"1.9.0"},"b":{"current":"1.0.0","latest":"linked"},"c":[{"current":"1.0.0","latest":"1.1.0"}]}"#), ["c 1.0.0 1.1.0"]);
    }

    #[test]
    fn a_hint_before_the_answer_does_not_matter() {
        assert_eq!(have(Pip, 0, "WARNING: something [1]\n[notice] new\n[{\"name\":\"a\",\"version\":\"1.0\"}]\nmore"), ["a 1.0"]);
    }
}
