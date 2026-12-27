//! What a person sees as one thing with one switch. The two PowerShells are one of them.

use super::find::{find, Spots};
use super::Manager;

pub struct Row {
    pub key: &'static str,
    pub managers: &'static [Manager],
    /// Of its makers.
    pub page: &'static str,
}

const fn row(key: &'static str, managers: &'static [Manager], page: &'static str) -> Row {
    Row { key, managers, page }
}

pub const ROWS: [Row; 15] = [
    row("store", &[Manager::Store], "https://apps.microsoft.com"),
    row("scoop", &[Manager::Scoop], "https://scoop.sh"),
    row("choco", &[Manager::Choco], "https://chocolatey.org"),
    row("npm", &[Manager::Npm], "https://www.npmjs.com"),
    row("pnpm", &[Manager::Pnpm], "https://pnpm.io"),
    row("bun", &[Manager::Bun], "https://bun.sh"),
    row("pip", &[Manager::Pip], "https://pypi.org"),
    row("uv", &[Manager::Uv], "https://docs.astral.sh/uv/"),
    row("dotnet", &[Manager::Dotnet], "https://dotnet.microsoft.com"),
    row("cargo", &[Manager::Cargo], "https://crates.io"),
    row("powershell", &[Manager::Ps5, Manager::Ps7], "https://www.powershellgallery.com"),
    row("vcpkg", &[Manager::Vcpkg], "https://vcpkg.io"),
    row("brew", &[Manager::Brew], "https://brew.sh"),
    row("snap", &[Manager::Snap], "https://snapcraft.io"),
    row("apt", &[Manager::Apt], "https://wiki.debian.org/Apt"),
];

impl Row {
    pub fn by_key(key: &str) -> Option<&'static Self> {
        ROWS.iter().find(|r| r.key == key)
    }

    /// Those of its managers that are on this PC.
    pub fn there(&self, spots: &Spots) -> Vec<Manager> {
        self.managers.iter().copied().filter(|m| find(*m, spots).is_some()).collect()
    }

    pub fn in_linux(&self) -> bool {
        matches!(self.managers[0], Manager::Brew | Manager::Snap | Manager::Apt)
    }

    /// On as soon as it is there. Packages of Chocolatey may change everything on the PC, and asking Linux starts it,
    /// so somebody has to want that.
    pub fn by_itself(&self) -> bool {
        self.managers[0] != Manager::Choco && !self.in_linux()
    }

    /// What Janitor installs to have it, in this order. Nothing if it is there, or if only its makers can bring it.
    pub fn gets(&self, spots: &Spots) -> Vec<&'static str> {
        const NODE: &str = "OpenJS.NodeJS.LTS";
        if !self.there(spots).is_empty() {
            return vec![];
        }
        match self.managers[0] {
            Manager::Scoop => vec!["scoop:scoop"],
            Manager::Choco => vec!["Chocolatey.Chocolatey"],
            Manager::Npm => vec![NODE],
            // Its tools run with Node.js.
            Manager::Pnpm if find(Manager::Npm, spots).is_none() => vec![NODE, "pnpm.pnpm"],
            Manager::Pnpm => vec!["pnpm.pnpm"],
            Manager::Bun => vec!["Oven-sh.Bun"],
            Manager::Pip => vec!["Python.Python.3.14"],
            Manager::Uv => vec!["astral-sh.uv"],
            Manager::Dotnet => vec!["Microsoft.DotNet.SDK.10"],
            Manager::Cargo => vec!["Rustlang.Rustup"],
            Manager::Brew | Manager::Snap | Manager::Apt => vec!["wsl:Ubuntu"],
            Manager::Store | Manager::Ps5 | Manager::Ps7 | Manager::Vcpkg | Manager::Wsl => vec![],
        }
    }

    /// How the ids in the list of winget begin that bring it, in small letters. With them Janitor finds the program
    /// that has to go if somebody wants to be rid of it. Without Scoop, which takes all of its apps along.
    pub fn comes_with(&self) -> Option<&'static str> {
        Some(match self.managers[0] {
            Manager::Choco => "chocolatey.chocolatey",
            Manager::Npm => "openjs.nodejs",
            Manager::Pnpm => "pnpm.pnpm",
            Manager::Bun => "oven-sh.bun",
            Manager::Pip => "python.python.3",
            Manager::Uv => "astral-sh.uv",
            Manager::Dotnet => "microsoft.dotnet.sdk",
            Manager::Cargo => "rustlang.rustup",
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::is_id;
    use janitor_core::storage::MANAGERS;

    #[test]
    fn every_manager_has_one_row_and_every_row_a_switch() {
        assert_eq!(ROWS.iter().map(|r| r.key).collect::<Vec<_>>(), MANAGERS);
        for m in Manager::ALL.into_iter().filter(|m| *m != Manager::Wsl) {
            assert_eq!(ROWS.iter().filter(|r| r.managers.contains(&m)).count(), 1, "{m:?}");
        }
        assert!(ROWS.iter().all(|r| r.page.starts_with("https://") && Row::by_key(r.key).is_some()));
        assert!(Row::by_key("winget").is_none());
    }

    #[test]
    fn only_what_nobody_minds_is_on_by_itself() {
        let off: Vec<_> = ROWS.iter().filter(|r| !r.by_itself()).map(|r| r.key).collect();
        assert_eq!(off, ["choco", "brew", "snap", "apt"]);
    }

    #[test]
    fn what_is_missing_comes_with_what_it_needs() {
        let folder = tempfile::tempdir().unwrap();
        let mut spots = Spots { programs: folder.path().into(), ..Default::default() };
        let gets = |key: &str, spots: &Spots| Row::by_key(key).unwrap().gets(spots);
        assert_eq!(gets("pnpm", &spots), ["OpenJS.NodeJS.LTS", "pnpm.pnpm"]);
        std::fs::create_dir(folder.path().join("nodejs")).unwrap();
        std::fs::write(folder.path().join(r"nodejs\npm.cmd"), "x").unwrap();
        assert_eq!((gets("pnpm", &spots), gets("npm", &spots)), (vec!["pnpm.pnpm"], vec![]));
        assert_eq!((gets("scoop", &spots), gets("vcpkg", &spots)), (vec!["scoop:scoop"], vec![]));
        // With a Linux there is nothing left to do for Janitor.
        spots.windows = folder.path().into();
        assert_eq!(gets("apt", &spots), ["wsl:Ubuntu"]);
        std::fs::create_dir(folder.path().join("System32")).unwrap();
        std::fs::write(folder.path().join(r"System32\wsl.exe"), "x").unwrap();
        spots.linux = Some("Ubuntu".into());
        assert!(gets("apt", &spots).is_empty());
        for id in ROWS.iter().flat_map(|r| r.gets(&Spots::default())) {
            assert!(is_id(id) || Manager::of(id).is_some(), "{id}");
        }
    }
}
