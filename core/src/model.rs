//! What the app knows about a program.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{fmt, str::FromStr};

/// Where an entry comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Root {
    Hklm64,
    Hklm32,
    Hkcu,
    Store,
}

impl Root {
    const ALL: [(Root, &'static str); 4] =
        [(Root::Hklm64, "hklm64"), (Root::Hklm32, "hklm32"), (Root::Hkcu, "hkcu"), (Root::Store, "store")];

    pub fn as_str(self) -> &'static str {
        Self::ALL.iter().find(|(root, _)| *root == self).map_or("", |(_, text)| text)
    }
}

/// Root and key name. Names and list positions change, this does not.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProgramId {
    pub root: Root,
    pub name: String,
}

impl fmt::Display for ProgramId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.root.as_str(), self.name)
    }
}

impl FromStr for ProgramId {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.split_once(':')
            .and_then(|(root, name)| {
                let (root, _) = Root::ALL.iter().find(|(_, text)| *text == root)?;
                Some(ProgramId { root: *root, name: name.into() })
            })
            .ok_or_else(|| format!("not a program id: {text}"))
    }
}

impl Serialize for ProgramId {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for ProgramId {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(serde::de::Error::custom)
    }
}

/// An uninstall entry as Windows stores it, only with readable values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawEntry {
    pub id: ProgramId,
    pub name: String,
    pub version: Option<String>,
    pub publisher: Option<String>,
    pub size_kb: Option<u64>,
    pub installed: Option<String>,
    pub location: Option<String>,
    pub command: Option<String>,
    pub quiet_command: Option<String>,
    pub icon_source: Option<String>,
    pub system_component: bool,
    pub parent: Option<String>,
    pub is_update: bool,
    pub msi: bool,
    pub winget_portable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Group {
    Games,
    Apps,
    Drivers,
    Runtimes,
}

/// What to expect when the program is removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Removal {
    /// The program is gone, only its entry is left.
    EntryOnly,
    /// The program is still there, but the file that would remove it is gone.
    NoUninstaller,
    Steam,
    Silent,
    OwnWindow,
    DriveMissing,
}

impl Removal {
    /// There is nothing that could be started, so all that can go is the entry.
    pub fn is_bare(self) -> bool {
        matches!(self, Self::EntryOnly | Self::NoUninstaller)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Msi,
    Inno,
    /// Made with Nullsoft's installer. Only a look into the uninstaller tells.
    Nsis,
    Steam,
    Store,
    WingetPortable,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Program {
    pub id: ProgramId,
    pub name: String,
    pub version: Option<String>,
    pub publisher: Option<String>,
    pub size_kb: Option<u64>,
    /// True if we added up the files ourselves.
    pub size_measured: bool,
    /// `YYYY-MM-DD`
    pub installed: Option<String>,
    /// Folder that belongs to this program alone, never a main folder.
    pub location: Option<String>,
    pub command: Option<String>,
    pub quiet_command: Option<String>,
    pub icon_source: Option<String>,
    pub kind: Kind,
    pub group: Group,
    pub removal: Removal,
}
