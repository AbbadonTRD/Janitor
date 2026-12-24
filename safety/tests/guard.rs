mod common;
use common::*;
use janitor_safety::guard::{check, check_target, hold, Protected, Refusal};
use std::path::{Path, PathBuf};

fn ask(world: &World, path: &str, others: &[&str]) -> Result<PathBuf, Refusal> {
    let others: Vec<String> = others.iter().map(|o| o.to_string()).collect();
    check(&world.base.join(path), &world.protected(), &others)
}

/// The main folders of this PC, only looked at.
fn real(path: &str) -> Result<PathBuf, Refusal> {
    check(Path::new(path), &Protected::system(), &[])
}

#[test]
fn main_folders_and_drives_are_refused() {
    for path in [r"C:\", "C:", r"C:\.", r"C:\Program Files", r"c:\program files (x86)\", r"C:\ProgramData", r"C:\Users"] {
        assert!(real(path).is_err(), "{path}");
    }
    assert_eq!(real(r"C:\"), Err(Refusal::Drive));
    for path in [r"C:\Windows", r"C:\Windows\System32", r"\\?\C:\Windows\System32", "C:/Windows/System32"] {
        assert!(matches!(real(path), Err(Refusal::Protected(_))), "{path}");
    }
    let home = std::env::var("USERPROFILE").unwrap();
    for path in ["", r"\AppData", r"\AppData\Local", r"\AppData\Roaming", r"\AppData\LocalLow", r"\AppData\Local\Packages"] {
        assert!(matches!(real(&format!("{home}{path}")), Err(Refusal::Protected(_))), "{path}");
    }
}

#[test]
fn everything_below_own_files_is_refused() {
    let home = std::env::var("USERPROFILE").unwrap();
    for folder in ["Documents", "Desktop", "Pictures", "Videos", "Music", "Downloads"] {
        let path = format!(r"{home}\{folder}\some game");
        assert!(matches!(real(&path), Err(Refusal::Protected(_))), "{folder}");
    }
    let world = World::new();
    world.write(r"Documents\Game\save.dat", "x");
    assert!(matches!(ask(&world, r"Documents\Game", &[]), Err(Refusal::Protected(_))));
}

#[test]
fn unclear_paths_are_refused() {
    let bad = [
        "", " ", "Git", r".\Git", r"\Git", r"C:Git", r"C:\..", r"C:\Windows.", r"C:\Windows \x", r"C:\a?b", r"C:\a*",
        r"C:\file.txt:stream", "C:\\a\0b", "\"C:\\Git\"", r"\\.\C:\Git", r"\\?\Volume{1}\Git",
    ];
    for path in bad {
        assert!(real(path).is_err(), "{path:?}");
    }
    assert_eq!(real(r"\\server\share\App"), Err(Refusal::Network));
    assert_eq!(real(r"\\?\UNC\server\share\App"), Err(Refusal::Network));
    assert_eq!(real(r"C:\janitor does not exist"), Err(Refusal::Missing));
}

#[test]
fn a_program_folder_passes() {
    let world = World::new();
    world.write(r"Programs\Git\git.exe", "x");
    assert_eq!(ask(&world, r"Programs\Git\", &[]), Ok(world.base.join(r"Programs\Git")));
    assert!(ask(&world, r"PROGRAMS\git", &[]).is_ok());
    assert!(ask(&world, r"Programs\x\..\Git", &[]).is_ok());
}

#[test]
fn git_is_not_github_cli() {
    let world = World::new();
    world.write(r"Programs\Git\git.exe", "x");
    world.write(r"Programs\GitHub CLI\gh.exe", "x");
    let at = |path: &str| world.base.join(path).to_str().unwrap().to_string();
    assert!(ask(&world, r"Programs\Git", &[&at(r"Programs\GitHub CLI")]).is_ok());
    assert!(ask(&world, r"Programs\GitHub CLI", &[&at(r"Programs\Git\")]).is_ok());
}

#[test]
fn other_programs_block_both_ways() {
    let world = World::new();
    world.write(r"Programs\Suite\One\one.exe", "x");
    let at = |path: &str| world.base.join(path).to_str().unwrap().to_string();
    let hit = |r| matches!(r, Err(Refusal::OtherProgram(_)));
    assert!(hit(ask(&world, r"Programs\Suite", &[&at(r"programs\suite\ONE")])));
    assert!(hit(ask(&world, r"Programs\Suite\One", &[&at(r"Programs\Suite")])));
    assert!(hit(ask(&world, r"Programs\Suite", &[&format!("\"{}\\\"", at(r"Programs\Suite"))])));
}

/// NETGEAR names `C:\Program Files (x86)\`, oneAPI Level Zero named `D:\`.
#[test]
fn a_location_that_is_refused_itself_blocks_nothing() {
    let world = World::new();
    world.write(r"Programs\Git\git.exe", "x");
    let main = world.base.join("Programs").to_str().unwrap().to_string() + r"\";
    let drive = main[..3].to_string();
    assert!(ask(&world, "Programs", &[]).is_err());
    assert!(ask(&world, r"Programs\Git", &[&main, &drive, "", r"D:\", "nonsense"]).is_ok());
    assert!(real(r"C:\Program Files (x86)\").is_err());
}

#[test]
fn links_are_found_in_the_path_and_above() {
    let world = World::new();
    world.write(r"Elsewhere\App\keep.txt", "x");
    junction(&world.base.join(r"Programs\Link"), &world.base.join("Elsewhere"));
    let link = world.base.join(r"Programs\Link");
    assert_eq!(ask(&world, r"Programs\Link", &[]), Err(Refusal::Link(link.clone())));
    assert_eq!(ask(&world, r"Programs\Link\App", &[]), Err(Refusal::Link(link.clone())));
    assert_eq!(ask(&world, r"Programs\Link\App\keep.txt", &[]), Err(Refusal::Link(link.clone())));
    let target = check_target(&link.join("New"), &world.protected(), &[]);
    assert_eq!(target, Err(Refusal::Link(link)));
}

#[test]
fn another_program_behind_a_link_still_counts() {
    let world = World::new();
    world.write(r"Programs\Real\App\a.exe", "x");
    junction(&world.base.join("Shortcut"), &world.base.join(r"Programs\Real"));
    let other = world.base.join(r"Shortcut\App").to_str().unwrap().to_string();
    assert!(matches!(ask(&world, r"Programs\Real", &[&other]), Err(Refusal::OtherProgram(_))));
}

#[test]
fn a_protected_folder_behind_a_link_is_still_protected() {
    let world = World::new();
    world.write(r"Moved\photo.jpg", "x");
    junction(&world.base.join("Pictures"), &world.base.join("Moved"));
    let protected = Protected { folders: vec![], trees: vec![world.base.join("Pictures").to_str().unwrap().into()] };
    assert!(matches!(check(&world.base.join("Moved"), &protected, &[]), Err(Refusal::Protected(_))));
}

#[test]
fn a_swapped_target_is_noticed() {
    let world = World::new();
    world.write(r"Programs\App\a.txt", "x");
    world.write(r"Victim\photo.jpg", "x");
    let checked = ask(&world, r"Programs\App", &[]).unwrap();
    std::fs::rename(&checked, world.base.join("away")).unwrap();
    junction(&checked, &world.base.join("Victim"));
    assert!(matches!(hold(&checked), Err(Refusal::Link(_))));

    // The same one level higher.
    let checked = world.base.join(r"Victim\Sub");
    std::fs::create_dir(&checked).unwrap();
    junction(&world.base.join("Up"), &world.base.join("Victim"));
    assert!(hold(&world.base.join(r"Up\Sub")).is_err());
    assert!(hold(&checked).is_ok());
}

#[test]
fn a_held_folder_cannot_be_swapped() {
    let world = World::new();
    world.write(r"Programs\App\Sub\a.txt", "x");
    let held = hold(&world.base.join(r"Programs\App\Sub")).unwrap();
    assert!(std::fs::rename(world.base.join(r"Programs\App\Sub"), world.base.join("away")).is_err());
    assert!(std::fs::rename(world.base.join(r"Programs\App"), world.base.join("away")).is_err());
    drop(held);
    assert!(std::fs::rename(world.base.join(r"Programs\App"), world.base.join("away")).is_ok());
}

#[test]
fn a_missing_target_passes_only_as_target() {
    let world = World::new();
    let path = world.base.join(r"Roaming\Vendor\New");
    assert_eq!(check(&path, &world.protected(), &[]), Err(Refusal::Missing));
    assert_eq!(check_target(&path, &world.protected(), &[]), Ok(path));
    let own = world.base.join(r"Documents\New");
    assert!(check_target(&own, &world.protected(), &[]).is_err());
}

#[test]
fn long_paths_pass() {
    let world = World::new();
    let mut path = world.base.join("Programs");
    for _ in 0..8 {
        path.push("a folder with a rather long name, forty");
    }
    std::fs::create_dir_all(&path).unwrap();
    assert!(path.as_os_str().len() > 300);
    assert_eq!(check(&path, &world.protected(), &[]), Ok(path));
}
