//! Clearing finds away and putting them back. Works only in a temp folder and below one test key.

mod common;
use common::*;
use janitor_core::model::Program;
use janitor_safety::backup::Error;
use janitor_safety::leftovers::{find, Find, Group, Kind, Traces};
use janitor_safety::shelf::Shelf;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use windows::Win32::System::Registry::*;
use windows_registry::CURRENT_USER;

struct Pc {
    world: World,
    gone: Program,
    traces: Traces,
}

impl Pc {
    /// A removed program whose entry named this folder.
    fn new(home: &str) -> Self {
        let world = World::new();
        let traces = Traces { home: Some(text(&world.base.join(home))), ..Default::default() };
        Self { gone: Program { name: "Probe".into(), ..program("hkcu:Gone") }, world, traces }
    }

    fn finds(&self) -> Vec<Find> {
        find(&self.gone, &self.traces, &[], &self.world.places())
    }

    fn only(&self) -> Find {
        let mut finds = self.finds();
        assert_eq!(finds.len(), 1, "{finds:?}");
        finds.remove(0)
    }

    fn shelf(&self) -> Shelf {
        Shelf::new(self.world.base.join("shelf"), self.world.protected())
    }

    fn put(&self, shelf: &Shelf, find: &Find) -> Result<(), Error> {
        shelf.put(&self.gone.id, find)
    }
}

const HOME: &str = r"Programs\Probe";

fn text(path: &Path) -> String {
    path.to_str().unwrap().into()
}

/// Every path in a folder, links not followed.
fn below(folder: &Path) -> Vec<String> {
    let folder = PathBuf::from(format!(r"\\?\{}", folder.display()));
    let (mut all, mut open) = (Vec::new(), vec![folder.clone()]);
    while let Some(at) = open.pop() {
        for entry in std::fs::read_dir(at).unwrap().flatten() {
            all.push(text(entry.path().strip_prefix(&folder).unwrap()));
            if entry.file_type().unwrap().is_dir() {
                open.push(entry.path());
            }
        }
    }
    all.sort();
    all
}

/// On the same drive it is moved, from another one it is copied and compared. Both have to end the same way.
fn both_ways(home: &str, check: impl Fn(&mut Pc, &Shelf)) {
    let mut pc = Pc::new(home);
    let shelf = pc.shelf();
    check(&mut pc, &shelf);
    let mut pc = Pc::new(home);
    let shelf = pc.shelf().as_from_another_drive();
    check(&mut pc, &shelf);
}

#[test]
fn a_folder_goes_and_comes_back_exactly() {
    both_ways(HOME, |pc, shelf| {
        let world = &pc.world;
        let folder = world.base.join(HOME);
        world.write(r"Programs\Probe\probe.exe", "program");
        world.write(r"Programs\Probe\Cache\page.tmp", "cache");
        let locked = world.write(r"Programs\Probe\deep\read only.dll", "library");
        read_only(&locked, true);
        std::fs::create_dir_all(folder.join("empty")).unwrap();
        let far = ["a".repeat(100), "b".repeat(100), "c".repeat(90)].join("\\");
        let far = PathBuf::from(format!(r"\\?\{}\{far}", folder.display()));
        std::fs::create_dir_all(&far).unwrap();
        std::fs::write(far.join("far.dll"), "far").unwrap();
        let time = std::fs::metadata(&locked).unwrap().modified().unwrap();
        let before = below(&folder);

        let find = pc.only();
        assert_eq!(find.group, Group::Sure);
        pc.put(shelf, &find).unwrap();
        assert_eq!(below(&world.base.join("Programs")), Vec::<String>::new(), "nothing of ours stays there");

        let kept = shelf.list();
        assert_eq!(kept.len(), 1);
        assert_eq!((kept[0].kind, &kept[0].path, kept[0].kb), (Kind::Folder, &text(&folder), 1));
        assert_eq!(kept[0].program, "hkcu:Gone");
        shelf.back(kept[0].number).unwrap();
        assert_eq!(below(&folder), before);
        assert_eq!(world.read(r"Programs\Probe\deep\read only.dll"), "library");
        let data = std::fs::metadata(&locked).unwrap();
        assert!(data.permissions().readonly());
        assert_eq!(data.modified().unwrap(), time);
        assert_eq!(below(&world.base.join("shelf")), Vec::<String>::new());
        read_only(&locked, false);
    });
}

#[test]
fn a_single_file_and_a_shortcut_go_and_come_back() {
    both_ways(HOME, |pc, shelf| {
        let file = pc.world.write(r"Programs\Common\codec.ax", "codec");
        pc.world.write(r"Programs\Common\other.dll", "other");
        pc.traces.files = vec![text(&file)];
        let link = pc.world.base.join(r"Menu\Probe.lnk");
        shortcut(&link, &text(&pc.world.base.join(r"Programs\Probe\probe.exe")));
        let before = std::fs::read(&link).unwrap();
        let finds = pc.finds();
        assert_eq!(finds.iter().map(|f| (f.kind, f.group)).collect::<Vec<_>>(), [(Kind::Shortcut, Group::Sure), (Kind::File, Group::Sure)]);
        for find in &finds {
            pc.put(shelf, find).unwrap();
        }
        assert!(!file.exists() && !link.exists());
        for kept in shelf.list() {
            shelf.back(kept.number).unwrap();
        }
        assert_eq!(std::fs::read(&link).unwrap(), before);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "codec");
        assert_eq!(below(file.parent().unwrap()), ["codec.ax", "other.dll"]);
    });
}

#[test]
fn keys_come_back_with_every_kind_of_value() {
    let pc = Pc::new(HOME);
    let key = pc.world.key.create(r"Software\Probe\Deep");
    let values = [
        ("", REG_SZ, vec![65, 0, 0, 0]),
        ("nothing", REG_NONE, vec![]),
        ("bytes", REG_BINARY, vec![0, 255, 1]),
        ("expands", REG_EXPAND_SZ, vec![37, 0, 0, 0]),
        ("many", REG_MULTI_SZ, vec![65, 0, 0, 0, 0, 0]),
        ("number", REG_DWORD, vec![1, 2, 3, 4]),
        ("long", REG_QWORD, vec![1, 2, 3, 4, 5, 6, 7, 8]),
        ("odd", REG_VALUE_TYPE(77), vec![9]),
    ];
    for (name, kind, data) in &values {
        let name = windows::core::HSTRING::from(*name);
        // SAFETY: the key is open, name and data live until the call returns.
        unsafe { RegSetValueExW(HKEY(key.as_raw() as _), &name, None, *kind, Some(data)) }.ok().unwrap();
    }
    drop(key);
    let read = || {
        let key = CURRENT_USER.open(format!(r"{}\Software\Probe\Deep", pc.world.key.path)).unwrap();
        let mut all: Vec<_> = key.values().unwrap().map(|(n, v)| (n, u32::from(v.ty()), v.to_vec())).collect();
        all.sort();
        all
    };
    let before = read();
    assert_eq!(before.len(), values.len());
    let find = pc.only();
    assert_eq!((find.kind, find.group), (Kind::Key, Group::Settings));
    let shelf = pc.shelf();
    pc.put(&shelf, &find).unwrap();
    assert!(!pc.world.key.exists(r"Software\Probe"));
    shelf.back(shelf.list()[0].number).unwrap();
    assert_eq!(read(), before);
}

#[test]
fn what_started_with_windows_comes_back_with_its_command() {
    let pc = Pc::new(HOME);
    let run = pc.world.key.create("Run");
    let command = format!("\"{}\" --hidden", pc.world.base.join(r"Programs\Probe\probe.exe").display());
    run.set_string("Probe", &command).unwrap();
    run.set_string("Other", "other.exe").unwrap();
    let find = pc.only();
    assert_eq!(find.kind, Kind::Autostart);
    let shelf = pc.shelf();
    pc.put(&shelf, &find).unwrap();
    assert!(run.get_string("Probe").is_err());
    assert_eq!(run.get_string("Other").unwrap(), "other.exe");
    let number = shelf.list()[0].number;

    // Installed again meanwhile: the new one stays.
    run.set_string("Probe", "new").unwrap();
    assert!(matches!(shelf.back(number), Err(Error::Taken)));
    assert_eq!(run.get_string("Probe").unwrap(), "new");
    run.remove_value("Probe").unwrap();
    shelf.back(number).unwrap();
    assert_eq!(run.get_string("Probe").unwrap(), command);
    assert!(shelf.list().is_empty());
}

#[test]
fn what_is_gone_after_the_look_leaves_nothing_in_the_backup() {
    let pc = Pc::new(HOME);
    let run = pc.world.key.create("Run");
    let command = format!("\"{}\"", pc.world.base.join(r"Programs\Probe\probe.exe").display());
    run.set_string("Probe", command).unwrap();
    let find = pc.only();
    run.remove_value("Probe").unwrap();
    assert!(pc.put(&pc.shelf(), &find).is_err());
    assert_eq!(below(&pc.world.base.join("shelf")), Vec::<String>::new());
}

#[test]
fn what_lies_there_by_now_is_never_replaced() {
    both_ways(HOME, |pc, shelf| {
        pc.world.write(r"Programs\Probe\probe.exe", "old");
        pc.put(shelf, &pc.only()).unwrap();
        pc.world.write(r"Programs\Probe\probe.exe", "new");
        assert!(matches!(shelf.back(shelf.list()[0].number), Err(Error::Taken)));
        assert_eq!(pc.world.read(r"Programs\Probe\probe.exe"), "new");
        assert_eq!(shelf.list().len(), 1, "it waits in the backup");
    });

    let pc = Pc::new(HOME);
    pc.world.key.create(r"Software\Probe").set_string("a", "old").unwrap();
    let shelf = pc.shelf();
    pc.put(&shelf, &pc.only()).unwrap();
    pc.world.key.create(r"Software\Probe").set_string("a", "new").unwrap();
    assert!(matches!(shelf.back(shelf.list()[0].number), Err(Error::Taken)));
    assert_eq!(pc.world.key.create(r"Software\Probe").get_string("a").unwrap(), "new");
}

#[test]
fn what_is_in_use_stays_whole() {
    both_ways(HOME, |pc, shelf| {
        pc.world.write(r"Programs\Probe\a.dll", "a");
        let file = pc.world.write(r"Programs\Probe\probe.exe", "x");
        let find = pc.only();
        let open = std::fs::OpenOptions::new().read(true).share_mode(1).open(&file).unwrap();
        let result = pc.put(shelf, &find);
        assert!(matches!(result, Err(Error::Locked(_))), "{result:?}");
        assert_eq!(below(&pc.world.base.join("Programs")), ["Probe", r"Probe\a.dll", r"Probe\probe.exe"]);
        assert_eq!(below(&pc.world.base.join("shelf")), Vec::<String>::new());
        drop(open);
        pc.put(shelf, &find).unwrap();
    });
}

/// Windows would let it go, and the program would lose the ground under its feet.
#[test]
fn a_folder_with_a_program_that_runs_stays() {
    both_ways(HOME, |pc, shelf| {
        pc.world.write(r"Programs\Probe\a.dll", "a");
        let running = Running::new(&pc.world.base.join(r"Programs\Probe\deep\probe.exe"));
        let find = pc.only();
        let result = pc.put(shelf, &find);
        assert!(matches!(&result, Err(Error::Locked(name)) if name == "probe.exe"), "{result:?}");
        assert_eq!(below(&pc.world.base.join("Programs")), ["Probe", r"Probe\a.dll", r"Probe\deep", r"Probe\deep\probe.exe"]);
        assert_eq!(below(&pc.world.base.join("shelf")), Vec::<String>::new());
        drop(running);
        pc.put(shelf, &find).unwrap();
    });
}

#[test]
fn a_folder_swapped_for_a_link_after_the_look_is_refused() {
    both_ways(HOME, |pc, shelf| {
        let world = &pc.world;
        world.write(r"Programs\Probe\probe.exe", "x");
        world.write(r"Victim\a.exe", "victim");
        let find = pc.only();
        std::fs::rename(world.base.join(HOME), world.base.join("away")).unwrap();
        junction(&world.base.join(HOME), &world.base.join("Victim"));
        assert!(matches!(pc.put(shelf, &find), Err(Error::Refused(_))));
        assert!(world.exists(HOME) && world.exists(r"Victim\a.exe"));
        assert_eq!(below(&world.base.join("shelf")), Vec::<String>::new());
    });
}

#[test]
fn a_link_above_is_refused_on_the_way_back() {
    both_ways(r"Programs\Vendor\Probe", |pc, shelf| {
        let world = &pc.world;
        world.write(r"Programs\Vendor\Probe\probe.exe", "x");
        pc.put(shelf, &pc.only()).unwrap();
        std::fs::remove_dir(world.base.join(r"Programs\Vendor")).unwrap();
        std::fs::create_dir(world.base.join("Victim")).unwrap();
        junction(&world.base.join(r"Programs\Vendor"), &world.base.join("Victim"));
        assert!(matches!(shelf.back(shelf.list()[0].number), Err(Error::Refused(_))));
        assert_eq!(below(&world.base.join("Victim")), Vec::<String>::new());
        assert_eq!(shelf.list().len(), 1);
    });
}

#[test]
fn a_link_inside_moves_as_a_link() {
    let pc = Pc::new(HOME);
    pc.world.write(r"Programs\Probe\probe.exe", "x");
    pc.world.write(r"Victim\a.exe", "victim");
    junction(&pc.world.base.join(r"Programs\Probe\link"), &pc.world.base.join("Victim"));
    let find = pc.only();
    assert_eq!(find.group, Group::Unclear);
    // A copy could not say where the link led.
    let other = pc.shelf().as_from_another_drive();
    assert!(matches!(pc.put(&other, &find), Err(Error::Link(name)) if name == "link"));
    let shelf = pc.shelf();
    pc.put(&shelf, &find).unwrap();
    assert!(pc.world.exists(r"Victim\a.exe"));
    shelf.back(shelf.list()[0].number).unwrap();
    assert!(pc.world.exists(r"Programs\Probe\link\a.exe") && pc.world.exists(r"Victim\a.exe"));
}

#[test]
fn what_is_out_of_reach_cannot_be_cleared() {
    both_ways(r"Games\Probe", |pc, shelf| {
        let picture = pc.world.write(r"Games\Probe\holiday.jpg", "x");
        let find = pc.only();
        assert_eq!(find.group, Group::Untouched);
        assert!(pc.put(shelf, &find).is_err());
        assert!(picture.exists());
    });
}

#[test]
fn missing_folders_above_are_made_again() {
    both_ways(r"Programs\Vendor\Suite\Probe", |pc, shelf| {
        let file = pc.world.write(r"Programs\Vendor\Suite\Probe\probe.exe", "x");
        pc.put(shelf, &pc.only()).unwrap();
        std::fs::remove_dir_all(pc.world.base.join(r"Programs\Vendor")).unwrap();
        shelf.back(shelf.list()[0].number).unwrap();
        assert!(file.exists());
    });
}

/// A power cut in between: what did not arrive is not offered, and nothing is lost.
#[test]
fn half_a_step_is_not_offered() {
    let pc = Pc::new(HOME);
    pc.world.write(r"Programs\Probe\probe.exe", "x");
    let shelf = pc.shelf();
    pc.put(&shelf, &pc.only()).unwrap();
    pc.world.write(r"shelf\7\data\probe.exe", "a copy without a note");
    pc.world.write(r"shelf\8\note.json", &pc.world.read(r"shelf\0\note.json"));
    pc.world.write(r"shelf\9\note.json", "damaged");
    let numbers = || shelf.list().iter().map(|k| k.number).collect::<Vec<_>>();
    assert_eq!(numbers(), [0]);
    assert!((7..=10).all(|n| shelf.back(n).is_err()));
    // The next one takes a free place.
    pc.world.key.create(r"Software\Probe");
    pc.put(&shelf, &pc.only()).unwrap();
    assert_eq!(numbers(), [0, 1]);
    assert_eq!(shelf.kb(), 1);
}

/// Somebody else could have changed the note.
#[test]
fn a_note_cannot_lead_to_a_protected_place() {
    let pc = Pc::new(HOME);
    pc.world.write(r"Programs\Probe\probe.exe", "x");
    let shelf = pc.shelf();
    pc.put(&shelf, &pc.only()).unwrap();
    let written = |path: &str| text(&pc.world.base.join(path)).replace('\\', r"\\");
    let note = pc.world.read(r"shelf\0\note.json");
    assert!(note.contains(&written(HOME)));
    pc.world.write(r"shelf\0\note.json", &note.replace(&written(HOME), &written(r"Documents\Probe")));
    assert!(matches!(shelf.back(0), Err(Error::Refused(_))));
    assert!(!pc.world.exists(r"Documents\Probe"));
}
