//! Decides how each program is removed and in which order. Starts nothing.

use janitor_core::command::{split, Command};
use janitor_core::location::clean;
use janitor_core::model::{Kind, Program, Removal, Root};
use regex::{Regex, RegexBuilder};
use serde::Deserialize;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// The program or its uninstaller is gone. Saves and clears its entry.
    Entry,
    /// Steam asks and removes the game itself.
    Steam { number: String },
    /// A packaged app of this account.
    Store { family: String },
    Msi { product: String },
    /// The same with the window of Windows Installer.
    MsiWindow { product: String },
    Winget { product: String },
    /// The command of the vendor.
    Vendor { command: Command, silent: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    DriveMissing,
    /// There is no usable uninstall command.
    NoCommand,
    /// Janitor cannot take away the ground it stands on. Its own remover does that.
    Itself,
}

impl Refusal {
    pub fn code(self) -> &'static str {
        match self {
            Refusal::DriveMissing => "driveMissing",
            Refusal::NoCommand => "noCommand",
            Refusal::Itself => "itself",
        }
    }
}

pub fn step(p: &Program) -> Result<Step, Refusal> {
    if p.id.root == Root::Hklm64 && p.id.name == "Janitor" {
        return Err(Refusal::Itself);
    }
    match p.removal {
        Removal::DriveMissing => return Err(Refusal::DriveMissing),
        removal if removal.is_bare() => return Ok(Step::Entry),
        _ => {}
    }
    let key = &p.id.name;
    match p.kind {
        Kind::Store => return Ok(Step::Store { family: key.clone() }),
        Kind::Steam => {
            let number = key.strip_prefix("Steam App ").filter(|n| is_number(n)).ok_or(Refusal::NoCommand)?;
            return Ok(Step::Steam { number: number.into() });
        }
        Kind::WingetPortable => return Ok(Step::Winget { product: key.clone() }),
        Kind::Msi if is_product_code(key) => return Ok(Step::Msi { product: key.clone() }),
        _ => {}
    }
    let vendor = |raw: &Option<String>| raw.as_deref().and_then(split);
    if let Some(command) = vendor(&p.quiet_command) {
        return Ok(product_of(&command).map_or(Step::Vendor { command, silent: true }, |product| Step::Msi { product }));
    }
    let command = vendor(&p.command).ok_or(Refusal::NoCommand)?;
    if let Some(product) = product_of(&command) {
        return Ok(Step::Msi { product });
    }
    if p.kind == Kind::Inno {
        let arguments = "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART".into();
        return Ok(Step::Vendor { command: Command { file: command.file, arguments }, silent: true });
    }
    if p.kind == Kind::Nsis {
        return Ok(Step::Vendor { command: Command { arguments: nsis_silent(&command.arguments), ..command }, silent: true });
    }
    Ok(Step::Vendor { command, silent: false })
}

/// `/S` only counts with a large letter. `_?=` has to stay the last one, everything after it is a folder.
fn nsis_silent(arguments: &str) -> String {
    if arguments.split(' ').any(|a| a == "/S") {
        return arguments.into();
    }
    let (options, folder) = arguments.split_at(arguments.find("_?=").unwrap_or(arguments.len()));
    [options.trim(), "/S", folder].join(" ").trim().into()
}

/// The way after a silent one that failed: the uninstaller as its maker meant it, with its window. `None` if there is
/// no other command than the silent one.
pub fn by_hand(p: &Program, silent: &Step) -> Option<Step> {
    let before = match silent {
        Step::Msi { product } => return Some(Step::MsiWindow { product: product.clone() }),
        Step::Vendor { command, silent: true } => command,
        _ => return None,
    };
    let mut command = split(p.command.as_deref()?)?;
    if let Some(product) = product_of(&command) {
        return Some(Step::MsiWindow { product });
    }
    if matches!(p.kind, Kind::Nsis | Kind::Inno) {
        const QUIET: [&str; 4] = ["/S", "/SILENT", "/VERYSILENT", "/SUPPRESSMSGBOXES"];
        command.arguments = command.arguments.split(' ').filter(|a| !QUIET.contains(a)).collect::<Vec<_>>().join(" ");
    }
    (command != *before).then_some(Step::Vendor { command, silent: false })
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// `{8-4-4-4-12}`, nothing else may reach `msiexec`.
pub fn is_product_code(text: &str) -> bool {
    let Some(inner) = text.strip_prefix('{').and_then(|t| t.strip_suffix('}')) else { return false };
    let parts: Vec<&str> = inner.split('-').collect();
    parts.iter().map(|p| p.len()).eq([8, 4, 4, 4, 12])
        && parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// The product of a `msiexec /x{…}` or `/i{…}` command. `/i` would only offer to change it.
fn product_of(command: &Command) -> Option<String> {
    let file = command.file.rsplit('\\').next()?.to_ascii_lowercase();
    if file != "msiexec.exe" && file != "msiexec" {
        return None;
    }
    let start = command.arguments.find('{')?;
    let code = command.arguments.get(start..start + 38)?;
    is_product_code(code).then(|| code.to_string())
}

/// Whoever shows a window although it should be silent, and then does nothing, waits for an answer.
pub const ASKS: Duration = Duration::from_secs(15);

impl Step {
    /// How long nothing may happen before the person hears about it.
    pub fn patience(&self, window: bool) -> Duration {
        if window && !self.has_window() {
            return ASKS;
        }
        Duration::from_secs(match self {
            // The work happens in a Windows service, its client looks asleep.
            Step::Msi { .. } | Step::MsiWindow { .. } | Step::Store { .. } | Step::Winget { .. } => 300,
            Step::Vendor { silent: true, .. } => 120,
            _ => 30,
        })
    }

    pub fn has_window(&self) -> bool {
        matches!(self, Step::Steam { .. } | Step::MsiWindow { .. } | Step::Vendor { silent: false, .. })
    }
}

/// Programs of the whole PC need administrator rights. Steam does its part itself.
pub fn needs_administrator(p: &Program) -> bool {
    matches!(p.id.root, Root::Hklm64 | Root::Hklm32) && p.kind != Kind::Steam
}

/// Without the helper Windows asks once per program. Only an entry has no program Windows could ask for.
pub fn needs_helper(p: &Program) -> bool {
    needs_administrator(p) && p.removal.is_bare()
}

struct Shared {
    vendor: String,
    publisher: Regex,
    file: Regex,
}

pub struct Windows {
    shared: Vec<Shared>,
    launchers: Vec<Regex>,
}

impl Windows {
    pub fn built_in() -> Self {
        #[derive(Deserialize)]
        struct File {
            shared: Vec<SharedText>,
            launchers: Vec<String>,
        }
        #[derive(Deserialize)]
        struct SharedText {
            vendor: String,
            publisher: String,
            file: String,
        }
        let pattern =
            |text: &str| RegexBuilder::new(text).case_insensitive(true).build().expect("the built-in rules are tested");
        let file: File =
            serde_json::from_str(include_str!("../../rules/windows.json")).expect("the built-in rules are tested");
        Self {
            shared: file
                .shared
                .iter()
                .map(|s| Shared { vendor: s.vendor.clone(), publisher: pattern(&s.publisher), file: pattern(&s.file) })
                .collect(),
            launchers: file.launchers.iter().map(|l| pattern(l)).collect(),
        }
    }

    /// The vendor if one window of theirs removes several programs.
    pub(crate) fn shared(&self, p: &Program, step: &Step) -> Option<&str> {
        let Step::Vendor { command, silent: false } = step else { return None };
        let publisher = p.publisher.as_deref()?;
        self.shared
            .iter()
            .find(|s| s.publisher.is_match(publisher) && s.file.is_match(&command.file))
            .map(|s| s.vendor.as_str())
    }

    fn is_launcher(&self, p: &Program) -> bool {
        self.launchers.iter().any(|l| l.is_match(&p.id.name))
    }
}

/// Programs that one step removes together, with the name to call them by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// Positions in the list that was passed in.
    pub members: Vec<usize>,
    pub step: Step,
    pub vendor: String,
}

/// Windows of other vendors first, then Steam, then launchers, then what runs by itself.
/// Programs that cannot be removed are left out, `step` says why.
pub fn groups(programs: &[Program], windows: &Windows) -> Vec<Group> {
    let mut groups: Vec<(u8, Option<String>, Group)> = Vec::new();
    for (i, p) in programs.iter().enumerate() {
        let Ok(step) = step(p) else { continue };
        let shared = windows.shared(p, &step).map(str::to_string);
        let same = |(_, vendor, group): &&mut (u8, Option<String>, Group)| {
            matches!(step, Step::Vendor { silent: false, .. })
                && (group.step == step || (shared.is_some() && *vendor == shared))
        };
        if let Some((.., group)) = groups.iter_mut().find(same) {
            group.members.push(i);
            continue;
        }
        let rank = match &step {
            _ if windows.is_launcher(p) => 2,
            Step::Steam { .. } => 1,
            Step::Vendor { silent: false, .. } => 0,
            _ => 3,
        };
        let vendor = match &step {
            Step::Steam { .. } => "Steam".into(),
            _ => shared.clone().unwrap_or_else(|| p.name.clone()),
        };
        groups.push((rank, shared, Group { members: vec![i], step, vendor }));
    }
    groups.sort_by_key(|(rank, ..)| *rank);
    groups.into_iter().map(|(.., group)| group).collect()
}

/// The file as a full path. Without one only Windows' own folder is searched.
pub fn full_path(file: &str, system: &str) -> Option<String> {
    if let Some(path) = clean(file) {
        return Some(path);
    }
    let plain = !file.contains(['\\', '/', ':']) && !file.is_empty();
    let name = if file.contains('.') { file.to_string() } else { format!("{file}.exe") };
    plain.then(|| format!(r"{system}\{name}"))
}
