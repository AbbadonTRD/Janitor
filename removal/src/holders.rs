//! Which programs have files of another one open. Its installer cannot replace those and gives up.

use crate::preview::file_name;
use crate::process::{image, modules, processes};
use janitor_core::command::split;
use janitor_core::location::{clean, is_inside, is_program_folder, Protected};

/// Where a program keeps what others load: its own folder, and folders with its name in `shared`, the one for
/// all accounts. OBS for example puts its hook for games into `obs-studio-hook` there.
pub fn folders(location: Option<&str>, command: Option<&str>, shared: &str) -> Vec<String> {
    // Not every program says where it is, but its uninstaller mostly lies there.
    let beside = || split(command?).and_then(|c| Some(c.file.rsplit_once('\\')?.0.to_string()));
    let Some(own) = location.and_then(clean).or_else(beside).filter(|f| is_program_folder(f, &Protected::system())) else {
        return Vec::new();
    };
    let name = own.trim_end_matches('\\').rsplit('\\').next().unwrap_or_default().to_lowercase();
    let mut list = vec![own];
    for entry in std::fs::read_dir(shared).into_iter().flatten().flatten() {
        let found = entry.file_name().to_string_lossy().into_owned();
        let same = found.to_lowercase().strip_prefix(&name).is_some_and(|rest| !rest.starts_with(char::is_alphanumeric));
        if same && entry.path().is_dir() {
            list.push(format!(r"{}\{found}", shared.trim_end_matches('\\')));
        }
    }
    list
}

/// Names of everything that runs out of these folders or has loaded something from there, as far as this
/// account may look. What lies in the folder of `others` is theirs, like a game in the folder of its launcher.
/// Janitor and the parts of Windows are left out, nobody can close those.
pub fn holders(folders: &[String], others: &[String]) -> Vec<String> {
    let inside = belongs(folders, others);
    let windows = Protected::system().trees;
    let mut names = Vec::new();
    if folders.is_empty() {
        return names;
    }
    for process in processes().iter().filter(|p| p.id != std::process::id()) {
        let Some(own) = image(process.id).filter(|i| !windows.iter().any(|w| is_inside(i, w))) else { continue };
        let name = file_name(&own);
        if !names.contains(&name) && (inside(&own) || modules(process.id).iter().any(&inside)) {
            names.push(name);
        }
    }
    names.sort_by_key(|n| n.to_lowercase());
    names
}

/// Whether something runs out of these folders right now.
pub fn runs(folders: &[String], others: &[String]) -> bool {
    let inside = belongs(folders, others);
    processes().iter().filter_map(|p| image(p.id)).any(|own| inside(&own))
}

/// Whether a path lies in one of the folders and not in the one of another program further inside.
fn belongs<'a>(folders: &'a [String], others: &'a [String]) -> impl Fn(&String) -> bool + 'a {
    let deeper: Vec<&String> = others.iter().filter(|o| folders.iter().any(|f| is_inside(o, f) && !is_inside(f, o))).collect();
    move |path| folders.iter().any(|f| is_inside(path, f)) && !deeper.iter().any(|o| is_inside(path, o))
}
