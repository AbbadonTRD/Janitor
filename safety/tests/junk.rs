//! Only touches a folder of its own.

use janitor_safety::junk::{clean, find, Junk, Kind, Places};
use std::fs::{self, File, FileTimes};
use std::os::windows::fs::FileTimesExt;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use tempfile::TempDir;

struct World {
    _temp: TempDir,
    places: Places,
}

impl World {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let places = Places { local: temp.path().join("Local"), local_low: temp.path().join("Low"), bin: false };
        Self { _temp: temp, places }
    }

    fn file(&self, path: &str) -> PathBuf {
        let path = self.places.local.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, vec![1; 2048]).unwrap();
        path
    }

    fn find(&self, id: Kind, running: &[&str]) -> Option<Junk> {
        let running: Vec<String> = running.iter().map(|r| r.to_string()).collect();
        find(&self.places, &running).into_iter().find(|j| j.id == id)
    }
}

fn age(path: &Path, days: u64) {
    let time = SystemTime::now() - Duration::from_secs(days * 24 * 60 * 60);
    let times = FileTimes::new().set_modified(time).set_created(time).set_accessed(time);
    let mut options = File::options();
    // Folders open only with this flag, FILE_FLAG_BACKUP_SEMANTICS.
    options.write(true).custom_flags(0x0200_0000).open(path).unwrap().set_times(times).unwrap();
}

#[test]
fn temporary_files_have_to_be_old_all_together() {
    let w = World::new();
    let (old, new) = (w.file(r"Temp\old.tmp"), w.file(r"Temp\new.tmp"));
    let (mixed_old, mixed_new) = (w.file(r"Temp\mixed\old.dll"), w.file(r"Temp\mixed\new.log"));
    let deep = w.file(r"Temp\deep\a\b.tmp");
    for path in [&old, &mixed_old, &deep, &deep.parent().unwrap().into(), &w.places.local.join(r"Temp\deep")] {
        age(path, 8);
    }
    age(&w.places.local.join(r"Temp\mixed"), 8);
    let junk = w.find(Kind::Temp, &[]).unwrap();
    assert_eq!((junk.kb, junk.files, junk.usual), (4, 2, true));

    let done = clean(&w.places, &[], &[Kind::Temp]);
    assert_eq!((done.kb, done.files, done.kept), (4, 2, 0));
    assert!(!old.exists() && !w.places.local.join(r"Temp\deep").exists());
    assert!(new.exists() && mixed_old.exists() && mixed_new.exists());
}

#[test]
fn a_folder_in_use_stays_whole() {
    let w = World::new();
    let (open, other) = (w.file(r"Temp\tool\open.dll"), w.file(r"Temp\tool\other.dll"));
    for path in [&open, &other, &w.places.local.join(r"Temp\tool")] {
        age(path, 30);
    }
    let held = File::options().read(true).share_mode(1).open(&open).unwrap();
    let done = clean(&w.places, &[], &[Kind::Temp]);
    assert_eq!((done.files, done.kept), (0, 2));
    assert!(open.exists() && other.exists());
    drop(held);
}

#[test]
fn an_open_browser_keeps_its_files() {
    let w = World::new();
    let cache = w.file(r"Google\Chrome\User Data\Default\Cache\Cache_Data\f_1");
    let cookies = w.file(r"Google\Chrome\User Data\Default\Network\Cookies");
    let own = w.file(r"Google\Chrome\User Data\Default\IndexedDB\site");
    let zen = w.file(r"zen\Profiles\abc.Default\cache2\entries\1");
    let places = w.file(r"zen\Profiles\abc.Default\places.sqlite");
    let junk = w.find(Kind::BrowserCaches, &["CHROME.exe"]).unwrap();
    assert_eq!((junk.files, junk.open), (1, vec!["Chrome".to_string()]));

    clean(&w.places, &["chrome.exe".into()], &[Kind::BrowserCaches]);
    assert!(cache.exists() && !zen.exists());
    clean(&w.places, &[], &[Kind::BrowserCaches]);
    assert!(!cache.exists() && cookies.exists() && own.exists() && places.exists());
}

#[test]
fn an_updater_folder_with_anything_else_stays() {
    let w = World::new();
    let gone = [w.file(r"obsidian-updater\installer.exe"), w.file(r"obsidian-updater\pending\update.exe")];
    let stay = [
        w.file(r"my-updater\installer.exe"),
        w.file(r"my-updater\settings.json"),
        w.file(r"Updater\installer.exe"),
    ];
    assert_eq!(w.find(Kind::Updaters, &[]).unwrap().files, 2);
    clean(&w.places, &[], &[Kind::Updaters]);
    assert!(gone.iter().all(|p| !p.exists()) && stay.iter().all(|p| p.exists()));
}

#[test]
fn never_goes_through_a_link() {
    let w = World::new();
    let outside = w.places.local_low.join("mine");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("letter.txt"), "x").unwrap();
    for link in ["CrashDumps", r"D3DSCache\inner", r"Temp\link"] {
        let link = w.places.local.join(link);
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        // Junctions need no administrator rights.
        let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(&outside).output();
        assert!(made.unwrap().status.success());
    }
    assert!(find(&w.places, &[]).is_empty());
    clean(&w.places, &[], &[Kind::Temp, Kind::Crashes, Kind::Shaders]);
    assert!(outside.join("letter.txt").exists());
}

#[test]
fn only_what_was_chosen_goes() {
    let w = World::new();
    let (shader, dump) = (w.file(r"AMD\DxCache\1"), w.file(r"CrashDumps\a.dmp"));
    assert!(!w.find(Kind::Shaders, &[]).unwrap().usual);
    clean(&w.places, &[], &[Kind::Crashes]);
    assert!(shader.exists() && !dump.exists());
}

#[test]
#[ignore = "looks at the real folders, reads only"]
fn reads_the_real_places() {
    let start = std::time::Instant::now();
    for junk in find(&Places::system().unwrap(), &[]) {
        println!("{:?}: {} MB in {} files", junk.id, junk.kb / 1024, junk.files);
    }
    println!("{:?}", start.elapsed());
}
