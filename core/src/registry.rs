// Based on Bulk Crap Uninstaller, Copyright Marcin Szeniak, Apache License 2.0
// (source/UninstallTools/Factory/RegistryFactory.cs)
//! Reads uninstall entries. Opens every key read-only.

use crate::command::split;
use crate::location::{clean, is_inside};
use crate::model::{ProgramId, RawEntry, Root};
use serde::{Deserialize, Serialize};
use windows::core::{HRESULT, HSTRING};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND};
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows_registry::{Key, Type, Value, CURRENT_USER, LOCAL_MACHINE};

const UNINSTALL: &str = r"Microsoft\Windows\CurrentVersion\Uninstall";

/// A key below HKLM (`machine`) or HKCU.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Branch {
    pub machine: bool,
    pub path: String,
}

#[derive(Debug, Clone)]
pub struct Roots {
    pub hklm64: Branch,
    pub hklm32: Branch,
    pub hkcu: Branch,
}

impl Roots {
    pub fn system() -> Self {
        let branch = |machine, software| Branch { machine, path: format!(r"{software}\{UNINSTALL}") };
        Self {
            hklm64: branch(true, "SOFTWARE"),
            hklm32: branch(true, r"SOFTWARE\WOW6432Node"),
            hkcu: branch(false, "SOFTWARE"),
        }
    }
}

pub struct Scan {
    pub entries: Vec<RawEntry>,
    /// Roots that exist but did not open. Their programs must not count as removed.
    pub unreadable: Vec<Root>,
    /// Keys that exist but did not open. A program known from before stays.
    pub locked: Vec<ProgramId>,
}

/// All visible entries.
pub fn read(roots: &Roots) -> Scan {
    let mut scan = Scan { entries: Vec::new(), unreadable: Vec::new(), locked: Vec::new() };
    let branches = [(Root::Hklm64, &roots.hklm64), (Root::Hklm32, &roots.hklm32), (Root::Hkcu, &roots.hkcu)];
    for (root, branch) in branches {
        let hive = if branch.machine { LOCAL_MACHINE } else { CURRENT_USER };
        let opened = hive.open(&branch.path).and_then(|key| {
            let names: Vec<String> = key.keys()?.collect();
            Ok((key, names))
        });
        match opened {
            Ok((key, names)) => {
                for name in names {
                    let id = ProgramId { root, name };
                    match key.open(&id.name) {
                        Ok(key) => scan.entries.extend(Some(entry(&key, id)).filter(visible).map(|e| with_location(e, hive, branch))),
                        Err(e) if is_missing(e.code()) => {}
                        Err(_) => scan.locked.push(id),
                    }
                }
            }
            Err(e) if is_missing(e.code()) => {}
            Err(_) => scan.unreadable.push(root),
        }
    }
    scan
}

/// One entry as it is right now, visible or not.
pub fn read_one(roots: &Roots, id: &ProgramId) -> windows::core::Result<Option<RawEntry>> {
    let branch = match id.root {
        Root::Hklm64 => &roots.hklm64,
        Root::Hklm32 => &roots.hklm32,
        Root::Hkcu => &roots.hkcu,
        Root::Store => return Ok(None),
    };
    // A name with a separator would lead to another key.
    if id.name.is_empty() || id.name.contains('\\') {
        return Ok(None);
    }
    let hive = if branch.machine { LOCAL_MACHINE } else { CURRENT_USER };
    match hive.open(format!(r"{}\{}", branch.path, id.name)) {
        Ok(key) => Ok(Some(with_location(entry(&key, id.clone()), hive, branch))),
        Err(e) if is_missing(e.code()) => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn visible(e: &RawEntry) -> bool {
    !e.name.is_empty() && e.command.is_some() && !e.system_component && e.parent.is_none() && !e.is_update
}

fn is_missing(code: HRESULT) -> bool {
    code == ERROR_FILE_NOT_FOUND.to_hresult() || code == ERROR_PATH_NOT_FOUND.to_hresult()
}

/// Programs made with electron-builder name their folder only in a second key, `Software\<name of the entry>`.
/// It counts if their uninstaller really lies in there.
fn with_location(mut e: RawEntry, hive: &Key, branch: &Branch) -> RawEntry {
    if e.location.is_none() {
        e.location = (|| {
            let software = branch.path.strip_suffix(UNINSTALL)?;
            let location = text(&hive.open(format!("{software}{}", e.id.name)).ok()?, "InstallLocation")?;
            let file = clean(&split(e.command.as_deref()?)?.file)?;
            is_inside(&file, &clean(&location)?).then_some(location)
        })();
    }
    e
}

fn entry(key: &Key, id: ProgramId) -> RawEntry {
    let quiet_command = command(key, "QuietUninstallString");
    RawEntry {
        name: text(key, "DisplayName").unwrap_or_default(),
        version: text(key, "DisplayVersion"),
        publisher: text(key, "Publisher"),
        size_kb: number(key, "EstimatedSize").filter(|&kb| kb > 0),
        installed: text(key, "InstallDate").and_then(|d| date(&d)),
        location: text(key, "InstallLocation"),
        command: command(key, "UninstallString").or_else(|| quiet_command.clone()),
        quiet_command,
        icon_source: text(key, "DisplayIcon"),
        system_component: number(key, "SystemComponent").is_some_and(|n| n != 0),
        parent: text(key, "ParentKeyName"),
        is_update: is_update(key),
        msi: number(key, "WindowsInstaller").is_some_and(|n| n != 0),
        winget_portable: text(key, "WinGetInstallerType").is_some_and(|t| t.eq_ignore_ascii_case("portable")),
        id,
    }
}

/// Some programs hide their command from Windows as `UninstallString_hidden`.
fn command(key: &Key, name: &str) -> Option<String> {
    text(key, name).or_else(|| {
        key.values()
            .ok()?
            .filter(|(n, _)| n.get(..name.len()).is_some_and(|start| start.eq_ignore_ascii_case(name)))
            .find_map(|(_, value)| value_text(&value))
    })
}

fn is_update(key: &Key) -> bool {
    let release = text(key, "ReleaseType").unwrap_or_default().to_lowercase();
    let default = text(key, "").unwrap_or_default();
    release.contains("update")
        || release.contains("hotfix")
        || (default.len() > 6
            && default.starts_with("KB")
            && default.as_bytes()[2].is_ascii_digit()
            && default.ends_with(|c: char| c.is_ascii_digit()))
}

/// `YYYYMMDD`, or `YYYYDDMM` as some vendors write it, as `YYYY-MM-DD`.
pub fn date(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.len() != 8 || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let part = |range: std::ops::Range<usize>| raw.get(range)?.parse::<u32>().ok();
    let (year, a, b) = (part(0..4)?, part(4..6)?, part(6..8)?);
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let exists = |&(month, day): &(u32, u32)| {
        year >= 1980 && (1..=12).contains(&month) && (1..=days[month as usize - 1]).contains(&day)
    };
    let (month, day) = [(a, b), (b, a)].into_iter().find(exists)?;
    Some(format!("{year}-{month:02}-{day:02}"))
}

fn text(key: &Key, name: &str) -> Option<String> {
    value_text(&key.get_value(name).ok()?)
}

/// Text, or a number written as text. Everything else counts as missing.
fn value_text(value: &Value) -> Option<String> {
    let text = match value.ty() {
        Type::String => wide(value),
        Type::ExpandString => expand(wide(value)),
        Type::U32 | Type::U64 => value_number(value)?.to_string(),
        _ => return None,
    };
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_string())
}

fn wide(value: &Value) -> String {
    let wide = value.as_wide();
    let end = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..end])
}

fn expand(text: String) -> String {
    let source = HSTRING::from(&text);
    let mut buffer = vec![0u16; 32 * 1024];
    // SAFETY: Windows writes at most the length of the buffer.
    let length = unsafe { ExpandEnvironmentStringsW(&source, Some(&mut buffer)) } as usize;
    match length {
        1.. if length <= buffer.len() => String::from_utf16_lossy(&buffer[..length - 1]),
        _ => text,
    }
}

fn number(key: &Key, name: &str) -> Option<u64> {
    let value = key.get_value(name).ok()?;
    value_number(&value).or_else(|| value_text(&value)?.parse().ok())
}

fn value_number(value: &Value) -> Option<u64> {
    match value.ty() {
        Type::U32 => Some(u32::from_le_bytes(value.get(..4)?.try_into().ok()?).into()),
        Type::U64 => Some(u64::from_le_bytes(value.get(..8)?.try_into().ok()?)),
        _ => None,
    }
}
