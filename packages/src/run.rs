//! Updates and installs packages one after the other.

use crate::catalog::Scope;
use crate::codes::{may_be_held, note, outcome, Outcome};
use janitor_core::run::{Answer, Guide, ItemState, Live, Run, RunItem, RunKind, RunPhase, Step};
use janitor_removal::flow::{Job, Timing};
use janitor_removal::process::{start_note, StartError};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub id: String,
    pub name: String,
    pub from: Option<String>,
    pub to: Option<String>,
    pub scope: Scope,
    pub location: Option<String>,
}

/// Only what winget itself uses in ids. Everything else could become a switch.
pub fn is_id(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 128
        && !text.starts_with('-')
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'+'))
}

/// `exact` names the scope, the second attempt lets winget choose.
pub fn arguments(kind: RunKind, p: &Package, exact: bool) -> Option<String> {
    if !is_id(&p.id) {
        return None;
    }
    let verb = if kind == RunKind::Update { "upgrade" } else { "install" };
    let mut line = format!(
        "{verb} --id {} --exact --source winget --silent --disable-interactivity \
         --accept-source-agreements --accept-package-agreements",
        p.id
    );
    if exact {
        match p.scope {
            Scope::User => line += " --scope user",
            Scope::Machine => line += " --scope machine",
            Scope::Unknown => {}
        }
    }
    if let Some(folder) = p.location.as_deref().filter(|l| !l.contains('"')) {
        line += &format!(" --location \"{}\"", folder.trim_end_matches('\\'));
    }
    Some(line)
}

/// One go at one package.
#[derive(Debug, Clone, Copy)]
pub struct Attempt<'a> {
    pub kind: RunKind,
    pub package: &'a Package,
    pub exact: bool,
    /// With administrator rights, through the helper.
    pub administrator: bool,
    /// For the app itself. The helper makes its own.
    pub arguments: &'a str,
}

/// Replaceable in tests.
pub trait World {
    fn start(&self, attempt: &Attempt) -> Result<Box<dyn Job>, StartError>;
    /// Whether anything can start with administrator rights at all.
    fn has_helper(&self) -> bool {
        false
    }
    /// Programs that have files of this one open.
    fn holders(&self, _: &Package) -> Vec<String> {
        Vec::new()
    }
    /// Installed version and the newer one that is still offered.
    fn look(&self, id: &str) -> Result<(Option<String>, Option<String>), String>;
    fn everything(&self) -> Vec<(String, String)>;
}

pub struct Flow<'a> {
    pub world: &'a dyn World,
    pub timing: Timing,
    pub answers: &'a Receiver<Answer>,
    pub report: &'a mut dyn FnMut(&Run),
}

pub fn new_run(id: i64, at: String, kind: RunKind, packages: &[Package]) -> Run {
    let item = |p: &Package| RunItem {
        id: p.id.clone(),
        name: p.name.clone(),
        removal: None,
        state: ItemState::Waiting,
        from: p.from.clone(),
        to: p.to.clone(),
        note: None,
    };
    Run {
        at,
        phase: RunPhase::Working,
        ..Run::new(id, kind, packages.iter().map(item).collect())
    }
}

/// What is or will be there for the whole PC goes through the helper. A folder of its own is a path, and those
/// never travel there.
pub fn for_helper(p: &Package) -> bool {
    p.scope == Scope::Machine && p.location.is_none()
}

/// Names of what is missing afterwards and has no successor.
pub fn also_gone(before: Vec<(String, String)>, after: &[(String, String)], packages: &[Package]) -> Vec<String> {
    let version = |word: &&str| !word.trim_start_matches('v').starts_with(|c: char| c.is_ascii_digit());
    let plain = |name: &str| name.split_whitespace().filter(version).collect::<Vec<_>>().join(" ");
    let gone = |(key, name): &&(String, String)| {
        // An update often gets a new key, and some have their version in the name. That is no loss.
        let follows = |(k, n): &(String, String)| {
            k == key || n == name || (plain(n) == plain(name) && !before.iter().any(|(old, _)| old == k))
        };
        !after.iter().any(follows) && !packages.iter().any(|p| p.name == *name)
    };
    before.iter().filter(gone).map(|(_, name)| name.clone()).collect()
}

enum End {
    /// What winget returned.
    Code(u32),
    /// The person did not want it any more.
    Stopped { rest_too: bool, goes_on: bool },
}

impl Flow<'_> {
    pub fn go(mut self, mut run: Run, packages: &[Package]) -> Run {
        let before = self.world.everything();
        (self.report)(&run);
        for (i, package) in packages.iter().enumerate() {
            while let Ok(answer) = self.answers.try_recv() {
                run.pausing |= stops(answer);
            }
            if run.pausing {
                set(&mut run, i, ItemState::Skipped, Some("stopped".into()));
                continue;
            }
            run.current = Some(i);
            set(&mut run, i, ItemState::Running, None);
            (self.report)(&run);
            let (state, note) = self.one(&mut run, i, package);
            set(&mut run, i, state, note);
            run.guide = None;
            run.live = None;
            (self.report)(&run);
        }
        let after = self.world.everything();
        run.also_gone = also_gone(before, &after, packages);
        run.phase = RunPhase::Done;
        run.current = None;
        run.pausing = false;
        (self.report)(&run);
        run
    }

    fn one(&mut self, run: &mut Run, i: usize, package: &Package) -> (ItemState, Option<String>) {
        let failed = |note: String| (ItemState::Failed, Some(note));
        let (mut busy, mut exact) = (0, true);
        let helper = self.world.has_helper();
        let mut administrator = helper && for_helper(package);
        let mut swapped = false;
        loop {
            let Some(line) = arguments(run.kind, package, exact) else {
                return failed("noCommand".into());
            };
            let job = match self.world.start(&Attempt { kind: run.kind, package, exact, administrator, arguments: &line }) {
                Ok(job) => job,
                Err(StartError::Denied) => return failed("denied".into()),
                Err(StartError::Windows(e)) => return failed(start_note(&e)),
            };
            let end = self.follow(run, job, package);
            run.live = None;
            let code = match end {
                End::Code(code) => code,
                End::Stopped { rest_too, goes_on } => {
                    let state = if rest_too { ItemState::Skipped } else { ItemState::Failed };
                    let note = if goes_on { "goesOn" } else if rest_too { "cancelled" } else { "ended" };
                    return (state, Some(note.into()));
                }
            };
            match outcome(code) {
                Outcome::Busy if busy < 3 => {
                    busy += 1;
                    set(run, i, ItemState::Running, Some("busy".into()));
                    (self.report)(run);
                    if self.cancelled_while_waiting(run) {
                        return (ItemState::Skipped, Some("cancelled".into()));
                    }
                }
                // What an app needs often exists only for all accounts.
                Outcome::DoesNotFit | Outcome::NeedsOther if exact && package.scope != Scope::Unknown => {
                    // The helper only ever looks at the whole PC.
                    (exact, administrator) = (false, false);
                }
                // winget itself says that it is the wrong side. Once, or it would go back and forth.
                Outcome::NeedsAdministrator if helper && !administrator && !swapped && package.location.is_none() => {
                    (administrator, swapped) = (true, true);
                }
                Outcome::RefusesAdministrator if administrator && !swapped => {
                    (administrator, swapped) = (false, true);
                }
                Outcome::Restart => return (ItemState::Restart, None),
                Outcome::Done => {
                    run.live = Some(Live { step: Step::Checking, done_kb: 0, total_kb: 0 });
                    (self.report)(run);
                    return self.check(run.kind, package);
                }
                _ => {
                    let holders = if may_be_held(code) { self.world.holders(package) } else { Vec::new() };
                    return failed(if holders.is_empty() { note(code) } else { format!("{}:{}", note(code), holders.join(", ")) });
                }
            }
        }
    }

    /// Another installation has to end first. True if the person did not want to wait for it.
    fn cancelled_while_waiting(&mut self, run: &mut Run) -> bool {
        let start = Instant::now();
        while let Some(left) = self.timing.busy.checked_sub(start.elapsed()) {
            match self.answers.recv_timeout(left) {
                Ok(Answer::Cancel | Answer::EndAndGoOn) => {
                    run.pausing = true;
                    return true;
                }
                Ok(answer) if stops(answer) => {
                    run.pausing = true;
                    (self.report)(run);
                }
                Ok(_) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => std::thread::sleep(left),
            }
        }
        false
    }

    /// Ends it and looks whether that worked. An installer with administrator rights goes on.
    fn stop(&self, job: &mut dyn Job, rest_too: bool) -> End {
        job.end();
        let start = Instant::now();
        loop {
            let goes_on = job.look().running;
            if !goes_on || start.elapsed() >= self.timing.settle.min(Duration::from_secs(2)) {
                return End::Stopped { rest_too, goes_on };
            }
            std::thread::sleep(self.timing.poll.min(Duration::from_millis(50)));
        }
    }

    /// winget reporting success is not enough.
    fn check(&self, kind: RunKind, package: &Package) -> (ItemState, Option<String>) {
        let start = Instant::now();
        loop {
            let there = match self.world.look(&package.id) {
                Ok((installed, newer)) if kind == RunKind::Update => {
                    newer.is_none() || (installed.is_some() && installed != package.from)
                }
                Ok((installed, _)) => installed.is_some(),
                Err(_) => return (ItemState::Done, Some("notChecked".into())),
            };
            if there {
                return (ItemState::Done, None);
            }
            if start.elapsed() >= self.timing.settle {
                return (ItemState::Failed, Some("noEffect".into()));
            }
            std::thread::sleep(self.timing.poll.max(Duration::from_millis(20)));
        }
    }

    fn follow(&mut self, run: &mut Run, mut job: Box<dyn Job>, package: &Package) -> End {
        // A download without progress is rare, an installer that waits for someone is not.
        let patience = self.timing.patience.unwrap_or(Duration::from_secs(180));
        let mut since = Instant::now();
        loop {
            let look = job.look();
            if let Some(code) = job.exit_code() {
                return End::Code(code);
            }
            if !look.running {
                return End::Code(u32::MAX);
            }
            let live = job.live();
            if live.is_some() && live != run.live {
                run.live = live;
                (self.report)(run);
            }
            let quiet = look.idle.min(since.elapsed()) >= patience;
            if quiet != run.guide.is_some() {
                run.guide = quiet.then(|| Guide {
                    vendor: package.name.clone(),
                    button: None,
                    quiet: true,
                    window: look.window,
                    covers: vec![package.name.clone()],
                });
                (self.report)(run);
            }
            match self.answers.recv_timeout(self.timing.poll) {
                Ok(Answer::ShowWindow) => {
                    job.show();
                }
                Ok(Answer::Wait) => since = Instant::now(),
                Ok(Answer::EndAndGoOn) => return self.stop(&mut *job, false),
                Ok(Answer::Cancel) => {
                    run.pausing = true;
                    return self.stop(&mut *job, true);
                }
                Ok(answer) => {
                    if stops(answer) {
                        run.pausing = true;
                        (self.report)(run);
                    }
                }
                Err(RecvTimeoutError::Disconnected) => std::thread::sleep(self.timing.poll),
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }
}

fn stops(answer: Answer) -> bool {
    matches!(answer, Answer::Pause | Answer::StopAll | Answer::Cancel)
}

fn set(run: &mut Run, i: usize, state: ItemState, note: Option<String>) {
    run.items[i].state = state;
    run.items[i].note = note;
}
