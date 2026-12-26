//! Files that somebody has open the way Windows opens a library: others may read, move and delete them, not write.
mod common;
use common::*;
use janitor_safety::aside::put_aside;
use std::fs::OpenOptions;
use std::io::Read;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::process::Command;

const READ_AND_DELETE: u32 = 0x1 | 0x4;

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

/// What stands behind the name of the file in the list of rights.
fn rights(file: &Path) -> String {
    let said = Command::new("icacls").arg(file).output().unwrap().stdout;
    String::from_utf8_lossy(&said).replace(&*file.to_string_lossy(), "")
}

#[test]
fn an_open_file_makes_room_and_the_same_one_stands_in_its_place() {
    let world = World::new();
    world.write(r"App\hook.dll", "old");
    world.write(r"Away\x", "");
    let (file, away) = (world.base.join(r"App\hook.dll"), world.base.join("Away"));
    // Rights of its own, apart from those of its folder.
    assert!(Command::new("icacls").arg(&file).args(["/grant", "*S-1-15-2-1:(RX)"]).output().unwrap().status.success());
    let before = rights(&file);
    let mut open = OpenOptions::new().read(true).share_mode(READ_AND_DELETE).open(&file).unwrap();
    assert!(std::fs::write(&file, "new").is_err());

    put_aside(&file, &away).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "old");
    assert_eq!(rights(&file), before);
    assert_eq!((names(&world.base.join("App")), names(&away).len()), (vec!["hook.dll".to_string()], 2));
    // The installer can do what it wants with it, and whoever had it open keeps the old one.
    std::fs::write(&file, "new").unwrap();
    let mut text = String::new();
    open.read_to_string(&mut text).unwrap();
    assert_eq!(text, "old");
}

#[test]
fn it_goes_wrong_without_changing_anything() {
    let world = World::new();
    world.write(r"App\hook.dll", "old");
    world.write(r"Away\x", "");
    let (app, away) = (world.base.join("App"), world.base.join("Away"));
    let link = world.base.join("Link");
    assert!(Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(&app).output().unwrap().status.success());
    for (file, away) in [
        (app.join("hook.dll"), world.base.join("nowhere")),
        (link.join("hook.dll"), away.clone()),
        (app.join("missing.dll"), away.clone()),
        (app.clone(), away.clone()),
        (app.join("hook.dll"), link.clone()),
    ] {
        assert!(put_aside(&file, &away).is_err(), "{} {}", file.display(), away.display());
        assert_eq!(names(&app), ["hook.dll"]);
    }
    // Whoever does not even let others move it stays where they are.
    let _open = OpenOptions::new().read(true).share_mode(0x1).open(app.join("hook.dll")).unwrap();
    assert!(put_aside(&app.join("hook.dll"), &away).is_err());
    assert_eq!((names(&app), names(&away)), (vec!["hook.dll".to_string()], vec!["x".to_string()]));
}
