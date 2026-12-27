//! Sorts programs into groups and predicts what happens when one is removed.

use crate::command::{has_known_extension, split};
use crate::location::{clean, drive_letter, folder_of, is_program_folder, Protected};
use crate::model::{Group, Kind, Program, RawEntry, Removal};
use crate::Error;
use regex::{bytes, Regex, RegexBuilder};
use serde::Deserialize;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::LazyLock;
use windows::core::HSTRING;
use windows::Win32::Foundation::ERROR_BAD_EXE_FORMAT;
use windows::Win32::Storage::FileSystem::{GetBinaryTypeW, GetDriveTypeW};

const DRIVE_REMOTE: u32 = 4;
const SCS_32BIT_BINARY: u32 = 0;
const SCS_64BIT_BINARY: u32 = 6;
/// An uninstaller made with NSIS says so in its manifest and before its data. In real ones at 50 to 160 kB.
static NSIS: LazyLock<bytes::Regex> =
    LazyLock::new(|| bytes::Regex::new(r"Nullsoft\.NSIS\.exehead|NullsoftInst").expect("a fixed pattern"));
const LONGEST_MARK: usize = 21;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drive {
    Present,
    Missing,
    Network,
}

/// The file system, replaceable in tests.
pub trait Files {
    fn drive(&self, letter: char) -> Drive;
    /// Only for local paths. A network path can block for a long time.
    fn exists(&self, path: &str) -> bool;
    /// Whether this program was made with NSIS.
    fn is_nsis(&self, _path: &str) -> bool {
        false
    }
    /// False for a file that only calls itself a program.
    fn runs(&self, _path: &str) -> bool {
        true
    }
}

pub struct RealFiles;

impl Files for RealFiles {
    fn drive(&self, letter: char) -> Drive {
        let root = format!(r"{letter}:\");
        // SAFETY: plain call with a valid, terminated text.
        if unsafe { GetDriveTypeW(&HSTRING::from(&root)) } == DRIVE_REMOTE {
            Drive::Network
        } else if Path::new(&root).exists() {
            Drive::Present
        } else {
            Drive::Missing
        }
    }

    fn exists(&self, path: &str) -> bool {
        Path::new(path).exists()
    }

    fn is_nsis(&self, path: &str) -> bool {
        const PIECE: u64 = 128 << 10;
        const MOST: usize = 2 << 20;
        let Ok(mut file) = File::open(path) else { return false };
        let mut seen = Vec::new();
        while seen.len() < MOST {
            let from = seen.len().saturating_sub(LONGEST_MARK);
            match file.by_ref().take(PIECE).read_to_end(&mut seen) {
                Ok(0) | Err(_) => return false,
                Ok(_) if NSIS.is_match(&seen[from..]) => return true,
                Ok(_) => {}
            }
        }
        false
    }

    fn runs(&self, path: &str) -> bool {
        let mut kind = 0;
        // SAFETY: plain call with a valid, terminated text. Only looks at the file.
        match unsafe { GetBinaryTypeW(&HSTRING::from(path), &mut kind) } {
            // Without a head of its own it counts as one for DOS.
            Ok(()) => [SCS_32BIT_BINARY, SCS_64BIT_BINARY].contains(&kind),
            // Anything else, a missing right for example, says nothing about the file.
            Err(e) => e.code() != ERROR_BAD_EXE_FORMAT.to_hresult() || is_for_arm(path),
        }
    }
}

/// On a PC with an ARM processor Windows translates Janitor, and then tells it that programs made for ARM are none.
fn is_for_arm(path: &str) -> bool {
    let mut head = Vec::new();
    if File::open(path).and_then(|f| f.take(4096).read_to_end(&mut head)).is_err() || !head.starts_with(b"MZ") {
        return false;
    }
    let at = head.get(0x3C..0x40).and_then(|b| b.try_into().ok()).map_or(0, u32::from_le_bytes) as usize;
    head.get(at..).is_some_and(|rest| rest.starts_with(b"PE\0\0\x64\xAA"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    Here,
    Gone,
    DriveMissing,
    /// Not looked at on purpose.
    Network,
}

pub(crate) fn place(path: &str, files: &dyn Files) -> Place {
    match drive_letter(path).map(|letter| files.drive(letter)) {
        None | Some(Drive::Network) => Place::Network,
        Some(Drive::Missing) => Place::DriveMissing,
        Some(Drive::Present) if files.exists(path) => Place::Here,
        Some(Drive::Present) => Place::Gone,
    }
}

struct Rule {
    group: Group,
    name: Option<Regex>,
    publisher: Option<Regex>,
    key: Option<Regex>,
}

pub struct Rules {
    groups: Vec<Rule>,
    /// Package names of Store apps that never appear.
    pub hidden: Vec<String>,
}

impl Rules {
    /// The rule files are part of the program, so nobody can swap them.
    pub fn built_in() -> Self {
        Self::from_json(include_str!("../../rules/groups.json"), include_str!("../../rules/store.json"))
            .expect("the built-in rules are tested")
    }

    pub fn from_json(groups: &str, store: &str) -> Result<Self, Error> {
        #[derive(Deserialize)]
        struct GroupFile {
            rules: Vec<RuleText>,
        }
        #[derive(Deserialize)]
        struct RuleText {
            group: Group,
            name: Option<String>,
            publisher: Option<String>,
            key: Option<String>,
        }
        #[derive(Deserialize)]
        struct StoreFile {
            hidden: Vec<String>,
        }
        let pattern = |text: Option<String>| {
            text.map(|t| RegexBuilder::new(&t).case_insensitive(true).build()).transpose()
        };
        let groups = serde_json::from_str::<GroupFile>(groups)?
            .rules
            .into_iter()
            .map(|r| {
                Ok(Rule {
                    group: r.group,
                    name: pattern(r.name)?,
                    publisher: pattern(r.publisher)?,
                    key: pattern(r.key)?,
                })
            })
            .collect::<Result<_, Error>>()?;
        Ok(Self { groups, hidden: serde_json::from_str::<StoreFile>(store)?.hidden })
    }

    /// The first rule whose fields all match wins. Without a match it is an app.
    pub fn group(&self, name: &str, publisher: &str, key: &str) -> Group {
        let fits = |pattern: &Option<Regex>, text: &str| pattern.as_ref().is_none_or(|p| p.is_match(text));
        self.groups
            .iter()
            .find(|r| fits(&r.name, name) && fits(&r.publisher, publisher) && fits(&r.key, key))
            .map_or(Group::Apps, |r| r.group)
    }
}

pub fn classify(entry: RawEntry, rules: &Rules, protected: &Protected, files: &dyn Files) -> Program {
    let kind = kind(&entry);
    let location = entry.location.as_deref().filter(|l| is_program_folder(l, protected)).and_then(clean);
    let removal = removal(&entry, kind, location.as_deref(), protected, files);
    let group = rules.group(&entry.name, entry.publisher.as_deref().unwrap_or(""), &entry.id.name);
    Program {
        id: entry.id,
        name: entry.name,
        version: entry.version,
        publisher: entry.publisher,
        size_kb: entry.size_kb,
        size_measured: false,
        installed: entry.installed,
        location,
        command: entry.command,
        quiet_command: entry.quiet_command,
        icon_source: entry.icon_source,
        kind,
        group,
        removal,
    }
}

/// What only the file of the uninstaller tells: whether it is a program at all, and whether NSIS made it.
/// Opening every one of them takes seconds after a start of Windows, so a list comes without it first.
pub fn look_inside(p: &mut Program, files: &dyn Files) {
    if !matches!(p.kind, Kind::Inno | Kind::Other) || !matches!(p.removal, Removal::Silent | Removal::OwnWindow) {
        return;
    }
    let commands = || [&p.quiet_command, &p.command].into_iter().flatten();
    if commands().next().is_some() && commands().all(|c| uninstaller(c, files).is_some_and(|(file, place)| is_broken(&file, place, files))) {
        p.removal = Removal::NoUninstaller;
    } else if p.kind == Kind::Other && p.quiet_command.is_none() {
        let own = p.command.as_deref().and_then(|c| uninstaller(c, files));
        if own.is_some_and(|(file, place)| place == Place::Here && is_exe(&file) && files.is_nsis(&file)) {
            (p.kind, p.removal) = (Kind::Nsis, Removal::Silent);
        }
    }
}

/// Only for local programs. Windows opens a script or a package with something else.
fn is_broken(file: &str, place: Place, files: &dyn Files) -> bool {
    place == Place::Gone || place == Place::Here && is_exe(file) && !files.runs(file)
}

fn is_exe(file: &str) -> bool {
    Path::new(file).extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))
}

/// The file a command starts and where that is. `None` if the command does not say it for sure.
fn uninstaller(command: &str, files: &dyn Files) -> Option<(String, Place)> {
    let file = clean(&split(command)?.file).filter(|file| has_known_extension(file))?;
    let place = place(&file, files);
    Some((file, place))
}

fn kind(entry: &RawEntry) -> Kind {
    let key = &entry.id.name;
    if entry.winget_portable {
        Kind::WingetPortable
    } else if entry.msi {
        Kind::Msi
    } else if steam_number(key).is_some() {
        Kind::Steam
    } else if key.ends_with("_is1") {
        Kind::Inno
    } else {
        Kind::Other
    }
}

/// The number in `Steam App 10`.
pub(crate) fn steam_number(key: &str) -> Option<&str> {
    key.strip_prefix("Steam App ").filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

fn removal(entry: &RawEntry, kind: Kind, location: Option<&str>, protected: &Protected, files: &dyn Files) -> Removal {
    // MSI, portable packages and commands without a full path have no file that could be missing.
    let has_file = !matches!(kind, Kind::Msi | Kind::WingetPortable | Kind::Store);
    let place_of = |command: &Option<String>| {
        command.as_deref().filter(|_| has_file).and_then(|c| uninstaller(c, files)).map_or(Place::Network, |(_, place)| place)
    };
    // Where the entry names no folder, the uninstaller would have been in it.
    let own = || folder_of(location, entry.command.as_deref()).filter(|f| is_program_folder(f, protected));
    match place_of(&entry.command) {
        Place::DriveMissing => return Removal::DriveMissing,
        Place::Gone => match own().map(|f| place(&f, files)) {
            Some(Place::DriveMissing) => return Removal::DriveMissing,
            Some(Place::Gone) | None => return Removal::EntryOnly,
            // Steam does it without that file, and another command may still be there.
            Some(Place::Here) if kind != Kind::Steam && (entry.quiet_command.is_none() || place_of(&entry.quiet_command) == Place::Gone) => {
                return Removal::NoUninstaller;
            }
            Some(Place::Here | Place::Network) => {}
        },
        Place::Here | Place::Network => {}
    }
    match kind {
        Kind::Steam => Removal::Steam,
        Kind::Msi | Kind::Inno | Kind::Nsis | Kind::Store | Kind::WingetPortable => Removal::Silent,
        Kind::Other if entry.quiet_command.is_some() => Removal::Silent,
        Kind::Other => Removal::OwnWindow,
    }
}
