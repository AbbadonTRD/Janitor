mod common;
use common::*;
use janitor_core::model::Program;
use janitor_safety::search::{settings_of, Places, Source};

fn found(world: &World, program: &Program) -> Vec<String> {
    let mut all: Vec<String> = settings_of(program, &world.places())
        .into_iter()
        .map(|s| match s {
            Source::Folder(p) => p.strip_prefix(&world.base).unwrap().to_str().unwrap().to_string(),
            Source::Key(k) => k.strip_prefix(&format!(r"{}\", world.key.path)).unwrap().to_string(),
        })
        .collect();
    all.sort();
    all
}

fn named(name: &str, publisher: &str, location: &str) -> Program {
    let some = |t: &str| (!t.is_empty()).then(|| t.to_string());
    Program { name: name.into(), publisher: some(publisher), location: some(location), ..program("hkcu:probe") }
}

fn folders(world: &World, paths: &[&str]) {
    paths.iter().for_each(|p| std::fs::create_dir_all(world.base.join(p)).unwrap());
}

#[test]
fn the_exact_name_matches_everywhere() {
    let world = World::new();
    folders(&world, &[r"Local\Obsidian", r"Roaming\obsidian", r"LocalLow\OBSIDIAN", r"Local\obsidian-updater", r"Local\ObsidianX"]);
    world.key.create(r"Software\Obsidian");
    let all = found(&world, &named("Obsidian", "Obsidian", ""));
    assert_eq!(all, [r"LocalLow\OBSIDIAN", r"Local\Obsidian", r"Roaming\obsidian", r"Software\Obsidian"]);
}

#[test]
fn versions_and_signs_do_not_matter() {
    let world = World::new();
    folders(&world, &[r"Roaming\open-whispr", r"Roaming\proton_mail", r"LocalLow\semiwork\Repo", r"Local\JDownloader 2", r"Roaming\Notepad++", r"Roaming\Notepad"]);
    assert_eq!(found(&world, &named("OpenWhispr 1.12.7 (x64)", "", "")), [r"Roaming\open-whispr"]);
    assert_eq!(found(&world, &named("Proton Mail", "Proton", "")), [r"Roaming\proton_mail"]);
    assert_eq!(found(&world, &named("R.E.P.O.", "semiwork", "")), [r"LocalLow\semiwork\Repo"]);
    assert_eq!(found(&world, &named("JDownloader 2", "AppWork GmbH", "")), [r"Local\JDownloader 2"]);
    assert_eq!(found(&world, &named("Notepad++ (64-bit x64)", "", "")), [r"Roaming\Notepad++"]);
}

#[test]
fn below_the_vendor_but_never_the_vendor() {
    let world = World::new();
    folders(&world, &[r"Local\Google\Chrome", r"Local\Google\Drive", r"Local\Razer\Razer Cortex", r"Local\Razer\Synapse", r"Roaming\Mozilla\Firefox"]);
    world.key.create(r"Software\Valve\Steam");
    world.key.create(r"Software\Google\Chrome");
    assert_eq!(found(&world, &named("Google Chrome", "Google LLC", "")), [r"Local\Google\Chrome", r"Software\Google\Chrome"]);
    assert_eq!(found(&world, &named("Razer Cortex", "Razer Inc.", r"C:\Program Files (x86)\Razer")), [r"Local\Razer\Razer Cortex"]);
    assert_eq!(found(&world, &named("Mozilla Firefox (x64 en-US)", "Mozilla", "")), [r"Roaming\Mozilla\Firefox"]);
    assert_eq!(found(&world, &named("Steam", "Valve Corporation", "")), [r"Software\Valve\Steam"]);
    assert!(found(&world, &named("Google", "Google LLC", "")).is_empty());
    assert!(found(&world, &named("Razer", "Razer Inc.", "")).is_empty());
}

#[test]
fn similar_names_are_something_else() {
    let world = World::new();
    folders(&world, &[r"Local\OpenAI", r"Roaming\GitHub CLI", r"Local\Git", r"Roaming\GitHub"]);
    assert!(found(&world, &named("OpenAL", "", "")).is_empty());
    assert_eq!(found(&world, &named("Git", "The Git Development Community", r"C:\Program Files\Git\")), [r"Local\Git"]);
    assert_eq!(found(&world, &named("GitHub CLI", "GitHub, Inc.", "")), [r"Roaming\GitHub CLI"]);
}

#[test]
fn generic_and_short_names_never_match_alone() {
    let world = World::new();
    for name in ["Update", "Microsoft", "Common", "AB", "Temp", "Packages", "Classes", "App", "Programs", "live", "bin64", "1.33.1"] {
        folders(&world, &[&format!(r"Local\{name}"), &format!(r"Local\Vendor\{name}")]);
        world.key.create(&format!(r"Software\{name}"));
        assert!(found(&world, &named(name, "Vendor", "")).is_empty(), "{name}");
        let inside = format!(r"C:\Program Files\Something\{name}");
        assert!(found(&world, &named("Something Else", "Vendor", &inside)).is_empty(), "{name}");
    }
    for name in ["", " ", "..", ".", r"..\..", r"C:\", "(x64)", "2.0", "™"] {
        assert!(found(&world, &named(name, name, name)).is_empty(), "{name:?}");
    }
}

#[test]
fn main_folders_and_drives_give_no_name() {
    let world = World::new();
    folders(&world, &[r"Local\Program Files (x86)", r"Local\Programs"]);
    assert!(found(&world, &named("NETGEAR A8000 Adapter", "NETGEAR", r"C:\Program Files (x86)\")).is_empty());
    assert!(found(&world, &named("oneAPI Level Zero", "Intel Corporation", r"D:\")).is_empty());
    let main = world.base.join("Programs").to_str().unwrap().to_string();
    assert!(found(&world, &named("Something", "", &main)).is_empty());
}

#[test]
fn the_install_folder_gives_a_name() {
    let world = World::new();
    folders(&world, &[r"Local\Ride", r"LocalLow\Nuggets Entertainment\Ride"]);
    let game = named("RV There Yet?", "Nuggets Entertainment", r"C:\Games\steamapps\common\Ride");
    assert_eq!(found(&world, &game), [r"LocalLow\Nuggets Entertainment\Ride", r"Local\Ride"]);
}

#[test]
fn special_cases() {
    let world = World::new();
    folders(&world, &[r"Roaming\Code", r"Roaming\Code - Insiders", r"Local\BraveSoftware\Brave-Browser", r"Local\LGHUB"]);
    assert_eq!(found(&world, &named("Microsoft Visual Studio Code (User)", "Microsoft Corporation", "")), [r"Roaming\Code"]);
    assert_eq!(found(&world, &named("Brave", "Brave Software Inc", "")), [r"Local\BraveSoftware\Brave-Browser"]);
    assert_eq!(found(&world, &named("Logitech G HUB", "Logitech", "")), [r"Local\LGHUB"]);
}

#[test]
fn a_folder_is_named_only_once() {
    let world = World::new();
    folders(&world, &[r"Local\Discord\Discord"]);
    assert_eq!(found(&world, &named("Discord", "Discord Inc.", r"C:\x\Discord")), [r"Local\Discord"]);
}

#[test]
fn store_apps_have_one_folder() {
    let world = World::new();
    folders(&world, &[r"Local\Packages\Vendor.App_abc", r"Local\App"]);
    let store = |id: &str| Program { name: "App One".into(), ..program(id) };
    assert_eq!(found(&world, &store("store:Vendor.App_abc")), [r"Local\Packages\Vendor.App_abc"]);
    for id in ["store:", "store:..", r"store:..\App", r"store:Vendor.App_abc\x", "store:.", "store:other"] {
        assert!(found(&world, &store(id)).is_empty(), "{id}");
    }
}

/// Only reads. The real places must never give a main folder.
#[test]
fn the_real_places_are_protected() {
    let places = Places::system();
    assert!(places.local.is_dir() && places.roaming.is_dir());
    for name in ["Microsoft", "Packages", "Temp", "Programs", "Classes"] {
        assert!(settings_of(&named(name, "Microsoft Corporation", ""), &places).is_empty(), "{name}");
    }
}

#[test]
fn the_name_of_the_account_does_not_hide_a_special_case() {
    let world = World::new();
    folders(&world, &[r"Local\Roblox", r"Local\Plugin"]);
    assert_eq!(found(&world, &named("Roblox Player for Somebody", "Roblox Corporation", "")), [r"Local\Roblox"]);
    assert!(found(&world, &named("Plugin for Something", "", "")).is_empty());
}
