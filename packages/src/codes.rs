// The meaning of the codes follows UniGetUI (MIT License, Copyright Martí Climent) and the winget documentation.
//! What a code of `winget.exe` means and what to do next.

use janitor_removal::process::LOST;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Reported as done. Looking still decides.
    Done,
    Restart,
    RestartFirst,
    /// The program or its files are in use.
    InUse,
    Busy,
    Space,
    /// No installer fits scope and architecture.
    DoesNotFit,
    /// Another program it needs could not be installed.
    NeedsOther,
    /// The installer itself failed and does not say why.
    Installer,
    Memory,
    /// A rule of this PC does not allow it.
    Forbidden,
    NotForThisPc,
    /// Works only without the old version.
    Replace,
    NeedsAdministrator,
    /// Somebody said no when Windows asked.
    Denied,
    RefusesAdministrator,
    /// The helper that ran winget is gone.
    Lost,
    /// The file is not what the source promised. It is never installed.
    WrongHash,
    Cancelled,
    /// The download did not get through, whoever of the two was away.
    Offline,
    /// The server is there, but it does not give out the file (any more).
    FileGone,
    /// The installer has to be told where to put the app.
    NeedsFolder,
    /// The list of winget cannot be read.
    Source,
    Other,
}

pub fn outcome(code: u32) -> Outcome {
    match code {
        0 | 0x8A15_010D | 0x8A15_010E | 0x8A15_004F | 0x8A15_0061 => Outcome::Done,
        0x8A15_0109 | 0x8A15_010B | 3010 | 1641 => Outcome::Restart,
        0x8A15_010A => Outcome::RestartFirst,
        0x8A15_0101 | 0x8A15_0103 | 0x8A15_0111 => Outcome::InUse,
        0x8A15_0102 | 1618 => Outcome::Busy,
        0x8A15_0105 => Outcome::Space,
        0x8A15_002B | 0x8A15_0010 => Outcome::DoesNotFit,
        0x8A15_0104 | 0x8A15_0110 | 0x8A15_006B => Outcome::NeedsOther,
        0x8A15_0006 | 0x8A15_0049 | 0x8A15_0108 | 0x8A15_0112 | 0x8A15_0115 | 1603 => Outcome::Installer,
        0x8A15_0106 => Outcome::Memory,
        0x8A15_010F | 0x8A15_003A => Outcome::Forbidden,
        0x8A15_005F => Outcome::NeedsFolder,
        0x8A15_0113 => Outcome::NotForThisPc,
        0x8A15_0114 | 0x8A15_008E => Outcome::Replace,
        0x8A15_0019 => Outcome::NeedsAdministrator,
        1223 | 0x8007_04C7 => Outcome::Denied,
        LOST => Outcome::Lost,
        0x8A15_0056 => Outcome::RefusesAdministrator,
        0x8A15_0011 => Outcome::WrongHash,
        0x8A15_010C | 1602 | 0xC000_013A => Outcome::Cancelled,
        0x8A15_0107 | 0x8A15_0008 | 0x8A15_002E | 0x8A15_006D | 0x8A15_0086 => Outcome::Offline,
        // The server took too long or has too much to do. Everything else from 400 to 499 stays that way.
        0x8019_0198 | 0x8019_01AD => Outcome::Offline,
        0x8019_0190..=0x8019_01F3 => Outcome::FileGone,
        // What Windows itself says about a connection, and what a server answers instead of the file.
        0x8007_2EE0..=0x8007_2F9F | 0x8019_0190..=0x8019_0257 => Outcome::Offline,
        0x8A15_000B | 0x8A15_000F | 0x8A15_003B | 0x8A15_003F | 0x8A15_0044 | 0x8A15_0045 | 0x8A15_004B => Outcome::Source,
        _ => Outcome::Other,
    }
}

/// Programs that have its files open may well be the reason. 0006 only says that the installer returned something.
pub fn may_be_held(code: u32) -> bool {
    outcome(code) == Outcome::InUse || matches!(code, 0x8A15_0006 | 0x8A15_0049 | 1603)
}

/// The code the interface has a sentence for.
pub fn note(code: u32) -> String {
    match outcome(code) {
        Outcome::RestartFirst => "restartFirst".into(),
        Outcome::InUse => "inUse".into(),
        Outcome::Busy => "installerBusy".into(),
        Outcome::Space => "space".into(),
        Outcome::DoesNotFit | Outcome::Replace => "reinstall".into(),
        Outcome::NeedsOther => "needsOther".into(),
        Outcome::Installer => "installer".into(),
        Outcome::Memory => "memory".into(),
        Outcome::Forbidden => "forbidden".into(),
        Outcome::NotForThisPc => "notForThisPc".into(),
        Outcome::NeedsAdministrator | Outcome::Denied => "denied".into(),
        Outcome::Lost => "helperLost".into(),
        Outcome::RefusesAdministrator => "refusesAdministrator".into(),
        Outcome::WrongHash => "hash".into(),
        Outcome::Cancelled => "cancelled".into(),
        Outcome::Offline => "offline".into(),
        Outcome::FileGone => "fileGone".into(),
        Outcome::Source => "source".into(),
        Outcome::Done | Outcome::Restart => "noEffect".into(),
        Outcome::Other | Outcome::NeedsFolder => format!("winget:{code:08X}"),
    }
}
