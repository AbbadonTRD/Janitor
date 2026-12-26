//! Finds where a program keeps its settings.

use crate::guard::{self, is_link, is_part, known_folder, Protected, Refusal};
use crate::tree;
use janitor_core::location::{clean, is_inside, is_program_folder};
use janitor_core::model::{Program, Root};
use janitor_core::registry::Branch;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use windows::Win32::UI::Shell::*;

/// Where settings and leftovers may lie. Replaceable in tests.
#[derive(Debug, Clone)]
pub struct Places {
    pub local: PathBuf,
    pub roaming: PathBuf,
    pub local_low: PathBuf,
    pub packages: PathBuf,
    /// Path below HKCU.
    pub software: String,
    /// Keys whose values start with Windows.
    pub runs: Vec<Branch>,
    /// Folders of the start menu.
    pub menus: Vec<PathBuf>,
    /// How many programs use a file.
    pub shared_files: Branch,
    /// Where programs lie, besides the folders above.
    pub programs: Vec<PathBuf>,
    /// Folders in which programs put what others load too.
    pub common: Vec<PathBuf>,
    /// What only administrators may change.
    pub machine: Vec<PathBuf>,
    pub protected: Protected,
}

impl Places {
    pub fn system() -> Self {
        // A folder Windows cannot name becomes an empty path, where nothing is ever found.
        let at = |id| known_folder(&id).map(PathBuf::from).unwrap_or_default();
        let all = |ids: &[_]| -> Vec<PathBuf> { ids.iter().filter_map(known_folder).map(PathBuf::from).collect() };
        let key = |machine, software: &str, name: &str| Branch {
            machine,
            path: format!(r"{software}\Microsoft\Windows\CurrentVersion\{name}"),
        };
        let machine = all(&[FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86, FOLDERID_ProgramData]);
        let local = at(FOLDERID_LocalAppData);
        Self {
            packages: if local.as_os_str().is_empty() { PathBuf::new() } else { local.join("Packages") },
            local,
            roaming: at(FOLDERID_RoamingAppData),
            local_low: at(FOLDERID_LocalAppDataLow),
            software: "Software".into(),
            runs: vec![
                key(false, "Software", "Run"),
                key(true, "Software", "Run"),
                key(true, r"Software\WOW6432Node", "Run"),
            ],
            menus: all(&[FOLDERID_Programs, FOLDERID_CommonPrograms]),
            shared_files: key(true, "Software", "SharedDLLs"),
            programs: machine.clone(),
            common: all(&[FOLDERID_ProgramFilesCommon, FOLDERID_ProgramFilesCommonX86]),
            machine,
            protected: Protected::system(),
        }
    }

    /// Pictures and sounds are part of programs there.
    pub(crate) fn is_for_programs(&self, path: &str) -> bool {
        let own = [&self.local, &self.roaming, &self.local_low].into_iter().filter(|p| p.is_absolute());
        own.chain(&self.programs).any(|p| is_inside(path, &p.to_string_lossy()))
    }

    /// What one program puts there is mostly for others too.
    pub(crate) fn is_shared(&self, path: &str) -> bool {
        let caches = self.machine.iter().chain([&self.local]).map(|p| p.join("Package Cache"));
        caches.chain(self.common.iter().cloned()).any(|p| is_inside(path, &p.to_string_lossy()))
    }

    pub(crate) fn root(&self, place: Place) -> &Path {
        match place {
            Place::Local => &self.local,
            Place::Roaming => &self.roaming,
            Place::LocalLow => &self.local_low,
            Place::Packages => &self.packages,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Folder(PathBuf),
    /// Path below HKCU.
    Key(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Place {
    Local,
    Roaming,
    LocalLow,
    Packages,
}

/// Paths are one name, or vendor and name, below the place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Spot {
    Folder(Place, String),
    Key(String),
}

/// Too common to say anything about a program, and vendors with many programs. Letters and digits only.
pub(crate) const GENERIC: &[&str] = &[
    "adobe", "advancedmicrodevices", "amd", "app", "appdata", "application", "applicationdata", "applications", "apple",
    "apps", "asus", "ati", "autodesk", "beta", "bin", "bin32", "bin64", "bin86", "binaries", "blackmagicdesign",
    "build", "cache", "classes", "client", "clients", "code", "common", "commonfiles", "config", "connecteddevicesplatform",
    "crashdumps", "current", "data", "default", "desktop", "documents", "downloads", "driver", "drivers", "electron",
    "electronicarts", "epicgames", "game", "games", "google", "history", "hp", "install", "installer", "intel",
    "jetbrains", "launcher", "lib", "live", "local", "locallow", "logitech", "logs", "main", "microsoft", "mozilla",
    "nvidia", "nvidiacorporation", "openai", "opt", "packagecache", "packages", "plugins", "policies", "portable",
    "product", "production", "profiles", "program", "programdata", "programfiles", "programfilesx86", "programs",
    "publishers", "razer", "registeredapplications", "release", "resources", "riotgames", "roaming", "runtime",
    "samsung", "server", "service", "services", "settings", "setup", "shared", "software", "sony", "stable", "support",
    "syswow64", "system", "system32", "temp", "temporaryinternetfiles", "test", "tmp", "tools", "ubisoft", "uninstall",
    "update", "updater", "updates", "user", "users", "utilities", "valve", "vendor", "version", "versions",
    "virtualstore", "win32", "win64", "windows", "windowsapps", "wow6432node", "x64", "x86",
];

/// Programs whose folders and keys are called differently. Names as `simple` writes them.
const SPECIAL: &[(&[&str], &[&str])] = &[
    (&["microsoftvisualstudiocode", "visualstudiocode"], &["Code", r"Microsoft\VSCode"]),
    (&["microsoftvisualstudiocodeinsiders", "visualstudiocodeinsiders"], &["Code - Insiders"]),
    (&["brave", "bravebrowser"], &[r"BraveSoftware\Brave-Browser"]),
    (&["mozillathunderbird"], &["Thunderbird"]),
    (&["logitechghub"], &["LGHUB", "G HUB", r"Logitech\LGHUB"]),
    (&["zenbrowser"], &["zen"]),
    (&["robloxplayer", "robloxstudio"], &["Roblox", "ROBLOX Corporation"]),
    (&["tailscale"], &["Tailscale IPN"]),
    (&["ubisoftconnect"], &["Ubisoft Game Launcher", r"Ubisoft\Ubisoft Game Launcher"]),
    (&["epicgameslauncher"], &["UnrealEngineLauncher", r"Epic Games\UnrealEngineLauncher"]),
    (&["ollama"], &["ollama app.exe"]),
    (&["riotclient"], &["riot-client-ux"]),
    (&["operastable", "opera"], &[r"Opera Software\Opera Stable", r"Opera Software\Opera"]),
];

/// Vendors that call their folder differently than themselves.
const VENDORS: &[(&str, &str)] =
    &[("advancedmicrodevices", "amd"), ("asustek", "asus"), ("asustekcomputer", "asus"), ("bravesoftware", "brave")];

const COMPANY: &[&str] = &[
    "ab", "ag", "as", "bv", "co", "company", "corp", "corporation", "foundation", "gmbh", "inc", "incorporated",
    "industries", "kg", "limited", "llc", "ltd", "nv", "oy", "plc", "sa", "sarl", "se", "software", "srl", "team",
    "technologies",
];

/// Generous: everything that may belong to the program's settings, never a vendor's whole folder.
pub fn settings_of(program: &Program, places: &Places) -> Vec<Source> {
    settings_with_names(program, places).into_iter().map(|(_, source)| source).collect()
}

/// The same, each with its one or two names below the place.
pub(crate) fn settings_with_names(program: &Program, places: &Places) -> Vec<(String, Source)> {
    let source = |spot| match spot {
        Spot::Folder(place, path) => (path.clone(), Source::Folder(places.root(place).join(path))),
        Spot::Key(path) => (path.clone(), Source::Key(format!(r"{}\{path}", places.software))),
    };
    // An unreadable place hides its own finds only. A backup asks for all of them and fails instead.
    PLACES
        .into_iter()
        .map(Some)
        .chain([None])
        .flat_map(|place| search(program, places, place).unwrap_or_default())
        .map(source)
        .collect()
}

const PLACES: [Place; 4] = [Place::Local, Place::Roaming, Place::LocalLow, Place::Packages];

/// Like `settings_of`, but fails if a place cannot be read.
pub(crate) fn find(program: &Program, places: &Places) -> Result<Vec<Spot>, tree::Error> {
    let all = PLACES.into_iter().map(Some).chain([None]);
    Ok(all.map(|p| search(program, places, p)).collect::<Result<Vec<_>, _>>()?.concat())
}

/// One place, or the registry.
fn search(program: &Program, places: &Places, place: Option<Place>) -> Result<Vec<Spot>, tree::Error> {
    let names = Names::of(program, places);
    let spots: Vec<Spot> = match place {
        Some(Place::Packages) if program.id.root == Root::Store => {
            let family = &program.id.name;
            let known = is_part(family) && names_in(&places.packages)?.iter().any(|n| n.eq_ignore_ascii_case(family));
            known.then(|| Spot::Folder(Place::Packages, family.clone())).into_iter().collect()
        }
        Some(Place::Packages) => vec![],
        _ if program.id.root == Root::Store => vec![],
        Some(place) => {
            let root = places.root(place);
            names.pick(|below| names_in(&root.join(below)))?.into_iter().map(|p| Spot::Folder(place, p)).collect()
        }
        None => {
            let below = |path: &str| {
                let path = [places.software.as_str(), path].join("\\");
                match tree::children(&Branch { machine: false, path: path.trim_end_matches('\\').into() }) {
                    Err(tree::Error::Missing) => Ok(vec![]),
                    names => names,
                }
            };
            names.pick(below)?.into_iter().map(Spot::Key).collect()
        }
    };
    let allowed = |spot: &Spot| match spot {
        // Links stay in the list, so that a backup can say what it left out.
        Spot::Folder(place, path) => {
            let known = guard::check(&places.root(*place).join(path), &places.protected, &[]);
            matches!(known, Ok(_) | Err(Refusal::Link(_)))
        }
        Spot::Key(_) => true,
    };
    Ok(spots.into_iter().filter(allowed).collect())
}

/// Folders directly in a folder. Links count too. Missing means empty, a link in between is an error.
fn names_in(folder: &Path) -> Result<Vec<String>, tree::Error> {
    if !folder.is_absolute() {
        return Ok(vec![]);
    }
    let entries = match std::fs::symlink_metadata(folder) {
        Ok(data) if is_link(data.file_attributes()) => return Err(tree::Error::Link),
        Ok(data) if !data.is_dir() => return Ok(vec![]),
        Ok(_) => folder.read_dir().map_err(windows::core::Error::from)?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(windows::core::Error::from(e).into()),
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(windows::core::Error::from)?;
        let attributes = entry.metadata().map_err(windows::core::Error::from)?.file_attributes();
        if attributes & windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_DIRECTORY.0 != 0 {
            names.extend(entry.file_name().into_string().ok().filter(|n| is_part(n)));
        }
    }
    Ok(names)
}

/// What the program and its vendor may be called, as `simple` writes it.
pub(crate) struct Names {
    /// The one in the list of programs, without its version.
    own: String,
    program: BTreeSet<String>,
    /// Names that count only in the folder of the vendor.
    inside: BTreeSet<String>,
    vendor: BTreeSet<String>,
    special: Vec<&'static str>,
}

impl Names {
    pub(crate) fn of(program: &Program, places: &Places) -> Self {
        let own = without_version(&program.name);
        let vendor = vendors(program.publisher.as_deref().unwrap_or(""));
        let mut names = BTreeSet::from([own.clone()]);
        names.extend(folder_name(program, places).filter(|n| !vendor.contains(n)));
        names.retain(|n| is_telling(n));
        let inside = vendor.iter().filter_map(|v| own.strip_prefix(v.as_str())).map(String::from);
        // Some add the account: `Roblox Player for Sam`.
        let short = without_version(program.name.split(" for ").next().unwrap_or(""));
        let special = SPECIAL.iter().filter(|(who, _)| who.contains(&short.as_str())).flat_map(|(_, paths)| *paths);
        Self {
            inside: inside.chain(names.iter().cloned()).filter(|n| is_telling(n)).collect(),
            program: names,
            special: special.copied().collect(),
            vendor,
            own,
        }
    }

    fn is_special(&self, path: &str) -> bool {
        self.special.iter().any(|s| s.eq_ignore_ascii_case(path))
    }

    /// Whether this place is called exactly like the program, not only similar.
    pub(crate) fn is_exact(&self, path: &str) -> bool {
        self.is_special(path)
            || match path.split_once('\\').map(|(top, below)| (simple(top), simple(below))) {
                None => simple(path) == self.own,
                Some((top, below)) => self.vendor.contains(&top) && (below == self.own || top + &below == self.own),
            }
    }

    /// Whether this is the name of the vendor, and not that of the program.
    pub(crate) fn is_vendor(&self, folder: &str) -> bool {
        let name = simple(folder);
        self.vendor.contains(&name) && name != self.own
    }

    /// Whether this program could keep something there, or its vendor.
    pub(crate) fn may_use(&self, path: &str) -> bool {
        self.is_special(path)
            || match path.split_once('\\').map(|(top, below)| (simple(top), simple(below))) {
                None => self.program.contains(&simple(path)) || self.vendor.contains(&simple(path)),
                Some((top, below)) => self.vendor.contains(&top) && self.inside.contains(&below),
            }
    }

    /// `list` names what lies below a path. Finds are at most two names deep and never lie in each other.
    fn pick(&self, list: impl Fn(&str) -> Result<Vec<String>, tree::Error>) -> Result<Vec<String>, tree::Error> {
        let special = |path: &str| self.is_special(path);
        let mut found = Vec::new();
        for top in list("")? {
            let name = simple(&top);
            if self.program.contains(&name) || special(&top) {
                found.push(top);
                continue;
            }
            let start = format!(r"{top}\").to_lowercase();
            let vendor = self.vendor.contains(&name);
            if vendor || self.special.iter().any(|s| s.to_lowercase().starts_with(&start)) {
                for below in list(&top)? {
                    let path = format!(r"{top}\{below}");
                    if (vendor && self.inside.contains(&simple(&below))) || special(&path) {
                        found.push(path);
                    }
                }
            }
        }
        Ok(found)
    }
}

fn is_telling(name: &str) -> bool {
    name.chars().count() >= 3 && !GENERIC.contains(&name) && name.chars().any(|c| c.is_alphabetic())
}

/// Letters, digits, `+` and `#`, in lower case.
pub(crate) fn simple(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric() || "+#".contains(*c)).flat_map(char::to_lowercase).collect()
}

fn without_version(name: &str) -> String {
    let (mut text, mut depth) = (String::new(), 0);
    for c in name.chars() {
        match c {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            _ if depth == 0 => text.push(c),
            _ => {}
        }
    }
    let is_version = |word: &str| {
        let word = word.trim_start_matches(['v', 'V']);
        word.contains('.') && word.starts_with(|c: char| c.is_ascii_digit())
    };
    let words = text.split_whitespace().filter(|w| !is_version(w) && !w.eq_ignore_ascii_case("version"));
    simple(&words.collect::<String>())
}

fn vendors(publisher: &str) -> BTreeSet<String> {
    let mut words: Vec<String> = publisher.split([' ', ',']).map(simple).filter(|w| !w.is_empty()).collect();
    let mut all = BTreeSet::from([words.concat()]);
    while words.len() > 1 && words.last().is_some_and(|w| COMPANY.contains(&w.as_str())) {
        words.pop();
        all.insert(words.concat());
    }
    let others: Vec<String> = VENDORS.iter().filter(|(who, _)| all.contains(*who)).map(|(_, n)| n.to_string()).collect();
    all.extend(others);
    all.remove("");
    all
}

/// Name of the install folder, if that folder belongs to the program alone.
fn folder_name(program: &Program, places: &Places) -> Option<String> {
    let location = clean(program.location.as_deref()?)?;
    let shared = janitor_core::location::Protected {
        folders: places.protected.folders.clone(),
        trees: places.protected.trees.clone(),
    };
    let own = is_program_folder(&location, &shared) && !location.starts_with(r"\\");
    let name = location.rsplit('\\').next()?;
    // A folder such as `1.33.1` names a version.
    (own && name.chars().any(|c| c.is_alphabetic())).then(|| simple(name))
}
