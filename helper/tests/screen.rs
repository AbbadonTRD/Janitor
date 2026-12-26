//! Alone in its file: a process has one console at most, and this one gives its own away.

use janitor_core::run::{Live, Step};
use janitor_helper::screen;
use janitor_packages::window::shown;
use janitor_removal::process::Tree;
use std::time::{Duration, Instant};
use windows::Win32::System::Console::FreeConsole;

#[test]
fn what_a_program_shows_without_a_window_can_be_read() {
    // SAFETY: plain call. What the tests print goes through a pipe.
    let _ = unsafe { FreeConsole() };
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("winget.cmd");
    std::fs::write(&file, "@echo Downloading https://a.example/a.exe\r\n@echo   ####  9.00 MB /  415 MB\r\n@ping -n 30 127.0.0.1 >nul\r\n").unwrap();
    let cmd = format!(r"{}\System32\cmd.exe", std::env::var("SystemRoot").unwrap());
    let mut tree = Tree::start(&cmd, &format!("/d /c \"{}\"", file.display()), true).unwrap();
    let start = Instant::now();
    let half = Live { step: Step::Downloading, done_kb: 9216, total_kb: 424_960 };
    while screen::read(tree.id()).map(|text| shown(&text)) != Some(half) {
        assert!(start.elapsed() < Duration::from_secs(20), "{:?}", screen::read(tree.id()));
        std::thread::sleep(Duration::from_millis(50));
    }
    // Looking does not disturb it.
    assert!(tree.look().running);
    let id = tree.id();
    tree.end();
    while tree.look().running {
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(screen::read(id), None);
}
