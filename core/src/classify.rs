//! Sorts programs into groups and predicts what happens when one is removed.

use crate::command::{has_known_extension, split};
use crate::location::{clean, drive_letter, is_program_folder, Protected};
use crate::model::{Group, Kind, Program, RawEntry, Removal};
use crate::Error;
use regex::{Regex, RegexBuilder};
use serde::Deserialize;
use std::path::Path;
use windows::core::HSTRING;
use windows::Win32::Storage::FileSystem::GetDriveTypeW;

const DRIVE_REMOTE: u32 = 4;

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
    let removal = removal(&entry, kind, location.as_deref(), files);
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

fn removal(entry: &RawEntry, kind: Kind, location: Option<&str>, files: &dyn Files) -> Removal {
    // MSI, portable packages and commands without a full path have no file that could be missing.
    let uninstaller = entry
        .command
        .as_deref()
        .filter(|_| !matches!(kind, Kind::Msi | Kind::WingetPortable | Kind::Store))
        .and_then(split)
        .and_then(|command| clean(&command.file))
        .filter(|file| has_known_extension(file))
        .map_or(Place::Network, |file| place(&file, files));
    let folder = || location.map(|l| place(l, files));
    match uninstaller {
        Place::DriveMissing => return Removal::DriveMissing,
        Place::Gone => match folder() {
            Some(Place::DriveMissing) => return Removal::DriveMissing,
            Some(Place::Gone) | None => return Removal::EntryOnly,
            Some(Place::Here | Place::Network) => {}
        },
        Place::Here | Place::Network => {}
    }
    match kind {
        Kind::Steam => Removal::Steam,
        Kind::Msi | Kind::Inno | Kind::Store | Kind::WingetPortable => Removal::Silent,
        Kind::Other if entry.quiet_command.is_some() => Removal::Silent,
        Kind::Other => Removal::OwnWindow,
    }
}
