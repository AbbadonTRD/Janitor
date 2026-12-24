//! The connection between the app and its helper. The app waits, the helper comes.

use janitor_removal::process::{image, session};
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::path::Path;
use std::time::{Duration, Instant};
use windows::core::{Owned, GUID, HSTRING};
use windows::Win32::Foundation::{ERROR_NO_DATA, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL};
use windows::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION};
use windows::Win32::System::Pipes::*;
use windows::Win32::System::Threading::{
    OpenProcess, WaitForSingleObject, INFINITE, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
};

const START: &str = "janitor-";
/// Only who created it, and administrators, because the helper may run as another account.
const WHO: &str = "D:P(A;;GRGW;;;OW)(A;;GRGW;;;BA)";

/// Only our own pattern, so the name cannot lead to another pipe or another PC.
pub fn is_name(text: &str) -> bool {
    text.strip_prefix(START).is_some_and(|id| {
        id.len() == 32 && id.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
    })
}

fn path(name: &str) -> String {
    format!(r"\\.\pipe\{name}")
}

/// Waits for exactly one connection.
pub struct Listener {
    pipe: File,
    name: String,
}

impl Listener {
    pub fn new() -> io::Result<Self> {
        let name = format!("{START}{:032x}", GUID::new()?.to_u128());
        let mut raw = PSECURITY_DESCRIPTOR::default();
        // SAFETY: the description lives until the pipe exists and is freed once, the handle is closed by `File`.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(WHO), SDDL_REVISION_1, &mut raw, None)?;
            let _free = Owned::new(HLOCAL(raw.0));
            let who = SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: raw.0,
                bInheritHandle: false.into(),
            };
            let pipe = CreateNamedPipeW(
                &HSTRING::from(path(&name)),
                PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
                // Waiting without an end would leave the app hanging if the helper never comes.
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_NOWAIT | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                8192,
                8192,
                0,
                Some(&who),
            );
            if pipe.is_invalid() {
                return Err(io::Error::last_os_error());
            }
            Ok(Self { pipe: File::from_raw_handle(pipe.0), name })
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Only the process that was started for it. `alive` tells whether it still runs.
    pub fn accept(self, expected: u32, alive: &dyn Fn() -> bool, wait: Duration) -> io::Result<File> {
        let pipe = HANDLE(self.pipe.as_raw_handle());
        let start = Instant::now();
        loop {
            // SAFETY: the pipe is open.
            let code = unsafe { ConnectNamedPipe(pipe, None) }.err().map(|e| e.code());
            if code == Some(ERROR_PIPE_CONNECTED.to_hresult()) {
                let mut other = 0;
                // SAFETY: the pipe is open, Windows fills the number.
                if unsafe { GetNamedPipeClientProcessId(pipe, &mut other) }.is_ok() && other == expected {
                    break;
                }
            }
            // A stranger was faster, or was here and has left. The right one may still come.
            if matches!(code, Some(c) if c == ERROR_PIPE_CONNECTED.to_hresult() || c == ERROR_NO_DATA.to_hresult()) {
                // SAFETY: the pipe is open.
                let _ = unsafe { DisconnectNamedPipe(pipe) };
            }
            if !alive() || start.elapsed() >= wait {
                return Err(io::ErrorKind::TimedOut.into());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let mode = PIPE_READMODE_BYTE | PIPE_WAIT;
        // SAFETY: the pipe is open.
        unsafe { SetNamedPipeHandleState(pipe, Some(&mode), None, None) }?;
        Ok(self.pipe)
    }
}

/// From the side of the helper. `trusts` gets the number of the process that made the pipe.
pub fn connect(name: &str, trusts: &dyn Fn(u32) -> bool) -> io::Result<File> {
    if !is_name(name) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    // The other side may learn who we are, but not act in our name.
    let pipe =
        OpenOptions::new().read(true).write(true).security_qos_flags(SECURITY_IDENTIFICATION.0).open(path(name))?;
    let mut other = 0;
    // SAFETY: the pipe is open, Windows fills the number.
    unsafe { GetNamedPipeServerProcessId(HANDLE(pipe.as_raw_handle()), &mut other) }?;
    if !trusts(other) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(pipe)
}

/// Someone else's process. As long as this lives, its number goes to nobody else.
pub struct Process(Owned<HANDLE>);

// SAFETY: a process handle belongs to the whole process, any thread may use it.
unsafe impl Send for Process {}

impl Process {
    /// Only if it runs exactly this file.
    pub fn of(id: u32, file: &Path) -> Option<Self> {
        let access = PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION;
        // SAFETY: the handle is ours and closed once.
        let held = Self(unsafe { Owned::new(OpenProcess(access, false, id).ok()?) });
        is_program(id, file).then_some(held)
    }

    pub fn wait(&self) {
        // SAFETY: the handle is open.
        unsafe { WaitForSingleObject(*self.0, INFINITE) };
    }
}

/// Whether this process runs exactly this file, for the same person at the screen.
pub fn is_program(id: u32, file: &Path) -> bool {
    let same = session(id).is_some_and(|s| Some(s) == session(std::process::id()));
    same && image(id).is_some_and(|path| path.eq_ignore_ascii_case(&file.to_string_lossy()))
}
