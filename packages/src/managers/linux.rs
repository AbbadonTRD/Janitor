//! Homebrew, Snap and APT. They only exist inside of a Linux, and Windows can have one in it.

use super::find::Spots;
use super::read::{Installed, Newer};
use super::web::Hit;
use super::{word, Manager, Outside, Trouble, COMPARING, READING};
use janitor_core::run::RunKind;
use serde_json::Value;
use std::collections::HashSet;
use std::time::Duration;
use windows_registry::CURRENT_USER;

/// Where Windows keeps the Linux systems of this account.
const SYSTEMS: &str = r"Software\Microsoft\Windows\CurrentVersion\Lxss";
/// Homebrew always lies here in a Linux.
const BREW: &str = "/home/linuxbrew/.linuxbrew/bin/brew";
/// The first question also starts the Linux.
const STARTING: Duration = Duration::from_secs(120);

/// The Linux that starts when nobody names one, or the first other one. Read without starting any.
pub fn system() -> Option<String> {
    let all = CURRENT_USER.open(SYSTEMS).ok()?;
    let first = all.get_string("DefaultDistribution").unwrap_or_default();
    let keys: Vec<String> = all.keys().ok()?.collect();
    let names = |only: bool| {
        let keys = keys.iter().filter(|k| k.eq_ignore_ascii_case(&first) == only);
        keys.filter_map(|k| all.open(k).ok()?.get_string("DistributionName").ok()).collect::<Vec<_>>()
    };
    pick(&names(true)).or_else(|| pick(&names(false)))
}

/// Docker has some of its own, and nobody should change anything in there.
fn pick(names: &[String]) -> Option<String> {
    let good = |n: &&String| {
        let plain = n.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
        plain && !n.is_empty() && !n.starts_with('-') && !["docker", "rancher", "podman"].iter().any(|d| n.to_lowercase().starts_with(d))
    };
    names.iter().find(good).cloned()
}

/// Windows itself only has a small program that fetches the real one.
pub fn has_wsl(spots: &Spots) -> bool {
    spots.programs.join(r"WSL\wsl.exe").is_file()
}

/// What tells Windows which Linux is meant.
pub fn chosen() -> Option<String> {
    system().map(|s| format!("-d {s} "))
}

/// The rest of the line after that. Homebrew refuses to work for the administrator of the Linux, the others need them.
pub fn line(manager: Manager, arguments: &str) -> Option<String> {
    Some(match manager {
        Manager::Brew => format!("-e {BREW} {arguments}"),
        Manager::Snap => format!("-u root -e snap {arguments}"),
        Manager::Apt => format!("-u root -e env LC_ALL=C DEBIAN_FRONTEND=noninteractive apt-get {arguments}"),
        _ => return None,
    })
}

/// Without a package of exactly this name, APT would take it as a pattern and install all that fit. An address of
/// another kind of processor stands behind the name.
pub fn install_line(name: &str) -> String {
    let (bare, install) = (name.split(':').next().unwrap_or(name), Manager::Apt.command(RunKind::Install, name));
    let install = install.map(|c| c.arguments).unwrap_or_default();
    format!(
        "-u root -e sh -c \"apt-cache pkgnames {bare} | grep -qxF {bare} && exec env LC_ALL=C DEBIAN_FRONTEND=noninteractive apt-get {install}; \
         echo 'error: there is no package {bare} here' >&2; exit 1\""
    )
}

fn ask(manager: Manager, inside: &str, limit: Duration, outside: &dyn Outside) -> Result<String, Trouble> {
    let answer = outside.ask(manager, inside, limit)?;
    let gone = |t: &str| t.contains("No such file or directory") || t.contains("command not found");
    match answer.code {
        0 => Ok(answer.out),
        // There is a Linux, but not this manager in it.
        127 => Err(Trouble::Missing),
        _ if gone(&answer.err) || gone(&answer.out) => Err(Trouble::Missing),
        _ => Err(Trouble::of(&answer)),
    }
}

const APT: &str = "-u root -e env LC_ALL=C";

pub fn installed(manager: Manager, outside: &dyn Outside) -> Result<Vec<Installed>, Trouble> {
    let get = |inside: &str| ask(manager, inside, STARTING, outside);
    let plain = |name: &str, version: &str| Installed { name: name.into(), version: version.into(), foreign: false };
    let mut all: Vec<Installed> = match manager {
        // Hundreds of parts come along with a Linux. Those that somebody wanted are marked.
        Manager::Apt => {
            let wanted = get(&format!("{APT} apt-mark showmanual"))?;
            let wanted: HashSet<&str> = wanted.lines().map(str::trim).collect();
            let all = get(&format!("{APT} apt list --installed"))?;
            apt(&all).filter(|(n, _, _)| wanted.contains(n)).map(|(n, v, _)| plain(n, v)).collect()
        }
        Manager::Snap => table(&get("-u root -e snap list")?).map(|c| plain(c[0], c[1])).collect(),
        _ => {
            let all = json(&get(&format!("-e {BREW} info --json=v2 --installed"))?)?;
            all.iter().filter_map(|f| Some(plain(f["name"].as_str()?, f["installed"][0]["version"].as_str()?))).collect()
        }
    };
    all.retain(|p| manager.allows(&p.name));
    all.sort_by_key(|p| p.name.to_lowercase());
    Ok(all)
}

/// The version of one package of APT, also of one that only came along with another.
pub fn look(name: &str, outside: &dyn Outside) -> Result<Option<String>, Trouble> {
    let all = ask(Manager::Apt, &format!("{APT} apt list --installed"), STARTING, outside)?;
    let found = apt(&all).find(|(n, _, _)| *n == name).map(|(_, version, _)| version.to_string());
    Ok(found)
}

pub fn newer(manager: Manager, known: &[Installed], outside: &dyn Outside) -> Result<Vec<Newer>, Trouble> {
    let get = |inside: &str| ask(manager, inside, COMPARING, outside);
    let one = |name: &str, from: &str, to: &str| Newer { name: name.into(), from: from.into(), to: to.into() };
    let mut all: Vec<Newer> = match manager {
        Manager::Apt => {
            get(&format!("{APT} apt-get update -q"))?;
            let all = get(&format!("{APT} apt list --upgradable"))?;
            apt(&all).filter_map(|(n, to, rest)| Some(one(n, rest.split_once("from: ")?.1.trim_end_matches(']'), to))).collect()
        }
        Manager::Snap => {
            let all = get("-u root -e snap refresh --list")?;
            let from = |n: &str| known.iter().find(|p| p.name == n).map_or("", |p| p.version.as_str());
            table(&all).map(|c| one(c[0], from(c[0]), c[1])).collect()
        }
        _ => {
            get(&format!("-e {BREW} update --quiet"))?;
            let all = json(&get(&format!("-e {BREW} outdated --json=v2"))?)?;
            let each = all.iter().filter(|f| f["pinned"] != Value::Bool(true));
            each.filter_map(|f| Some(one(f["name"].as_str()?, f["installed_versions"][0].as_str()?, f["current_version"].as_str()?))).collect()
        }
    };
    all.retain(|p| manager.allows(&p.name) && p.from != p.to);
    Ok(all)
}

pub fn search(manager: Manager, query: &str, outside: &dyn Outside) -> Result<Vec<Hit>, Trouble> {
    let Some(query) = word(query) else { return Ok(vec![]) };
    let get = |inside: &str| ask(manager, inside, READING, outside);
    let hit = |name: &str, version: &str, text: &str, maker: Option<&str>, page: String| Hit {
        name: name.into(),
        version: version.into(),
        text: text.trim().into(),
        maker: maker.map(str::to_string),
        loads: None,
        page,
    };
    let mut all: Vec<Hit> = match manager {
        Manager::Apt => {
            let all = get(&format!("{APT} apt-cache search --names-only {query}"))?;
            let one = |l: &str| l.split_once(" - ").map(|(n, t)| hit(n, "", t, None, format!("https://packages.ubuntu.com/{n}")));
            super::scoop::search(&all.lines().filter_map(one).collect::<Vec<_>>(), query)
        }
        Manager::Snap => {
            let all = get(&format!("-u root -e snap find {query}"))?;
            // A sign behind the name of the maker says that somebody checked who that is.
            let maker = |m: &str| m.trim_end_matches(|c: char| !c.is_alphanumeric()).to_string();
            let one = |c: Vec<&str>| (c.len() >= 5).then(|| hit(c[0], c[1], &c[4..].join(" "), Some(&maker(c[2])), format!("https://snapcraft.io/{}", c[0])));
            table(&all).filter_map(one).collect()
        }
        _ => {
            let all = get(&format!("-e {BREW} search --formula {query}"))?;
            let names: Vec<&str> = all.split_whitespace().filter(|n| manager.allows(n)).take(15).collect();
            if names.is_empty() {
                return Ok(vec![]);
            }
            let all = json(&get(&format!("-e {BREW} info --json=v2 --formula {}", names.join(" ")))?)?;
            let one = |f: &Value| {
                let name = f["name"].as_str()?;
                Some(hit(name, f["versions"]["stable"].as_str()?, f["desc"].as_str().unwrap_or(""), None, format!("https://formulae.brew.sh/formula/{name}")))
            };
            all.iter().filter_map(one).collect()
        }
    };
    all.retain(|h| manager.allows(&h.name));
    all.truncate(20);
    Ok(all)
}

/// Homebrew keeps the programs in this part. The other one is only for the Mac.
fn json(out: &str) -> Result<Vec<Value>, Trouble> {
    let mut all: Value = serde_json::from_str(out).map_err(|_| Trouble::Said("?".into()))?;
    match all["formulae"].take() {
        Value::Array(all) => Ok(all),
        _ => Err(Trouble::Said("?".into())),
    }
}

/// `name/where,now 1.2-3 amd64 [installed]`: name, version and the rest.
fn apt(out: &str) -> impl Iterator<Item = (&str, &str, &str)> {
    out.lines().filter_map(|l| {
        let (name, rest) = l.split_once('/')?;
        let mut words = rest.splitn(4, ' ').skip(1);
        let (version, _, rest) = (words.next()?, words.next()?, words.next().unwrap_or(""));
        Some((name, version, rest))
    })
}

/// The lines below the heading, in words.
fn table(out: &str) -> impl Iterator<Item = Vec<&str>> {
    let lines = out.lines().skip_while(|l| !l.starts_with("Name ")).skip(1);
    lines.map(|l| l.split_whitespace().collect::<Vec<_>>()).filter(|c| c.len() >= 3)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::managers::ask::Answer;
    use Manager::*;

    struct Linux(Vec<(&'static str, u32, &'static str)>);

    impl Outside for Linux {
        fn ask(&self, _: Manager, line: &str, _: Duration) -> Result<Answer, Trouble> {
            let found = self.0.iter().find(|(part, _, _)| line.contains(part)).unwrap_or_else(|| panic!("nobody expected {line}"));
            let (out, err) = if found.1 == 0 { (found.2, "") } else { ("", found.2) };
            Ok(Answer { code: found.1, out: out.into(), err: err.into() })
        }
        fn fetch(&self, address: &str) -> Result<Option<Vec<u8>>, Trouble> {
            panic!("{address}")
        }
    }

    fn known(all: &[Installed]) -> Vec<(&str, &str)> {
        all.iter().map(|p| (p.name.as_str(), p.version.as_str())).collect()
    }

    #[test]
    fn apt_shows_what_somebody_wanted_and_every_update() {
        let linux = Linux(vec![
            ("showmanual", 0, "hello\nbash\n"),
            ("--installed", 0, "Listing...\nbash/noble,now 5.2.21-2ubuntu4 amd64 [installed]\nhello/noble,now 2.10-3build1 amd64 [installed]\nlibc6/noble,now 2.39 amd64 [installed,automatic]\n"),
            ("apt-get update", 0, "Reading package lists..."),
            ("--upgradable", 0, "Listing...\nlibc6/noble-updates,noble-security 2.40 amd64 [upgradable from: 2.39]\n"),
        ]);
        assert_eq!(known(&installed(Apt, &linux).unwrap()), [("bash", "5.2.21-2ubuntu4"), ("hello", "2.10-3build1")]);
        assert_eq!(newer(Apt, &[], &linux), Ok(vec![Newer { name: "libc6".into(), from: "2.39".into(), to: "2.40".into() }]));
        // What came along with something else is not shown, but its update still has to be seen.
        assert_eq!(crate::managers::look(Apt, "libc6", &linux), Ok(Some("2.39".into())));
        assert_eq!(crate::managers::look(Apt, "libc", &linux), Ok(None));
        let linux = Linux(vec![("--names-only hello", 0, "hello-traditional - friendly greeting\nhello - example package based on GNU hello\n")]);
        let found = search(Apt, "hello", &linux).unwrap();
        assert_eq!(found.iter().map(|h| h.name.as_str()).collect::<Vec<_>>(), ["hello", "hello-traditional"]);
    }

    #[test]
    fn snap_answers_in_tables() {
        let linux = Linux(vec![
            ("snap list", 0, "Name    Version   Rev    Tracking       Publisher   Notes\ncore22  20260101  1748   latest/stable  canonical✓  base\nhello   2.10      42     latest/stable  canonical✓  -\n"),
            ("refresh --list", 0, "Name   Version  Rev  Size   Publisher   Notes\nhello  2.12     43   98kB   canonical✓  -\n"),
            ("snap find hello", 0, "Name         Version  Publisher   Notes  Summary\nhello        2.10     canonical✓  -      GNU Hello, the \"hello world\" snap\nhello-world  6.4      canonical✓  -      The 'hello-world' of snaps\n"),
        ]);
        let all = installed(Snap, &linux).unwrap();
        assert_eq!(known(&all), [("core22", "20260101"), ("hello", "2.10")]);
        assert_eq!(newer(Snap, &all, &linux), Ok(vec![Newer { name: "hello".into(), from: "2.10".into(), to: "2.12".into() }]));
        let found = search(Snap, "hello", &linux).unwrap();
        assert_eq!((found[0].maker.as_deref(), found[0].text.as_str(), found.len()), (Some("canonical"), "GNU Hello, the \"hello world\" snap", 2));
        // The first one is a real answer of a Linux without any.
        let linux = Linux(vec![("snap list", 0, "No snaps are installed yet. Try 'snap install hello-world'."), ("refresh", 0, "All snaps up to date.")]);
        assert_eq!((installed(Snap, &linux), newer(Snap, &[], &linux)), (Ok(vec![]), Ok(vec![])));
    }

    #[test]
    fn homebrew_answers_in_json() {
        let linux = Linux(vec![
            ("info --json=v2 --installed", 0, r#"{"formulae":[{"name":"jq","installed":[{"version":"1.7"}]}],"casks":[]}"#),
            ("update --quiet", 0, ""),
            ("outdated", 0, r#"{"formulae":[{"name":"jq","installed_versions":["1.7"],"current_version":"1.8","pinned":false},{"name":"old","installed_versions":["1"],"current_version":"2","pinned":true}]}"#),
            ("search --formula jq", 0, "jq\njqp\n"),
            ("--formula jq jqp", 0, r#"{"formulae":[{"name":"jq","desc":"JSON","versions":{"stable":"1.8"}},{"name":"jqp","desc":null,"versions":{"stable":"0.7"}}]}"#),
        ]);
        assert_eq!(known(&installed(Brew, &linux).unwrap()), [("jq", "1.7")]);
        assert_eq!(newer(Brew, &[], &linux).unwrap().iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["jq"]);
        assert_eq!(search(Brew, "jq", &linux).unwrap().len(), 2);
    }

    #[test]
    fn a_linux_without_this_manager_says_so() {
        for (code, err) in [(127, ""), (1, "<3>WSL ERROR: CreateProcessCommon:640: execvpe(snap) failed: No such file or directory")] {
            assert_eq!(installed(Snap, &Linux(vec![("snap", code, err)])), Err(Trouble::Missing), "{err}");
        }
        let linux = Linux(vec![("snap", 1, "error: cannot list snaps: cannot communicate with server")]);
        assert_eq!(installed(Snap, &linux), Err(Trouble::Said("cannot list snaps: cannot communicate with server".into())));
        let linux = Linux(vec![("apt-get update", 100, "W: Failed to fetch http://x  Temporary failure in name resolution")]);
        assert_eq!(newer(Apt, &[], &linux), Err(Trouble::Offline));
    }

    #[test]
    fn docker_keeps_its_own_linux_to_itself() {
        let all = |names: &[&str]| pick(&names.iter().map(|n| n.to_string()).collect::<Vec<_>>());
        assert_eq!(all(&["docker-desktop", "Ubuntu-24.04"]).as_deref(), Some("Ubuntu-24.04"));
        assert_eq!(all(&["docker-desktop", "podman-machine-default", "a b", "-x", "a&b", ""]), None);
    }

    /// `apt-get install a.` takes everything with an "a" in it if there is no package of that name.
    #[test]
    fn apt_never_guesses_which_package_is_meant() {
        assert_eq!(
            install_line("python3.12:amd64"),
            "-u root -e sh -c \"apt-cache pkgnames python3.12 | grep -qxF python3.12 && exec env LC_ALL=C DEBIAN_FRONTEND=noninteractive apt-get install -y python3.12:amd64; \
             echo 'error: there is no package python3.12 here' >&2; exit 1\""
        );
    }

    #[test]
    fn each_of_them_works_for_the_right_person() {
        assert_eq!(line(Brew, "install jq").unwrap(), "-e /home/linuxbrew/.linuxbrew/bin/brew install jq");
        assert_eq!(line(Apt, "install -y jq").unwrap(), "-u root -e env LC_ALL=C DEBIAN_FRONTEND=noninteractive apt-get install -y jq");
        assert_eq!(line(Snap, "refresh jq").unwrap(), "-u root -e snap refresh jq");
        assert_eq!(line(Npm, "x"), None);
    }
}
