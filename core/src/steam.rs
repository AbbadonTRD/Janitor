//! Sizes and folders of Steam games. Windows only knows their names.

use crate::classify::{place, steam_number, Files, Place};
use crate::location::{clean, is_inside};
use crate::model::Program;
use std::path::{Path, PathBuf};
use windows_registry::CURRENT_USER;

pub fn folder() -> Option<PathBuf> {
    let raw = CURRENT_USER.open(r"Software\Valve\Steam").ok()?.get_string("SteamPath").ok()?;
    clean(&raw).map(PathBuf::from)
}

/// True while a library still has the manifest of this game.
pub fn has_manifest(steam: &Path, number: &str) -> bool {
    let folders = std::fs::read(steam.join(r"steamapps\libraryfolders.vdf")).unwrap_or_default();
    let folders = String::from_utf8_lossy(&folders).into_owned();
    let mut libraries: Vec<PathBuf> = values(&folders, "path").filter_map(|p| clean(&p)).map(PathBuf::from).collect();
    libraries.push(steam.to_path_buf());
    libraries.iter().any(|l| l.join(format!(r"steamapps\appmanifest_{number}.acf")).exists())
}

/// Adds what the manifests know. Never adds or removes a program.
pub fn complete(list: &mut [Program], steam: &Path, files: &dyn Files) {
    if !list.iter().any(|p| steam_number(&p.id.name).is_some()) {
        return;
    }
    let read = |path: &str| (place(path, files) != Place::Network && place(path, files) != Place::DriveMissing)
        .then(|| std::fs::read(path).ok())
        .flatten()
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
    let folders = steam.join(r"steamapps\libraryfolders.vdf");
    let Some(folders) = read(&folders.to_string_lossy()) else { return };
    let libraries: Vec<String> = values(&folders, "path").filter_map(|p| clean(&p)).collect();
    for program in list {
        let Some(number) = steam_number(&program.id.name) else { continue };
        let found = libraries.iter().find_map(|library| {
            let apps = format!(r"{}\steamapps", library.trim_end_matches('\\'));
            let text = read(&format!(r"{apps}\appmanifest_{number}.acf"))?;
            let common = format!(r"{apps}\common");
            let size = values(&text, "SizeOnDisk").next()?.parse::<u64>().ok()?;
            let folder = clean(&format!(r"{common}\{}", values(&text, "installdir").next()?))?;
            (is_inside(&folder, &common) && !is_inside(&common, &folder)).then_some((size / 1024, folder))
        });
        if let Some((size_kb, folder)) = found {
            program.size_kb = (size_kb > 0).then_some(size_kb).or(program.size_kb);
            program.location.get_or_insert(folder);
        }
    }
}

/// Values of a key in Valve's text format, one pair of quoted texts per line.
fn values<'a>(text: &'a str, key: &'a str) -> impl Iterator<Item = String> + 'a {
    text.lines().filter_map(move |line| {
        let (name, rest) = quoted(line)?;
        let (value, _) = quoted(rest)?;
        name.eq_ignore_ascii_case(key).then_some(value)
    })
}

fn quoted(text: &str) -> Option<(String, &str)> {
    let text = text.trim_start().strip_prefix('"')?;
    let mut value = String::new();
    let mut chars = text.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return Some((value, &text[i + 1..])),
            '\\' => value.push(chars.next()?.1),
            _ => value.push(c),
        }
    }
    None
}
