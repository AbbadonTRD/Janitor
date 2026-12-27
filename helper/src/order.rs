//! Everything the two sides can say to each other.

use janitor_core::model::{ProgramId, Root};
use janitor_core::run::{Live, RestorePoint, RunKind};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};

/// No order and no answer is longer.
const LONGEST: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "order", rename_all = "camelCase", deny_unknown_fields)]
pub enum Order {
    /// A run begins. Nothing starts outside of one.
    Begin,
    End,
    /// Removes the program behind this key of the uninstall list.
    Remove { id: String },
    /// The same with the window of its maker, after it did not go without one.
    Window { id: String },
    /// Updates a package of winget that is there for the whole PC. It never installs anything new.
    Update { id: String },
    /// Installs a package of winget for the whole PC, only from its own source.
    Install { id: String },
    /// Does one thing with a package of Chocolatey, only from its own source.
    Choco { what: Chore, name: String },
    /// Makes room for the installer of a program of the whole PC where others have its files loaded.
    Free { id: String },
    /// Something with the leftovers of the whole PC. They belong to one backup of the app.
    Keep { backup: i64, what: Keeping },
    /// A restore point of Windows.
    Point,
    /// The app does not wait any longer for what was started last, for example because it left a
    /// program running.
    LetGo,
    /// The rest is about what was started last.
    Look,
    Show,
    Stop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Chore {
    Install,
    Update,
    Remove,
}

impl Chore {
    pub fn kind(self) -> RunKind {
        match self {
            Self::Install => RunKind::Install,
            Self::Update => RunKind::Update,
            Self::Remove => RunKind::Uninstall,
        }
    }

    pub fn of(kind: RunKind) -> Option<Self> {
        [Self::Install, Self::Update, Self::Remove].into_iter().find(|c| c.kind() == kind)
    }
}

/// Never says where something lies. The helper knows that itself, or it does not do it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Keeping {
    /// Writes down what nobody can tell any more once the program is gone.
    Remember { id: String },
    /// Puts one of its own finds aside, named by its mark.
    PutAway { id: String, find: String },
    /// Takes an entry out of the uninstall list whose program is gone.
    ClearEntry { id: String },
    PutBack { number: u32 },
    /// The backup is gone, and with it all of this.
    Forget,
}

impl Keeping {
    fn is_valid(&self) -> bool {
        match self {
            Self::Remember { id } | Self::ClearEntry { id } => program_id(id).is_some(),
            Self::PutAway { id, find } => program_id(id).is_some() && is_mark(find),
            Self::PutBack { .. } | Self::Forget => true,
        }
    }
}

fn is_mark(text: &str) -> bool {
    text.len() == 16 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Whether both make sense at all.
pub fn is_keeping(backup: i64, what: &Keeping) -> bool {
    backup > 0 && what.is_valid()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "camelCase", deny_unknown_fields)]
pub enum Answer {
    Done,
    /// Whether a window came to the front.
    Shown { yes: bool },
    #[serde(rename_all = "camelCase")]
    Look { running: bool, idle_ms: u64, window: bool, code: Option<u32>, live: Option<Live>, said: Option<String> },
    /// Whether something was in the way and is not any more.
    Freed { yes: bool },
    /// Everything lies where it was, with a code that says why.
    Stays { why: String },
    Point { point: RestorePoint },
    Refused { why: Refusal },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
pub enum Refusal {
    /// Not an id at all, or not one of the whole PC.
    #[error("not a valid id")]
    Invalid,
    /// A normal account could swap what would run. The app starts it without these rights.
    #[error("the app has to do this itself")]
    NotMine(Because),
    #[error("not installed any more")]
    Gone,
    #[error("something else is still running")]
    Busy,
    /// Outside of a run, or the time is up.
    #[error("too late")]
    Late,
    #[error("Windows: {0:08X}")]
    Windows(i32),
    /// The helper is gone.
    #[error("the helper is gone")]
    Lost,
}

/// Why the helper leaves something to the app. Only for the log, so that nobody has to guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Because {
    /// It belongs to one account, or needs no such rights.
    NoNeed,
    /// Its entry cannot be read, or has no usable command.
    Entry,
    /// A normal account could change the file or its folder.
    File,
    /// Its command says something that could be swapped, or runs a tool of Windows.
    Command,
    /// The package of Windows Installer is not only there for the whole PC.
    Package,
    /// There is no winget, or it cannot be found.
    NoWinget,
    /// The settings of winget name a folder, or cannot be read.
    WingetSettings,
    /// There is no Chocolatey.
    NoChoco,
}

/// Only programs of the whole PC, and only by their key.
pub fn program_id(text: &str) -> Option<ProgramId> {
    let id: ProgramId = text.parse().ok()?;
    let whole_pc = matches!(id.root, Root::Hklm64 | Root::Hklm32);
    let plain = !id.name.is_empty() && !id.name.contains(|c: char| c == '\\' || c.is_control());
    (whole_pc && plain).then_some(id)
}

/// The length, then the text.
pub fn write(to: &mut impl Write, message: &impl Serialize) -> io::Result<()> {
    let text = serde_json::to_vec(message)?;
    if text.len() > LONGEST {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut all = (text.len() as u32).to_le_bytes().to_vec();
    all.extend(text);
    to.write_all(&all)
}

pub fn read<T: DeserializeOwned>(from: &mut impl Read) -> io::Result<T> {
    let mut length = [0; 4];
    from.read_exact(&mut length)?;
    let length = u32::from_le_bytes(length) as usize;
    if length > LONGEST {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut text = vec![0; length];
    from.read_exact(&mut text)?;
    Ok(serde_json::from_slice(&text)?)
}
