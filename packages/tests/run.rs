//! No test here starts winget to change something. The real tool is only asked to read.

use janitor_core::run::{Answer, ItemState, Live, Run, RunKind, Step};
use janitor_packages::catalog::Scope;
use janitor_packages::run::{also_gone, arguments, for_helper, is_id, new_run, own_folder, Attempt, Flow, Package, World};
use janitor_removal::flow::{Job, Timing};
use janitor_removal::process::{Look, StartError};
use std::cell::RefCell;
use std::sync::mpsc::channel;
use std::time::Duration;

fn package(id: &str, scope: Scope) -> Package {
    Package {
        id: id.into(),
        name: id.into(),
        from: Some("1".into()),
        to: Some("2".into()),
        scope,
        location: None,
        shown: false,
    }
}

/// The code, whether Janitor ended it, and how far it is.
struct Ended(Option<u32>, bool, Option<Live>);

/// What a tool of another manager returned and said.
struct Spoke(u32, Option<String>);

impl Job for Spoke {
    fn look(&mut self) -> Look {
        Look { running: false, idle: Duration::ZERO, window: false }
    }
    fn exit_code(&self) -> Option<u32> {
        Some(self.0)
    }
    fn show(&self) -> bool {
        false
    }
    fn end(&mut self) {}
    fn said(&self) -> Option<String> {
        self.1.clone()
    }
}

/// What is installed before and after, for packages of other managers.
#[derive(Default)]
struct Other {
    ends: RefCell<Vec<(u32, Option<&'static str>)>>,
    before: Option<&'static str>,
    after: Option<&'static str>,
    helper: bool,
    lines: RefCell<Vec<(String, bool)>>,
}

impl World for Other {
    fn start(&self, attempt: &Attempt) -> Result<Box<dyn Job>, StartError> {
        self.lines.borrow_mut().push((attempt.arguments.into(), attempt.administrator));
        let (code, said) = self.ends.borrow_mut().remove(0);
        Ok(Box::new(Spoke(code, said.map(str::to_string))))
    }
    fn has_helper(&self) -> bool {
        self.helper
    }
    fn holders(&self, _: &Package) -> Vec<String> {
        panic!("nothing of a package is in the way of others")
    }
    fn free(&self, _: &Package, _: bool) -> bool {
        panic!("nothing of a package is moved aside")
    }
    fn refresh(&self) -> Option<Box<dyn Job>> {
        panic!("the list of winget has nothing to do with it")
    }
    fn look(&self, _: &str) -> Result<(Option<String>, Option<String>), String> {
        let there = if self.lines.borrow().is_empty() { self.before } else { self.after };
        Ok((there.map(str::to_string), None))
    }
    fn everything(&self) -> Vec<(String, String)> {
        vec![]
    }
}

impl Job for Ended {
    fn look(&mut self) -> Look {
        Look {
            running: self.0.is_none() && !self.1,
            idle: Duration::from_secs(1000),
            window: false,
        }
    }
    fn exit_code(&self) -> Option<u32> {
        self.0
    }
    fn show(&self) -> bool {
        false
    }
    fn end(&mut self) {
        self.1 = true;
    }
    fn live(&self) -> Option<Live> {
        self.2
    }
}

#[derive(Default)]
struct Fake {
    /// Codes in the order they are returned. `None` never ends.
    codes: RefCell<Vec<Option<u32>>>,
    lines: RefCell<Vec<String>>,
    /// Whether each start had administrator rights.
    sides: RefCell<Vec<bool>>,
    helper: bool,
    /// Still offers the update afterwards.
    lies: bool,
    /// Programs that use its files.
    holders: Vec<String>,
    /// Moving the files of others out of the way works.
    frees: bool,
    freed: RefCell<Vec<bool>>,
    /// The list of winget can be loaded again.
    refreshes: bool,
    /// It is open itself.
    open: bool,
    /// It is open from the first try on.
    opens: bool,
    /// The first installer takes the old version away.
    loses: bool,
    /// It never says which version it is.
    silent: bool,
    /// Nothing in Windows says that it is there.
    nowhere: bool,
    /// The list of Windows has this one afterwards.
    arrives: Option<&'static str>,
    folder: Option<std::path::PathBuf>,
    live: Option<Live>,
}

impl World for Fake {
    fn start(&self, attempt: &Attempt) -> Result<Box<dyn Job>, StartError> {
        self.lines.borrow_mut().push(attempt.arguments.into());
        self.sides.borrow_mut().push(attempt.administrator);
        Ok(Box::new(Ended(self.codes.borrow_mut().remove(0), false, self.live)))
    }
    fn has_helper(&self) -> bool {
        self.helper
    }
    fn holders(&self, package: &Package) -> Vec<String> {
        assert_eq!(package.id, "A.A");
        self.holders.clone()
    }
    fn free(&self, _: &Package, administrator: bool) -> bool {
        self.freed.borrow_mut().push(administrator);
        self.frees
    }
    fn runs(&self, _: &Package) -> bool {
        self.open || self.opens && !self.lines.borrow().is_empty()
    }
    fn folder(&self, _: RunKind, _: &Package) -> Option<std::path::PathBuf> {
        self.folder.clone()
    }
    fn gone(&self, _: &Package) -> bool {
        self.loses
    }
    fn refresh(&self) -> Option<Box<dyn Job>> {
        self.lines.borrow_mut().push("refresh".into());
        self.refreshes.then(|| Box::new(Ended(Some(0), false, None)) as Box<dyn Job>)
    }
    fn look(&self, _: &str) -> Result<(Option<String>, Option<String>), String> {
        Ok(if self.nowhere {
            (None, None)
        } else if self.silent {
            (Some("Unknown".into()), Some("2".into()))
        } else if self.lies {
            (Some("1".into()), Some("2".into()))
        } else {
            (Some("2".into()), None)
        })
    }
    fn everything(&self) -> Vec<(String, String)> {
        let mut list = vec![("a".to_string(), "Stays".to_string())];
        if self.lines.borrow().is_empty() {
            list.push(("b".into(), "Old runtime".into()));
        } else if let Some(name) = self.arrives {
            list.push(("c".into(), name.into()));
        }
        list
    }
}

fn go(world: &dyn World, packages: &[Package], each: impl FnMut(&Run) -> Option<Answer>) -> Run {
    go_as(RunKind::Update, world, packages, each)
}

fn go_as(kind: RunKind, world: &dyn World, packages: &[Package], mut each: impl FnMut(&Run) -> Option<Answer>) -> Run {
    let (send, answers) = channel();
    let ms = Duration::from_millis;
    let flow = Flow {
        world,
        timing: Timing {
            poll: ms(5),
            settle: ms(30),
            busy: ms(1),
            patience: Some(ms(20)),
        },
        answers: &answers,
        report: &mut |run| {
            if let Some(answer) = each(run) {
                send.send(answer).unwrap();
            }
        },
    };
    flow.go(
        new_run(1, String::new(), kind, packages),
        packages,
    )
}

fn result(run: &Run) -> (ItemState, Option<&str>) {
    (run.items[0].state, run.items[0].note.as_deref())
}

#[test]
fn winget_removes_nothing_this_way() {
    for kind in [RunKind::Remove, RunKind::Restore, RunKind::Uninstall] {
        assert_eq!(arguments(kind, &package("7zip.7zip", Scope::User), true), None, "{kind:?}");
    }
}

/// Moving its files aside would leave half of it old. What helps is to close it.
#[test]
fn a_program_that_is_open_itself_is_named_as_the_reason() {
    // The code stays, in case that was not the reason after all.
    let world = Fake { open: true, frees: true, holders: vec!["A".into()], ..fake(&[0x8A150006]) };
    assert_eq!(result(&go(&world, &[package("A.A", Scope::User)], |_| None)), (ItemState::Failed, Some("open:8A150006")));
    assert!(world.freed.borrow().is_empty());
    // winget says it is done, but Windows only changes a packaged app once nobody uses it.
    let world = Fake { open: true, lies: true, ..fake(&[0]) };
    assert_eq!(result(&go(&world, &[package("A.A", Scope::User)], |_| None)), (ItemState::Failed, Some("open:0")));
    // Another reason stays the reason.
    let world = Fake { open: true, ..fake(&[0x8A150002]) };
    assert!(!result(&go(&world, &[package("A.A", Scope::User)], |_| None)).1.unwrap().starts_with("open"));
    // An installer that starts it before it fails was not kept from working by it.
    let world = Fake { opens: true, ..fake(&[0x8A150006]) };
    assert_eq!(result(&go(&world, &[package("A.A", Scope::User)], |_| None)).1, Some("installer"));
}

#[test]
fn an_update_that_lost_the_old_version_installs_the_new_one() {
    let one = [package("A.A", Scope::Machine)];
    let world = Fake { loses: true, helper: true, ..fake(&[0x8A150006, 0]) };
    let mut told = Vec::new();
    let run = go(&world, &one, |run| {
        told.extend(run.items[0].note.clone());
        None
    });
    assert_eq!(result(&run), (ItemState::Done, None));
    let lines = world.lines.borrow();
    assert!(lines[0].starts_with("upgrade --id A.A ") && lines[1].starts_with("install --id A.A "), "{lines:?}");
    assert_eq!(*world.sides.borrow(), [true, true]);
    assert!(told.contains(&"instead".to_string()));
    // If that fails too, it says that nothing is there any more.
    let world = Fake { loses: true, ..fake(&[0x8A150006, 0x8A150006]) };
    assert_eq!(result(&go(&world, &one, |_| None)), (ItemState::Failed, Some("oldGone")));
    // Somebody who ends it does not get it installed again.
    let world = Fake { loses: true, codes: RefCell::new(vec![None]), ..Default::default() };
    let run = go(&world, &one, |run| run.guide.as_ref().map(|_| Answer::EndAndGoOn));
    assert_eq!((result(&run).0, world.lines.borrow().len()), (ItemState::Failed, 1));
}

#[test]
fn what_comes_from_github_never_reaches_winget_or_the_helper() {
    let all = |note| (ItemState::Failed, Some(note));
    let one = [package("skill:superpowers", Scope::Machine)];
    let world = Fake { helper: true, ..fake(&[0]) };
    assert_eq!(result(&go_as(RunKind::Install, &world, &one, |_| None)), (ItemState::Done, None));
    assert_eq!((&world.lines.borrow()[..], &world.sides.borrow()[..]), (&[String::new()][..], &[false][..]));
    // Its page says more than any code could.
    assert_eq!(result(&go_as(RunKind::Install, &fake(&[1603]), &one, |_| None)), all("github"));
    // A file that arrived damaged comes a second time, but the list of winget has nothing to do with it.
    let world = Fake { refreshes: true, ..fake(&[0x8A15_0011; 5]) };
    assert_eq!(result(&go_as(RunKind::Install, &world, &one, |_| None)), all("hash"));
    assert_eq!(world.lines.borrow().len(), 2);
    // Anything else with such a name goes nowhere.
    let world = fake(&[]);
    assert_eq!(result(&go_as(RunKind::Install, &world, &[package("skill:unknown", Scope::User)], |_| None)), all("noCommand"));
    assert!(world.lines.borrow().is_empty());
}

#[test]
fn a_package_of_another_manager_never_goes_to_winget() {
    let one = [package("npm:cowsay", Scope::Unknown)];
    for (kind, before, after, line) in [
        (RunKind::Install, None, Some("2"), "npm install -g cowsay@latest"),
        (RunKind::Update, Some("1"), Some("2"), "npm install -g cowsay@latest"),
        (RunKind::Uninstall, Some("1"), None, "npm uninstall -g cowsay"),
    ] {
        let world = Other { before, after, helper: true, ends: RefCell::new(vec![(0, None)]), ..Default::default() };
        assert_eq!(result(&go_as(kind, &world, &one, |_| None)), (ItemState::Done, None), "{kind:?}");
        assert_eq!(*world.lines.borrow(), [(line.to_string(), false)]);
    }
    // One that Janitor cannot name, or that this manager does not do.
    for (id, kind) in [("npm:-g", RunKind::Install), ("npm:npm", RunKind::Uninstall), ("vcpkg:zlib", RunKind::Update), ("7zip.7zip", RunKind::Uninstall)] {
        let world = Other::default();
        assert_eq!(result(&go_as(kind, &world, &[package(id, Scope::Unknown)], |_| None)), (ItemState::Failed, Some("noCommand")), "{id}");
        assert!(world.lines.borrow().is_empty());
    }
}

#[test]
fn a_package_is_done_when_it_can_be_seen() {
    let one = [package("pip:cowsay", Scope::Unknown)];
    let end = |kind, after| {
        let world = Other { before: Some("1"), after, ends: RefCell::new(vec![(0, Some("all fine"))]), ..Default::default() };
        let run = go_as(kind, &world, &one, |_| None);
        (run.items[0].state, run.items[0].note.clone())
    };
    let no = (ItemState::Failed, Some("noEffect".to_string()));
    assert_eq!(end(RunKind::Uninstall, None), (ItemState::Done, None));
    assert_eq!(end(RunKind::Uninstall, Some("1")), no);
    assert_eq!(end(RunKind::Update, Some("1")), no);
    assert_eq!(end(RunKind::Update, None), no);
    assert_eq!(end(RunKind::Update, Some("3")), (ItemState::Done, None));
    assert_eq!(end(RunKind::Install, None), no);
    // Somebody was faster.
    let world = Other { after: Some("2"), ends: RefCell::new(vec![(0, None)]), ..Default::default() };
    let was = Package { from: Some("2.0".into()), to: Some("2".into()), ..package("pip:cowsay", Scope::Unknown) };
    assert_eq!(result(&go(&world, &[was], |_| None)), (ItemState::Done, None));
}

/// The code says nothing here, and it must not lead to what helps an installer.
#[test]
fn what_the_tool_said_is_the_reason() {
    let one = [package("npm:cowsay", Scope::Unknown)];
    let world = Other { before: Some("1"), after: Some("1"), helper: true, ends: RefCell::new(vec![(1603, Some("404 Not Found"))]), ..Default::default() };
    assert_eq!(result(&go(&world, &one, |_| None)), (ItemState::Failed, Some("said:404 Not Found")));
    let world = Other { ends: RefCell::new(vec![(1603, None)]), ..Default::default() };
    assert_eq!(result(&go(&world, &one, |_| None)), (ItemState::Failed, Some("tool")));
}

/// PowerShell protects against a module that somebody took over. What it says about that is far too long to read.
#[test]
fn another_signature_than_before_has_its_own_words() {
    let one = [package("ps5:PSWriteColor", Scope::Unknown)];
    let said = "Authenticode issuer 'CN=New' of the new module 'PSWriteColor' with version '1.0.7' from root certificate authority 'CN=Root' is not matching";
    let world = Other { before: Some("1"), after: Some("1"), ends: RefCell::new(vec![(1603, Some(said))]), ..Default::default() };
    assert_eq!(result(&go(&world, &one, |_| None)), (ItemState::Failed, Some("signer")));
}

#[test]
fn a_lost_connection_is_tried_again() {
    let one = [package("npm:cowsay", Scope::Unknown)];
    let lost = (0x8A15_0008, Some("ENOTFOUND"));
    let world = Other { after: Some("2"), ends: RefCell::new(vec![lost, lost, (0, None)]), ..Default::default() };
    assert_eq!(result(&go_as(RunKind::Install, &world, &one, |_| None)), (ItemState::Done, None));
    let world = Other { ends: RefCell::new(vec![lost; 9]), ..Default::default() };
    assert_eq!(result(&go_as(RunKind::Install, &world, &one, |_| None)), (ItemState::Failed, Some("offline")));
    assert_eq!(world.lines.borrow().len(), 4);
}

/// Its folder belongs to administrators, so it only works through the helper.
#[test]
fn chocolatey_goes_through_the_helper_or_not_at_all() {
    let one = [package("choco:hexyl", Scope::Unknown)];
    let world = Other { after: Some("2"), helper: true, ends: RefCell::new(vec![(3010, None)]), ..Default::default() };
    assert_eq!(result(&go_as(RunKind::Install, &world, &one, |_| None)), (ItemState::Restart, None));
    assert!(world.lines.borrow()[0].1);
    let world = Other::default();
    assert_eq!(result(&go_as(RunKind::Install, &world, &one, |_| None)), (ItemState::Failed, Some("needsHelper")));
}

#[test]
fn two_managers_with_the_same_name_are_two_things() {
    let two = [package("npm:cowsay", Scope::Unknown), package("pip:cowsay", Scope::Unknown)];
    let world = Other { after: None, before: Some("1"), ends: RefCell::new(vec![(0, None), (0, None)]), ..Default::default() };
    let run = go_as(RunKind::Uninstall, &world, &two, |_| None);
    assert!(run.items.iter().all(|i| i.state == ItemState::Done));
    let lines = world.lines.borrow();
    assert!(lines[0].0.starts_with("npm ") && lines[1].0.starts_with("python "), "{lines:?}");
}

/// The Store is a second source of winget, so everything else stays as it is there.
#[test]
fn an_app_of_the_store_comes_through_winget() {
    let line = arguments(RunKind::Install, &package("store:9NBLGGH4NNS1", Scope::Unknown), true).unwrap();
    assert!(line.starts_with("install --id 9NBLGGH4NNS1 --exact --source msstore "), "{line}");
    assert_eq!(arguments(RunKind::Update, &package("store:9NBLGGH4NNS1", Scope::Unknown), true), None);
    assert_eq!(arguments(RunKind::Install, &package("npm:cowsay", Scope::Unknown), true), None);
}

fn fake(codes: &[u32]) -> Fake {
    Fake {
        codes: RefCell::new(codes.iter().map(|c| Some(*c)).collect()),
        ..Default::default()
    }
}

#[test]
fn the_command_names_exactly_one_package() {
    let mut p = package("Git.Git", Scope::User);
    p.location = Some(r"D:\Tools\Git\".into());
    let line = arguments(RunKind::Update, &p, true).unwrap();
    assert!(line.starts_with(
        "upgrade --id Git.Git --exact --source winget --silent --disable-interactivity"
    ));
    assert!(
        line.ends_with(r#"--scope user --location "D:\Tools\Git""#),
        "{line}"
    );
    // Nobody sees the window of a new app either, so winget must not ask there.
    p.location = None;
    p.scope = Scope::Unknown;
    assert_eq!(
        arguments(RunKind::Install, &p, true).unwrap(),
        "install --id Git.Git --exact --source winget --silent --disable-interactivity \
         --accept-source-agreements --accept-package-agreements"
    );
}

#[test]
fn an_id_can_never_become_a_switch() {
    assert!(is_id("Notepad++.Notepad++"));
    // What winget itself forbids in names, and what nobody would see.
    for bad in ["", "--all", "A B", "A\"B", "A/B", "A\\B", "A:B", "A*", "A?", "A<B", "A>B", "A|B", "A\tB", "A\u{202e}B", "A\u{200b}B", "A\u{a0}B"] {
        assert!(!is_id(bad), "{bad}");
        assert_eq!(
            arguments(RunKind::Update, &package(bad, Scope::User), true),
            None
        );
    }
}

/// Real ones from December 2026. 39 of the 17 671 apps have such a name.
#[test]
fn every_name_that_winget_allows_can_be_installed() {
    for id in ["Allen&Heath.SQMixPad", "IDMComputerSolutions,Inc.UltraEdit", "NHNCorporation.Dooray!Drive", "nitichote@dev.thaikeyfix", "BRÖTJE.ProfiTool", "PicoTechnology.Picoscope.T&M"] {
        assert!(is_id(id), "{id}");
        let line = arguments(RunKind::Install, &package(id, Scope::Unknown), true).unwrap();
        assert!(line.starts_with(&format!("install --id {id} --exact ")), "{line}");
    }
}

#[test]
fn success_counts_only_when_it_is_visible() {
    let p = [package("A.A", Scope::User)];
    let run = go(&fake(&[0]), &p, |_| None);
    assert_eq!(result(&run), (ItemState::Done, None));
    assert_eq!(run.also_gone, ["Old runtime"]);
    let run = go(
        &Fake {
            lies: true,
            ..fake(&[0])
        },
        &p,
        |_| None,
    );
    assert_eq!(result(&run), (ItemState::Failed, Some("noEffect")));
}

#[test]
fn names_the_programs_that_keep_an_installer_from_its_files() {
    let p = [package("A.A", Scope::User)];
    let held = |code: u32, holders: &[&str]| {
        let world = Fake { holders: holders.iter().map(|h| h.to_string()).collect(), ..fake(&[code]) };
        result(&go(&world, &p, |_| None)).1.map(str::to_string)
    };
    // OBS says 6 to winget when others have its files open, and winget only says that the installer failed.
    for (code, note) in [(0x8A15_0006, "installer"), (1603, "installer"), (0x8A15_0101, "inUse"), (0x8A15_0103, "inUse"), (0x8A15_0111, "inUse")] {
        assert_eq!(held(code, &["Riot Client", "ollama"]), Some(format!("{note}:Riot Client, ollama")), "{code:X}");
    }
    assert_eq!(held(0x8A15_0006, &[]).as_deref(), Some("installer"));
    assert_eq!(held(0x8A15_0101, &[]).as_deref(), Some("inUse"));
    // Another reason stays the reason, whoever has them open. 0112 says that the call itself was wrong.
    assert_eq!(held(0x8A15_0105, &["Riot Client"]).as_deref(), Some("space"));
    assert_eq!(held(0x8A15_0112, &["Riot Client"]).as_deref(), Some("installer"));
}

#[test]
fn retries_end() {
    let p = [package("A.A", Scope::User)];
    let busy = fake(&[1618; 9]);
    assert_eq!(
        result(&go(&busy, &p, |_| None)),
        (ItemState::Failed, Some("installerBusy"))
    );
    assert_eq!(busy.lines.borrow().len(), 4);

    let scope = Fake { lies: true, ..fake(&[0x8A15_002B; 9]) };
    assert_eq!(
        result(&go(&scope, &p, |_| None)),
        (ItemState::Failed, Some("reinstall"))
    );
    let lines = scope.lines.borrow();
    assert!(lines.len() == 2 && lines[0].contains("--scope") && !lines[1].contains("--scope"));
}

/// Something the app needs exists only for everybody. Insisting on one account made that fail.
#[test]
fn what_an_app_needs_may_come_from_outside_its_scope() {
    for code in [0x8A15_0104, 0x8A15_0110] {
        let p = [package("A.A", Scope::User)];
        let world = fake(&[code, 0]);
        assert_eq!(result(&go(&world, &p, |_| None)), (ItemState::Done, None));
        assert!(!world.lines.borrow()[1].contains("--scope"));
        assert_eq!(result(&go(&fake(&[code; 9]), &p, |_| None)), (ItemState::Failed, Some("needsOther")));
    }
}

#[test]
fn cancelling_ends_this_one_at_once_and_leaves_the_rest() {
    let world = Fake { codes: RefCell::new(vec![None]), ..Default::default() };
    let list = [package("A.A", Scope::User), package("B.B", Scope::User)];
    let mut told = false;
    let run = go(&world, &list, |run| {
        let now = run.current.is_some() && !told;
        told |= now;
        now.then_some(Answer::Cancel)
    });
    assert_eq!(result(&run), (ItemState::Skipped, Some("cancelled")));
    assert_eq!((run.items[1].state, run.items[1].note.as_deref()), (ItemState::Skipped, Some("stopped")));
    assert_eq!(world.lines.borrow().len(), 1);
}

/// Another installation can take minutes. The person must not have to sit that out.
#[test]
fn waiting_for_another_installation_can_be_cancelled() {
    let world = fake(&[1618; 9]);
    let (send, answers) = channel();
    let packages = [package("A.A", Scope::User)];
    let flow = Flow {
        world: &world,
        timing: Timing { poll: Duration::from_millis(5), settle: Duration::ZERO, busy: Duration::from_secs(60), patience: None },
        answers: &answers,
        report: &mut |run: &Run| {
            if run.items[0].note.as_deref() == Some("busy") {
                send.send(Answer::Cancel).unwrap();
            }
        },
    };
    let start = std::time::Instant::now();
    let run = flow.go(new_run(1, String::new(), RunKind::Update, &packages), &packages);
    assert!(start.elapsed() < Duration::from_secs(5));
    assert_eq!(result(&run), (ItemState::Skipped, Some("cancelled")));
}

/// An installer with administrator rights cannot be ended by us. Saying it was would be a lie.
#[test]
fn an_installer_that_cannot_be_ended_is_told() {
    struct Stubborn;
    impl Job for Stubborn {
        fn look(&mut self) -> Look {
            Look { running: true, idle: Duration::ZERO, window: false }
        }
        fn exit_code(&self) -> Option<u32> {
            None
        }
        fn show(&self) -> bool {
            false
        }
        fn end(&mut self) {}
    }
    struct One;
    impl World for One {
        fn start(&self, _: &Attempt) -> Result<Box<dyn Job>, StartError> {
            Ok(Box::new(Stubborn))
        }
        fn look(&self, _: &str) -> Result<(Option<String>, Option<String>), String> {
            Ok((None, None))
        }
        fn everything(&self) -> Vec<(String, String)> {
            Vec::new()
        }
    }
    let (send, answers) = channel();
    send.send(Answer::GoOn).unwrap();
    let packages = [package("A.A", Scope::User)];
    let flow = Flow {
        world: &One,
        timing: Timing { poll: Duration::from_millis(5), settle: Duration::from_millis(30), busy: Duration::ZERO, patience: None },
        answers: &answers,
        report: &mut |run: &Run| {
            if run.current.is_some() {
                let _ = send.send(Answer::Cancel);
            }
        },
    };
    let run = flow.go(new_run(1, String::new(), RunKind::Update, &packages), &packages);
    assert_eq!(result(&run), (ItemState::Skipped, Some("goesOn")));
}

/// The maker often puts a new file at the old address, and the list learns about it a little later. So a
/// fresh list gets one more try. The file is checked every time, nothing ever goes around that.
#[test]
fn a_wrong_file_gets_one_more_try_with_a_fresh_list() {
    let p = [package("A.A", Scope::User)];
    let world = Fake { refreshes: true, ..fake(&[0x8A15_0011; 5]) };
    assert_eq!(result(&go(&world, &p, |_| None)), (ItemState::Failed, Some("hash")));
    let lines = world.lines.borrow();
    assert!(lines.len() == 3 && lines[1] == "refresh" && lines[0] == lines[2], "{lines:?}");
    assert!(lines.iter().all(|l| !l.contains("hash") && !l.contains("force")));

    let world = Fake { refreshes: true, ..fake(&[0x8A15_0011, 0]) };
    assert_eq!(result(&go(&world, &p, |_| None)), (ItemState::Done, None));
}

/// The network goes away for a moment, or the server of the maker has a bad minute.
#[test]
fn a_download_that_breaks_off_is_tried_again() {
    let p = [package("A.A", Scope::User)];
    let codes = [0x8A15_0008, 0x8A15_002E, 0x8A15_006D, 0x8A15_0086, 0x8A15_0107, 0x8007_2EE7, 0x8007_2EFD, 0x8019_01F7];
    for code in codes {
        let world = fake(&[code, code, 0]);
        let mut said = Vec::new();
        let run = go(&world, &p, |run| {
            said.extend(run.items[0].note.clone());
            None
        });
        assert_eq!(result(&run), (ItemState::Done, None), "{code:X}");
        assert!(said.iter().any(|n| n == "again"), "{code:X} {said:?}");
        // It ends some time.
        let world = fake(&[code; 9]);
        assert_eq!(result(&go(&world, &p, |_| None)), (ItemState::Failed, Some("offline")), "{code:X}");
        assert_eq!(world.lines.borrow().len(), 4, "{code:X}");
    }
}

/// Without its list winget finds nothing at all.
#[test]
fn a_broken_list_is_loaded_again() {
    let p = [package("A.A", Scope::User)];
    for code in [0x8A15_000B, 0x8A15_000F, 0x8A15_003B, 0x8A15_003F, 0x8A15_0044, 0x8A15_0045, 0x8A15_004B] {
        let world = Fake { refreshes: true, ..fake(&[code, 0]) };
        assert_eq!(result(&go(&world, &p, |_| None)), (ItemState::Done, None), "{code:X}");
        assert_eq!(world.lines.borrow()[1], "refresh");
        let world = Fake { refreshes: true, ..fake(&[code; 9]) };
        assert_eq!(result(&go(&world, &p, |_| None)), (ItemState::Failed, Some("source")), "{code:X}");
        assert_eq!(world.lines.borrow().len(), 3);
    }
}

/// OBS puts files into games and launchers. Its installer gives up as long as one of them is open.
#[test]
fn files_that_others_hold_are_moved_away_once() {
    let held = || vec!["Riot Client".to_string()];
    for (code, scope, helper, side) in [(0x8A15_0006, Scope::Machine, true, true), (1603, Scope::User, true, false), (0x8A15_0101, Scope::Machine, false, false)] {
        let p = [package("A.A", scope)];
        let world = Fake { frees: true, helper, holders: held(), ..fake(&[code, 0]) };
        let mut said = Vec::new();
        let run = go(&world, &p, |run| {
            said.extend(run.items[0].note.clone());
            None
        });
        assert_eq!(result(&run), (ItemState::Done, None), "{code:X}");
        assert_eq!(*world.freed.borrow(), [side], "{code:X}");
        assert!(said.iter().any(|n| n == "freeing"), "{said:?}");
        // Still no: then it says who it is, as before.
        let world = Fake { frees: true, helper, holders: held(), ..fake(&[code; 9]) };
        assert!(result(&go(&world, &p, |_| None)).1.unwrap_or_default().ends_with(":Riot Client"));
        assert_eq!((world.lines.borrow().len(), world.freed.borrow().len()), (2, 1));
    }
    // Nobody has them open, or it cannot be done: no second try for nothing.
    let world = fake(&[0x8A15_0006; 9]);
    assert_eq!(result(&go(&world, &[package("A.A", Scope::User)], |_| None)), (ItemState::Failed, Some("installer")));
    assert_eq!(world.lines.borrow().len(), 1);
    // Another reason stays the reason.
    let world = Fake { frees: true, ..fake(&[0x8A15_0105; 9]) };
    go(&world, &[package("A.A", Scope::User)], |_| None);
    assert!(world.freed.borrow().is_empty());
}

#[test]
fn all_ways_out_together_end_too() {
    let codes = [1618, 0x8A15_0008, 0x8A15_0011, 0x8A15_0006, 0x8A15_0104, 0x8A15_0008, 1618, 0x8A15_0008, 0x8A15_0008, 1618, 0x8A15_0011];
    let world = Fake { frees: true, refreshes: true, ..fake(&codes) };
    let run = go(&world, &[package("A.A", Scope::User)], |_| None);
    assert_eq!(run.items[0].state, ItemState::Failed);
    assert!(world.lines.borrow().len() <= 12);
}

/// What was tried last must not stand there while the next try is already going on.
#[test]
fn a_way_out_is_told_only_while_it_lasts() {
    let world = fake(&[1618, 0x8A15_0008, 0]);
    let mut said = Vec::new();
    go(&world, &[package("A.A", Scope::User)], |run| {
        if run.items[0].state == ItemState::Running && said.last() != Some(&run.items[0].note) {
            said.push(run.items[0].note.clone());
        }
        None
    });
    let text = |t: &str| Some(t.to_string());
    assert_eq!(said, [None, text("busy"), None, text("again"), None]);
}

/// winget says so when somebody was faster. Looking still decides.
#[test]
fn what_is_there_already_is_no_failure() {
    let p = [package("A.A", Scope::User)];
    assert_eq!(result(&go_as(RunKind::Install, &fake(&[0x8A15_0061]), &p, |_| None)), (ItemState::Done, None));
    let world = Fake { lies: true, ..fake(&[0x8A15_0061]) };
    assert_eq!(result(&go(&world, &p, |_| None)), (ItemState::Failed, Some("noEffect")));
}

/// Roblox does not write its version down. Without the switch winget refuses it, whatever else it is told.
#[test]
fn a_program_without_a_version_is_updated_too() {
    let p = Package { from: Some("Unknown".into()), ..package("A.A", Scope::User) };
    assert!(arguments(RunKind::Update, &p, true).unwrap().contains(" --include-unknown"));
    assert!(!arguments(RunKind::Install, &p, true).unwrap().contains("--include-unknown"));
    // Afterwards it is as silent as before. That is neither a failure nor a proof.
    let world = Fake { silent: true, ..fake(&[0]) };
    assert_eq!(result(&go(&world, &[p], |_| None)), (ItemState::Done, Some("notChecked")));
    // One that did name its version before has to show the new one.
    let world = Fake { lies: true, ..fake(&[0]) };
    assert_eq!(result(&go(&world, &[package("A.A", Scope::User)], |_| None)), (ItemState::Failed, Some("noEffect")));
}

/// Many programs update themselves while the list is still on the screen. Nobody has to remove anything then.
#[test]
fn one_that_was_faster_is_no_failure() {
    let p = [package("A.A", Scope::User)];
    assert_eq!(result(&go(&fake(&[0x8A15_002B; 2]), &p, |_| None)), (ItemState::Done, None));
}

/// The way it was installed has changed, or its maker wants the old one gone first.
/// Installing it again helps nobody who does not have it yet.
#[test]
fn a_new_app_without_a_fitting_installer_does_not_run_here() {
    for code in [0x8A15_002B, 0x8A15_0010] {
        let world = Fake { codes: RefCell::new(vec![Some(code), Some(code)]), ..Default::default() };
        let run = go_as(RunKind::Install, &world, &[package("A.A", Scope::User)], |_| None);
        assert_eq!(result(&run), (ItemState::Failed, Some("notForThisPc")), "{code:X}");
    }
}

#[test]
fn some_only_work_without_the_old_version() {
    for code in [0x8A15_008E, 0x8A15_0114] {
        assert_eq!(result(&go(&fake(&[code; 3]), &[package("A.A", Scope::User)], |_| None)), (ItemState::Failed, Some("reinstall")), "{code:X}");
    }
}

/// The last way out: the person sees the installer itself and can answer it.
#[test]
fn an_installer_can_be_shown() {
    let p = [Package { shown: true, ..package("A.A", Scope::Machine) }];
    let line = arguments(RunKind::Update, &p[0], true).unwrap();
    assert!(line.contains(" --interactive ") && !line.contains("silent") && !line.contains("disable-interactivity"), "{line}");
    // It asks Windows itself. Through the helper that would be a second question.
    assert!(!for_helper(&p[0]));
    let live = Some(Live { step: Step::Installing, done_kb: 0, total_kb: 0 });
    let world = Fake { helper: true, live, codes: RefCell::new(vec![None]), ..Default::default() };
    let mut guide = None;
    go(&world, &p, |run| {
        guide = guide.take().or(run.guide.clone());
        run.guide.is_some().then_some(Answer::EndAndGoOn)
    });
    let guide = guide.unwrap();
    assert!(!guide.quiet && guide.vendor == "A.A", "{guide:?}");
    assert_eq!(*world.sides.borrow(), [false]);
}

#[test]
fn a_waiting_one_can_be_ended_and_the_rest_stopped() {
    let world = Fake {
        codes: RefCell::new(vec![None]),
        ..Default::default()
    };
    let list = [package("A.A", Scope::User), package("B.B", Scope::User)];
    let mut step = 0;
    let run = go(&world, &list, |run| {
        let quiet = run.guide.as_ref().is_some_and(|g| g.quiet);
        step += usize::from(quiet || run.pausing);
        match step {
            1 if quiet && !run.pausing => Some(Answer::Pause),
            2 if run.pausing => Some(Answer::EndAndGoOn),
            _ => None,
        }
    });
    assert_eq!(result(&run), (ItemState::Failed, Some("ended")));
    assert_eq!(run.items[1].state, ItemState::Skipped);
}

struct Loading(u32);

impl Job for Loading {
    fn look(&mut self) -> Look {
        self.0 += 1;
        Look { running: true, idle: Duration::ZERO, window: false }
    }
    fn exit_code(&self) -> Option<u32> {
        (self.0 > 6).then_some(0)
    }
    fn show(&self) -> bool {
        false
    }
    fn end(&mut self) {}
    fn live(&self) -> Option<Live> {
        // Twice the same, and once nothing to be read.
        (self.0 != 3).then_some(Live { step: Step::Downloading, done_kb: u64::from(self.0 / 2), total_kb: 3 })
    }
}

struct Loads;

impl World for Loads {
    fn start(&self, _: &Attempt) -> Result<Box<dyn Job>, StartError> {
        Ok(Box::new(Loading(0)))
    }
    fn look(&self, _: &str) -> Result<(Option<String>, Option<String>), String> {
        Ok((Some("2".into()), None))
    }
    fn everything(&self) -> Vec<(String, String)> {
        Vec::new()
    }
}

#[test]
fn every_step_is_told_once_and_the_check_at_the_end_too() {
    let (_send, answers) = channel();
    let mut told: Vec<Option<Live>> = Vec::new();
    let packages = [package("A.A", Scope::User)];
    let flow = Flow {
        world: &Loads,
        timing: Timing { poll: Duration::from_millis(1), settle: Duration::ZERO, busy: Duration::ZERO, patience: None },
        answers: &answers,
        report: &mut |run| told.push(run.live),
    };
    let run = flow.go(new_run(1, String::new(), RunKind::Install, &packages), &packages);
    let steps: Vec<_> = told.iter().flatten().map(|l| (l.step, l.done_kb)).collect();
    assert_eq!(
        steps,
        [(Step::Downloading, 0), (Step::Downloading, 1), (Step::Downloading, 2), (Step::Downloading, 3), (Step::Checking, 0)]
    );
    assert_eq!(run.live, None);
}

#[test]
fn a_run_of_an_older_version_can_still_be_read() {
    let mut old = serde_json::to_value(new_run(1, String::new(), RunKind::Install, &[])).unwrap();
    old.as_object_mut().unwrap().remove("live").unwrap();
    assert_eq!(serde_json::from_value::<Run>(old).unwrap().live, None);
}

const NEEDS: u32 = 0x8A15_0019;
const REFUSES: u32 = 0x8A15_0056;

fn sides(helper: bool, codes: &[u32], package: Package) -> (Vec<bool>, Run) {
    sides_of(RunKind::Update, helper, codes, package)
}

fn sides_of(kind: RunKind, helper: bool, codes: &[u32], package: Package) -> (Vec<bool>, Run) {
    let world = Fake { helper, ..fake(codes) };
    let run = go_as(kind, &world, &[package], |_| None);
    (world.sides.into_inner(), run)
}

#[test]
fn what_is_there_for_the_whole_pc_goes_through_the_helper() {
    assert_eq!(sides(true, &[0], package("A.A", Scope::Machine)).0, [true]);
    for scope in [Scope::User, Scope::Unknown] {
        assert_eq!(sides(true, &[0], package("A.A", scope)).0, [false]);
    }
    // Without it everything stays as it was.
    assert_eq!(sides(false, &[0], package("A.A", Scope::Machine)).0, [false]);
    let own_folder = Package { location: Some(r"D:\Tools".into()), ..package("A.A", Scope::Machine) };
    assert!(!for_helper(&own_folder));
    assert_eq!(sides(true, &[NEEDS], own_folder).0, [false]);
}

#[test]
fn winget_may_send_it_to_the_other_side_once() {
    assert_eq!(sides(true, &[NEEDS, 0], package("A.A", Scope::Unknown)).0, [false, true]);
    assert_eq!(sides(true, &[REFUSES, 0], package("A.A", Scope::Machine)).0, [true, false]);
    let (sides_of, run) = sides(true, &[NEEDS, REFUSES, NEEDS], package("A.A", Scope::Unknown));
    assert_eq!((sides_of, result(&run)), (vec![false, true], (ItemState::Failed, Some("refusesAdministrator"))));
    let (sides_of, run) = sides(false, &[NEEDS], package("A.A", Scope::Unknown));
    assert_eq!((sides_of, result(&run)), (vec![false], (ItemState::Failed, Some("denied"))));
}

/// A no is a no. It must not bring up the next question.
#[test]
fn a_refusal_is_not_asked_again() {
    for code in [1223, 0x8007_04C7] {
        let (sides_of, run) = sides(true, &[code], package("A.A", Scope::Unknown));
        assert_eq!((sides_of, result(&run)), (vec![false], (ItemState::Failed, Some("denied"))));
    }
}

#[test]
fn a_lost_helper_is_told() {
    let (_, run) = sides(true, &[janitor_removal::process::LOST], package("A.A", Scope::Machine));
    assert_eq!(result(&run), (ItemState::Failed, Some("helperLost")));
}

/// Without a scope winget also takes what the account has registered for itself. Never with these rights.
#[test]
fn without_a_scope_the_rights_are_gone() {
    const DOES_NOT_FIT: u32 = 0x8A15_0010;
    assert_eq!(sides(true, &[DOES_NOT_FIT, 0], package("A.A", Scope::Machine)).0, [true, false]);
}

/// The same rules as for updates, so several new apps bring up only one question.
#[test]
fn new_apps_for_the_whole_pc_go_through_the_helper() {
    let install = |helper, codes: &[u32], scope| sides_of(RunKind::Install, helper, codes, package("A.A", scope));
    let (sides, run) = install(true, &[0], Scope::Machine);
    assert_eq!((sides, result(&run)), (vec![true], (ItemState::Done, None)));
    assert_eq!(install(true, &[0], Scope::Unknown).0, [false]);
    assert_eq!(install(false, &[0], Scope::Machine).0, [false]);
    // Some do not want these rights, and winget only finds out while it installs.
    assert_eq!(install(true, &[REFUSES, 0], Scope::Machine).0, [true, false]);
    assert_eq!(install(true, &[NEEDS, 0], Scope::Unknown).0, [false, true]);
}

/// There is no window any more that somebody could look at.
#[test]
fn a_quiet_install_does_not_promise_a_window() {
    let world = Fake { codes: RefCell::new(vec![None]), ..Default::default() };
    let mut guides = Vec::new();
    go_as(RunKind::Install, &world, &[package("A.A", Scope::Unknown)], |run| {
        let guide = run.guide.as_ref()?;
        guides.push(guide.window);
        Some(Answer::EndAndGoOn)
    });
    assert_eq!(guides.first(), Some(&false));
}

/// Without "System" nothing for the whole PC ever went through the helper.
#[test]
fn knows_both_words_for_the_whole_pc() {
    for word in ["System", "Machine", "machine"] {
        assert_eq!(Scope::from_winget(word), Scope::Machine, "{word}");
    }
    assert_eq!(Scope::from_winget("User"), Scope::User);
    assert_eq!(Scope::from_winget(""), Scope::Unknown);
}

#[test]
fn a_new_version_in_the_name_is_no_loss() {
    let list = |names: &[(&str, &str)]| names.iter().map(|(k, n)| (k.to_string(), n.to_string())).collect::<Vec<_>>();
    let gone = |before: &[(&str, &str)], after: &[(&str, &str)]| also_gone(list(before), &list(after), &[package("A.A", Scope::Machine)]);
    assert!(gone(&[("1", "Disk Map 2.9.2")], &[("2", "Disk Map 2.9.3")]).is_empty());
    assert!(gone(&[("1", "Disk Map 2.9 (x64)")], &[("2", "Disk Map 3.0 (x64)")]).is_empty());
    // Another version that was there before does not stand in for the one that went.
    assert_eq!(gone(&[("1", "Runtime 8.0"), ("2", "Runtime 9.0")], &[("2", "Runtime 9.0")]), ["Runtime 8.0"]);
    assert_eq!(gone(&[("1", "Runtime 8.0 (x86)")], &[("2", "Runtime 8.1 (x64)")]), ["Runtime 8.0 (x86)"]);
}

/// 23 of 1000 addresses in the list of winget lead to nothing (December 2026). Waiting does not bring them back.
#[test]
fn a_file_that_the_maker_took_away_is_not_a_bad_connection() {
    let p = [package("A.A", Scope::User)];
    for code in [0x8019_0194, 0x8019_019A] {
        let world = Fake { refreshes: true, ..fake(&[code, code]) };
        let mut waited = false;
        let run = go_as(RunKind::Install, &world, &p, |run| {
            waited |= run.items[0].note.as_deref() == Some("again");
            None
        });
        assert_eq!(result(&run), (ItemState::Failed, Some("fileGone")), "{code:X}");
        assert!(!waited);
        // A newer list may know the new address.
        assert_eq!(world.lines.borrow().len(), 3);
        assert_eq!(world.lines.borrow()[1], "refresh");
    }
    let world = Fake { refreshes: true, ..fake(&[0x8019_0194, 0]) };
    assert_eq!(result(&go_as(RunKind::Install, &world, &p, |_| None)), (ItemState::Done, None));
}

/// Battle.net is one of five.
#[test]
fn an_app_that_wants_to_know_its_folder_gets_one() {
    let home = tempfile::tempdir().unwrap();
    let own = home.path().join("A");
    let p = [Package { from: None, ..package("A.A", Scope::Machine) }];
    let world = Fake { helper: true, folder: Some(own.clone()), ..fake(&[0x8A15_005F, 0]) };
    let run = go_as(RunKind::Install, &world, &p, |_| None);
    assert_eq!(result(&run), (ItemState::Done, None));
    assert!(!world.lines.borrow()[0].contains("--location"));
    assert!(world.lines.borrow()[1].ends_with(&format!("--location \"{}\"", own.display())), "{:?}", world.lines);
    // A path never travels to the helper.
    assert_eq!(*world.sides.borrow(), [true, false]);
    // Without a second question about the same thing.
    let world = Fake { folder: Some(own.clone()), ..fake(&[0x8A15_005F, 0x8A15_005F]) };
    assert_eq!(result(&go_as(RunKind::Install, &world, &p, |_| None)).0, ItemState::Failed);
    // Some only unpack themselves there, and then nothing in Windows says that they are installed.
    let world = Fake { folder: Some(own.clone()), nowhere: true, ..fake(&[0x8A15_005F, 0]) };
    assert_eq!(result(&go_as(RunKind::Install, &world, &p, |_| None)), (ItemState::Failed, Some("noEffect")));
    std::fs::create_dir(&own).unwrap();
    std::fs::write(own.join("a.exe"), "").unwrap();
    let world = Fake { folder: Some(own.clone()), nowhere: true, ..fake(&[0x8A15_005F, 0]) };
    let run = go_as(RunKind::Install, &world, &p, |_| None);
    assert_eq!(result(&run), (ItemState::Done, Some(&*format!("inFolder:{}", own.display()))));
}

#[test]
fn a_folder_of_its_own_is_named_like_the_app() {
    let at = |name: &str, scope| own_folder(name, scope).unwrap().to_string_lossy().into_owned();
    assert!(at("Battle.net", Scope::Machine).ends_with(r"Program Files\Battle.net"));
    assert!(at("MAME", Scope::Unknown).ends_with(r"AppData\Local\Programs\MAME"));
    assert!(at("A: \"B\" / C?. ", Scope::User).ends_with(r"Programs\A B C"));
    for nothing in ["", "..", " . ", "???"] {
        assert_eq!(own_folder(nothing, Scope::User), None, "{nothing}");
    }
}

#[test]
fn a_new_program_with_its_name_counts_even_if_winget_does_not_know_it_again() {
    let p = [Package { name: "Sync Tool".into(), ..package("A.SyncTool", Scope::User) }];
    let ends = |arrives| {
        let world = Fake { nowhere: true, arrives, ..fake(&[0]) };
        let run = go_as(RunKind::Install, &world, &p, |_| None);
        (run.items[0].state, run.items[0].note.clone())
    };
    assert_eq!(ends(Some("SyncTool 3.1 (x64)")), (ItemState::Done, None));
    // Something it brought along does not mean that the app itself is there.
    for other in [Some("Microsoft Visual C++ 2015-2022"), Some("Sync"), Some("Stays"), None] {
        assert_eq!(ends(other), (ItemState::Failed, Some("noEffect".into())), "{other:?}");
    }
}
