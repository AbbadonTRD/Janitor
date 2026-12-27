//! Asks the winget of this PC. Reads only. Run with `--ignored`, it needs the network.

use janitor_core::environment::winget;
use janitor_packages::catalog::{Scope, about, entries, look, picked, search, updates};
use janitor_packages::index::{Index, place};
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

    // Decides who goes through the helper. These four stand for the ways vendors do it.
    let apps = entries(["7zip.7zip", "VideoLAN.VLC", "Discord.Discord", "Microsoft.VisualStudioCode"]).unwrap();
    let scope = |id: &str| apps.iter().find(|a| a.id == id).unwrap().scope.unwrap();
    assert_eq!(scope("7zip.7zip"), Scope::Machine);
    assert_eq!(scope("VideoLAN.VLC"), Scope::Machine);
    assert_eq!(scope("Discord.Discord"), Scope::Unknown);
    assert_eq!(scope("Microsoft.VisualStudioCode"), Scope::Unknown);

    println!("{:?}", start.elapsed());
    let found = search("inkscape").unwrap();
    assert!(
        found.iter().any(|a| a.id == "Inkscape.Inkscape"),
        "{found:?}"
    );
    assert!(look("Inkscape.Inkscape").is_ok());
    println!("{:?}", start.elapsed());
}

/// winget itself comes as a packaged app, so every PC with winget has this one.
#[test]
#[ignore = "needs winget and the network"]
fn a_packaged_app_has_the_version_that_windows_names() {
    prepare();
    let there = janitor_core::store::version("Microsoft.DesktopAppInstaller_8wekyb3d8bbwe");
    assert!(there.is_some());
    assert_eq!(look("Microsoft.AppInstaller").unwrap().0, there);
}

#[test]
#[ignore = "needs the list of winget"]
fn the_list_of_winget_has_the_picked_apps_and_finds_what_people_look_for() {
    let start = std::time::Instant::now();
    let index = Index::read(&place().unwrap()).unwrap();
    println!("{} apps in {:?}", index.len(), start.elapsed());
    assert!(index.len() > 10_000);
    let missing: Vec<_> = picked(Some(&index)).into_iter().filter(|a| a.version.is_none()).map(|a| a.id).collect();
    assert!(missing.len() < 5, "{missing:?}");
    println!("without a version: {missing:?}");
    for (query, id) in [
        ("canva", "Canva.Canva"),
        ("affinity", "Canva.Affinity"),
        ("docker", "Docker.DockerDesktop"),
        ("claude code", "Anthropic.ClaudeCode"),
        ("cursor", "Anysphere.Cursor"),
        ("zed", "ZedIndustries.Zed"),
        ("wireshark", "WiresharkFoundation.Wireshark"),
        ("winrar", "RARLab.WinRAR"),
        ("rufus", "Rufus.Rufus"),
        ("jdownloader", "AppWork.JDownloader"),
        ("affine", "ToEverything.AFFiNE"),
        ("speedtest", "Ookla.Speedtest.Desktop"),
        ("vscode", "Microsoft.VisualStudioCode"),
        ("steam", "Valve.Steam"),
        ("git", "Git.Git"),
    ] {
        let start = std::time::Instant::now();
        let (found, total) = index.search(query, 120);
        let at = found.iter().position(|a| a.id == id);
        println!("{query}: {total} hits, {id} at {at:?}, {:?}", start.elapsed());
        assert!(at.is_some_and(|at| at < 4), "{query}: {:?}", found.iter().take(5).map(|a| &a.id).collect::<Vec<_>>());
    }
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

/// Installs an app, so only on a PC that is thrown away afterwards.
#[test]
#[ignore = "installs an app of the Store"]
fn an_app_of_the_store_is_known_as_soon_as_it_is_there() {
    prepare();
    let (id, family) = ("store:9P7KNL5RWT25", "Microsoft.SysinternalsSuite_8wekyb3d8bbwe");
    let line = janitor_packages::managers::Manager::Store.command(janitor_core::run::RunKind::Install, &id[6..]).unwrap().to_string();
    // winget begins to remember what is installed with the first question.
    println!("before: {:?}, Windows {:?}\n  {}", look(id), janitor_core::store::version(family), janitor_packages::catalog::trace(id));
    assert_eq!(look(id).unwrap().0, None);
    let start = std::time::Instant::now();
    let done = std::process::Command::new(winget().unwrap()).args(line.split(' ').skip(1)).status().unwrap();
    println!("winget {:?} after {:?}", done.code(), start.elapsed());
    let mut known = None;
    for _ in 0..30 {
        let (says, has) = (look(id), janitor_core::store::version(family));
        println!("{:?}: {says:?}, Windows {has:?}\n  {}", start.elapsed(), janitor_packages::catalog::trace(id));
        if says.is_ok_and(|s| s.0.is_some()) && has.is_some() {
            known = Some(start.elapsed());
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
    println!("known: {known:?}");
    assert!(known.is_some());
}

/// Changes this account, so only on a PC that is thrown away afterwards. Needs Claude Code, Git and Node.js.
#[test]
#[ignore = "installs every skill for this account"]
fn every_skill_arrives() {
    use janitor_packages::extras::{Places, all};
    let folder = tempfile::tempdir().unwrap();
    let mut missing = vec![];
    for skill in all().iter().filter(|e| e.id.starts_with("skill:") && e.comes()) {
        let there = || skill.is_there(&Places::system().unwrap(), std::iter::empty());
        assert!(!there(), "{} is here already", skill.id);
        let start = std::time::Instant::now();
        let mut job = skill.start(Places::system().unwrap(), folder.path().join(skill.id.replace(':', "-")), there).unwrap();
        while job.exit_code().is_none() && job.look().running && start.elapsed().as_secs() < 400 {
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        println!("{}: {:?} after {:?}, there: {}", skill.id, job.exit_code(), start.elapsed(), there());
        if job.exit_code() != Some(0) || !there() {
            job.end();
            missing.push(&skill.id);
        }
    }
    assert!(missing.is_empty(), "{missing:?}");
}
