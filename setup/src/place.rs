//! Puts Janitor in its place and takes it away again. Runs with administrator rights, so nothing in
//! here listens to anybody: the files are in this program, and the places come from Windows.

use janitor_helper::{trust, APP, HELPER, KEPT};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};
use windows::core::{Interface, GUID, HSTRING, PCWSTR};
use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_DELAY_UNTIL_REBOOT};
use windows::Win32::System::Com::*;
use windows::Win32::System::SystemInformation::GetWindowsDirectoryW;
use windows::Win32::UI::Shell::*;
use windows_registry::{Key, LOCAL_MACHINE};

pub const REMOVER: &str = "uninstall.exe";
pub const WINGET_TYPES: &str = "Microsoft.Management.Deployment.winmd";
/// Everything that ever lies in the folder. Only this is removed, whatever else is there stays.
pub const FILES: [&str; 4] = [APP, HELPER, WINGET_TYPES, REMOVER];
const LINK: &str = "Janitor.lnk";
/// The temp folder of the helper.
const TEMP: &str = "Temp";
pub const ENTRY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Janitor";

/// One file that belongs to Janitor, as it will lie in the folder.
pub struct File {
    pub name: &'static str,
    pub content: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "why", content = "what", rename_all = "camelCase")]
pub enum Failure {
    /// Janitor or its helper still runs.
    #[error("Janitor is open")]
    Open,
    /// A normal account could change the folder, so nothing with administrator rights may start there.
    #[error("not a safe place: {0}")]
    Place(String),
    /// The other process ended in the middle of it, so nobody knows how far it came.
    #[error("{0}")]
    Lost(String),
    #[error("{0}")]
    Windows(String),
}

impl From<io::Error> for Failure {
    fn from(e: io::Error) -> Self {
        Failure::Windows(e.to_string())
    }
}

impl From<windows::core::Error> for Failure {
    fn from(e: windows::core::Error) -> Self {
        Failure::Windows(e.to_string())
    }
}

pub struct Place<'a> {
    pub folder: PathBuf,
    pub start_menu: PathBuf,
    pub desktop: PathBuf,
    pub hive: &'a Key,
    pub entry: String,
    /// Where a file that is still running waits for the next start of Windows.
    pub waiting: PathBuf,
    /// Whether only administrators can change this file or folder.
    pub safe: fn(&Path) -> Result<(), String>,
}

fn known(id: &GUID) -> io::Result<PathBuf> {
    // SAFETY: Windows allocates the text, we copy it and free it exactly once.
    unsafe {
        let raw = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None)?;
        let text = raw.to_string();
        CoTaskMemFree(Some(raw.0 as _));
        text.map(PathBuf::from).map_err(io::Error::other)
    }
}

fn windows_folder() -> PathBuf {
    let mut buffer = [0; 260];
    // SAFETY: Windows writes at most the length of the buffer.
    let length = unsafe { GetWindowsDirectoryW(Some(&mut buffer)) } as usize;
    String::from_utf16_lossy(&buffer[..length.min(buffer.len())]).into()
}

fn safe(path: &Path) -> Result<(), String> {
    let held = if path.is_dir() { trust::hold_folder(path) } else { trust::hold(path) };
    held.map(drop).map_err(|e| e.to_string())
}

/// `Program Files\Janitor`, for everybody who only wants to know.
pub fn folder() -> io::Result<PathBuf> {
    Ok(known(&FOLDERID_ProgramFiles)?.join("Janitor"))
}

impl Place<'static> {
    pub fn system() -> io::Result<Self> {
        Ok(Self {
            folder: folder()?,
            start_menu: known(&FOLDERID_CommonPrograms)?,
            desktop: known(&FOLDERID_PublicDesktop)?,
            hive: LOCAL_MACHINE,
            entry: ENTRY.into(),
            waiting: windows_folder().join("Temp"),
            safe,
        })
    }
}

/// How far it is, 0 to 1.
pub type Report<'a> = &'a mut dyn FnMut(f32);

impl Place<'_> {
    fn links(&self) -> [PathBuf; 2] {
        [self.start_menu.join(LINK), self.desktop.join(LINK)]
    }

    /// Everything or nothing: after a failure it is as it was before.
    pub fn install(&self, files: &[File], desktop: bool, version: &str, report: Report) -> Result<(), Failure> {
        let fresh = !self.folder.exists();
        if !fresh {
            (self.safe)(&self.folder).map_err(Failure::Place)?;
        }
        std::fs::create_dir_all(&self.folder)?;
        let mut swapped = Vec::new();
        let had = self.links().map(|link| link.exists());
        let result = self.copy(files, &mut swapped, report).and_then(|()| {
            let app = self.folder.join(APP);
            for file in [&app, &self.folder.join(HELPER)] {
                (self.safe)(file).map_err(Failure::Place)?;
            }
            link(&self.links()[0], &app)?;
            if desktop {
                link(&self.links()[1], &app)?;
            }
            self.write_entry(files, version)
        });
        if result.is_err() {
            for (file, old) in swapped.into_iter().rev() {
                let _ = std::fs::remove_file(&file);
                if let Some(old) = old {
                    let _ = std::fs::rename(old, file);
                }
            }
            for (link, had) in self.links().iter().zip(had) {
                if !had {
                    let _ = std::fs::remove_file(link);
                }
            }
            if fresh {
                let _ = std::fs::remove_dir(&self.folder);
                let _ = self.hive.remove_tree(&self.entry);
            }
        }
        for file in files {
            let _ = std::fs::remove_file(self.fresh(file.name));
            let _ = std::fs::remove_file(self.old(file.name));
        }
        report(1.0);
        result
    }

    fn fresh(&self, name: &str) -> PathBuf {
        self.folder.join(format!("{name}.new"))
    }

    fn old(&self, name: &str) -> PathBuf {
        self.folder.join(format!("{name}.old"))
    }

    /// First all of them next to the old ones, then the names change hands.
    fn copy(
        &self,
        files: &[File],
        swapped: &mut Vec<(PathBuf, Option<PathBuf>)>,
        report: Report,
    ) -> Result<(), Failure> {
        const PIECE: usize = 1 << 20;
        let total: usize = files.iter().map(|f| f.content.len()).sum();
        let mut done = 0;
        for file in files {
            let mut to = std::fs::File::create(self.fresh(file.name))?;
            for piece in file.content.chunks(PIECE) {
                io::Write::write_all(&mut to, piece)?;
                done += piece.len();
                report(0.9 * done as f32 / total.max(1) as f32);
            }
            to.sync_all()?;
        }
        for file in files {
            let (path, old) = (self.folder.join(file.name), self.old(file.name));
            let _ = std::fs::remove_file(&old);
            let before = if path.exists() {
                std::fs::rename(&path, &old).map_err(open)?;
                Some(old)
            } else {
                None
            };
            swapped.push((path.clone(), before));
            std::fs::rename(self.fresh(file.name), &path)?;
        }
        Ok(())
    }

    fn write_entry(&self, files: &[File], version: &str) -> Result<(), Failure> {
        let kb = files.iter().map(|f| f.content.len()).sum::<usize>() / 1024;
        let path = |name: &str| self.folder.join(name).to_string_lossy().into_owned();
        let key = self.hive.create(&self.entry)?;
        for (name, value) in [
            ("DisplayName", "Janitor".to_string()),
            ("DisplayVersion", version.to_string()),
            ("Publisher", "AbbadonTRD".to_string()),
            ("DisplayIcon", path(APP)),
            ("InstallLocation", self.folder.to_string_lossy().into_owned()),
            ("UninstallString", format!("\"{}\"", path(REMOVER))),
        ] {
            key.set_string(name, value)?;
        }
        for (name, value) in [("EstimatedSize", kb as u32), ("NoModify", 1), ("NoRepair", 1)] {
            key.set_u32(name, value)?;
        }
        Ok(())
    }

    /// The program itself goes first. If it does not, nothing has changed.
    /// What the helper cleared away of the whole PC belongs to the backups and only goes with `all` of them.
    pub fn remove(&self, all: bool, report: Report) -> Result<(), Failure> {
        if !self.folder.exists() {
            return Ok(self.forget()?);
        }
        (self.safe)(&self.folder).map_err(Failure::Place)?;
        for (i, name) in FILES.into_iter().filter(|n| *n != REMOVER).enumerate() {
            gone(std::fs::remove_file(self.folder.join(name))).map_err(open)?;
            report((i + 1) as f32 / FILES.len() as f32);
        }
        self.forget()?;
        let _ = std::fs::remove_dir_all(self.folder.join(TEMP));
        let kept = self.folder.join(KEPT);
        let _ = if all { std::fs::remove_dir_all(kept) } else { std::fs::remove_dir(kept) };
        // Everything else is gone by now, so this is no reason to call it a failure.
        let _ = self.remove_running(&self.folder.join(REMOVER));
        // Stays if somebody put something else into it.
        let _ = std::fs::remove_dir(&self.folder);
        report(1.0);
        Ok(())
    }

    fn forget(&self) -> io::Result<()> {
        for link in self.links() {
            gone(std::fs::remove_file(link))?;
        }
        if self.hive.open(&self.entry).is_ok() {
            self.hive.remove_tree(&self.entry)?;
        }
        Ok(())
    }

    /// This program runs from here, and Windows deletes no running program. It may be moved, though.
    fn remove_running(&self, file: &Path) -> io::Result<()> {
        if gone(std::fs::remove_file(file)).is_ok() {
            return Ok(());
        }
        let away = self.waiting.join(format!("janitor-{:032x}.exe", GUID::new()?.to_u128()));
        let moved = std::fs::rename(file, &away).is_ok();
        let rest: &Path = if moved { &away } else { file };
        // SAFETY: plain call. Without it the file only stays longer.
        unsafe { MoveFileExW(&HSTRING::from(rest), PCWSTR::null(), MOVEFILE_DELAY_UNTIL_REBOOT) }?;
        Ok(())
    }
}

fn gone(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

/// A program that runs cannot be touched, Windows then says «access denied» or «in use».
fn open(e: io::Error) -> Failure {
    if matches!(e.raw_os_error(), Some(5 | 32)) { Failure::Open } else { e.into() }
}

fn link(at: &Path, to: &Path) -> Result<(), Failure> {
    // SAFETY: COM is started for this thread and stays, the program ends soon after.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(to))?;
        if let Some(folder) = to.parent() {
            link.SetWorkingDirectory(&HSTRING::from(folder))?;
        }
        link.cast::<IPersistFile>()?.Save(&HSTRING::from(at), true)?;
    }
    Ok(())
}
