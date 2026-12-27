//! One run removes, updates, installs or restores several programs. The interface always gets the
//! whole state, texts come from there. Notes are codes such as `running:Discord` or `exit:1603`.

use crate::model::Removal;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RunKind {
    Remove,
    Update,
    Install,
    Restore,
    /// Takes away packages of other package managers. They belong to nobody else, so there is no backup.
    Uninstall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RunPhase {
    /// Windows asks for permission.
    Consent,
    Backup,
    /// The restore point failed. Go on without it?
    AskNoPoint,
    Working,
    Done,
    /// The person said no to Windows. Nothing happened.
    Denied,
    /// No backup worked, so nothing was removed.
    NothingSaved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ItemState {
    Waiting,
    Running,
    Done,
    StillThere,
    Skipped,
    Failed,
    NotSaved,
    /// Done after the next restart of Windows.
    Restart,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunItem {
    pub id: String,
    pub name: String,
    pub removal: Option<Removal>,
    pub state: ItemState,
    pub from: Option<String>,
    pub to: Option<String>,
    pub note: Option<String>,
}

/// What the person has to do in the window of someone else.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Guide {
    pub vendor: String,
    /// Exact label, only if a rule knows the window.
    pub button: Option<String>,
    /// Nothing has happened for a while.
    pub quiet: bool,
    /// There is a window that can be brought to the front.
    #[serde(default)]
    pub window: bool,
    /// Names of all programs this one window removes.
    pub covers: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Step {
    /// winget looks for the app and its installer.
    Preparing,
    Downloading,
    Installing,
    /// Janitor looks whether it really is there.
    Checking,
    /// The settings are copied into the backup.
    Saving,
    /// Windows makes a restore point.
    Point,
    /// The folder of the program gets smaller.
    Removing,
}

/// What happens to the current item right now. Only what was really seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Live {
    pub step: Step,
    pub done_kb: u64,
    /// 0: unknown.
    pub total_kb: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RestorePoint {
    Made,
    /// Windows made one in the last 24 hours and skips this one.
    Exists,
    Off,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub id: i64,
    pub kind: RunKind,
    /// Local time, `YYYY-MM-DDTHH:MM:SS`.
    pub at: String,
    pub phase: RunPhase,
    pub items: Vec<RunItem>,
    pub current: Option<usize>,
    pub guide: Option<Guide>,
    #[serde(default)]
    pub live: Option<Live>,
    /// Stops after the program that is running now.
    pub pausing: bool,
    pub restore_point: Option<RestorePoint>,
    pub backup: Option<i64>,
    /// Programs that disappeared without being asked for.
    pub also_gone: Vec<String>,
}

impl Run {
    pub fn new(id: i64, kind: RunKind, items: Vec<RunItem>) -> Self {
        Self {
            id,
            kind,
            at: String::new(),
            phase: RunPhase::Consent,
            items,
            current: None,
            guide: None,
            live: None,
            pausing: false,
            restore_point: None,
            backup: None,
            also_gone: Vec::new(),
        }
    }

    pub fn finished(&self) -> bool {
        matches!(self.phase, RunPhase::Done | RunPhase::Denied | RunPhase::NothingSaved)
    }
}

/// What the person clicked while a run was waiting or working.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Answer {
    GoOn,
    Cancel,
    Again,
    Skip,
    StopAll,
    Pause,
    ShowWindow,
    Wait,
    EndAndGoOn,
}
