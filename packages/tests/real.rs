//! Asks the winget of this PC. Reads only. Run with `--ignored`, it needs the network.

use janitor_core::environment::winget;
use janitor_packages::catalog::{Scope, about, look, picked, search, updates};
use janitor_packages::window::Window;

/// Without this file next to the program the first call fails with 0x80073D54.
fn prepare() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let name = "Microsoft.Management.Deployment.winmd";
        let folder = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();
        std::fs::copy(format!("winmd/{name}"), folder.join(name)).unwrap();
    });
}

#[test]
#[ignore = "needs winget and the network"]
fn reads_updates_and_finds_apps() {
    prepare();
    let start = std::time::Instant::now();
    let updates = updates().unwrap();
    println!("{:?}", start.elapsed());
    println!(
        "updates: {}, with keys: {}",
        updates.len(),
        updates.iter().filter(|u| !u.keys.is_empty()).count()
    );
    assert!(updates.iter().all(|u| !u.id.is_empty() && !u.to.is_empty()));
    // winget knows it for each. If this fails it has a new word for it, and the helper is left out.
    assert!(updates.iter().all(|u| u.scope != Scope::Unknown), "{updates:?}");

    let apps = picked().unwrap();
    assert_eq!(apps.len(), 40);
    let missing: Vec<_> = apps
        .iter()
        .filter(|a| a.version.is_none())
        .map(|a| &a.id)
        .collect();
    println!(
        "installed: {}, without a version: {missing:?}",
        apps.iter().filter(|a| a.installed.is_some()).count()
    );
    assert!(missing.len() < 5);
    // Decides who goes through the helper. These four stand for the ways vendors do it.
    let scope = |id: &str| apps.iter().find(|a| a.id == id).unwrap().scope;
    assert_eq!(scope("7zip.7zip"), Scope::Machine);
    assert_eq!(scope("VideoLAN.VLC"), Scope::Machine);
    assert_eq!(scope("Discord.Discord"), Scope::Unknown);
    assert_eq!(scope("Microsoft.VisualStudioCode"), Scope::Unknown);
    println!("for the whole PC: {}", apps.iter().filter(|a| a.scope == Scope::Machine).count());

    println!("{:?}", start.elapsed());
    let found = search("inkscape").unwrap();
    assert!(
        found.iter().any(|a| a.id == "Inkscape.Inkscape"),
        "{found:?}"
    );
    assert!(look("Inkscape.Inkscape").is_ok());
    println!("{:?}", start.elapsed());
}

#[test]
#[ignore = "needs winget and the network"]
fn describes_an_app() {
    prepare();
    let start = std::time::Instant::now();
    let app = about("VideoLAN.VLC").unwrap().unwrap();
    println!("{:?} {app:?}", start.elapsed());
    assert!(app.text.is_some() && app.homepage.unwrap().starts_with("https://"));
    let again = std::time::Instant::now();
    about("Git.Git").unwrap().unwrap();
    println!("the next one: {:?}", again.elapsed());
    assert!(about("No.Such.App.Anywhere").unwrap().is_none());
}

/// Only asks winget about packages, out of sight.
#[test]
#[ignore = "needs winget and the network"]
fn the_real_winget_answers_in_the_window() {
    let folder = tempfile::tempdir().unwrap();
    let window = Window::new(winget().unwrap(), folder.path().join("queue")).unwrap();
    let code = |line: &str| {
        let mut job = window.start(line).unwrap();
        let start = std::time::Instant::now();
        while job.exit_code().is_none() {
            assert!(job.look().running && start.elapsed().as_secs() < 40);
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        println!(
            "{line}: {:X?} after {:?}, brought to the front: {}",
            job.exit_code(),
            start.elapsed(),
            job.show()
        );
        job.exit_code().unwrap()
    };
    assert_eq!(code("show --id Git.Git --exact --source winget"), 0);
    assert_eq!(
        code("show --id No.Such.App --exact --source winget"),
        0x8A15_0014
    );
    window.finish();
    std::thread::sleep(std::time::Duration::from_secs(6));
}

/// Updates run in a window nobody sees. Its progress has to be readable there too. Installs nothing.
#[test]
#[ignore = "downloads one small installer into a temp folder"]
fn progress_is_seen_out_of_sight_and_ending_leaves_nothing_behind() {
    let folder = tempfile::tempdir().unwrap();
    let line = |to: &str| {
        format!(
            "download --id Git.Git --exact --source winget --disable-interactivity \
             --accept-source-agreements --accept-package-agreements --download-directory {}",
            folder.path().join(to).display()
        )
    };
    let queue = Window::new(winget().unwrap(), folder.path().join("queue")).unwrap();
    let job = queue.start(&line("whole")).unwrap();
    let start = std::time::Instant::now();
    let mut seen = Vec::new();
    while job.exit_code().is_none() {
        let live = job.live();
        if seen.last() != Some(&live) {
            println!("{:?} {live:?}", start.elapsed());
            seen.push(live);
        }
        assert!(start.elapsed().as_secs() < 100);
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    println!("code {:X?} after {:?}", job.exit_code(), start.elapsed());
    let loading = |l: &Option<janitor_core::run::Live>| l.is_some_and(|l| l.step == janitor_core::run::Step::Downloading);
    assert!(seen.iter().any(loading), "no progress");

    let mut job = queue.start(&line("half")).unwrap();
    while !loading(&job.live()) {
        assert!(job.exit_code().is_none(), "too fast to be ended");
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    job.end();
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert!(!job.look().running);
    let left = janitor_removal::process::processes();
    let left: Vec<_> = left.iter().filter(|p| p.name.eq_ignore_ascii_case("winget.exe")).map(|p| p.id).collect();
    println!("winget still running: {left:?}");
    assert!(left.is_empty());
}
