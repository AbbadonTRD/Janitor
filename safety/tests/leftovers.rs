//! What is left of a removed program, and how sure that is. Only looks, moves nothing.

mod common;
use common::*;
use janitor_core::model::{Program, Removal};
use janitor_safety::guard::Protected;
use janitor_safety::leftovers::{find, Find, Group, Kind, Traces};

struct Pc {
    world: World,
    gone: Program,
    traces: Traces,
    others: Vec<Program>,
}

impl Pc {
    fn new(name: &str) -> Self {
        let world = World::new();
        let gone = Program { name: name.into(), ..program("hkcu:Gone") };
        Self { world, gone, traces: Traces::default(), others: vec![] }
    }

    fn at(&self, path: &str) -> String {
        self.world.base.join(path).to_str().unwrap().into()
    }

    /// The entry of the program named this folder.
    fn home(mut self, path: &str) -> Self {
        self.traces.home = Some(if path.contains(':') { path.into() } else { self.at(path) });
        self
    }

    fn other(mut self, name: &str, path: &str) -> Self {
        let id = format!("hkcu:Other{}", self.others.len());
        self.others.push(Program { name: name.into(), location: Some(self.at(path)), ..program(&id) });
        self
    }

    fn look(&self) -> Vec<Find> {
        // The places of Windows are protected here too, like in the real app.
        let (mut places, windows) = (self.world.places(), Protected::system());
        places.protected.folders.extend(windows.folders);
        places.protected.trees.extend(windows.trees);
        find(&self.gone, &self.traces, &self.others, &places)
    }

    /// Kind, group, path below the test folder, and what speaks against it.
    fn short(&self) -> Vec<(Kind, Group, String, Option<String>)> {
        let base = format!(r"{}\", self.at(""));
        let short = |p: &str| p.replace(&base.replace(r"\\", r"\"), "").replace(&format!(r"HKCU\{}\", self.world.key.path), "");
        self.look().into_iter().map(|f| (f.kind, f.group, short(&f.path), f.but)).collect()
    }
}

fn one(kind: Kind, group: Group, path: &str, but: Option<&str>) -> Vec<(Kind, Group, String, Option<String>)> {
    vec![(kind, group, path.into(), but.map(String::from))]
}

/// An own AI gets these. A link could lead to what has nothing to do with the program.
#[test]
fn names_of_files_come_from_the_top_and_never_through_a_link() {
    let pc = Pc::new("Probe").home(r"Programs\Probe");
    for file in [r"Programs\Probe\deep\below.txt", r"Programs\Probe\top.txt", r"private\diary.txt"] {
        pc.world.write(file, "x");
    }
    junction(&pc.world.base.join(r"Programs\Probe\away"), &pc.world.base.join("private"));
    let find = pc.look().into_iter().find(|f| f.kind == Kind::Folder).unwrap();
    assert_eq!(find.names(50), ["top.txt", "below.txt"]);
    assert_eq!(find.names(1), ["top.txt"]);
}

#[test]
fn a_folder_with_nothing_but_the_program_surely_belongs_to_it() {
    let pc = Pc::new("Probe").home(r"Programs\Probe");
    pc.world.write(r"Programs\Probe\probe.exe", "x");
    pc.world.write(r"Programs\Probe\lib\a.DLL", "x");
    pc.world.write(r"Programs\Probe\resources\app.asar", "x");
    pc.world.write(r"Programs\Probe\install.log", "x");
    pc.world.write(r"Programs\Probe\Crashpad\reports\anything.bin", "x");
    std::fs::create_dir_all(pc.world.base.join(r"Programs\Probe\empty\deep")).unwrap();
    assert_eq!(pc.short(), one(Kind::Folder, Group::Sure, r"Programs\Probe", None));
    let find = &pc.look()[0];
    assert_eq!((find.why.as_str(), find.kb), ("home", 1));
}

#[test]
fn a_folder_that_is_gone_is_no_find() {
    assert_eq!(Pc::new("Probe").home(r"Programs\Probe").short(), []);
}

/// Measured: NETGEAR names `C:\Program Files (x86)\` and oneAPI Level Zero a whole drive.
#[test]
fn a_program_that_names_a_shared_place_leaves_nothing() {
    let pc = Pc::new("NETGEAR").home("Programs");
    pc.world.write(r"Programs\Somebody\a.exe", "x");
    assert_eq!(pc.short(), []);
    for place in [r"C:\", r"C:", r"C:\Program Files (x86)\", r"C:\Windows\System32", r"\\server\share\Probe", "", r"Q:\Probe"] {
        let mut pc = Pc::new("oneAPI Level Zero");
        pc.traces.home = Some(place.into());
        assert_eq!(pc.short(), [], "{place}");
    }
}

/// Such a place is not the folder of another program either, or everything in it would be out of reach.
#[test]
fn another_program_that_names_a_shared_place_blocks_nothing() {
    let pc = Pc::new("Probe").home(r"Programs\Probe").other("NETGEAR", "Programs");
    pc.world.write(r"Programs\Probe\probe.exe", "x");
    assert_eq!(pc.short(), one(Kind::Folder, Group::Sure, r"Programs\Probe", None));
}

#[test]
fn only_whole_names_count() {
    let pc = Pc::new("Git").home(r"Programs\Git").other("GitHub CLI", r"Programs\GitHub CLI");
    pc.world.write(r"Programs\Git\git.exe", "x");
    pc.world.write(r"Programs\GitHub CLI\gh.exe", "x");
    pc.world.write(r"Roaming\GitHub CLI\config.yml", "x");
    assert_eq!(pc.short(), one(Kind::Folder, Group::Sure, r"Programs\Git", None));
}

/// Calculated from its rules: here BCU would have ticked the folder of OpenAI.
#[test]
fn a_similar_name_is_not_even_a_hint() {
    let pc = Pc::new("OpenAL");
    pc.world.write(r"Roaming\OpenAI\settings.json", "x");
    pc.world.write(r"Local\OpenAI\state", "x");
    pc.world.key.create(r"Software\OpenAI");
    assert_eq!(pc.short(), []);
}

#[test]
fn files_of_the_person_make_the_whole_folder_unclear() {
    for file in ["save.dat", "mods\\best mod.zip", "notes.txt", "holiday.jpg"] {
        let pc = Pc::new("Probe").home(r"Programs\Probe");
        pc.world.write(r"Programs\Probe\probe.exe", "x");
        let path = pc.world.write(&format!(r"Programs\Probe\{file}"), "x");
        let name = path.file_name().unwrap().to_str().unwrap();
        assert_eq!(pc.short(), one(Kind::Folder, Group::Unclear, r"Programs\Probe", Some(&format!("other:{name}"))));
    }
}

#[test]
fn pictures_outside_of_the_places_for_programs_are_never_touched() {
    let pc = Pc::new("Probe").home(r"Games\Probe");
    pc.world.write(r"Games\Probe\probe.exe", "x");
    pc.world.write(r"Games\Probe\Screenshots\best.JPG", "x");
    assert_eq!(pc.short(), one(Kind::Folder, Group::Untouched, r"Games\Probe", Some("personal:best.JPG")));
}

#[test]
fn a_link_is_never_followed() {
    let pc = Pc::new("Probe").home(r"Programs\Probe");
    pc.world.write(r"Programs\Probe\probe.exe", "x");
    pc.world.write(r"Victim\a.exe", "x");
    junction(&pc.world.base.join(r"Programs\Probe\link"), &pc.world.base.join("Victim"));
    assert_eq!(pc.short(), one(Kind::Folder, Group::Unclear, r"Programs\Probe", Some("link:link")));

    // The folder itself leads somewhere else.
    let pc = Pc::new("Probe").home(r"Programs\Probe");
    pc.world.write(r"Victim\a.exe", "x");
    junction(&pc.world.base.join(r"Programs\Probe"), &pc.world.base.join("Victim"));
    assert_eq!(pc.short(), []);
}

#[test]
fn a_folder_with_another_program_stays() {
    let pc = Pc::new("Launcher").home(r"Programs\Launcher").other("Moon Race", r"Programs\Launcher\games\Moon Race");
    pc.world.write(r"Programs\Launcher\launcher.exe", "x");
    pc.world.write(r"Programs\Launcher\games\Moon Race\race.exe", "x");
    assert_eq!(pc.short(), one(Kind::Folder, Group::Untouched, r"Programs\Launcher", Some("shared:Moon Race")));

    // And the other way round.
    let pc = Pc::new("Moon Race").home(r"Programs\Launcher\games\Moon Race").other("Launcher", r"Programs\Launcher");
    pc.world.write(r"Programs\Launcher\games\Moon Race\race.exe", "x");
    assert_eq!(pc.short(), one(Kind::Folder, Group::Untouched, r"Programs\Launcher\games\Moon Race", Some("shared:Launcher")));
}

/// Measured: a launcher names the folder of its vendor, and the games of that vendor lie in it too.
#[test]
fn a_folder_called_like_the_vendor_is_never_sure() {
    let mut pc = Pc::new("Moon Launcher").home(r"Programs\Moon Games");
    pc.gone.publisher = Some("Moon Games, Inc.".into());
    pc.world.write(r"Programs\Moon Games\Racer\racer.exe", "x");
    assert_eq!(pc.short(), one(Kind::Folder, Group::Unclear, r"Programs\Moon Games", Some("vendor:Moon Games")));

    // Its own name is its own, even if the vendor is called the same.
    let mut pc = Pc::new("Moon").home(r"Programs\Moon");
    pc.gone.publisher = Some("Moon".into());
    pc.world.write(r"Programs\Moon\moon.exe", "x");
    assert_eq!(pc.short(), one(Kind::Folder, Group::Sure, r"Programs\Moon", None));
}

#[test]
fn the_folder_for_updates_that_the_program_named_belongs_to_it() {
    let mut pc = Pc::new("Probe").home(r"Programs\Probe");
    let yml = pc.world.write(r"Programs\Probe\resources\app-update.yml", "owner: x\r\nupdaterCacheDirName: probe-updater\r\n");
    pc.world.write(r"Local\probe-updater\pending\probe.7z", "x");
    pc.gone.location = Some(pc.at(r"Programs\Probe"));
    pc.traces = Traces::of(&pc.gone, &pc.world.places());
    assert_eq!(pc.traces.named, [pc.at(r"Local\probe-updater")]);
    std::fs::remove_file(yml).unwrap();
    std::fs::remove_dir_all(pc.world.base.join(r"Programs\Probe")).unwrap();
    assert_eq!(pc.short(), one(Kind::Folder, Group::Sure, r"Local\probe-updater", None));
    assert_eq!(pc.look()[0].why, "named");
}

#[test]
fn a_program_cannot_name_what_is_not_its_own() {
    for name in ["Microsoft", "..\\Victim", "", "Temp", "google", "C:\\Victim"] {
        let mut pc = Pc::new("Probe");
        std::fs::create_dir_all(pc.world.base.join(r"Local\Microsoft")).unwrap();
        std::fs::create_dir_all(pc.world.base.join(r"Local\Google")).unwrap();
        pc.world.write(r"Programs\Probe\resources\app-update.yml", &format!("updaterCacheDirName: {name}\n"));
        pc.gone.location = Some(pc.at(r"Programs\Probe"));
        assert_eq!(Traces::of(&pc.gone, &pc.world.places()).named, Vec::<String>::new(), "{name}");
    }
}

#[test]
fn what_starts_a_missing_program_goes_with_it() {
    let pc = Pc::new("Probe").home(r"Programs\Probe").other("Other", r"Programs\Other");
    let run = pc.world.key.create("Run");
    run.set_string("Probe", format!("\"{}\" --hidden", pc.at(r"Programs\Probe\probe.exe"))).unwrap();
    run.set_string("Other", format!("\"{}\"", pc.at(r"Programs\Other\other.exe"))).unwrap();
    run.set_string("Prober", format!("\"{}\"", pc.at(r"Programs\Prober\probe.exe"))).unwrap();
    assert_eq!(pc.short(), one(Kind::Autostart, Group::Sure, r"Run\Probe", None));
    assert_eq!(pc.look()[0].why, "starts:probe.exe");

    // It is still there, so it still starts something.
    pc.world.write(r"Programs\Probe\probe.exe", "x");
    assert_eq!(pc.short(), one(Kind::Folder, Group::Sure, r"Programs\Probe", None));
}

#[test]
fn shortcuts_that_lead_nowhere_go_too() {
    let pc = Pc::new("Probe").home(r"Programs\Probe");
    let menu = |name: &str| pc.world.base.join("Menu").join(name);
    std::fs::create_dir_all(menu("Vendor")).unwrap();
    std::fs::create_dir_all(menu("Probe Suite")).unwrap();
    shortcut(&menu("Probe.lnk"), &pc.at(r"Programs\Probe\probe.exe"));
    shortcut(&menu(r"Vendor\Probe.lnk"), &pc.at(r"Programs\Probe\probe.exe"));
    shortcut(&menu(r"Vendor\Other.lnk"), &pc.at(r"Programs\Other\other.exe"));
    // Nothing else is in this one, so the folder goes as a whole.
    shortcut(&menu(r"Probe Suite\Probe.lnk"), &pc.at(r"Programs\Probe\probe.exe"));
    shortcut(&menu(r"Probe Suite\Remove Probe.lnk"), &pc.at(r"Programs\Probe\uninstall.exe"));
    let found = pc.short();
    let paths: Vec<_> = found.iter().map(|(kind, group, path, _)| (*kind, *group, path.as_str())).collect();
    assert_eq!(
        paths,
        [
            (Kind::Folder, Group::Sure, r"Menu\Probe Suite"),
            (Kind::Shortcut, Group::Sure, r"Menu\Probe.lnk"),
            (Kind::Shortcut, Group::Sure, r"Menu\Vendor\Probe.lnk"),
        ]
    );
}

#[test]
fn settings_are_shown_but_only_with_their_exact_name() {
    let mut pc = Pc::new("Probe 4.2");
    pc.gone.publisher = Some("Vendor Inc.".into());
    pc.world.write(r"Roaming\Probe\settings.json", "x");
    pc.world.write(r"Local\Vendor\Probe\state.db", "x");
    pc.world.write(r"Local\Vendor\Else\state.db", "x");
    pc.world.key.create(r"Software\Probe\Window");
    let mut found = pc.short();
    found.sort_by(|a, b| a.2.cmp(&b.2));
    let all = |path: &str, kind| (kind, Group::Settings, path.to_string(), None);
    assert_eq!(
        found,
        [all(r"Local\Vendor\Probe", Kind::Folder), all(r"Roaming\Probe", Kind::Folder), all(r"Software\Probe", Kind::Key)]
    );
    assert!(pc.look().iter().all(|f| f.why == "name"));
}

#[test]
fn a_name_that_only_the_folder_had_is_a_hint() {
    let pc = Pc::new("Probe Desktop").home(r"Programs\probe-app");
    let gone = Program { location: pc.traces.home.clone(), ..pc.gone.clone() };
    let pc = Pc { gone, ..pc };
    pc.world.write(r"Roaming\probe-app\settings.json", "x");
    assert_eq!(pc.short(), one(Kind::Folder, Group::Unclear, r"Roaming\probe-app", None));
    assert_eq!(pc.look()[0].why, "similar");
}

#[test]
fn settings_another_program_uses_stay() {
    let pc = Pc::new("Visual Studio Code (User)").other("Visual Studio Code", r"Programs\Code");
    pc.world.write(r"Roaming\Code\User\settings.json", "x");
    assert_eq!(pc.short(), one(Kind::Folder, Group::Untouched, r"Roaming\Code", Some("shared:Visual Studio Code")));

    // The folder of its vendor, and the vendor is still here.
    let mut pc = Pc::new("Notion").other("Notion Calendar", r"Programs\Calendar");
    pc.others[0].publisher = Some("Notion".into());
    pc.world.write(r"Roaming\Notion\Calendar\state", "x");
    assert_eq!(pc.short(), one(Kind::Folder, Group::Untouched, r"Roaming\Notion", Some("shared:Notion Calendar")));
}

#[test]
fn a_program_in_the_profile_is_found_once() {
    let pc = Pc::new("Probe").home(r"Local\Probe");
    pc.world.write(r"Local\Probe\probe.exe", "x");
    assert_eq!(pc.short(), one(Kind::Folder, Group::Sure, r"Local\Probe", None));
}

#[test]
fn files_windows_installer_named_belong_to_it_unless_shared() {
    let mut pc = Pc::new("Probe").other("Other", r"Programs\Other");
    let mine = pc.world.write(r"Programs\Common Files\Probe\codec.ax", "x");
    let shared = pc.world.write(r"Programs\Common Files\Shared\runtime.dll", "x");
    let foreign = pc.world.write(r"Programs\Other\plugin.dll", "x");
    let text = |p: &std::path::PathBuf| p.to_str().unwrap().to_string();
    pc.world.key.create("SharedDLLs").set_u32(text(&shared), 2).unwrap();
    pc.world.key.create("SharedDLLs").set_u32(text(&mine), 1).unwrap();
    pc.traces.files = vec![text(&mine), text(&shared), text(&foreign), pc.at(r"Programs\gone.dll"), r"C:\Windows\explorer.exe".into()];
    assert_eq!(pc.short(), one(Kind::File, Group::Unclear, r"Programs\Common Files\Probe\codec.ax", Some("common")));
    assert_eq!(pc.look()[0].why, "installer");
}

/// Measured: Windows Installer says that a runtime alone put its library there, and other programs load it.
#[test]
fn nothing_in_the_folder_for_all_programs_is_sure() {
    let mut pc = Pc::new("Probe").home(r"Programs\Common Files\Probe");
    pc.world.write(r"Programs\Common Files\Probe\probe.dll", "x");
    assert_eq!(pc.short(), one(Kind::Folder, Group::Unclear, r"Programs\Common Files\Probe", Some("common")));
    pc = Pc::new("Probe").home(r"Programs\Gone");
    pc.traces.files = vec![pc.at(r"Programs\Probe\probe.dll")];
    pc.world.write(r"Programs\Probe\probe.dll", "x");
    assert_eq!(pc.short(), one(Kind::File, Group::Sure, r"Programs\Probe\probe.dll", None));
}

/// Installed again meanwhile, and the new entry does not say where. What it starts still tells.
#[test]
fn a_folder_that_another_program_starts_from_is_shared() {
    for of in ["command", "icon"] {
        let mut pc = Pc::new("Probe").home(r"Programs\Probe").other("Probe 2", r"Programs\Probe");
        pc.world.write(r"Programs\Probe\probe.exe", "x");
        let file = pc.at(r"Programs\Probe\probe.exe");
        let other = pc.others.last_mut().unwrap();
        other.location = None;
        match of {
            "command" => other.command = Some(format!("\"{file}\" /remove")),
            _ => other.icon_source = Some(format!("{file},0")),
        }
        assert_eq!(pc.short(), one(Kind::Folder, Group::Untouched, r"Programs\Probe", Some("shared:Probe 2")), "{of}");
    }
}

/// The person chooses from one list, and it is cleared from another one made anew.
#[test]
fn a_find_is_known_again_by_its_mark() {
    let pc = Pc::new("Probe").home(r"Programs\Probe");
    pc.world.write(r"Programs\Probe\probe.exe", "x");
    pc.world.key.create(r"Software\Probe");
    let (first, second) = (pc.look(), pc.look());
    let marks = |finds: &[Find]| finds.iter().map(Find::mark).collect::<Vec<_>>();
    assert_eq!(marks(&first), marks(&second));
    assert_eq!(first.len(), 2);
    assert_ne!(first[0].mark(), first[1].mark());
    assert!(first[0].mark().len() == 16 && first[0].mark().bytes().all(|b| b.is_ascii_hexdigit()));
}

/// Its entry named no folder. Where Windows Installer put its files is a hint, never proof.
#[test]
fn the_folder_windows_installer_filled_is_a_hint() {
    let mut pc = Pc::new("Probe");
    pc.traces.files = vec![pc.at(r"Programs\Vendor\Probe\probe.exe"), pc.at(r"Programs\Vendor\Probe\lib\a.dll")];
    pc.world.write(r"Programs\Vendor\Probe\service.log", "x");
    assert_eq!(pc.short(), one(Kind::Folder, Group::Unclear, r"Programs\Vendor\Probe", None));
    assert_eq!(pc.look()[0].why, "installerFolder");
}

/// Its uninstaller is missing and its entry named no folder. The uninstaller would have been in it.
#[test]
fn the_folder_of_a_missing_uninstaller_is_a_hint() {
    let mut pc = Pc::new("Probe");
    pc.world.write(r"Programs\Probe\probe.exe", "x");
    pc.world.write(r"private\probe.exe", "x");
    let gone = |pc: &Pc, folder: &str, removal| {
        let command = Some(format!("\"{}\" /x", pc.at(&format!(r"{folder}\un.exe"))));
        Program { command, removal, ..pc.gone.clone() }
    };
    let traces = |pc: &Pc| Traces::of(&pc.gone, &pc.world.places());
    pc.gone = gone(&pc, r"Programs\Probe", Removal::NoUninstaller);
    pc.traces = traces(&pc);
    assert_eq!(pc.short(), one(Kind::Folder, Group::Unclear, r"Programs\Probe", None));
    assert_eq!(pc.look()[0].why, "installerFolder");
    pc = pc.other("Other", r"Programs\Probe");
    assert_eq!(pc.short(), one(Kind::Folder, Group::Untouched, r"Programs\Probe", Some("shared:Other")));
    // Nobody keeps programs there, or it is the place for all of them, or it was not missing.
    for (folder, removal) in [("private", Removal::NoUninstaller), ("Programs", Removal::NoUninstaller), (r"Programs\Probe", Removal::OwnWindow)] {
        pc.gone = gone(&pc, folder, removal);
        pc.traces = traces(&pc);
        assert_eq!(pc.short(), [], "{folder}");
    }
    // What lies there is mostly used by others too, and nobody named this folder.
    for folder in [r"Programs\Common Files\Probe", r"Machine\Package Cache\Probe", r"Local\Package Cache\Probe"] {
        pc.world.write(&format!(r"{folder}\probe.exe"), "x");
        pc.gone = gone(&pc, folder, Removal::NoUninstaller);
        pc.traces = traces(&pc);
        assert_eq!(pc.short(), [], "{folder}");
    }
}

#[test]
fn what_needs_administrators_says_so() {
    let pc = Pc::new("Probe").home(r"Machine\Probe");
    pc.world.write(r"Machine\Probe\probe.exe", "x");
    assert!(pc.look()[0].machine);
    let pc = Pc::new("Probe").home(r"Programs\Probe");
    pc.world.write(r"Programs\Probe\probe.exe", "x");
    assert!(!pc.look()[0].machine);
}

/// Only looks at this PC, as if each program had just gone. For the eyes, nothing of it is written down.
#[test]
#[ignore = "reads the real PC"]
fn this_pc() {
    use janitor_core::merge::{scan, Context};
    use janitor_safety::search::Places;
    let all = scan(&Context::system()).programs;
    let (send, done) = std::sync::mpsc::channel();
    // Adding up a large folder takes minutes. Whoever is not done by then says nothing.
    for gone in all.iter().filter(|p| p.kind != janitor_core::model::Kind::Steam).cloned() {
        let others: Vec<Program> = all.iter().filter(|p| p.id != gone.id).cloned().collect();
        let send = send.clone();
        std::thread::spawn(move || {
            let places = Places::system();
            let traces = Traces::of(&gone, &places);
            let mut text = format!("{} [{}] {} files, home {:?}\n", gone.name, gone.id, traces.files.len(), traces.home);
            for f in find(&gone, &traces, &others, &places) {
                let pc = if f.machine { " PC" } else { "" };
                text += &format!("    {:?} {:?} {} | {} {:?}{pc}\n", f.group, f.kind, f.path, f.why, f.but);
            }
            let _ = send.send(text);
        });
    }
    drop(send);
    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while let Ok(text) = done.recv_timeout(end.saturating_duration_since(std::time::Instant::now())) {
        println!("{text}");
    }
}
