//! Updates and installs packages one after the other.

use crate::catalog::Scope;
use crate::codes::{may_be_held, note, outcome, Outcome};
use crate::extras;
use crate::managers::Manager;
use crate::version::{self, is_unknown};
use janitor_core::run::{Answer, Guide, ItemState, Live, Run, RunItem, RunKind, RunPhase, Step};
use janitor_removal::flow::{Job, Timing};
use janitor_removal::plan::ASKS;
use janitor_removal::process::{start_note, StartError};
use std::path::{Path, PathBuf};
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
    /// The installer shows its own window, and the person answers it.
    pub shown: bool,
}

/// Only what winget itself allows in ids, so that none becomes a switch, a path or a second word. It never goes
/// through a command prompt, where a few of these signs would mean something.
pub fn is_id(text: &str) -> bool {
    // These turn the direction of the text around or are not to be seen, so that an id looks like another one.
    let hidden = |c: char| matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}');
    let quote = |c: char| matches!(c, '"' | '\u{201c}'..='\u{201f}');
    !text.is_empty()
        && text.chars().count() <= 128
        && !text.starts_with(['-', '/', '@'])
        && !text.chars().any(|c| c.is_whitespace() || c.is_control() || hidden(c) || quote(c) || r"\/:*?<>|".contains(c))
}

/// `exact` names the scope, the second attempt lets winget choose.
pub fn arguments(kind: RunKind, p: &Package, exact: bool) -> Option<String> {
    // The Store is a second source of winget.
    if let Some((Manager::Store, name)) = Manager::of(&p.id) {
        return Manager::Store.command(kind, name).map(|c| c.arguments);
    }
    let verb = match kind {
        RunKind::Update => "upgrade",
        RunKind::Install => "install",
        // Programs go through their own uninstaller, with a backup first.
        RunKind::Remove | RunKind::Restore | RunKind::Uninstall => return None,
    };
    if !is_id(&p.id) {
        return None;
    }
    let how = if p.shown { "--interactive" } else { "--silent --disable-interactivity" };
    let mut line = format!(
        "{verb} --id {} --exact --source winget {how} --accept-source-agreements --accept-package-agreements",
        p.id
    );
    // Without it winget refuses every program that does not name its version.
    if kind == RunKind::Update {
        line += " --include-unknown";
    }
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
    /// Moves files that other programs have open out of the way. True if there were any.
    fn free(&self, _: &Package, _administrator: bool) -> bool {
        false
    }
    /// Whether it is open itself.
    fn runs(&self, _: &Package) -> bool {
        false
    }
    /// Whether nothing of it is installed any more.
    fn gone(&self, _: &Package) -> bool {
        false
    }
    /// Where it belongs, for the few installers that have to be told.
    fn folder(&self, _: RunKind, _: &Package) -> Option<PathBuf> {
        None
    }
    /// Loads the list of winget again.
    fn refresh(&self) -> Option<Box<dyn Job>> {
        None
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
/// never travel there. An installer that is shown asks Windows itself, and one question is enough.
pub fn for_helper(p: &Package) -> bool {
    p.scope == Scope::Machine && p.location.is_none() && !p.shown
}

/// A folder for an app that has none yet, where Windows expects it: for everybody or for this account.
pub fn own_folder(name: &str, scope: Scope) -> Option<PathBuf> {
    let clean: String = name.chars().filter(|c| !c.is_control() && !r#"<>:"/\|?*"#.contains(*c)).collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean = clean.trim_matches(['.', ' ']);
    let base = match scope {
        Scope::Machine => PathBuf::from(std::env::var_os("ProgramFiles")?),
        _ => Path::new(&std::env::var_os("LOCALAPPDATA")?).join("Programs"),
    };
    (!clean.is_empty()).then(|| base.join(clean))
}

/// Loads the list of winget again.
pub const REFRESH: &str = "source update --name winget --disable-interactivity";
/// So many times a download that broke off is tried again.
const AGAIN: u32 = 3;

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
    /// What winget or another tool returned, and what that one said.
    Code(u32, Option<String>),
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
            let (state, note) = self.whole(&mut run, i, package);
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

    /// Some installers take the old version away before they fail. Nothing is left to update then, but the new
    /// version can still be installed.
    fn whole(&mut self, run: &mut Run, i: usize, package: &Package) -> (ItemState, Option<String>) {
        let first = self.one(run, i, package, run.kind);
        let ended = matches!(first.1.as_deref(), Some("ended" | "goesOn"));
        let other = Manager::of(&package.id).is_some();
        if run.kind != RunKind::Update || first.0 != ItemState::Failed || ended || other || !self.world.gone(package) {
            return first;
        }
        self.tell(run, i, Some("instead"));
        match self.one(run, i, package, RunKind::Install) {
            done @ (ItemState::Done | ItemState::Restart, _) => done,
            (state, _) => (state, Some("oldGone".into())),
        }
    }

    /// A package of another manager. Its tool knows no installers, scopes or files that others hold.
    fn other(&mut self, run: &mut Run, i: usize, package: &Package, manager: Manager, name: &str) -> (ItemState, Option<String>) {
        let failed = |note: String| (ItemState::Failed, Some(note));
        let Some(command) = manager.command(run.kind, name) else { return failed("noCommand".into()) };
        // Only it keeps its packages where nobody else may write.
        let administrator = manager == Manager::Choco;
        if administrator && !self.world.has_helper() {
            return failed("needsHelper".into());
        }
        let line = command.to_string();
        let mut again = 0;
        loop {
            let attempt = Attempt { kind: run.kind, package, exact: true, administrator, arguments: &line };
            let job = match self.world.start(&attempt) {
                Ok(job) => job,
                Err(StartError::Denied) => return failed("denied".into()),
                Err(StartError::Windows(e)) => return failed(start_note(&e)),
            };
            let (code, said) = match self.follow(run, job, package) {
                End::Code(code, said) => (code, said),
                End::Stopped { rest_too, goes_on } => return ended(rest_too, goes_on),
            };
            run.live = None;
            match outcome(code) {
                Outcome::Done => {
                    run.live = Some(Live { step: Step::Checking, done_kb: 0, total_kb: 0 });
                    (self.report)(run);
                    return self.check_other(run.kind, package);
                }
                Outcome::Restart => return (ItemState::Restart, None),
                Outcome::Offline if again < AGAIN => {
                    again += 1;
                    if self.cancelled_while_waiting(run, i, "again", self.timing.busy / 3 * again) {
                        return (ItemState::Skipped, Some("cancelled".into()));
                    }
                }
                Outcome::Offline => return failed("offline".into()),
                Outcome::Lost => return failed("helperLost".into()),
                // PowerShell does not replace a module with one that somebody else has signed.
                _ if said.as_deref().is_some_and(|line| line.starts_with("Authenticode issuer")) => return failed("signer".into()),
                _ => return failed(said.map_or("tool".into(), |line| format!("said:{line}"))),
            }
        }
    }

    fn check_other(&self, kind: RunKind, package: &Package) -> (ItemState, Option<String>) {
        let same = |a: &str, b: &Option<String>| b.as_deref().is_some_and(|b| version::same(a, b));
        let start = Instant::now();
        loop {
            let good = match (kind, self.world.look(&package.id)) {
                (_, Err(_)) => return (ItemState::Done, Some("notChecked".into())),
                (RunKind::Uninstall, Ok((there, _))) => there.is_none(),
                // Somebody else may have been faster, and then it is the new one already.
                (RunKind::Update, Ok((Some(there), _))) => !same(&there, &package.from) || same(&there, &package.to),
                (_, Ok((there, _))) => there.is_some() && kind == RunKind::Install,
            };
            if good {
                return (ItemState::Done, None);
            }
            if start.elapsed() >= self.timing.settle {
                return (ItemState::Failed, Some("noEffect".into()));
            }
            std::thread::sleep(self.timing.poll.max(Duration::from_millis(20)));
        }
    }

    fn one(&mut self, run: &mut Run, i: usize, package: &Package, kind: RunKind) -> (ItemState, Option<String>) {
        if let Some((manager, name)) = Manager::of(&package.id).filter(|(m, _)| *m != Manager::Store) {
            return self.other(run, i, package, manager, name);
        }
        let failed = |note: String| (ItemState::Failed, Some(note));
        // Every way out has an end, so all of them together have one too.
        let (mut busy, mut again, mut fresh, mut freed, mut exact) = (0, 0, false, false, true);
        // Straight from its maker, winget and the helper know nothing about it.
        let extra = kind == RunKind::Install && extras::find(&package.id).is_some();
        let helper = self.world.has_helper() && !package.shown && !extra;
        let mut administrator = helper && for_helper(package);
        let mut swapped = false;
        let mut placed: Option<Package> = None;
        // Before the installer begins, some start it again at the end.
        let open = kind == RunKind::Update && self.world.runs(package);
        let before = if kind == RunKind::Install && !extra { self.world.everything() } else { vec![] };
        loop {
            let wanted = placed.as_ref().unwrap_or(package);
            let line = match arguments(kind, wanted, exact) {
                Some(line) => line,
                None if extra => String::new(),
                None => return failed("noCommand".into()),
            };
            let job = match self.world.start(&Attempt { kind, package: wanted, exact, administrator, arguments: &line }) {
                Ok(job) => job,
                Err(StartError::Denied) => return failed("denied".into()),
                Err(StartError::Windows(e)) => return failed(start_note(&e)),
            };
            let end = self.follow(run, job, package);
            run.live = None;
            let code = match end {
                End::Code(code, _) => code,
                End::Stopped { rest_too, goes_on } => return ended(rest_too, goes_on),
            };
            match outcome(code) {
                // Its page shows how to do it by hand.
                Outcome::Installer if extra => return failed("github".into()),
                Outcome::Busy if busy < 3 => {
                    busy += 1;
                    if self.cancelled_while_waiting(run, i, "busy", self.timing.busy) {
                        return (ItemState::Skipped, Some("cancelled".into()));
                    }
                }
                Outcome::Offline if again < AGAIN => {
                    again += 1;
                    // Five seconds, ten, fifteen: a router that starts anew needs a moment.
                    if self.cancelled_while_waiting(run, i, "again", self.timing.busy / 3 * again) {
                        return (ItemState::Skipped, Some("cancelled".into()));
                    }
                }
                // The maker has put another file there, and the list may already know about it.
                Outcome::Source | Outcome::WrongHash | Outcome::FileGone if !fresh => {
                    fresh = true;
                    self.tell(run, i, Some("refresh"));
                    if let Some(job) = (!extra).then(|| self.world.refresh()).flatten() {
                        if let End::Stopped { rest_too, goes_on } = self.follow(run, job, package) {
                            return ended(rest_too, goes_on);
                        }
                    }
                    self.tell(run, i, None);
                }
                // Half of its files would stay the old ones.
                _ if may_be_held(code) && !freed && open && self.world.runs(package) => return failed(format!("open:{code:08X}")),
                Outcome::Installer | Outcome::InUse if may_be_held(code) && !freed => {
                    freed = true;
                    self.tell(run, i, Some("freeing"));
                    let could = self.world.free(package, administrator);
                    self.tell(run, i, None);
                    if !could {
                        return failed(self.held(code, package));
                    }
                }
                // What an app needs often exists only for all accounts.
                Outcome::DoesNotFit | Outcome::NeedsOther if exact && package.scope != Scope::Unknown => {
                    // The helper only ever looks at the whole PC.
                    (exact, administrator) = (false, false);
                }
                Outcome::NeedsFolder if wanted.location.is_none() => {
                    let Some(folder) = self.world.folder(kind, package) else { return failed(note(code)) };
                    // A path never travels to the helper, so the installer asks Windows itself.
                    administrator = false;
                    placed = Some(Package { location: Some(folder.to_string_lossy().into_owned()), ..package.clone() });
                }
                // winget itself says that it is the wrong side. Once, or it would go back and forth.
                Outcome::NeedsAdministrator if helper && !administrator && !swapped && package.location.is_none() => {
                    (administrator, swapped) = (true, true);
                }
                Outcome::RefusesAdministrator if administrator && !swapped => {
                    (administrator, swapped) = (false, true);
                }
                // For what is not there yet the old version cannot be the reason.
                Outcome::DoesNotFit if kind == RunKind::Install => return failed("notForThisPc".into()),
                // Nothing to update any more: somebody was faster, often the program itself.
                Outcome::DoesNotFit if self.is_new(package) => return (ItemState::Done, None),
                Outcome::Restart => return (ItemState::Restart, None),
                Outcome::Done => {
                    run.live = Some(Live { step: Step::Checking, done_kb: 0, total_kb: 0 });
                    (self.report)(run);
                    let seen = self.check(kind, package, open);
                    // winget does not know every app again that it has just installed.
                    let unseen = seen.0 == ItemState::Failed && kind == RunKind::Install;
                    if unseen && !extra && has_come(&before, &self.world.everything(), &package.name) {
                        return (ItemState::Done, None);
                    }
                    // Some only unpack themselves there and never tell Windows.
                    return match placed.and_then(|p| p.location) {
                        Some(folder) if unseen && has_something(&folder) => {
                            (ItemState::Done, Some(format!("inFolder:{folder}")))
                        }
                        _ => seen,
                    };
                }
                _ => return failed(self.held(code, package)),
            }
        }
    }

    /// Why it failed, with the programs that may be the reason.
    fn held(&self, code: u32, package: &Package) -> String {
        let holders = if may_be_held(code) { self.world.holders(package) } else { Vec::new() };
        if holders.is_empty() { note(code) } else { format!("{}:{}", note(code), holders.join(", ")) }
    }

    /// What Janitor does between two tries. Nothing, once the next one begins.
    fn tell(&mut self, run: &mut Run, i: usize, way: Option<&str>) {
        run.live = None;
        set(run, i, ItemState::Running, way.map(str::to_string));
        (self.report)(run);
    }

    /// Something else has to end or come back first. True if the person did not want to wait for it.
    fn cancelled_while_waiting(&mut self, run: &mut Run, i: usize, why: &str, how_long: Duration) -> bool {
        self.tell(run, i, Some(why));
        let start = Instant::now();
        while let Some(left) = how_long.checked_sub(start.elapsed()) {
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
        self.tell(run, i, None);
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

    fn is_new(&self, package: &Package) -> bool {
        matches!(self.world.look(&package.id), Ok((Some(installed), None)) if package.from.as_ref() != Some(&installed))
    }

    /// winget reporting success is not enough.
    fn check(&self, kind: RunKind, package: &Package, open: bool) -> (ItemState, Option<String>) {
        let start = Instant::now();
        loop {
            let there = match self.world.look(&package.id) {
                // It names no version, neither before nor after, so nobody can see it.
                Ok((Some(installed), Some(_))) if kind == RunKind::Update && is_unknown(&installed) => {
                    return (ItemState::Done, Some("notChecked".into()));
                }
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
                // A packaged app only changes once nobody uses it, and winget does not say so.
                let open = open && self.world.runs(package);
                return (ItemState::Failed, Some(if open { "open:0" } else { "noEffect" }.into()));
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
                return End::Code(code, job.said());
            }
            if !look.running {
                return End::Code(u32::MAX, job.said());
            }
            let live = job.live();
            if live.is_some() && live != run.live {
                run.live = live;
                (self.report)(run);
            }
            // An installer that is shown waits for the person from the beginning on, and nobody hurries them.
            let patience = if look.window { patience.min(ASKS) } else { patience };
            let quiet = !package.shown && look.idle.min(since.elapsed()) >= patience;
            let guide = (quiet || package.shown && installs(run, look.window)).then(|| Guide {
                vendor: package.name.clone(),
                button: None,
                quiet,
                window: look.window,
                covers: vec![package.name.clone()],
            });
            if guide.is_some() != run.guide.is_some() || package.shown && guide != run.guide {
                run.guide = guide;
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

/// Whether the installer itself is at work. Before that there is nothing to answer.
fn installs(run: &Run, window: bool) -> bool {
    window || run.live.is_some_and(|live| live.step == Step::Installing)
}

/// Whether Windows has a new program of this name. What an app brings along has another one.
fn has_come(before: &[(String, String)], after: &[(String, String)], name: &str) -> bool {
    let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let own = plain(name);
    let is_new = |key: &str| !before.iter().any(|(old, _)| old == key);
    !own.is_empty() && after.iter().any(|(key, n)| is_new(key) && plain(n).contains(&own))
}

fn has_something(folder: &str) -> bool {
    std::fs::read_dir(folder).is_ok_and(|mut files| files.next().is_some())
}

/// How it stands after the person did not want it any more.
fn ended(rest_too: bool, goes_on: bool) -> (ItemState, Option<String>) {
    let state = if rest_too { ItemState::Skipped } else { ItemState::Failed };
    let note = if goes_on { "goesOn" } else if rest_too { "cancelled" } else { "ended" };
    (state, Some(note.into()))
}

fn stops(answer: Answer) -> bool {
    matches!(answer, Answer::Pause | Answer::StopAll | Answer::Cancel)
}

fn set(run: &mut Run, i: usize, state: ItemState, note: Option<String>) {
    run.items[i].state = state;
    run.items[i].note = note;
}
