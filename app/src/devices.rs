//! The page with the drivers. Asks the vendors at most once a day, unless the person wants it now.

use crate::removal::now;
use janitor_core::environment::data_dir;
use janitor_core::registry::{read, Roots};
use janitor_devices::check::{self, Checked, Device, Local, Opens};
use janitor_devices::{installed, vendor, windows_update};
use std::path::{Path, PathBuf};
use windows_registry::LOCAL_MACHINE;

fn file() -> PathBuf {
    data_dir().join("drivers.json")
}

fn saved() -> Option<Checked> {
    serde_json::from_slice(&std::fs::read(file()).ok()?).ok()
}

fn local() -> Local {
    let entries = read(&Roots::system()).entries;
    let version = |name: &str| entries.iter().find(|e| e.name == name).and_then(|e| e.version.clone());
    let board = LOCAL_MACHINE.open(r"HARDWARE\DESCRIPTION\System\BIOS").and_then(|k| k.get_string("BaseBoardProduct"));
    Local { adrenalin: version("AMD Software"), chipset: version("AMD Chipset Software"), board: board.ok() }
}

/// What was found out last. Quick, asks nobody.
#[tauri::command(async)]
pub fn devices() -> Vec<Device> {
    check::devices(&installed::read(), &local(), saved().as_ref())
}

/// Asks AMD and Windows Update, takes about half a minute. Without `again` an answer of today is enough.
#[tauri::command(async)]
pub fn check_devices(again: bool) -> Vec<Device> {
    let (drivers, local, at) = (installed::read(), local(), now().1);
    let checked = match saved().filter(|c| !again && c.offers.is_some() && c.at.get(..10) == at.get(..10)) {
        Some(checked) => checked,
        None => {
            let offers = std::thread::spawn(|| windows_update::offers().ok());
            let ask = |page: String| (page.clone(), vendor::ask_amd(&page));
            let pages = check::pages(&drivers, &local).into_iter().map(ask).collect();
            let checked = Checked::new(&at, pages, offers.join().ok().flatten());
            // Without it the next look simply asks again.
            let _ = serde_json::to_vec(&checked).map(|bytes| std::fs::write(file(), bytes));
            checked
        }
    };
    check::devices(&drivers, &local, Some(&checked))
}

/// Opens the program of the vendor, or its page if it is not there.
#[tauri::command(async)]
pub fn open_device(opens: Opens) -> Result<(), String> {
    let amd = || LOCAL_MACHINE.open(r"SOFTWARE\AMD\CN").and_then(|k| k.get_string("InstallDir")).ok();
    let (program, page) = match opens {
        Opens::Adrenalin => {
            (amd().map(|f| format!(r"{}\RadeonSoftware.exe", f.trim_end_matches('\\'))), "https://www.amd.com/en/support")
        }
        Opens::AmdInstallManager => (
            Some(r"C:\Program Files\AMD\AMDInstallManager\AMDInstallManager.exe".into()),
            "https://www.amd.com/en/support",
        ),
        Opens::Intel => (None, "https://www.intel.com/content/www/us/en/support/detect.html"),
        Opens::Nvidia => (
            Some(r"C:\Program Files\NVIDIA Corporation\NVIDIA App\CEF\NVIDIA App.exe".into()),
            "https://www.nvidia.com/en-us/drivers/",
        ),
        Opens::WindowsUpdate => (None, "ms-settings:windowsupdate-optionalupdates"),
    };
    let target = program.filter(|p| Path::new(p).is_file()).unwrap_or_else(|| page.into());
    std::process::Command::new("explorer.exe").arg(target).spawn().map(drop).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `cargo test -p janitor-app this_pc -- --ignored --nocapture` prints what the page would show here.
    #[test]
    #[ignore = "reads the devices of this PC, asks AMD and Windows Update"]
    fn this_pc() {
        let (drivers, local) = (installed::read(), local());
        let pages = check::pages(&drivers, &local).into_iter().map(|p| (p.clone(), janitor_devices::vendor::ask_amd(&p))).collect();
        let checked = Checked::new("2026-01-01T00:00:00", pages, janitor_devices::windows_update::offers().ok());
        println!("{local:?}\n{:?}", checked.pages);
        for d in check::devices(&drivers, &local, Some(&checked)) {
            println!("{:?} {} {} {:?}: {:?} {:?}, opens {:?}", d.kind, d.name, d.version, d.date, d.state, d.latest, d.opens);
        }
    }
}
