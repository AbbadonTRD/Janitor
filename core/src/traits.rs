//! What the quick filters need to know: who starts with Windows and who is a browser.

use crate::command::split;
use crate::environment::known_folder;
use crate::location::{clean, is_inside};
use crate::model::{Program, ProgramId};
use serde::Serialize;
use windows::core::{Interface, HSTRING};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, STGM_READ,
};
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::UI::Shell::{
    FOLDERID_CommonStartup, FOLDERID_Startup, IShellLinkW, ShellLink, SLGP_RAWPATH,
};
use windows_registry::{Key, CURRENT_USER, LOCAL_MACHINE};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Traits {
    pub autostart: Vec<ProgramId>,
    pub browsers: Vec<ProgramId>,
}

pub fn read(programs: &[Program]) -> Traits {
    let mut started = Vec::new();
    for (hive, software, approved) in [
        (CURRENT_USER, "Software", "Run"),
        (LOCAL_MACHINE, "Software", "Run"),
        (LOCAL_MACHINE, r"Software\WOW6432Node", "Run32"),
    ] {
        let run = format!(r"{software}\Microsoft\Windows\CurrentVersion\Run");
        started.extend(run_commands(hive, &run, &format!(r"{APPROVED}\{approved}")));
    }
    for (hive, folder) in [(CURRENT_USER, &FOLDERID_Startup), (LOCAL_MACHINE, &FOLDERID_CommonStartup)] {
        started.extend(known_folder(folder).map(|f| shortcuts(hive, &f)).unwrap_or_default());
    }
    let mut browsers = Vec::new();
    for (hive, software) in [(CURRENT_USER, "Software"), (LOCAL_MACHINE, "Software")] {
        browsers.extend(browser_commands(hive, &format!(r"{software}\Clients\StartMenuInternet")));
    }
    Traits { autostart: owners(&started, programs), browsers: owners(&browsers, programs) }
}

const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

/// Commands that Windows runs after signing in, without those the person has switched off.
pub fn run_commands(hive: &Key, run: &str, approved: &str) -> Vec<String> {
    let Ok(values) = hive.open(run).and_then(|k| Ok(k.values()?.collect::<Vec<_>>())) else { return vec![] };
    let commands = values.into_iter().filter(|(name, _)| is_on(hive, approved, name));
    commands.filter_map(|(_, value)| String::try_from(value).ok()).collect()
}

/// Windows writes an odd first byte for what is switched off, and nothing at all at the beginning.
fn is_on(hive: &Key, approved: &str, name: &str) -> bool {
    let value = hive.open(approved).and_then(|k| k.get_value(name));
    value.map_or(true, |v| v.first().is_none_or(|b| b % 2 == 0))
}

fn shortcuts(hive: &Key, folder: &str) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(folder) else { return vec![] };
    let files = entries.filter_map(|e| e.ok()?.file_name().into_string().ok());
    let on = files.filter(|name| is_on(hive, &format!(r"{APPROVED}\StartupFolder"), name));
    on.filter_map(|name| {
        let path = format!(r"{folder}\{name}");
        if name.to_lowercase().ends_with(".lnk") { shortcut_target(&path) } else { Some(format!("\"{path}\"")) }
    })
    .map(|file| if file.starts_with('"') { file } else { format!("\"{file}\"") })
    .collect()
}

/// Where a shortcut leads, as it says itself.
pub fn shortcut_target(shortcut: &str) -> Option<String> {
    let mut buffer = [0u16; 1024];
    // SAFETY: COM is ready on this thread, all objects are used only here. The link is only read, never searched for.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        link.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(shortcut), STGM_READ).ok()?;
        link.GetPath(&mut buffer, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32).ok()?;
    }
    let end = buffer.iter().position(|&c| c == 0)?;
    Some(String::from_utf16_lossy(&buffer[..end])).filter(|p| !p.is_empty())
}

pub fn browser_commands(hive: &Key, clients: &str) -> Vec<String> {
    let Ok(names) = hive.open(clients).and_then(|k| Ok(k.keys()?.collect::<Vec<_>>())) else { return vec![] };
    let command = |name| hive.open(format!(r"{clients}\{name}\shell\open\command")).ok()?.get_string("").ok();
    names.into_iter().filter_map(command).collect()
}

/// The programs these commands belong to, in the order of the list.
pub fn owners(commands: &[String], programs: &[Program]) -> Vec<ProgramId> {
    let files: Vec<String> = commands.iter().filter_map(|c| command_file(c)).collect();
    let owned: Vec<&ProgramId> = files.iter().filter_map(|f| owner(f, programs)).map(|p| &p.id).collect();
    programs.iter().filter(|p| owned.contains(&&p.id)).map(|p| p.id.clone()).collect()
}

/// The full path of what a command starts.
pub fn command_file(command: &str) -> Option<String> {
    clean(&split(&expand(command))?.file)
}

/// The program with the closest folder: a game lies in the folder of its launcher too.
pub fn owner<'a>(file: &str, programs: &'a [Program]) -> Option<&'a Program> {
    let length = |p: &Program| p.location.as_ref().map_or(0, String::len);
    programs.iter().filter(|p| p.location.as_ref().is_some_and(|l| is_inside(file, l))).max_by_key(|p| length(p))
}

fn expand(text: &str) -> String {
    if !text.contains('%') {
        return text.into();
    }
    let mut buffer = vec![0u16; 4096];
    // SAFETY: Windows writes at most as much as fits and returns the length with the final zero.
    let length = unsafe { ExpandEnvironmentStringsW(&HSTRING::from(text), Some(&mut buffer)) } as usize;
    if length == 0 || length > buffer.len() {
        return text.into();
    }
    String::from_utf16_lossy(&buffer[..length - 1])
}
