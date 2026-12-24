use janitor_removal::process::{Look, Tree};
use std::thread::sleep;
use std::time::{Duration, Instant};
use windows_registry::CURRENT_USER;

const FAKE: &str = env!("CARGO_BIN_EXE_fake-uninstaller");

struct Entry(String);

impl Entry {
    fn new(name: &str) -> Self {
        let path = format!(r"Software\JanitorTest\process-{}-{name}", std::process::id());
        CURRENT_USER.create(&path).unwrap();
        Self(path)
    }

    fn exists(&self) -> bool {
        CURRENT_USER.open(&self.0).is_ok()
    }
}

impl Drop for Entry {
    fn drop(&mut self) {
        let _ = CURRENT_USER.remove_tree(&self.0);
    }
}

fn until(tree: &mut Tree, mut done: impl FnMut(Look) -> bool) -> Look {
    let start = Instant::now();
    loop {
        let look = tree.look();
        if done(look) {
            return look;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "took too long: {look:?}");
        sleep(Duration::from_millis(50));
    }
}

#[test]
fn waits_for_the_copy_in_the_temp_folder() {
    let entry = Entry::new("copy");
    let mut tree = Tree::start(FAKE, &format!("copies-itself {}", entry.0), true).unwrap();
    until(&mut tree, |look| !look.running);
    assert!(!entry.exists(), "ended before the copy was done");
    assert_eq!(tree.exit_code(), Some(0));
}

#[test]
fn the_exit_code_comes_from_the_first_process() {
    let entry = Entry::new("code");
    let mut tree = Tree::start(FAKE, &format!("fails {}", entry.0), true).unwrap();
    until(&mut tree, |look| !look.running);
    assert_eq!(tree.exit_code(), Some(1603));
}

#[test]
fn sees_a_window() {
    let entry = Entry::new("window");
    let mut tree = Tree::start(FAKE, &format!("window {}", entry.0), true).unwrap();
    until(&mut tree, |look| look.window);
    assert!(!until(&mut tree, |look| !look.running).window);
}

#[test]
fn a_sleeping_one_counts_as_idle_and_can_be_ended() {
    let entry = Entry::new("hangs");
    let mut tree = Tree::start(FAKE, &format!("hangs {}", entry.0), true).unwrap();
    until(&mut tree, |look| look.running && look.idle > Duration::from_secs(2));
    tree.end();
    until(&mut tree, |look| !look.running);
    assert!(entry.exists());
}

#[test]
fn a_missing_file_is_an_error() {
    assert!(Tree::start(r"C:\janitor-does-not-exist\u.exe", "", true).is_err());
}

#[test]
fn the_question_of_windows_names_its_file() {
    use janitor_removal::process::asked_about;
    assert_eq!(asked_about("tool-4.4.3-setup.exe is requesting your permission").as_deref(), Some("tool-4.4.3-setup.exe"));
    assert_eq!(asked_about("Big Tool.msi fordert Ihre Zustimmung an.").as_deref(), Some("Big Tool.msi"));
    assert_eq!(asked_about("User Account Control"), None);
}

#[test]
fn only_a_winget_of_somebody_else_is_in_the_way() {
    use janitor_removal::process::{others_install, Process};
    let p = |id, parent, name: &str| Process { id, parent, name: name.into() };
    let own = vec![p(1, 0, "janitor.exe"), p(2, 1, "powershell.exe"), p(3, 2, "winget.exe")];
    assert!(!others_install(&own, 1));
    let left = vec![p(1, 0, "janitor.exe"), p(3, 9, "winget.exe")];
    assert!(others_install(&left, 1));
    // The numbers of ended processes are used again.
    assert!(others_install(&[p(3, 4, "winget.exe"), p(4, 3, "a.exe")], 1));
}
