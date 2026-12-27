//! Both sides look who is on the other end.

use janitor_core::model::ProgramId;
use janitor_core::run::{Live, RestorePoint, Step};
use janitor_helper::client::Helper;
use janitor_helper::order::{Chore, Keeping, Refusal};
use janitor_helper::pipe::{connect, is_name, is_program, Listener, Process};
use janitor_helper::serve::{serve, Life, Work};
use janitor_helper::trust;
use janitor_removal::flow::Job;
use janitor_removal::process::{Look, LOST};
use janitor_removal::system::Administrator;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_secs(5);

#[test]
fn a_stranger_is_turned_away() {
    let listener = Listener::new().unwrap();
    let name = listener.name().to_string();
    let stranger = connect(&name, &|_| true).unwrap();
    // This process is connected and stays, but another one was expected.
    assert!(listener.accept(4, &|| true, Duration::from_millis(200)).is_err());
    drop(stranger);
}

/// One that is quicker than the helper takes nothing away from it.
#[test]
fn a_stranger_does_not_stop_the_right_one() {
    let listener = Listener::new().unwrap();
    let name = listener.name().to_string();
    let ask = format!("$p = New-Object IO.Pipes.NamedPipeClientStream '.','{name}'; $p.Connect(5000); 'in'; Start-Sleep 20");
    let mut stranger =
        Command::new("powershell").args(["-NoProfile", "-Command", &ask]).stdout(Stdio::piped()).spawn().unwrap();
    let mut said = String::new();
    BufReader::new(stranger.stdout.as_mut().unwrap()).read_line(&mut said).unwrap();
    assert_eq!(said.trim(), "in");
    assert!(connect(&name, &|_| true).is_err());
    let right = std::thread::spawn(move || loop {
        if let Ok(line) = connect(&name, &|_| true) {
            return line;
        }
        std::thread::sleep(Duration::from_millis(5));
    });
    let line = listener.accept(std::process::id(), &|| true, WAIT);
    let _ = stranger.kill();
    let _ = stranger.wait();
    assert!(line.is_ok(), "{line:?}");
    drop(right.join().unwrap());
}

#[test]
fn the_end_of_janitor_is_noticed() {
    let shell = Path::new(r"C:\Windows\System32\ping.exe");
    let mut other = Command::new(shell).args(["-n", "30", "127.0.0.1"]).stdout(Stdio::null()).spawn().unwrap();
    assert!(Process::of(other.id(), Path::new(r"C:\Windows\System32\janitor.exe")).is_none());
    let held = Process::of(other.id(), shell).unwrap();
    let waiting = std::thread::spawn(move || held.wait());
    std::thread::sleep(Duration::from_millis(100));
    assert!(!waiting.is_finished());
    other.kill().unwrap();
    other.wait().unwrap();
    waiting.join().unwrap();
}

#[test]
fn the_helper_only_talks_to_janitor() {
    let listener = Listener::new().unwrap();
    assert!(connect(listener.name(), &|_| false).is_err());

    let me = std::env::current_exe().unwrap();
    assert!(is_program(std::process::id(), &me));
    assert!(!is_program(std::process::id(), &me.with_file_name("janitor.exe")));
    assert!(!is_program(0, &me) && !is_program(4, &me));
}

#[test]
fn there_is_exactly_one_connection() {
    let listener = Listener::new().unwrap();
    let first = connect(listener.name(), &|_| true).unwrap();
    assert!(connect(listener.name(), &|_| true).is_err());
    let name = listener.name().to_string();
    let _line = listener.accept(std::process::id(), &|| true, WAIT).unwrap();
    assert!(connect(&name, &|_| true).is_err());
    drop(first);
}

#[test]
fn waiting_ends() {
    let start = Instant::now();
    assert!(Listener::new().unwrap().accept(4, &|| true, Duration::from_millis(50)).is_err());
    // The helper ended before it said anything.
    assert!(Listener::new().unwrap().accept(4, &|| false, WAIT).is_err());
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn names_lead_nowhere_else() {
    assert!(is_name(Listener::new().unwrap().name()));
    for bad in ["", "janitor-", r"..\x", r"\\server\pipe\x", "janitor-0123456789abcdef0123456789abcdeg", "docker"] {
        assert!(!is_name(bad), "{bad}");
        assert!(connect(bad, &|_| true).is_err());
    }
}

struct Fake;
struct Running(bool);

impl Work for Fake {
    fn remove(&self, id: &ProgramId) -> Result<Box<dyn Job>, Refusal> {
        if id.name == "Mine" { Ok(Box::new(Running(true))) } else { Err(Refusal::NotMine(janitor_helper::order::Because::File)) }
    }
    fn window(&self, id: &ProgramId) -> Result<Box<dyn Job>, Refusal> {
        self.remove(id)
    }
    fn install(&self, id: &str) -> Result<Box<dyn Job>, Refusal> {
        self.update(id)
    }
    fn choco(&self, what: Chore, name: &str) -> Result<Box<dyn Job>, Refusal> {
        if (what, name) == (Chore::Update, "git") { Ok(Box::new(Running(true))) } else { self.update(name) }
    }
    fn update(&self, _: &str) -> Result<Box<dyn Job>, Refusal> {
        Err(Refusal::Windows(-2147024891))
    }
    fn free(&self, id: &ProgramId) -> bool {
        id.name == "Mine"
    }
    fn keep(&self, backup: i64, _: &Keeping) -> Result<(), String> {
        if backup == 5 { Ok(()) } else { Err("locked:a.dll".into()) }
    }
    fn point(&self) -> RestorePoint {
        RestorePoint::Made
    }
}

impl Job for Running {
    fn look(&mut self) -> Look {
        Look { running: self.0, idle: Duration::from_millis(1500), window: true }
    }
    fn exit_code(&self) -> Option<u32> {
        (!self.0).then_some(7)
    }
    fn show(&self) -> bool {
        true
    }
    fn end(&mut self) {
        self.0 = false;
    }
    fn live(&self) -> Option<Live> {
        Some(Live { step: Step::Installing, done_kb: 1, total_kb: 2 })
    }
    fn said(&self) -> Option<String> {
        Some("The server is not there".into())
    }
}

#[test]
fn the_app_sees_a_job_as_if_it_were_its_own() {
    let listener = Listener::new().unwrap();
    let name = listener.name().to_string();
    let other = std::thread::spawn(move || {
        let mut line = connect(&name, &|_| true).unwrap();
        let _ = serve(&mut line, &Fake, &Life::new(WAIT, WAIT));
    });
    let helper = Helper::over(listener.accept(std::process::id(), &|| true, WAIT).unwrap());
    let id = |name: &str| format!("hklm64:{name}").parse::<ProgramId>().unwrap();

    assert!(matches!(helper.remove(&id("Mine")), Err(Refusal::Late)));
    assert!(helper.begin());
    assert!(matches!(helper.remove(&id("Other")), Err(Refusal::NotMine(_))));
    // The app hears that it has to do this one itself.
    assert!(Administrator::window(&helper, &id("Other")).is_none());
    assert!(Administrator::window(&helper, &id("Mine")).unwrap().unwrap().look().running);
    assert!(matches!(helper.update("A.A"), Err(Refusal::Windows(-2147024891))));
    assert!(matches!(helper.install("A.A"), Err(Refusal::Windows(-2147024891))));
    let mut job = helper.remove(&id("Mine")).unwrap();
    assert_eq!(job.look(), Look { running: true, idle: Duration::from_millis(1500), window: true });
    assert_eq!((job.exit_code(), job.live().unwrap().step), (None, Step::Installing));
    assert!(job.show());
    job.end();
    assert!(!job.look().running);
    assert_eq!(job.exit_code(), Some(7));
    drop(job);
    // Only what is over has a reason.
    let mut job = helper.choco(Chore::Update, "git").unwrap();
    job.look();
    assert_eq!(job.said(), None);
    job.end();
    job.look();
    assert_eq!(job.said().as_deref(), Some("The server is not there"));
    drop(job);
    assert!(matches!(helper.choco(Chore::Install, "git"), Err(Refusal::Windows(_))));
    // Dropped while it still runs, and the next one starts all the same.
    drop(helper.remove(&id("Mine")).unwrap());
    drop(helper.remove(&id("Mine")).unwrap());
    assert!(helper.free(&id("Mine")) && !helper.free(&id("Other")));
    assert_eq!(helper.keep(5, Keeping::Forget), Ok(()));
    assert_eq!(helper.keep(6, Keeping::Forget), Err("locked:a.dll".into()));
    assert_eq!(helper.point(), RestorePoint::Made);
    helper.end();

    // Once the helper is gone, a job is over and says why.
    assert!(helper.begin());
    let mut job = helper.remove(&id("Mine")).unwrap();
    helper.close();
    other.join().unwrap();
    assert!(!job.look().running);
    assert_eq!(job.exit_code(), Some(LOST));
    assert!(!helper.begin());
    assert_eq!(helper.keep(5, Keeping::Forget), Err("helperLost".into()));
    assert_eq!(helper.point(), RestorePoint::Failed);
}

/// The real program, without a question of Windows. Without rights it does nothing, and with them it still
/// refuses, because any account could swap it where it lies here.
#[test]
fn from_here_it_does_nothing() {
    let listener = Listener::new().unwrap();
    let program = Path::new(env!("CARGO_BIN_EXE_janitor-helper"));
    let mut child = Command::new(program).arg(listener.name()).spawn().unwrap();
    let expected = if trust::is_administrator() { 3 } else { 2 };
    assert_eq!(child.wait().unwrap().code(), Some(expected));
    assert!(listener.accept(child.id(), &|| false, WAIT).is_err());
}
