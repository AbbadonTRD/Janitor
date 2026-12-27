//! Package managers next to winget. What each one is called, which names it takes and what it is told.

pub mod act;
pub mod ask;
pub mod find;
pub mod linux;
pub mod modules;
pub mod read;
pub mod rows;
pub mod scoop;
pub mod web;

use crate::catalog;
use ask::{ask, Answer, Problem};
use find::{find, freshen, Spots};
use janitor_core::http;
use janitor_core::run::RunKind;
use read::{Installed, Newer};
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Manager {
    Scoop,
    Choco,
    Store,
    Npm,
    Pnpm,
    Bun,
    Pip,
    Uv,
    Dotnet,
    Cargo,
    /// The PowerShell of Windows. It has modules of its own.
    Ps5,
    Ps7,
    Vcpkg,
    Brew,
    Snap,
    Apt,
    /// Not a manager, but where the last three live: a Linux inside of Windows.
    Wsl,
}

/// What is started and what it is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub program: &'static str,
    pub arguments: String,
}

impl std::fmt::Display for Command {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} {}", self.program, self.arguments)
    }
}

impl Manager {
    pub const ALL: [Self; 17] = [
        Self::Scoop, Self::Choco, Self::Store, Self::Npm, Self::Pnpm, Self::Bun, Self::Pip, Self::Uv, Self::Dotnet,
        Self::Cargo, Self::Ps5, Self::Ps7, Self::Vcpkg, Self::Brew, Self::Snap, Self::Apt, Self::Wsl,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Scoop => "scoop",
            Self::Choco => "choco",
            Self::Store => "store",
            Self::Npm => "npm",
            Self::Pnpm => "pnpm",
            Self::Bun => "bun",
            Self::Pip => "pip",
            Self::Uv => "uv",
            Self::Dotnet => "dotnet",
            Self::Cargo => "cargo",
            Self::Ps5 => "ps5",
            Self::Ps7 => "ps7",
            Self::Vcpkg => "vcpkg",
            Self::Brew => "brew",
            Self::Snap => "snap",
            Self::Apt => "apt",
            Self::Wsl => "wsl",
        }
    }

    pub fn by_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.key() == key)
    }

    /// The manager and the name in an id such as `npm:typescript`. Nothing for a name that must not be started.
    pub fn of(id: &str) -> Option<(Self, &str)> {
        let (key, name) = id.split_once(':')?;
        let manager = Self::by_key(key)?;
        manager.allows(name).then_some((manager, name))
    }

    pub fn id(self, name: &str) -> String {
        format!("{}:{name}", self.key())
    }

    /// Only real names, so that none is a switch, a path, an address or a second command. Many managers would also
    /// take those, and then something else than the shown package gets on the PC.
    pub fn allows(self, name: &str) -> bool {
        static RULES: LazyLock<Vec<Regex>> =
            LazyLock::new(|| Manager::ALL.iter().map(|m| Regex::new(m.rule()).expect("the rules are tested")).collect());
        let lower = name.to_ascii_lowercase();
        let ends = |with: &[&str]| with.iter().any(|e| lower.ends_with(e));
        let elsewhere = match self {
            Self::Npm | Self::Pnpm | Self::Bun => ends(&[".tgz", ".tar.gz", ".tar"]),
            Self::Pip | Self::Uv => ends(&[".whl", ".zip", ".tar", ".gz", ".tgz", ".bz2", ".xz"]),
            Self::Scoop => ends(&[".json"]),
            Self::Choco => lower == "all" || ends(&[".config", ".nupkg", ".nuspec"]),
            Self::Store => !name.contains(|c: char| c.is_ascii_digit()),
            Self::Apt => ends(&["-"]),
            _ => false,
        };
        // Without the length first, a very long text would only cost time.
        name.len() <= 214 && !elsewhere && RULES[self as usize].is_match(name)
    }

    fn rule(self) -> &'static str {
        match self {
            Self::Npm | Self::Pnpm | Self::Bun => r"\A(@[A-Za-z0-9][A-Za-z0-9._~-]*/)?[A-Za-z0-9][A-Za-z0-9._~-]*\z",
            Self::Pip | Self::Uv => r"\A[A-Za-z0-9]([A-Za-z0-9._-]*[A-Za-z0-9])?\z",
            Self::Dotnet | Self::Choco | Self::Ps5 | Self::Ps7 => r"\A[A-Za-z0-9_][A-Za-z0-9._-]*\z",
            Self::Cargo => r"\A[A-Za-z][A-Za-z0-9_-]*\z",
            Self::Scoop => r"\A[A-Za-z0-9][A-Za-z0-9._+-]*\z",
            Self::Store => r"\A[A-Z0-9]{12,14}\z",
            Self::Vcpkg => r"\A[a-z0-9][a-z0-9-]*(:[a-z0-9][a-z0-9-]*)?\z",
            Self::Brew => r"\A[a-z0-9][a-z0-9@.+_-]*\z",
            Self::Snap => r"\A[a-z0-9][a-z0-9-]*\z",
            Self::Wsl => r"\AUbuntu\z",
            Self::Apt => r"\A[a-z0-9][a-z0-9.+-]*(:[a-z0-9]+)?\z",
        }
    }

    /// All that take their packages from the same place. What one of them finds, the others can install too.
    pub fn family(self) -> &'static [Self] {
        match self {
            Self::Npm | Self::Pnpm | Self::Bun => &[Self::Npm, Self::Pnpm, Self::Bun],
            Self::Pip | Self::Uv => &[Self::Pip, Self::Uv],
            Self::Ps5 | Self::Ps7 => &[Self::Ps5, Self::Ps7],
            _ => &Self::ALL[self as usize..=self as usize],
        }
    }

    /// Whether these two names mean the same package. Each manager has its own view on that.
    pub fn same(self, a: &str, b: &str) -> bool {
        match self {
            Self::Pip | Self::Uv => web::pip_name(a) == web::pip_name(b),
            Self::Dotnet | Self::Choco | Self::Ps5 | Self::Ps7 | Self::Scoop | Self::Store => a.eq_ignore_ascii_case(b),
            Self::Cargo => a.replace('_', "-") == b.replace('_', "-"),
            // `zlib` stands for the one with the kind of this PC behind it.
            Self::Vcpkg => a == b || a.split(':').next() == b.split(':').next() && (!a.contains(':') || !b.contains(':')),
            _ => a == b,
        }
    }

    /// Its own name in its own list. Whoever takes that away cannot take away anything after it.
    fn is_itself(self, name: &str) -> bool {
        let own = if self == Self::Choco { "chocolatey" } else { self.key() };
        name.eq_ignore_ascii_case(own)
    }

    /// Nothing for what this manager cannot do, or what it must not do.
    pub fn command(self, kind: RunKind, name: &str) -> Option<Command> {
        if !self.allows(name) || matches!(kind, RunKind::Remove | RunKind::Restore) {
            return None;
        }
        let (renew, away) = (kind == RunKind::Update, kind == RunKind::Uninstall);
        if away && self.is_itself(name) {
            return None;
        }
        if self == Self::Scoop && self.is_itself(name) {
            // The newest is taken with every look at its collections. Janitor brings the script along.
            let arguments = "-NoProfile -ExecutionPolicy Bypass -File scoop-install.ps1".into();
            return (kind == RunKind::Install).then_some(Command { program: "powershell", arguments });
        }
        let either = |add: &str, new: &str, gone: &str| (if away { gone } else if renew { new } else { add }).to_string();
        let (program, arguments) = match self {
            Self::Npm if away => ("npm", format!("uninstall -g {name}")),
            Self::Npm => ("npm", format!("install -g {name}@latest")),
            Self::Pnpm if away => ("pnpm", format!("remove -g {name}")),
            Self::Pnpm => ("pnpm", format!("add -g {name}@latest")),
            Self::Bun if away => ("bun", format!("remove -g {name}")),
            Self::Bun => ("bun", format!("add -g {name}@latest")),
            Self::Pip if away => ("python", format!("-m pip uninstall -y {name} --disable-pip-version-check")),
            Self::Pip => {
                let how = if renew { "install --upgrade" } else { "install" };
                ("python", format!("-m pip {how} {name} --disable-pip-version-check --no-input"))
            }
            Self::Uv if away => ("uv", format!("tool uninstall {name}")),
            // Keeps what somebody added to it, a new installation would not.
            Self::Uv if renew => ("uv", format!("tool upgrade {name}")),
            Self::Uv => ("uv", format!("tool install {name}@latest")),
            Self::Dotnet => ("dotnet", format!("tool {} -g {name}", either("install", "update", "uninstall"))),
            // It also builds the newer version of what is there.
            Self::Cargo => ("cargo", format!("{} {name}", either("install", "install", "uninstall"))),
            Self::Ps5 => ("powershell", script(&old_shell(away, name))),
            Self::Ps7 => ("pwsh", script(&new_shell(kind, name))),
            Self::Scoop => ("scoop", format!("{} {name}", either("install", "update", "uninstall"))),
            Self::Choco if away => ("choco", format!("uninstall {name} {QUIET}")),
            Self::Choco => ("choco", format!("{} {name} {QUIET} --source {COMMUNITY}", if renew { "upgrade" } else { "install" })),
            // Windows keeps them up to date, and they are programs like all others.
            Self::Store if renew || away => return None,
            Self::Store => (
                "winget",
                format!("install --id {name} --exact --source msstore --silent --disable-interactivity --accept-source-agreements --accept-package-agreements"),
            ),
            Self::Vcpkg if renew => return None,
            Self::Wsl if renew || away => return None,
            Self::Wsl => ("wsl", format!("--install -d {name} --no-launch")),
            Self::Vcpkg => ("vcpkg", format!("{} {name}", either("install", "", "remove"))),
            Self::Brew => ("brew", format!("{} {name}", either("install", "upgrade", "uninstall"))),
            Self::Snap => ("snap", format!("{} {name}", either("install", "refresh", "remove"))),
            Self::Apt => ("apt-get", format!("{} -y {name}", either("install", "install --only-upgrade", "remove"))),
        };
        Some(Command { program, arguments })
    }
}

/// Where Chocolatey gets its packages from, whatever else is set up on the PC.
pub const COMMUNITY: &str = "https://community.chocolatey.org/api/v2/";
const QUIET: &str = "-y -r --no-progress";

/// Without the profile of the person, which may print something or take long.
fn script(what: &str) -> String {
    format!(
        "-NoProfile -NonInteractive -ExecutionPolicy Bypass -Command \"$ErrorActionPreference='Stop'; $ProgressPreference='SilentlyContinue'; \
         try {{ {what} }} catch {{ [Console]::Error.WriteLine($_.Exception.Message); exit 1 }}\""
    )
}

/// The PowerShell of Windows first needs NuGet, and asks for it in a window nobody would see.
fn old_shell(away: bool, name: &str) -> String {
    if away {
        return format!("Uninstall-Module {name} -AllVersions -Force");
    }
    format!(
        "[Net.ServicePointManager]::SecurityProtocol='Tls12'; \
         if (-not (Get-PackageProvider NuGet -ListAvailable -ErrorAction Ignore)) {{ Install-PackageProvider NuGet -MinimumVersion 2.8.5.201 -Scope CurrentUser -Force | Out-Null }}; \
         Install-Module {name} -Repository PSGallery -Scope CurrentUser -Force -AllowClobber"
    )
}

fn new_shell(kind: RunKind, name: &str) -> String {
    match kind {
        RunKind::Uninstall => format!("Uninstall-PSResource {name} -Version '*' -Scope CurrentUser"),
        RunKind::Update => format!("Update-PSResource {name} -Repository PSGallery -Scope CurrentUser -TrustRepository -Quiet"),
        _ => format!("Install-PSResource {name} -Repository PSGallery -Scope CurrentUser -TrustRepository -Quiet"),
    }
}

/// Why nothing is known about a manager.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    Missing,
    Slow,
    Offline,
    /// It answered, but not with what was asked for. In its words.
    Said(String),
}

impl Trouble {
    /// The word the interface has a sentence for.
    pub fn note(&self) -> String {
        match self {
            Self::Missing => "missing".into(),
            Self::Slow => "slow".into(),
            Self::Offline => "offline".into(),
            Self::Said(line) => format!("said:{line}"),
        }
    }

    fn of(answer: &Answer) -> Self {
        if act::sounds_offline(&answer.err) || act::sounds_offline(&answer.out) {
            return Self::Offline;
        }
        Self::Said(act::reason(&answer.out, &answer.err).unwrap_or_else(|| format!("{:X}", answer.code)))
    }
}

/// Some start slowly the first time, because Windows checks each of their files.
const READING: Duration = Duration::from_secs(60);
/// This one also waits for the registry.
const COMPARING: Duration = Duration::from_secs(150);

/// Replaceable in tests: asks the manager, or fetches an address.
pub trait Outside: Sync {
    fn ask(&self, manager: Manager, line: &str, limit: Duration) -> Result<Answer, Trouble>;
    /// Nothing if the registry has no such thing.
    fn fetch(&self, address: &str) -> Result<Option<Vec<u8>>, Trouble>;
}

/// The real one.
pub struct Here;

impl Outside for Here {
    fn ask(&self, manager: Manager, line: &str, limit: Duration) -> Result<Answer, Trouble> {
        freshen();
        let file = Spots::system().and_then(|s| find(manager, &s)).ok_or(Trouble::Missing)?;
        let inside = matches!(manager, Manager::Brew | Manager::Snap | Manager::Apt);
        let which = if inside { linux::chosen().ok_or(Trouble::Missing)? } else { String::new() };
        let line = &format!("{which}{line}");
        ask(Path::new(&file), line, limit).map_err(|p| match p {
            Problem::Missing => Trouble::Missing,
            Problem::TimedOut => Trouble::Slow,
            Problem::Start(why) => Trouble::Said(why),
        })
    }

    fn fetch(&self, address: &str) -> Result<Option<Vec<u8>>, Trouble> {
        match http::request(address, &[], None, 30) {
            Ok(a) if a.status == 200 => Ok(Some(a.body)),
            Ok(a) if a.status == 404 || a.status == 410 => Ok(None),
            Ok(a) => Err(Trouble::Said(format!("HTTP {}", a.status))),
            Err(_) => Err(Trouble::Offline),
        }
    }
}

/// Everything that this manager has installed.
pub fn installed(manager: Manager, outside: &dyn Outside) -> Result<Vec<Installed>, Trouble> {
    match manager {
        Manager::Ps5 | Manager::Ps7 => return Ok(modules::installed(&modules::folders(manager))),
        Manager::Brew | Manager::Snap | Manager::Apt => return linux::installed(manager, outside),
        Manager::Wsl => {
            let ubuntu = linux::system().filter(|s| s.starts_with("Ubuntu")).map(|_| Installed { name: "Ubuntu".into(), version: String::new(), foreign: true });
            return Ok(ubuntu.into_iter().collect());
        }
        Manager::Scoop => return Ok(scoop::installed(&Spots::system().map(|s| find::scoop_root(&s)).ok_or(Trouble::Missing)?)),
        _ => {}
    }
    let mut trouble = Trouble::Missing;
    for line in read::installed_lines(manager) {
        let answer = outside.ask(manager, line, READING)?;
        match read::installed(manager, &answer) {
            Ok(all) => return with_origin(manager, all, outside),
            // An older version may know the next question.
            Err(_) => trouble = Trouble::of(&answer),
        }
    }
    Err(trouble)
}

/// The lists of pip and uv do not say what came from a folder or a repository.
fn with_origin(manager: Manager, mut all: Vec<Installed>, outside: &dyn Outside) -> Result<Vec<Installed>, Trouble> {
    match manager {
        Manager::Pip => {
            let answer = outside.ask(manager, "-m pip freeze --disable-pip-version-check", READING)?;
            if answer.code != 0 {
                return Err(Trouble::of(&answer));
            }
            let elsewhere = read::from_elsewhere(&answer.out);
            all.iter_mut().filter(|p| elsewhere.iter().any(|e| manager.same(e, &p.name))).for_each(|p| p.foreign = true);
        }
        Manager::Uv => {
            let receipts = Receipts::find(outside);
            all.iter_mut().for_each(|p| p.foreign = receipts.of(&p.name).0);
        }
        _ => {}
    }
    Ok(all)
}

/// The folder in which uv writes down how each tool was installed.
struct Receipts(Option<PathBuf>);

impl Receipts {
    fn find(outside: &dyn Outside) -> Self {
        let answer = outside.ask(Manager::Uv, "tool dir", READING).ok().filter(|a| a.code == 0);
        Self(answer.map(|a| PathBuf::from(a.out.trim())).filter(|p| p.is_absolute()))
    }

    /// Whether it came from elsewhere, and whether somebody holds its version.
    fn of(&self, name: &str) -> (bool, bool) {
        let file = self.0.as_ref().map(|f| f.join(web::pip_name(name)).join("uv-receipt.toml"));
        file.and_then(|f| std::fs::read_to_string(f).ok()).map_or((false, false), |text| read::receipt(&text))
    }
}

/// What there is a newer version of. `known` is what `installed` said.
pub fn newer(manager: Manager, known: &[Installed], outside: &dyn Outside) -> Result<Vec<Newer>, Trouble> {
    let mut all = compare(manager, known, outside)?;
    if manager == Manager::Uv && !all.is_empty() {
        let receipts = Receipts::find(outside);
        all.retain(|n| !receipts.of(&n.name).1);
    }
    let mixed = match manager {
        Manager::Dotnet => true,
        Manager::Choco if !all.is_empty() => read::other_places(&outside.ask(manager, "source list -r", READING)?),
        _ => false,
    };
    if !mixed {
        return Ok(all);
    }
    let mut real = Vec::new();
    for one in all {
        let Some(address) = web::version_address(manager, &one.name, &one.from) else { continue };
        if outside.fetch(&address)?.is_some() {
            real.push(one);
        }
    }
    Ok(real)
}

fn compare(manager: Manager, known: &[Installed], outside: &dyn Outside) -> Result<Vec<Newer>, Trouble> {
    if manager == Manager::Scoop {
        // Its collections are folders on this PC, and this brings them up to date.
        let answer = outside.ask(manager, "update", COMPARING)?;
        let root = Spots::system().map(|s| find::scoop_root(&s)).ok_or(Trouble::Missing)?;
        return if answer.code == 0 && !act::sounds_offline(&answer.out) { Ok(scoop::newer(&root, known)) } else { Err(Trouble::of(&answer)) };
    }
    if matches!(manager, Manager::Brew | Manager::Snap | Manager::Apt) {
        return linux::newer(manager, known, outside);
    }
    if known.is_empty() {
        // Some answer this question with an error then.
        return Ok(vec![]);
    }
    let own = |name: &str| known.iter().find(|p| manager.same(&p.name, name));
    if let Some(line) = read::newer_line(manager) {
        let answer = outside.ask(manager, line, COMPARING)?;
        match read::newer(manager, &answer) {
            Ok(mut all) => {
                all.retain(|n| own(&n.name).is_none_or(|p| !p.foreign));
                return Ok(all);
            }
            // Older versions of uv cannot compare, but its registry can be asked.
            Err(_) if manager == Manager::Uv && Trouble::of(&answer) != Trouble::Offline => {}
            Err(_) => return Err(Trouble::of(&answer)),
        }
    }
    let ours: Vec<&Installed> = known.iter().filter(|p| !p.foreign).collect();
    let mut all = Vec::new();
    // A few at the same time. A registry should not think that somebody attacks it.
    for some in ours.chunks(6) {
        let answers: Vec<_> = std::thread::scope(|s| {
            let started: Vec<_> = some.iter().map(|p| s.spawn(|| latest(manager, &p.name, outside))).collect();
            started.into_iter().map(|t| t.join().unwrap_or(Ok(None))).collect()
        });
        for (p, to) in some.iter().zip(answers) {
            if let Some(to) = to?.filter(|to| crate::version::newer(to, &p.version)) {
                all.push(Newer { name: p.name.clone(), from: p.version.clone(), to });
            }
        }
    }
    Ok(all)
}

fn latest(manager: Manager, name: &str, outside: &dyn Outside) -> Result<Option<String>, Trouble> {
    let Some(address) = web::newest_address(manager, name) else { return Ok(None) };
    Ok(outside.fetch(&address)?.and_then(|body| web::newest(manager, name, &body)))
}

/// The version of one package that is installed now.
pub fn look(manager: Manager, name: &str, outside: &dyn Outside) -> Result<Option<String>, Trouble> {
    if manager == Manager::Apt {
        return linux::look(name, outside);
    }
    Ok(installed(manager, outside)?.into_iter().find(|p| manager.same(&p.name, name)).map(|p| p.version))
}

/// What there is with these words. Nothing found is an empty list.
pub fn search(manager: Manager, query: &str, outside: &dyn Outside) -> Result<Vec<web::Hit>, Trouble> {
    match manager {
        Manager::Brew | Manager::Snap | Manager::Apt => return linux::search(manager, query, outside),
        Manager::Scoop => {
            let root = Spots::system().filter(|s| find(manager, s).is_some()).map(|s| find::scoop_root(&s)).ok_or(Trouble::Missing)?;
            return Ok(scoop::search_in(&root, query));
        }
        // winget itself looks through the Store.
        Manager::Store => {
            let found = catalog::search_store(query).map_err(|e| Trouble::Said(e.to_string()))?;
            let hit = |e: catalog::Entry| web::Hit {
                page: format!("https://apps.microsoft.com/detail/{}", e.id),
                name: e.id,
                version: e.version.unwrap_or_default(),
                text: e.name,
                maker: e.publisher,
                loads: None,
            };
            return Ok(found.into_iter().map(hit).filter(|h| manager.allows(&h.name)).collect());
        }
        Manager::Vcpkg => {
            let Some(word) = word(query) else { return Ok(vec![]) };
            let answer = outside.ask(manager, &format!("search {word}"), READING)?;
            return if answer.code == 0 { Ok(read::ports(&answer.out)) } else { Err(Trouble::of(&answer)) };
        }
        _ => {}
    }
    let Some(address) = web::address(manager, query) else { return Ok(vec![]) };
    let Some(body) = outside.fetch(&address)? else { return Ok(vec![]) };
    web::hits(manager, &body).ok_or_else(|| Trouble::Said("?".into()))
}

/// One word that can stand in a command. The registries take everything, the tools do not.
fn word(query: &str) -> Option<&str> {
    let good = |b: u8| b.is_ascii_alphanumeric() || b"-_.+@".contains(&b);
    Some(query.trim()).filter(|q| !q.is_empty() && q.len() <= 100 && !q.starts_with('-') && q.bytes().all(good))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::is_id;
    use Manager::*;

    #[test]
    fn every_manager_has_a_key_of_its_own_and_finds_it_again() {
        let mut keys: Vec<_> = Manager::ALL.iter().map(|m| m.key()).collect();
        for m in Manager::ALL {
            let name = match m {
                Store => "9NBLGGH4NNS1",
                Wsl => "Ubuntu",
                _ => "abc",
            };
            let id = m.id(name);
            assert_eq!(id, format!("{}:{name}", m.key()));
            assert_eq!(Manager::of(&id), Some((m, name)));
            assert_eq!(Manager::by_key(m.key()), Some(m));
            // winget must never get one of them.
            assert!(!is_id(&id), "{id}");
        }
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), Manager::ALL.len());
        for other in ["7zip.7zip", "github:a/b", "skill:gsd", "web:paper.design", "npm", "npm:", ":abc", "NPM:abc", ""] {
            assert_eq!(Manager::of(other), None, "{other}");
        }
    }

    #[test]
    fn a_name_that_could_be_a_switch_or_a_command_is_none() {
        let long = "a".repeat(300);
        for bad in [
            "", "-g", "--global", "a b", "a&b", "a|b", "a%b%", "a^b", "a\"b", "a'b", "a`b", "a;b", "a,b", "$(x)", "(a)", "a>b", "a<b",
            "../x", "..", ".", r"a\b", r"C:\x", "a\nb", "a\tb", "ä", "a=b", "a==1", "a!b", "a*", "a?", "#a", "~", "/a", "a/", &long,
        ] {
            for m in Manager::ALL {
                assert!(!m.allows(bad), "{m:?} {bad:?}");
                assert_eq!(Manager::of(&format!("{}:{bad}", m.key())), None, "{m:?} {bad:?}");
                assert_eq!(m.command(RunKind::Install, bad), None);
            }
        }
    }

    /// Each of these looks like a name and would fetch something else, or do something else.
    #[test]
    fn what_leads_elsewhere_is_no_name() {
        for m in [Npm, Pnpm, Bun] {
            for bad in ["user/repo", "a@npm:b", "a@1", "file:x", "a.tgz", "a.tar.gz", "a.TAR", "@a", "@a/", "@/a", "@a/b/c", "@a/b@1", ".a", "_a"] {
                assert!(!m.allows(bad), "{m:?} {bad}");
            }
        }
        for m in [Pip, Uv] {
            for bad in ["a/b", "git+https://x", "a@b", "a[b]", "a-1.whl", "a.zip", "a.tar.gz", "a-", "a.", "_a"] {
                assert!(!m.allows(bad), "{m:?} {bad}");
            }
        }
        assert!(!Cargo.allows("a@1") && !Cargo.allows("a.b"));
        assert!(!Scoop.allows("a.json") && !Scoop.allows("extras/a") && !Scoop.allows("https:a"));
        for bad in ["all", "ALL", "a.config", "a.nupkg", "a.nuspec"] {
            assert!(!Choco.allows(bad), "{bad}");
        }
        // A dash at the end tells APT to remove it.
        assert!(!Apt.allows("bash-") && Apt.allows("g++") && Apt.allows("libc6:i386"));
    }

    #[test]
    fn each_manager_knows_its_own_names() {
        let takes = |name: &str| Manager::ALL.into_iter().filter(|m| m.allows(name)).collect::<Vec<_>>();
        assert_eq!(takes("@angular/cli"), [Npm, Pnpm, Bun]);
        assert_eq!(takes("gcc-libs:x64-windows"), [Vcpkg]);
        assert!(takes("9NBLGGH4NNS1").contains(&Store));
        assert!(Wsl.allows("Ubuntu") && !Wsl.allows("Debian"));
        assert!(!Store.allows("9nblggh4nns1") && !Store.allows("ABCDEFGHIJKL") && Store.allows("XP89DCGQ3K6VLD"));
        assert!(Brew.allows("python@3.12"));
        for (m, name) in [
            (Npm, "lodash.merge"), (Pip, "ruamel.yaml"), (Pip, "Foo_Bar"), (Dotnet, "dotnet-ef"), (Cargo, "cargo_edit"), (Ps5, "Az.Accounts"),
            (Scoop, "7zip"), (Choco, "7zip.install"), (Choco, "KB2919355"), (Snap, "hello-world"), (Apt, "libstdc++6"), (Vcpkg, "zlib"),
        ] {
            assert!(m.allows(name), "{m:?} {name}");
        }
    }

    #[test]
    fn the_lines_are_the_ones_that_were_tried() {
        let line = |m: Manager, kind, name| m.command(kind, name).map(|c| c.to_string());
        let (add, renew, away) = (RunKind::Install, RunKind::Update, RunKind::Uninstall);
        for (m, kind, name, wanted) in [
            (Npm, add, "cowsay", "npm install -g cowsay@latest"),
            (Npm, renew, "@angular/cli", "npm install -g @angular/cli@latest"),
            (Npm, away, "cowsay", "npm uninstall -g cowsay"),
            (Pnpm, renew, "cowsay", "pnpm add -g cowsay@latest"),
            (Pnpm, away, "cowsay", "pnpm remove -g cowsay"),
            (Bun, renew, "cowsay", "bun add -g cowsay@latest"),
            (Bun, away, "cowsay", "bun remove -g cowsay"),
            (Pip, add, "cowsay", "python -m pip install cowsay --disable-pip-version-check --no-input"),
            (Pip, renew, "cowsay", "python -m pip install --upgrade cowsay --disable-pip-version-check --no-input"),
            (Pip, away, "cowsay", "python -m pip uninstall -y cowsay --disable-pip-version-check"),
            (Uv, add, "pycowsay", "uv tool install pycowsay@latest"),
            (Uv, renew, "pycowsay", "uv tool upgrade pycowsay"),
            (Uv, away, "pycowsay", "uv tool uninstall pycowsay"),
            (Dotnet, add, "dotnetsay", "dotnet tool install -g dotnetsay"),
            (Dotnet, renew, "dotnetsay", "dotnet tool update -g dotnetsay"),
            (Dotnet, away, "dotnetsay", "dotnet tool uninstall -g dotnetsay"),
            (Cargo, renew, "hexyl", "cargo install hexyl"),
            (Cargo, away, "hexyl", "cargo uninstall hexyl"),
            (Scoop, renew, "jq", "scoop update jq"),
            (Choco, renew, "hexyl", "choco upgrade hexyl -y -r --no-progress --source https://community.chocolatey.org/api/v2/"),
            (Choco, away, "hexyl", "choco uninstall hexyl -y -r --no-progress"),
            (Store, add, "9NBLGGH4NNS1", "winget install --id 9NBLGGH4NNS1 --exact --source msstore --silent --disable-interactivity --accept-source-agreements --accept-package-agreements"),
            (Vcpkg, add, "zlib", "vcpkg install zlib"),
            (Apt, away, "hello", "apt-get remove -y hello"),
            (Snap, renew, "hello", "snap refresh hello"),
            (Brew, renew, "hello", "brew upgrade hello"),
            (Wsl, add, "Ubuntu", "wsl --install -d Ubuntu --no-launch"),
        ] {
            assert_eq!(line(m, kind, name).as_deref(), Some(wanted));
        }
        // Windows keeps apps of the Store up to date, and Janitor removes them as programs.
        assert_eq!((line(Store, renew, "9NBLGGH4NNS1"), line(Store, away, "9NBLGGH4NNS1")), (None, None));
        // It only knows a new version once its own folder is newer.
        assert_eq!(line(Vcpkg, renew, "zlib"), None);
        for m in Manager::ALL {
            for kind in [RunKind::Remove, RunKind::Restore] {
                assert_eq!(line(m, kind, "abc"), None);
            }
        }
    }

    #[test]
    fn a_manager_never_removes_itself() {
        for (m, name) in [(Npm, "npm"), (Pnpm, "pnpm"), (Bun, "bun"), (Pip, "pip"), (Uv, "uv"), (Choco, "Chocolatey")] {
            assert_eq!(m.command(RunKind::Uninstall, name), None, "{m:?}");
            assert!(m.command(RunKind::Update, name).is_some(), "{m:?}");
        }
        // Taking Scoop away takes all of its apps away, so Janitor does not offer it at all.
        assert_eq!((Scoop.command(RunKind::Uninstall, "scoop"), Scoop.command(RunKind::Update, "scoop")), (None, None));
        assert_eq!(Scoop.command(RunKind::Install, "scoop").unwrap().program, "powershell");
    }

    #[test]
    fn a_name_spelled_differently_is_the_same_package() {
        assert!(Pip.same("Foo_Bar", "foo-bar") && Dotnet.same("DotnetSay", "dotnetsay") && Choco.same("InnoSetup", "innosetup") && Ps5.same("Az", "az"));
        assert!(Vcpkg.same("zlib", "zlib:x64-windows") && !Vcpkg.same("zlib:x86-windows", "zlib:x64-windows") && Cargo.same("cargo_edit", "cargo-edit"));
        // npm has old packages with capital letters, and they are others.
        assert!(!Npm.same("JSONStream", "jsonstream") && !Npm.same("a_b", "a-b"));
    }

    /// Answers by what the question contains.
    struct Said(Vec<(&'static str, Result<Answer, Trouble>)>);

    impl Said {
        fn get(&self, what: &str) -> Result<Answer, Trouble> {
            self.0.iter().find(|(part, _)| what.contains(part)).unwrap_or_else(|| panic!("nobody expected {what}")).1.clone()
        }
    }

    impl Outside for Said {
        fn ask(&self, _: Manager, line: &str, _: Duration) -> Result<Answer, Trouble> {
            self.get(line)
        }
        fn fetch(&self, address: &str) -> Result<Option<Vec<u8>>, Trouble> {
            self.get(address).map(|a| (a.code == 200).then(|| a.out.into_bytes()))
        }
    }

    fn says(code: u32, out: &str) -> Result<Answer, Trouble> {
        Ok(Answer { code, out: out.into(), err: String::new() })
    }

    fn cry(code: u32, err: &str) -> Result<Answer, Trouble> {
        Ok(Answer { code, out: String::new(), err: err.into() })
    }

    #[test]
    fn an_older_version_is_asked_in_its_own_way() {
        let old = "Package Id      Version      Commands\n-------------------------------\ndotnetsay       2.1.4        dotnetsay";
        let world = Said(vec![("--format json", cry(1, "Unrecognized command or argument '--format'.")), ("tool list -g", says(0, old))]);
        assert_eq!(look(Dotnet, "DotnetSay", &world), Ok(Some("2.1.4".into())));
        assert_eq!(look(Dotnet, "other", &world), Ok(None));
        let world = Said(vec![("tool list", cry(1, "error: it broke"))]);
        assert_eq!(installed(Dotnet, &world), Err(Trouble::Said("it broke".into())));
        // One that does not answer is not asked a second time.
        let world = Said(vec![("--format json", Err(Trouble::Slow))]);
        assert_eq!(installed(Dotnet, &world), Err(Trouble::Slow));
    }

    #[test]
    fn what_a_manager_cannot_compare_the_registry_does() {
        let p = |name: &str, version: &str, foreign| Installed { name: name.into(), version: version.into(), foreign };
        let line = |v: &str| says(200, &format!("{{\"name\":\"x\",\"vers\":\"{v}\",\"yanked\":false}}"));
        let known = [p("hexyl", "0.14.0", false), p("bat", "0.25.0", false), p("mine", "0.1.0", true), p("taken-back", "1.0.0", false)];
        let world = Said(vec![("/hexyl", line("0.17.0")), ("/bat", line("0.25.0")), ("/taken-back", says(404, ""))]);
        assert_eq!(newer(Cargo, &known, &world), Ok(vec![Newer { name: "hexyl".into(), from: "0.14.0".into(), to: "0.17.0".into() }]));
        // Half an answer would look as if the rest was up to date.
        let world = Said(vec![("/hexyl", line("0.17.0")), ("/bat", Err(Trouble::Offline)), ("/taken", line("1"))]);
        assert_eq!(newer(Cargo, &known, &world), Err(Trouble::Offline));
        // An old uv does not know the question.
        let body = r#"{"info":{"name":"pycowsay","version":"0.0.0.2"}}"#;
        let world = Said(vec![("--outdated", cry(2, "error: unexpected argument '--outdated' found")), ("pypi.org", says(200, body)), ("tool dir", cry(2, "no"))]);
        assert_eq!(newer(Uv, &[p("pycowsay", "0.0.0.1", false)], &world).unwrap()[0].to, "0.0.0.2");
        let world = Said(vec![("--outdated", cry(2, "error: dns error"))]);
        assert_eq!(newer(Uv, &[p("pycowsay", "0.0.0.1", false)], &world), Err(Trouble::Offline));
    }

    #[test]
    fn what_came_from_elsewhere_gets_no_update() {
        let world = Said(vec![("outdated", says(1, r#"{"a":{"current":"1.0.0","latest":"2.0.0"},"b":{"current":"1.0.0","latest":"2.0.0"}}"#))]);
        let known = [Installed { name: "a".into(), version: "1.0.0".into(), foreign: true }];
        assert_eq!(newer(Npm, &known, &world).unwrap().iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["b"]);
    }

    /// Bun answers this with an error, and a new one without packages looked as if it was broken.
    #[test]
    fn without_packages_there_is_nothing_to_compare() {
        let world = Said(vec![("outdated", cry(1, "error: missing package.json, nothing outdated"))]);
        for m in [Npm, Pnpm, Bun, Pip, Uv, Dotnet, Cargo, Choco, Ps5, Ps7, Vcpkg] {
            assert_eq!(newer(m, &[], &world), Ok(vec![]), "{m:?}");
        }
        let known = [Installed { name: "cowsay".into(), version: "1.5.0".into(), foreign: false }];
        assert_eq!(newer(Bun, &known, &world), Err(Trouble::Said("missing package.json, nothing outdated".into())));
    }

    /// `uv tool install -e .` for a tool that is called like one of somebody else.
    #[test]
    fn a_tool_of_uv_is_only_compared_when_it_came_from_the_registry() {
        let tools = tempfile::tempdir().unwrap();
        let receipt = |name: &str, of: &str| {
            std::fs::create_dir(tools.path().join(name)).unwrap();
            std::fs::write(tools.path().join(name).join("uv-receipt.toml"), format!("[tool]\nrequirements = [{of}]\nentrypoints = []\n")).unwrap();
        };
        receipt("mine", r#"{ name = "mine", editable = "C:\\mine" }"#);
        receipt("from-git", r#"{ name = "from-git", git = "https://example.org/a.git?rev=1" }"#);
        receipt("held", r#"{ name = "held", specifier = "==1.0" }"#);
        receipt("docs", "\n    { name = \"docs\", extras = [\"x\"] },\n    { name = \"more\", specifier = \">=2\" },\n");
        let list = "mine v1.0\n- mine\nfrom.git v1.0\nheld v1.0\ndocs v1.0\nbare v1.0\n";
        let newest = "mine v1.0 [latest: 2.0]\nfrom-git v1.0 [latest: 2.0]\nheld v1.0 [latest: 2.0]\ndocs v1.0 [latest: 2.0]\nbare v1.0 [latest: 2.0]\n";
        let folder: &'static str = Box::leak(tools.path().display().to_string().into_boxed_str());
        let world = Said(vec![("tool dir", says(0, folder)), ("--outdated", says(0, newest)), ("tool list", says(0, list))]);
        let known = installed(Uv, &world).unwrap();
        assert_eq!(known.iter().filter(|p| p.foreign).map(|p| p.name.as_str()).collect::<Vec<_>>(), ["from.git", "mine"]);
        assert_eq!(newer(Uv, &known, &world).unwrap().iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["bare", "docs"]);
    }

    #[test]
    fn pip_says_in_a_second_answer_what_came_from_elsewhere() {
        let list = r#"[{"name":"cowsay","version":"6.0"},{"name":"My.Tool","version":"1.0"}]"#;
        let world = Said(vec![("pip list", says(0, list)), ("pip freeze", says(0, "cowsay==6.0\nmy-tool @ git+https://example.org/a.git@123\n"))]);
        let all = installed(Pip, &world).unwrap();
        assert_eq!(all.iter().map(|p| (p.name.as_str(), p.foreign)).collect::<Vec<_>>(), [("cowsay", false), ("My.Tool", true)]);
    }

    /// A company has a package of its own that is called like a public one. That one must never take its place.
    #[test]
    fn a_version_the_registry_never_had_came_from_somewhere_else() {
        let ours = "chocolatey|https://community.chocolatey.org/api/v2/|False|||0|False|False|False\n";
        let theirs: &'static str = Box::leak(format!("{ours}work|https://intern.example.org/|False|||0|False|False|False\n").into_boxed_str());
        let off: &'static str = Box::leak(format!("{ours}work|https://intern.example.org/|True|||0|False|False|False\n").into_boxed_str());
        let rows = "hexyl|0.14.0|0.17.0|false\ntool|1.0.0|9.0.0|false\n";
        let world = |sources: &'static str| {
            Said(vec![("source list", says(0, sources)), ("outdated -r --source https://community.chocolatey.org/api/v2/", says(0, rows)), ("Id='hexyl',Version='0.14.0'", says(200, "x")), ("Id='tool'", says(404, ""))])
        };
        let known = ["hexyl 0.14.0", "tool 1.0.0"].map(|p| p.split_once(' ').unwrap()).map(|(n, v)| Installed { name: n.into(), version: v.into(), foreign: false });
        let names = |w: &Said| newer(Choco, &known, w).unwrap().into_iter().map(|n| n.name).collect::<Vec<_>>();
        assert_eq!(names(&world(theirs)), ["hexyl"]);
        assert_eq!(names(&world(off)), ["hexyl", "tool"]);
        // Without other places nobody has to be asked.
        assert_eq!(names(&Said(vec![("source list", says(0, ours)), ("outdated", says(0, rows))])), ["hexyl", "tool"]);
        let p = Installed { name: "DotnetSay".into(), version: "2.1.4".into(), foreign: false };
        let found = r#"{"data":[{"id":"dotnetsay","version":"3.0.3"}]}"#;
        let world = |code| Said(vec![("packageid:", says(200, found)), ("/dotnetsay/2.1.4/dotnetsay.nuspec", says(code, "x"))]);
        assert_eq!(newer(Dotnet, std::slice::from_ref(&p), &world(200)).unwrap().len(), 1);
        assert_eq!(newer(Dotnet, std::slice::from_ref(&p), &world(404)).unwrap().len(), 0);
    }

    #[test]
    fn those_with_the_same_registry_belong_together() {
        assert_eq!((Pnpm.family(), Ps7.family()), (&[Npm, Pnpm, Bun][..], &[Ps5, Ps7][..]));
        for m in Manager::ALL {
            assert!(m.family().contains(&m), "{m:?}");
            assert!(m.family().iter().all(|other| other.family() == m.family()), "{m:?}");
        }
    }

    #[test]
    fn a_tool_that_searches_gets_one_harmless_word() {
        let ports = "zlib   1.3.1   A compression library\nace[zlib]   Enable zlib support\nbzip2#1   1.0.8#6   Another one\n";
        let world = Said(vec![("search zlib", says(0, ports))]);
        let found: Vec<_> = search(Vcpkg, " zlib ", &world).unwrap().into_iter().map(|h| (h.name, h.version, h.text)).collect();
        assert_eq!(found, [("zlib".to_string(), "1.3.1".to_string(), "A compression library".to_string())]);
        for bad in ["a b", "-g", "a&calc", "a%PATH%", "a\"b", "", "(a)", "a>b"] {
            // The test would fail if anything was asked.
            for m in [Vcpkg, Apt, Snap, Brew] {
                assert_eq!(search(m, bad, &Said(vec![])), Ok(vec![]), "{m:?} {bad}");
            }
        }
    }

    #[test]
    fn a_search_that_finds_nothing_is_no_error() {
        let world = Said(vec![("pypi.org", says(404, "")), ("registry.npmjs", says(200, "<html>")), ("crates.io", Err(Trouble::Offline))]);
        assert_eq!(search(Pip, "nothing-like-it", &world), Ok(vec![]));
        assert_eq!(search(Pip, "two words", &world), Ok(vec![]));
        assert!(search(Npm, "x", &world).is_err());
        assert_eq!(search(Cargo, "x", &world), Err(Trouble::Offline));
    }

    /// The whole script stands between two quotes, so there is none inside.
    #[test]
    fn powershell_gets_one_script_and_says_what_went_wrong() {
        for m in [Ps5, Ps7] {
            for kind in [RunKind::Install, RunKind::Update, RunKind::Uninstall] {
                let Command { program, arguments } = m.command(kind, "PSWriteColor").unwrap();
                assert_eq!(program, if m == Ps5 { "powershell" } else { "pwsh" });
                let script = arguments.split_once(" -Command \"").unwrap().1.strip_suffix('"').unwrap();
                assert!(!script.contains(['"', '%', '\n']) && script.contains("PSWriteColor") && script.contains("exit 1"), "{script}");
                // A module that somebody else signs now is a question for the person.
                assert!(!script.contains("SkipPublisherCheck"));
            }
        }
    }
}
