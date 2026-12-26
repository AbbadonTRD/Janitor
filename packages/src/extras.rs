//! What winget does not have: apps their makers only put on GitHub, and skills for Claude Code.
//! Which ones and from where is fixed in `rules/extras.json`. Nothing from the network decides what runs.

use crate::window::NOTHING_YET;
use janitor_core::http;
use janitor_core::run::{Live, Step};
use janitor_removal::flow::Job;
use janitor_removal::process::{Look, StartError, Tree};
use regex::RegexBuilder;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Deserialize)]
pub struct Extra {
    pub id: String,
    pub name: String,
    pub group: String,
    pub maker: String,
    pub page: String,
    #[serde(flatten)]
    pub way: Way,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "way", rename_all = "camelCase")]
pub enum Way {
    /// An installer that shows its own window and can do nothing else.
    Setup { repo: String, file: String, r#match: String },
    /// A packed folder. Janitor unpacks it and gives it an entry in Windows, so that it can be removed again.
    Folder { repo: String, file: String, program: String, r#match: String },
    /// A plugin of Claude Code.
    Plugin { market: String, plugin: String },
    /// Comes through Node and leaves `there` in the folder of Claude Code.
    Node { package: String, arguments: String, there: String },
    /// Needs the setup of its maker, which asks things only the person can answer. Without it the plugin alone
    /// fails at every start of Claude Code, so Janitor only leads to its page.
    Page { there: String },
}

pub fn all() -> &'static [Extra] {
    static ALL: LazyLock<Vec<Extra>> = LazyLock::new(|| {
        #[derive(Deserialize)]
        struct Rules {
            extras: Vec<Extra>,
        }
        let rules: Rules = serde_json::from_str(include_str!("../../rules/extras.json")).expect("the extras are tested");
        rules.extras
    });
    &ALL
}

pub fn find(id: &str) -> Option<&'static Extra> {
    all().iter().find(|e| e.id == id)
}

/// What an installer of another kind would return, so that the interface has a sentence for it.
const OFFLINE: u32 = 0x8A15_0008;
const HASH: u32 = 0x8A15_0011;
const FAILED: u32 = 1603;
const CLOSED: u32 = 1602;
const FULL: u32 = 0x8A15_0105;

/// Where things are for this account.
#[derive(Debug, Clone)]
pub struct Places {
    /// Folder of Claude Code.
    pub claude: PathBuf,
    /// Programs of this account.
    pub programs: PathBuf,
    /// Its start menu.
    pub menu: PathBuf,
    /// Where commands are looked for.
    pub path: Vec<PathBuf>,
}

impl Places {
    pub fn system() -> Option<Self> {
        let folder = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
        let (home, local, roaming) = (folder("USERPROFILE")?, folder("LOCALAPPDATA")?, folder("APPDATA")?);
        let mut path: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
        // Janitor only knows the search path from when it was opened, and one of these may have come since.
        path.extend([home.join(r".local\bin"), roaming.join("npm"), local.join(r"Microsoft\WinGet\Links")]);
        path.extend([r"C:\Program Files\nodejs", r"C:\Program Files\Git\cmd"].map(PathBuf::from));
        Some(Self {
            claude: folder("CLAUDE_CONFIG_DIR").unwrap_or_else(|| home.join(".claude")),
            programs: local.join("Programs"),
            menu: roaming.join(r"Microsoft\Windows\Start Menu\Programs"),
            path: path.into_iter().filter(|p| p.is_absolute()).collect(),
        })
    }

    fn command(&self, name: &str) -> Option<PathBuf> {
        self.path.iter().flat_map(|p| ["exe", "cmd"].map(|e| p.join(name).with_extension(e))).find(|f| f.is_file())
    }
}

impl Extra {
    /// It shows a window and the person clicks through it.
    pub fn is_shown(&self) -> bool {
        matches!(self.way, Way::Setup { .. })
    }

    /// Whether this PC has what it takes. If not, only its page is left.
    pub fn can(&self, places: &Places) -> bool {
        match &self.way {
            Way::Setup { .. } | Way::Folder { .. } => true,
            // Claude Code gets the projects with Git.
            Way::Plugin { .. } => ["claude", "git"].iter().all(|c| places.command(c).is_some()),
            Way::Node { .. } => ["claude", "npx"].iter().all(|c| places.command(c).is_some()),
            Way::Page { .. } => false,
        }
    }

    /// Already here, by the names in the program list or by the files of Claude Code.
    pub fn is_there<'a>(&self, places: &Places, mut names: impl Iterator<Item = &'a str>) -> bool {
        match &self.way {
            Way::Setup { r#match, .. } | Way::Folder { r#match, .. } => {
                let rule = RegexBuilder::new(r#match).case_insensitive(true).build().expect("the extras are tested");
                names.any(|name| rule.is_match(name))
            }
            Way::Plugin { plugin, .. } => has_plugin(&places.claude, plugin),
            Way::Node { there, .. } | Way::Page { there } => places.claude.join(there).is_dir(),
        }
    }

    /// What happens, for the person to read.
    pub fn commands(&self) -> Vec<String> {
        match &self.way {
            Way::Setup { repo, .. } | Way::Folder { repo, .. } => vec![format!("# https://github.com/{repo}/releases/latest")],
            Way::Plugin { market, plugin } => {
                vec![format!("claude plugin marketplace add {market}"), format!("claude plugin install {plugin}")]
            }
            Way::Node { package, arguments, .. } => vec![format!("npx --yes {package} {arguments}")],
            Way::Page { .. } => vec![],
        }
    }

    /// `folder` must be new. `there` looks whether an installer has done its work.
    pub fn start(
        &'static self,
        places: Places,
        folder: PathBuf,
        there: impl Fn() -> bool + Send + 'static,
    ) -> Result<Box<dyn Job>, StartError> {
        std::fs::create_dir_all(&folder).map_err(windows::core::Error::from)?;
        let inner = Arc::new(Mutex::new(Inner { live: NOTHING_YET, moved: Instant::now(), tree: None, code: None }));
        let work = Work { inner: inner.clone(), stop: Arc::default(), places, folder };
        let stop = work.stop.clone();
        std::thread::spawn(move || {
            let code = work.whole(self, &there).err().unwrap_or(0);
            // An installer often opens what it has just installed. That stays open.
            lock(&work.inner).code = Some(code);
            // Its file is in use for as long as its last page is open.
            for _ in 0..1800 {
                if std::fs::remove_dir_all(&work.folder).is_ok() || !work.folder.exists() {
                    break;
                }
                std::thread::sleep(Duration::from_secs(1));
            }
        });
        Ok(Box::new(Get { inner, stop }))
    }
}

fn has_plugin(claude: &Path, plugin: &str) -> bool {
    let read = || {
        let text = std::fs::read_to_string(claude.join("plugins").join("installed_plugins.json")).ok()?;
        serde_json::from_str::<serde_json::Value>(&text).ok()
    };
    read().is_some_and(|all| all["plugins"][plugin].as_array().is_some_and(|a| !a.is_empty()))
}

struct Inner {
    live: Live,
    moved: Instant,
    tree: Option<Tree>,
    code: Option<u32>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Get {
    inner: Arc<Mutex<Inner>>,
    stop: Arc<AtomicBool>,
}

impl Job for Get {
    fn look(&mut self) -> Look {
        let mut inner = lock(&self.inner);
        // Without a process there is nothing left that could go on.
        let running = inner.code.is_none() && !(self.stop.load(Ordering::Relaxed) && inner.tree.is_none());
        let quiet = inner.moved.elapsed();
        match &mut inner.tree {
            Some(tree) => Look { running, ..tree.look() },
            None => Look { running, idle: quiet, window: false },
        }
    }

    fn exit_code(&self) -> Option<u32> {
        lock(&self.inner).code
    }

    fn show(&self) -> bool {
        lock(&self.inner).tree.as_ref().is_some_and(Tree::show)
    }

    fn end(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let mut inner = lock(&self.inner);
        if let Some(tree) = &mut inner.tree {
            tree.end();
        }
    }

    fn live(&self) -> Option<Live> {
        Some(lock(&self.inner).live)
    }
}

/// The file of the newest release: name, address and checksum.
#[derive(Debug, PartialEq, Eq)]
struct Newest {
    name: String,
    url: String,
    hash: String,
}

/// Only a file of this very project, and only one GitHub has a checksum for.
fn newest(answer: &[u8], repo: &str, file: &str) -> Option<Newest> {
    let answer: serde_json::Value = serde_json::from_slice(answer).ok()?;
    let rule = RegexBuilder::new(file).build().expect("the extras are tested");
    answer["assets"].as_array()?.iter().find_map(|asset| {
        let name = asset["name"].as_str().filter(|n| rule.is_match(n))?;
        let url = asset["browser_download_url"].as_str()?;
        let hash = asset["digest"].as_str()?.strip_prefix("sha256:")?.to_ascii_lowercase();
        let own = format!("https://github.com/{repo}/releases/download/");
        let fits = url.starts_with(&own) && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit());
        fits.then(|| Newest { name: name.into(), url: url.into(), hash })
    })
}

struct Work {
    inner: Arc<Mutex<Inner>>,
    stop: Arc<AtomicBool>,
    places: Places,
    folder: PathBuf,
}

impl Work {
    fn whole(&self, extra: &Extra, there: &dyn Fn() -> bool) -> Result<(), u32> {
        match &extra.way {
            Way::Setup { repo, file, .. } => {
                let setup = self.load(repo, file)?;
                self.tell(Step::Installing);
                self.run(&setup, "", false)?;
                // It may open the app and wait for it, so its end says nothing. The entry in Windows does.
                loop {
                    let running = self.running();
                    if there() {
                        return Ok(());
                    }
                    if !running {
                        return Err(CLOSED);
                    }
                    std::thread::sleep(Duration::from_millis(700));
                }
            }
            Way::Folder { repo, file, program, .. } => {
                let packed = self.load(repo, file)?;
                self.tell(Step::Installing);
                self.unpack(extra, &packed, program)
            }
            Way::Plugin { market, plugin } => {
                let claude = self.places.command("claude").ok_or(FAILED)?;
                let claude = claude.to_string_lossy();
                self.tell(Step::Installing);
                // The market may be known already. Only the plugin decides.
                self.commands(&format!("\"{claude}\" plugin marketplace add {market} & \"{claude}\" plugin install {plugin}"))
            }
            Way::Node { package, arguments, .. } => {
                let npx = self.places.command("npx").ok_or(FAILED)?;
                self.tell(Step::Installing);
                self.commands(&format!("\"{}\" --yes {package} {arguments}", npx.to_string_lossy()))
            }
            Way::Page { .. } => Err(FAILED),
        }
    }

    fn tell(&self, step: Step) {
        let mut inner = lock(&self.inner);
        inner.live = Live { step, ..inner.live };
        inner.moved = Instant::now();
    }

    fn load(&self, repo: &str, file: &str) -> Result<PathBuf, u32> {
        let answer = http::request(&format!("https://api.github.com/repos/{repo}/releases/latest"), &[], None, 30);
        let answer = answer.ok().filter(|a| a.status == 200).ok_or(OFFLINE)?;
        let newest = newest(&answer.body, repo, file).ok_or(HASH)?;
        self.tell(Step::Downloading);
        // The name comes from the network but has passed the rule, which allows no folder in it.
        let path = self.folder.join(&newest.name);
        let mut to = File::create(&path).map_err(|_| FAILED)?;
        let (mut hash, mut full) = (Sha256::new(), false);
        let status = http::download(&newest.url, &mut |part, done, total| {
            hash.update(part);
            full = to.write_all(part).is_err();
            let mut inner = lock(&self.inner);
            inner.live = Live { step: Step::Downloading, done_kb: done / 1024, total_kb: total / 1024 };
            inner.moved = Instant::now();
            !full && !self.stop.load(Ordering::Relaxed)
        });
        if full {
            return Err(FULL);
        }
        if !matches!(status, Ok(200)) || to.sync_all().is_err() {
            return Err(OFFLINE);
        }
        let own: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if own != newest.hash { Err(HASH) } else { Ok(path) }
    }

    fn run(&self, file: &Path, arguments: &str, hidden: bool) -> Result<(), u32> {
        if self.stop.load(Ordering::Relaxed) {
            return Err(CLOSED);
        }
        let tree = Tree::start(&file.to_string_lossy(), arguments, hidden).map_err(|e| match e {
            StartError::Denied => 1223,
            StartError::Windows(e) => e.code().0 as u32,
        })?;
        let mut inner = lock(&self.inner);
        let tree = inner.tree.insert(tree);
        // Stopped in just this moment.
        if self.stop.load(Ordering::Relaxed) {
            tree.end();
            return Err(CLOSED);
        }
        Ok(())
    }

    fn running(&self) -> bool {
        lock(&self.inner).tree.as_mut().is_some_and(|t| t.look().running)
    }

    /// Runs it to its end, out of sight.
    fn wait(&self, file: &Path, arguments: &str) -> Result<(), u32> {
        self.run(file, arguments, true)?;
        while self.running() {
            std::thread::sleep(Duration::from_millis(100));
        }
        match lock(&self.inner).tree.as_ref().and_then(Tree::exit_code) {
            Some(0) => Ok(()),
            _ => Err(FAILED),
        }
    }

    fn commands(&self, line: &str) -> Result<(), u32> {
        self.wait(&system("cmd.exe"), &format!("/d /s /c \"{line}\""))
    }

    /// Next to where it belongs and then all at once, so nothing half is ever left there.
    fn unpack(&self, extra: &Extra, packed: &Path, program: &str) -> Result<(), u32> {
        let own = extra.name.replace(' ', "");
        let (place, fresh) = (self.places.programs.join(&own), self.places.programs.join(format!("{own}.new")));
        // Whatever is there may be the work of the person.
        if place.exists() {
            return Err(FAILED);
        }
        let _ = std::fs::remove_dir_all(&fresh);
        std::fs::create_dir_all(&fresh).map_err(|_| FAILED)?;
        let done = self
            .wait(&system("tar.exe"), &format!("-xf \"{}\" -C \"{}\"", packed.display(), fresh.display()))
            .and_then(|()| if fresh.join(program).is_file() { Ok(()) } else { Err(FAILED) })
            .and_then(|()| std::fs::rename(&fresh, &place).map_err(|_| FAILED));
        if done.is_err() {
            let _ = std::fs::remove_dir_all(&fresh);
            return done;
        }
        let link = self.places.menu.join(format!("{}.lnk", extra.name));
        let _ = janitor_core::shortcut::create(&link, &place.join(program));
        entry(extra, &place, program, &link).map_err(|e| e.code().0 as u32)
    }
}

fn system(file: &str) -> PathBuf {
    Path::new(&std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join("System32").join(file)
}

const ENTRIES: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";

/// So that Windows and Janitor can remove it. Only commands of Windows itself, so it also works without Janitor.
fn remover(place: &Path, link: &Path, key: &str) -> String {
    let (place, link) = (place.display(), link.display());
    format!(
        "\"{}\" /d /s /c \"rmdir /s /q \"{place}\" & if not exist \"{place}\" (del /q \"{link}\" & reg delete \"HKCU\\{ENTRIES}\\{key}\" /f)\"",
        system("cmd.exe").display()
    )
}

fn entry(extra: &Extra, place: &Path, program: &str, link: &Path) -> windows::core::Result<()> {
    let key = format!("Janitor.{}", extra.name.replace(' ', ""));
    let remover = remover(place, link, &key);
    let made = windows_registry::CURRENT_USER.create(format!(r"{ENTRIES}\{key}"))?;
    for (name, value) in [
        ("DisplayName", extra.name.clone()),
        ("Publisher", extra.maker.clone()),
        ("DisplayIcon", place.join(program).to_string_lossy().into_owned()),
        ("InstallLocation", place.to_string_lossy().into_owned()),
        ("URLInfoAbout", extra.page.clone()),
        ("UninstallString", remover.clone()),
        ("QuietUninstallString", remover),
    ] {
        made.set_string(name, value)?;
    }
    for name in ["NoModify", "NoRepair"] {
        made.set_u32(name, 1)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::is_id;

    fn places(folder: &Path) -> Places {
        Places { claude: folder.join("claude"), programs: folder.join("programs"), menu: folder.join("menu"), path: vec![folder.join("bin")] }
    }

    #[test]
    fn every_extra_is_complete_and_safe_to_run() {
        let plain = |text: &str, more: &[char]| !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || more.contains(&c));
        for e in all() {
            // winget must never get one of them.
            assert!(!is_id(&e.id), "{}", e.id);
            assert!(e.page.starts_with("https://github.com/") && plain(&e.page, &[':', '/', '.', '-', '_']), "{}", e.page);
            assert!(plain(&e.name, &[' ']) && plain(&e.maker, &['-']), "{}", e.name);
            match &e.way {
                Way::Setup { repo, file, .. } | Way::Folder { repo, file, .. } => {
                    assert_eq!(e.page, format!("https://github.com/{repo}"));
                    let rule = regex::Regex::new(file).unwrap();
                    assert!(file.starts_with('^') && file.ends_with('$'));
                    assert!(!rule.is_match("..\\evil.exe") && !rule.is_match("a/b.zip"));
                }
                Way::Plugin { market, plugin } => {
                    assert!(plain(market, &['/', '-', '_', '.']) && market.matches('/').count() == 1, "{market}");
                    assert!(plain(plugin, &['@', '-', '_']) && plugin.matches('@').count() == 1, "{plugin}");
                }
                Way::Node { package, arguments, there } => {
                    assert!(plain(package, &['@', '/', '-']) && plain(arguments, &['-', ' ']) && plain(there, &['-']));
                }
                Way::Page { there } => assert!(plain(there, &['-', '/'])),
            }
        }
        let mut ids: Vec<_> = all().iter().map(|e| &e.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), all().len());
    }

    #[test]
    fn takes_only_the_right_file_with_a_checksum() {
        let asset = |name: &str, url: &str, digest: &str| {
            format!(r#"{{"name":"{name}","browser_download_url":"{url}","digest":{digest}}}"#)
        };
        let answer = |assets: &[String]| format!(r#"{{"tag_name":"v1","assets":[{}]}}"#, assets.join(",")).into_bytes();
        let (own, hash) = ("https://github.com/a/b/releases/download/v1/App-1.exe", "a".repeat(64));
        let good = format!("\"sha256:{hash}\"");
        let take = |assets: &[String]| newest(&answer(assets), "a/b", r"^App-[0-9.]+\.exe$");
        let other = asset("App-1.dmg", own, &good);
        assert_eq!(take(&[other.clone(), asset("App-1.exe", own, &good)]).unwrap(), Newest { name: "App-1.exe".into(), url: own.into(), hash });
        assert_eq!(take(&[other]), None);
        assert_eq!(take(&[asset("App-1.exe", own, "null")]), None);
        assert_eq!(take(&[asset("App-1.exe", own, "\"sha256:12\"")]), None);
        for elsewhere in ["https://evil.example/App-1.exe", "https://github.com/a/bad/releases/download/v1/App-1.exe", "http://github.com/a/b/releases/download/v1/App-1.exe"] {
            assert_eq!(take(&[asset("App-1.exe", elsewhere, &good)]), None, "{elsewhere}");
        }
        assert_eq!(newest(b"no JSON", "a/b", "x"), None);
    }

    #[test]
    fn a_skill_is_there_once_claude_code_lists_it() {
        let folder = tempfile::tempdir().unwrap();
        let places = places(folder.path());
        let (plugin, node) = (find("skill:superpowers").unwrap(), find("skill:gsd").unwrap());
        assert!(!plugin.can(&places) && !plugin.is_there(&places, [].into_iter()));
        std::fs::create_dir_all(folder.path().join("bin")).unwrap();
        std::fs::write(folder.path().join(r"bin\claude.cmd"), "").unwrap();
        assert!(!plugin.can(&places));
        std::fs::write(folder.path().join(r"bin\git.exe"), "").unwrap();
        assert!(plugin.can(&places) && !node.can(&places));
        std::fs::create_dir_all(places.claude.join("plugins")).unwrap();
        let list = places.claude.join(r"plugins\installed_plugins.json");
        std::fs::write(&list, r#"{"version":2,"plugins":{"other@market":[{}],"superpowers@claude-plugins-official":[]}}"#).unwrap();
        assert!(!plugin.is_there(&places, [].into_iter()));
        std::fs::write(&list, r#"{"version":2,"plugins":{"superpowers@claude-plugins-official":[{"scope":"user"}]}}"#).unwrap();
        assert!(plugin.is_there(&places, [].into_iter()));
        std::fs::create_dir_all(places.claude.join("gsd-core")).unwrap();
        assert!(node.is_there(&places, [].into_iter()));
        let app = find("github:Davidonchik/rustify").unwrap();
        assert!(app.is_there(&places, ["Uncrustify", "Rustify"].into_iter()) && !app.is_there(&places, ["Uncrustify"].into_iter()));
    }

    #[test]
    fn what_needs_the_setup_of_its_maker_is_never_installed_from_here() {
        let folder = tempfile::tempdir().unwrap();
        let places = places(folder.path());
        std::fs::create_dir_all(folder.path().join("bin")).unwrap();
        for command in ["claude.exe", "git.exe", "npx.cmd"] {
            std::fs::write(folder.path().join("bin").join(command), "").unwrap();
        }
        let pages: Vec<_> = all().iter().filter(|e| matches!(e.way, Way::Page { .. })).collect();
        assert_eq!(pages.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["skill:gstack", "skill:claude-mem"]);
        for e in pages {
            assert!(!e.can(&places) && e.commands().is_empty() && !e.is_there(&places, [].into_iter()), "{}", e.id);
        }
        std::fs::create_dir_all(places.claude.join(r"skills\gstack")).unwrap();
        assert!(find("skill:gstack").unwrap().is_there(&places, [].into_iter()));
    }

    /// Really runs the commands of Windows, but only in a folder of its own and on a key that does not exist.
    #[test]
    fn the_remover_takes_the_folder_and_the_link_with_it() {
        let folder = tempfile::tempdir().unwrap();
        let (place, link) = (folder.path().join("A b & c"), folder.path().join("A b.lnk"));
        std::fs::create_dir_all(place.join("deep")).unwrap();
        std::fs::write(place.join(r"deep\file.txt"), "x").unwrap();
        std::fs::write(&link, "x").unwrap();
        let line = remover(&place, &link, "Janitor.Test.Does.Not.Exist");
        let (file, arguments) = line[1..].split_once("\" ").unwrap();
        let mut tree = Tree::start(file, arguments, true).unwrap();
        let start = Instant::now();
        while tree.look().running && start.elapsed().as_secs() < 20 {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(!place.exists() && !link.exists() && folder.path().exists());
    }
}
