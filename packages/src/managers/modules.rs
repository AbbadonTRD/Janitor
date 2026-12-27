//! Modules of PowerShell. They are read from their folders, because asking PowerShell takes up to half a minute.

use super::read::Installed;
use super::Manager;
use crate::version;
use janitor_core::environment::documents;
use std::cmp::Ordering;
use std::path::{Path, PathBuf};

/// Where the modules of this account lie. Those for all accounts need administrator rights, and Windows has its own there.
pub fn folders(manager: Manager) -> Vec<PathBuf> {
    let name = match manager {
        Manager::Ps5 => "WindowsPowerShell",
        Manager::Ps7 => "PowerShell",
        _ => return vec![],
    };
    documents().map(|d| d.join(name).join("Modules")).into_iter().collect()
}

/// Each module has a folder, with one folder for each version. Only those that came from a gallery have this file.
pub fn installed(folders: &[PathBuf]) -> Vec<Installed> {
    let inside = |folder: &Path| folder.read_dir().into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect::<Vec<_>>();
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut all = Vec::new();
    for module in folders.iter().flat_map(|f| inside(f)).filter(|m| Manager::Ps5.allows(&name(m))) {
        let versions = inside(&module).into_iter().filter_map(|v| Some((from_gallery(&v)?, name(&v))));
        let highest = versions.filter(|(_, v)| version::order(v, v).is_some()).max_by(|(_, a), (_, b)| version::order(a, b).unwrap_or(Ordering::Equal));
        if let Some((gallery, version)) = highest {
            all.push(Installed { name: name(&module), version, foreign: !gallery });
        }
    }
    all.sort_by_key(|p| p.name.to_lowercase());
    all.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
    all
}

/// Nothing for a module that somebody only copied there. Companies have galleries of their own.
fn from_gallery(version: &Path) -> Option<bool> {
    let bytes = std::fs::read(version.join("PSGetModuleInfo.xml")).ok()?;
    Some(super::ask::text(&bytes).contains(">PSGallery<"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_modules_from_a_gallery_and_the_highest_version() {
        let folder = tempfile::tempdir().unwrap();
        let info = |from: &str| format!("<Objs><S N=\"Repository\">{from}</S></Objs>");
        for (at, text) in [
            (r"PSWriteColor\1.0.7\PSGetModuleInfo.xml", info("PSGallery")),
            (r"PSWriteColor\1.0.10\PSGetModuleInfo.xml", info("PSGallery")),
            (r"PSWriteColor\1.0.9\PSGetModuleInfo.xml", info("PSGallery")),
            (r"Own\Own.psm1", String::new()),
            (r"Copied\1.0\Copied.psd1", String::new()),
            (r"Company\2.0\PSGetModuleInfo.xml", info("Intern")),
            (r"a & b\2.0\PSGetModuleInfo.xml", info("PSGallery")),
            (r"Odd\en-US\PSGetModuleInfo.xml", info("PSGallery")),
        ] {
            let at = folder.path().join(at);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, text).unwrap();
        }
        let all = installed(&[folder.path().to_path_buf(), folder.path().join("gone")]);
        let shown: Vec<_> = all.iter().map(|p| (p.name.as_str(), p.version.as_str(), p.foreign)).collect();
        assert_eq!(shown, [("Company", "2.0", true), ("PSWriteColor", "1.0.10", false)]);
        assert!(folders(Manager::Npm).is_empty() && folders(Manager::Ps5) != folders(Manager::Ps7));
    }
}
