//! A batch file plays winget. Nothing is installed.

use janitor_packages::codes::{outcome, Outcome};
use janitor_core::run::{Live, Step};
use janitor_packages::window::{read_screen, Window};
use janitor_removal::flow::Job;
use std::time::{Duration, Instant};

fn window(folder: &std::path::Path) -> Window {
    let winget = folder.join("it's winget.cmd");
    // Repeats what it got and ends with a code that winget really uses.
    std::fs::write(&winget, "@echo %*>>\"%~dp0got.txt\"\r\n@if \"%3\"==\"Bad.App\" exit /b -1978335189\r\n@if \"%3\"==\"Slow.App\" ping -n 30 127.0.0.1 >nul\r\n@if \"%3\"==\"Big.App\" (echo Downloading & echo   ####  5.20 MB / 9.30 MB & ping -n 3 127.0.0.1 >nul & echo   ########  9.30 MB / 9.30 MB & echo Starting & ping -n 3 127.0.0.1 >nul)\r\n@exit /b 0\r\n").unwrap();
    Window::new(winget.to_str().unwrap().into(), folder.join("queue"))
    .unwrap()
}

fn code(window: &Window, line: &str) -> u32 {
    let mut job = window.start(line).unwrap();
    let start = Instant::now();
    loop {
        if let Some(code) = job.exit_code() {
            return code;
        }
        assert!(job.look().running, "the window ended");
        assert!(start.elapsed() < Duration::from_secs(20), "no answer");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn one_window_for_all_apps() {
    let folder = tempfile::tempdir().unwrap();
    let window = window(folder.path());
    assert_eq!(code(&window, "install --id Good.App --exact"), 0);
    assert_eq!(code(&window, "install --id Bad.App --exact"), 0x8A15_002B);
    let got = std::fs::read_to_string(folder.path().join("got.txt")).unwrap();
    assert_eq!(
        got.lines().collect::<Vec<_>>(),
        [
            "install --id Good.App --exact",
            "install --id Bad.App --exact"
        ]
    );
    window.finish();
}

fn wait(job: &mut dyn Job, mut until: impl FnMut(&mut dyn Job) -> bool) {
    let start = Instant::now();
    while !until(job) {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "nothing happened"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_window_the_person_closed_is_not_opened_again() {
    let folder = tempfile::tempdir().unwrap();
    let window = window(folder.path());
    let mut job = window.start("install --id Slow.App").unwrap();
    let got = folder.path().join("got.txt");
    wait(&mut *job, |_| got.is_file());
    window.close_like_a_person();
    wait(&mut *job, |job| job.exit_code().is_some());
    assert_eq!(outcome(job.exit_code().unwrap()), Outcome::Cancelled);
    let next = window.start("install --id Good.App").unwrap();
    assert_eq!(outcome(next.exit_code().unwrap()), Outcome::Cancelled);
    assert_eq!(std::fs::read_to_string(got).unwrap().lines().count(), 1);
}

#[test]
fn ending_one_app_goes_on_with_the_next_in_a_new_window() {
    let folder = tempfile::tempdir().unwrap();
    let window = window(folder.path());
    let mut job = window.start("install --id Slow.App").unwrap();
    let got = folder.path().join("got.txt");
    wait(&mut *job, |_| got.is_file());
    job.end();
    assert_eq!(code(&window, "install --id Good.App"), 0);
    window.finish();
}

#[test]
fn the_window_tells_how_far_the_download_is() {
    let folder = tempfile::tempdir().unwrap();
    let window = window(folder.path());
    let mut job = window.start("install --id Big.App").unwrap();
    let mut seen: Vec<Live> = Vec::new();
    wait(&mut *job, |job| {
        if let Some(live) = job.live().filter(|l| seen.last() != Some(l)) {
            seen.push(live);
        }
        job.exit_code().is_some()
    });
    let half = Live { step: Step::Downloading, done_kb: 5325, total_kb: 9523 };
    let full = Live { step: Step::Installing, done_kb: 9523, total_kb: 9523 };
    assert!(seen.contains(&half), "{seen:?}");
    assert_eq!(seen.last(), Some(&full), "{seen:?}");
    // The next app does not start with the numbers of this one.
    let job = window.start("install --id Good.App").unwrap();
    assert_ne!(job.live(), Some(full));
}

#[test]
fn only_what_stands_below_the_last_command_counts() {
    let live = |step, done_kb, total_kb| Some(Live { step, done_kb, total_kb });
    let old = "> winget install --id A.A\n  ###  2 MB / 2 MB\nok\n";
    // Not complete: somebody is still writing.
    assert_eq!(read_screen(old), None);
    assert_eq!(read_screen(&format!("{old}> winget install --id B.B\nFound\n#")), live(Step::Preparing, 0, 0));
    assert_eq!(read_screen("> winget install\n  ##  512 KB / 1.50 MB\n#"), live(Step::Downloading, 512, 1536));
    assert_eq!(read_screen("> winget install\n  ##  1,00 GB / 2,00 GB\n#"), live(Step::Downloading, 1 << 20, 2 << 20));
    // As winget 1.x really writes it, with both units on one line.
    let real = "> winget install\nDownloading https://a.example/A-3.6.1-64.exe\n  \u{2588}\u{2588}\u{258a}      1024 KB / 10.5 MB\n#";
    assert_eq!(read_screen(real), live(Step::Downloading, 1024, 10752));
    // Three digits before the unit get a space in front, so that all numbers are equally wide.
    let wide = "> winget upgrade\nDownloading https://a.example/A.exe\n  \u{258b}        9.00 MB /  415 MB\n#";
    assert_eq!(read_screen(wide), live(Step::Downloading, 9216, 424_960));
    let both = "> winget upgrade\n  \u{2588}\u{2588}     156 MB /  415 MB\n#";
    assert_eq!(read_screen(both), live(Step::Downloading, 159_744, 424_960));
    // A second file, for example something the app needs.
    let two = "> winget install\n ## 2 MB / 2 MB\nVerified\n # 1 MB / 4 MB\n#";
    assert_eq!(read_screen(two), live(Step::Downloading, 1024, 4096));
    // The first one is in, the second one has not begun to arrive.
    let next = "> winget install\nDownloading https://a.example/needs.exe\n ## 2 MB / 2 MB\nVerified\nDownloading https://a.example/A.exe\n \\\n#";
    assert_eq!(read_screen(next), live(Step::Downloading, 0, 0));
    assert_eq!(read_screen("> winget install\n ## 2 MB / 2 MB\n#"), live(Step::Installing, 2048, 2048));
}

/// Windows may take minutes before the first number, or the person has switched the bar of winget off.
#[test]
fn a_download_is_one_as_soon_as_its_address_stands_there() {
    let live = |step| Some(Live { step, done_kb: 0, total_kb: 0 });
    let found = "> winget upgrade --id A.A\nFound A [A.A] Version 2\n";
    assert_eq!(read_screen(&format!("{found}#")), live(Step::Preparing));
    assert_eq!(read_screen(&format!("{found}Downloading https://a.example/A.exe\n  \\ \n#")), live(Step::Downloading));
    // The address of the app before does not count.
    assert_eq!(read_screen(&format!("Downloading https://a.example/A.exe\n{found}#")), live(Step::Preparing));
}

/// Nothing on the screen tells that an installer has begun, but its process does.
#[test]
fn an_installer_that_runs_is_seen_without_any_numbers() {
    let folder = tempfile::tempdir().unwrap();
    let window = window(folder.path());
    let mut job = window.start("install --id Slow.App").unwrap();
    wait(&mut *job, |job| job.look().running && job.live().is_some_and(|l| l.step == Step::Installing));
    job.end();
    wait(&mut *job, |job| !job.look().running);
}

#[test]
fn every_known_code_says_something_people_understand() {
    use janitor_packages::codes::note;
    for (code, says) in [
        (0x8A15_0104, "needsOther"),
        (0x8A15_0110, "needsOther"),
        (0x8A15_0006, "installer"),
        (0x8A15_0106, "memory"),
        (0x8A15_010F, "forbidden"),
        (0x8A15_0113, "notForThisPc"),
        (0x8A15_0114, "reinstall"),
        (0x8007_04C7, "denied"),
        (1223, "denied"),
    ] {
        assert_eq!(note(code), says, "{code:X}");
    }
}
