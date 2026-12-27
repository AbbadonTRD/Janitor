//! One run from the backup to the last look. Knows nothing about windows of our own and nothing
//! about administrator rights, both come from outside.

use crate::plan::{by_hand, groups, needs_helper, step, Group, Step, Windows};
use crate::process::{start_note, Look, StartError, LOST};
use janitor_core::model::{Program, ProgramId, Removal};
use janitor_core::run::{Answer, Guide, ItemState, Live, RestorePoint, Run, RunItem, RunKind, RunPhase, Step as Doing};
use janitor_core::size::folder_kb;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

const RESTART: [u32; 2] = [3010, 1641];
const INSTALLER_BUSY: u32 = 1618;
/// Somebody said no, to Windows Installer or to Windows.
const SAID_NO: [u32; 2] = [1602, 1223];

/// A started uninstaller.
pub trait Job {
    fn look(&mut self) -> Look;
    fn exit_code(&self) -> Option<u32>;
    fn show(&self) -> bool;
    fn end(&mut self);
    /// How far it is, if anybody can tell.
    fn live(&self) -> Option<Live> {
        None
    }
    /// What it said last, once it failed. In its own words, without anything about the person.
    fn said(&self) -> Option<String> {
        None
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum State {
    Gone,
    There(Box<Program>),
    /// Windows did not let us look. Never counts as gone.
    Unknown,
}

/// What a run does to this PC, replaceable in tests.
pub trait World {
    /// Reads the program again, never from memory.
    fn state(&self, id: &ProgramId) -> State;
    /// The same with a look into the uninstaller. Not while that works, it could keep it from deleting itself.
    fn closely(&self, id: &ProgramId) -> State {
        self.state(id)
    }
    fn everything(&self) -> Vec<(ProgramId, String)>;
    /// Saves and verifies. Returns the ones that failed with a code. `step` gets the program and how many of
    /// its bytes are copied.
    fn save(
        &self,
        run: &Run,
        programs: &[Program],
        step: &mut dyn FnMut(&ProgramId, u64, u64),
    ) -> Result<Vec<(ProgramId, String)>, String>;
    /// The folder that belongs to this program alone.
    fn folder(&self, _program: &Program) -> Option<PathBuf> {
        None
    }
    /// Removes a saved entry whose program is gone.
    fn clear_entry(&self, run: &Run, program: &Program) -> Result<(), String>;
    fn start(&self, program: &Program, step: &Step) -> Result<Box<dyn Job>, StartError>;
    /// Whether Windows would ask the person before this starts.
    fn asks(&self, _program: &Program, _step: &Step) -> bool {
        true
    }
    /// Makes room where others hold files of this program. True if something was in the way and is not any more.
    fn free(&self, _program: &Program) -> bool {
        false
    }
    /// Label of the button in Steam, if its language is known.
    fn steam_button(&self) -> Option<String>;
    fn may_use_helper(&self) -> bool;
    /// An extra on top of our own backup. `None` if nobody here may make one.
    fn restore_point(&self) -> Option<RestorePoint> {
        None
    }
}

pub struct Timing {
    pub poll: Duration,
    /// How long an entry may take to disappear.
    pub settle: Duration,
    pub busy: Duration,
    /// Replaces the patience of every step.
    pub patience: Option<Duration>,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            poll: Duration::from_millis(200),
            settle: Duration::from_secs(10),
            busy: Duration::from_secs(15),
            patience: None,
        }
    }
}

pub fn new_run(id: i64, at: String, programs: &[Program]) -> Run {
    let item = |p: &Program| RunItem {
        id: p.id.to_string(),
        name: p.name.clone(),
        removal: Some(p.removal),
        state: ItemState::Waiting,
        from: p.version.clone(),
        to: None,
        note: None,
    };
    Run { at, phase: RunPhase::Backup, ..Run::new(id, RunKind::Remove, programs.iter().map(item).collect()) }
}

/// After a crash or a power cut: looks what really happened. Never goes on by itself.
pub fn recover(mut run: Run, state: &dyn Fn(&ProgramId) -> State) -> Run {
    for item in &mut run.items {
        if !matches!(item.state, ItemState::Waiting | ItemState::Running | ItemState::StillThere) {
            continue;
        }
        let gone = item.id.parse().is_ok_and(|id| state(&id) == State::Gone);
        item.state = if gone { ItemState::Done } else { ItemState::Skipped };
        item.note = (!gone).then(|| "interrupted".into());
    }
    run.phase = RunPhase::Done;
    run.current = None;
    run.guide = None;
    run.live = None;
    run.pausing = false;
    run
}

pub struct Flow<'a> {
    pub world: &'a dyn World,
    pub windows: &'a Windows,
    pub timing: Timing,
    pub answers: &'a Receiver<Answer>,
    /// Gets every change before the step it belongs to happens.
    pub report: &'a mut dyn FnMut(&Run),
}

enum End {
    /// All of its processes ended, with the code of the first.
    Ended(Option<u32>),
    /// The person did not want to wait any longer.
    GivenUp,
}

impl Flow<'_> {
    pub fn remove(mut self, mut run: Run, programs: &[Program]) -> Run {
        let before = self.world.everything();
        (self.report)(&run);

        // Everything may have changed since the list was read.
        let mut fresh: Vec<Program> = programs.to_vec();
        for (i, program) in fresh.iter_mut().enumerate() {
            match self.world.closely(&program.id) {
                State::Gone => set(&mut run, i, ItemState::Done, Some("alreadyGone")),
                State::Unknown => set(&mut run, i, ItemState::Failed, Some("unreadable")),
                State::There(now) if now.name != program.name => {
                    set(&mut run, i, ItemState::Failed, Some("changed"))
                }
                State::There(now) => {
                    *program = *now;
                    if let Err(refusal) = step(program) {
                        set(&mut run, i, ItemState::Failed, Some(refusal.code()));
                    } else if needs_helper(program) && !self.world.may_use_helper() {
                        set(&mut run, i, ItemState::Failed, Some("needsSetup"));
                    }
                }
            }
        }
        let programs = fresh;

        let open = |run: &Run| -> Vec<usize> {
            (0..programs.len()).filter(|&i| run.items[i].state == ItemState::Waiting).collect()
        };
        let wanted: Vec<Program> = open(&run).into_iter().map(|i| programs[i].clone()).collect();
        if wanted.is_empty() {
            return self.finish(run, RunPhase::Done);
        }
        let mut shown = run.clone();
        let mut last = Instant::now();
        let saved = self.world.save(&run, &wanted, &mut |id, done, total| {
            let current = programs.iter().position(|p| p.id == *id);
            if current == shown.current && last.elapsed() < Duration::from_millis(150) {
                return;
            }
            last = Instant::now();
            shown.current = current;
            shown.live = Some(Live { step: Doing::Saving, done_kb: done / 1024, total_kb: total.div_ceil(1024) });
            (self.report)(&shown);
        });
        match saved {
            Ok(failed) => {
                for (id, note) in failed {
                    if let Some(i) = programs.iter().position(|p| p.id == id) {
                        set(&mut run, i, ItemState::NotSaved, Some(&note));
                    }
                }
            }
            Err(note) => {
                for i in open(&run) {
                    set(&mut run, i, ItemState::NotSaved, Some(&note));
                }
            }
        }
        let saved = open(&run);
        if saved.is_empty() {
            return self.finish(run, RunPhase::NothingSaved);
        }
        run.backup = Some(run.id);
        if !self.restore_point(&mut run) {
            for i in open(&run) {
                set(&mut run, i, ItemState::Skipped, Some("stopped"));
            }
            return self.finish(run, RunPhase::Done);
        }
        run.phase = RunPhase::Working;
        (self.report)(&run);

        let list: Vec<Program> = saved.iter().map(|&i| programs[i].clone()).collect();
        for mut group in groups(&list, self.windows) {
            group.members.iter_mut().for_each(|m| *m = saved[*m]);
            while let Ok(answer) = self.answers.try_recv() {
                stop(&mut run, answer);
            }
            if run.pausing {
                break;
            }
            self.group(&mut run, &programs, group);
        }
        for i in open(&run) {
            set(&mut run, i, ItemState::Skipped, Some("stopped"));
        }

        let after: Vec<ProgramId> = self.world.everything().into_iter().map(|(id, _)| id).collect();
        let asked = |id: &ProgramId| programs.iter().any(|p| p.id == *id);
        run.also_gone =
            before.into_iter().filter(|(id, _)| !after.contains(id) && !asked(id)).map(|(_, name)| name).collect();
        self.finish(run, RunPhase::Done)
    }

    /// False if the person does not want to go on without one.
    fn restore_point(&mut self, run: &mut Run) -> bool {
        if !self.world.may_use_helper() {
            return true;
        }
        run.live = Some(Live { step: Doing::Point, done_kb: 0, total_kb: 0 });
        (self.report)(run);
        run.restore_point = self.world.restore_point();
        run.live = None;
        if run.restore_point != Some(RestorePoint::Failed) {
            return true;
        }
        run.phase = RunPhase::AskNoPoint;
        (self.report)(run);
        loop {
            // If nobody can answer any more, nothing is touched.
            match self.answers.recv().unwrap_or(Answer::Cancel) {
                Answer::GoOn => return true,
                Answer::Cancel | Answer::StopAll => return false,
                _ => {}
            }
        }
    }

    fn finish(&mut self, mut run: Run, phase: RunPhase) -> Run {
        run.phase = phase;
        run.current = None;
        run.guide = None;
        run.live = None;
        run.pausing = false;
        (self.report)(&run);
        run
    }

    /// Removes the programs of one step and asks again while they are still there.
    fn group(&mut self, run: &mut Run, programs: &[Program], group: Group) {
        let mut left = group.members;
        let mut busy = 0;
        let mut freed = false;
        // The window that comes after a silent way that failed.
        let mut hand: Option<Step> = None;
        loop {
            for &i in &left {
                set(run, i, ItemState::Running, hand.as_ref().map(|_| "byHand"));
            }
            run.current = left.first().copied();
            // One that disappeared together with another keeps its own command, not a stale one.
            let program = &programs[left[0]];
            let Ok(step) = hand.clone().map_or_else(|| step(program), Ok) else { return };
            run.guide = self.guide(&step, &group.vendor, &left, programs);
            (self.report)(run);

            let end = if step == Step::Entry {
                End::Ended(None)
            } else {
                let folders = left.iter().filter_map(|&i| self.world.folder(&programs[i])).collect();
                let shrinks = Shrinks::watch(folders);
                match self.world.start(program, &step) {
                    Ok(job) => self.follow(run, job, &step, &left, programs, &group.vendor, &shrinks),
                    Err(StartError::Denied) => {
                        if self.ask(run, &left, "denied") {
                            continue;
                        }
                        return;
                    }
                    Err(StartError::Windows(e)) => {
                        let note = start_note(&e);
                        let next = by_hand(program, &step).filter(|_| note != "helperLost");
                        hand = self.open_by_hand(run, &left, program, next, &note);
                        if hand.is_some() {
                            continue;
                        }
                        return;
                    }
                }
            };
            run.guide = None;
            run.live = None;
            let code = match end {
                End::Ended(code) => code,
                End::GivenUp => {
                    for i in std::mem::take(&mut left) {
                        let gone = self.world.state(&programs[i].id) == State::Gone;
                        let (state, note) = if gone { (ItemState::Done, None) } else { (ItemState::Failed, Some("ended")) };
                        set(run, i, state, note);
                    }
                    return self.done_with_group(run);
                }
            };
            if code == Some(INSTALLER_BUSY) && busy < 3 {
                busy += 1;
                left.iter().for_each(|&i| set(run, i, ItemState::Running, Some("busy")));
                (self.report)(run);
                std::thread::sleep(self.timing.busy);
                continue;
            }
            self.settle(run, &mut left, programs, &step, code);
            if left.is_empty() {
                return self.done_with_group(run);
            }
            let note = match code {
                Some(INSTALLER_BUSY) => "installerBusy".into(),
                Some(LOST) => "helperLost".into(),
                Some(code) if code != 0 => format!("exit:{code}"),
                _ => "noEffect".into(),
            };
            if step.has_window() {
                if !self.ask(run, &left, &note) {
                    return;
                }
                continue;
            }
            let failed = !code.is_some_and(|c| SAID_NO.contains(&c) || [INSTALLER_BUSY, LOST].contains(&c));
            if failed && !freed && step != Step::Entry {
                freed = true;
                if self.world.free(program) {
                    continue;
                }
            }
            hand = self.open_by_hand(run, &left, program, by_hand(program, &step).filter(|_| failed), &note);
            if hand.is_none() {
                return;
            }
        }
    }

    /// Gives `next` back if it may open. By itself only without another question of Windows, one per run is enough.
    /// Otherwise the person decides. Without a next way this is the end of it.
    fn open_by_hand(&mut self, run: &mut Run, left: &[usize], program: &Program, next: Option<Step>, note: &str) -> Option<Step> {
        let Some(next) = next else {
            left.iter().for_each(|&i| set(run, i, ItemState::Failed, Some(note)));
            self.done_with_group(run);
            return None;
        };
        let may = !self.world.asks(program, &next) || self.ask(run, left, &format!("byHand:{note}"));
        may.then_some(next)
    }

    fn done_with_group(&mut self, run: &mut Run) {
        run.guide = None;
        run.current = None;
        (self.report)(run);
    }

    fn guide(&self, step: &Step, vendor: &str, left: &[usize], programs: &[Program]) -> Option<Guide> {
        step.has_window().then(|| Guide {
            vendor: vendor.into(),
            button: matches!(step, Step::Steam { .. }).then(|| self.world.steam_button()).flatten(),
            quiet: false,
            window: true,
            covers: left.iter().map(|&i| programs[i].name.clone()).collect(),
        })
    }

    /// Waits for the end of the uninstaller and passes on what the person clicks.
    #[allow(clippy::too_many_arguments)]
    fn follow(
        &mut self,
        run: &mut Run,
        mut job: Box<dyn Job>,
        step: &Step,
        left: &[usize],
        programs: &[Program],
        vendor: &str,
        shrinks: &Shrinks,
    ) -> End {
        let guide = run.guide.clone();
        let mut waiting_since = Instant::now();
        let mut looked = Instant::now();
        let mut gone = false;
        loop {
            let look = job.look();
            if !look.running {
                return End::Ended(job.exit_code());
            }
            // Some leave a helper process behind that never ends.
            if looked.elapsed() >= Duration::from_secs(1) {
                looked = Instant::now();
                gone = left.iter().all(|&i| self.world.state(&programs[i].id) == State::Gone);
            }
            let live = shrinks.live();
            if live.is_some() && live != run.live {
                run.live = live;
                (self.report)(run);
            }
            let asleep = !look.window && look.idle >= Duration::from_secs(5);
            if gone && (asleep || matches!(step, Step::Steam { .. })) {
                return End::Ended(job.exit_code());
            }
            let patience = self.timing.patience.unwrap_or(step.patience(look.window));
            let quiet = look.idle.min(waiting_since.elapsed()) >= patience;
            if quiet != run.guide.as_ref().is_some_and(|g| g.quiet) {
                run.guide = if quiet {
                    let names = || left.iter().map(|&i| programs[i].name.clone()).collect();
                    let known = guide.clone();
                    let known = known.unwrap_or_else(|| Guide {
                        vendor: vendor.into(),
                        button: None,
                        quiet,
                        window: look.window,
                        covers: names(),
                    });
                    Some(Guide { quiet, window: look.window, ..known })
                } else {
                    guide.clone()
                };
                (self.report)(run);
            }
            match self.answers.recv_timeout(self.timing.poll) {
                Ok(Answer::ShowWindow) => {
                    job.show();
                }
                Ok(Answer::Wait) => waiting_since = Instant::now(),
                Ok(answer @ (Answer::EndAndGoOn | Answer::Cancel)) => {
                    stop(run, answer);
                    job.end();
                    return End::GivenUp;
                }
                Ok(answer) => {
                    if stop(run, answer) {
                        (self.report)(run);
                    }
                }
                // Without an app that asks, the run still ends properly.
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => std::thread::sleep(self.timing.poll),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            }
        }
    }

    /// The exit code never decides alone. What is gone leaves `left`.
    fn settle(&mut self, run: &mut Run, left: &mut Vec<usize>, programs: &[Program], step: &Step, code: Option<u32>) {
        let restart = code.is_some_and(|c| RESTART.contains(&c));
        let start = Instant::now();
        let bare = *step == Step::Entry;
        let look = |id: &ProgramId| if bare { self.world.closely(id) } else { self.world.state(id) };
        loop {
            let over = start.elapsed() >= self.timing.settle;
            left.retain(|&i| match look(&programs[i].id) {
                State::Gone => {
                    set(run, i, if restart { ItemState::Restart } else { ItemState::Done }, None);
                    false
                }
                // Some take their own file first and their entry last, so that has time until the end.
                State::There(now)
                    if now.removal == Removal::EntryOnly
                        || now.removal == Removal::NoUninstaller && !restart && (bare || over) =>
                {
                    let note = if bare && now.removal == Removal::NoUninstaller { "noUninstaller" } else { "entry" };
                    match self.world.clear_entry(run, &now) {
                        Ok(()) => set(run, i, ItemState::Done, Some(note)),
                        Err(note) => set(run, i, ItemState::Failed, Some(&note)),
                    }
                    false
                }
                State::There(_) if restart => {
                    set(run, i, ItemState::Restart, None);
                    false
                }
                _ => true,
            });
            if left.is_empty() || over {
                return;
            }
            std::thread::sleep(self.timing.poll);
        }
    }

    /// «… is still there.» True if its window should open again.
    fn ask(&mut self, run: &mut Run, left: &[usize], note: &str) -> bool {
        left.iter().for_each(|&i| set(run, i, ItemState::StillThere, Some(note)));
        run.guide = None;
        run.current = left.first().copied();
        (self.report)(run);
        loop {
            // If nobody can answer any more, nothing else is touched.
            match self.answers.recv().unwrap_or(Answer::StopAll) {
                Answer::Again => return true,
                Answer::Skip => break,
                Answer::StopAll | Answer::Cancel => {
                    run.pausing = true;
                    break;
                }
                Answer::Pause => run.pausing = true,
                _ => {}
            }
        }
        let note = note.strip_prefix("byHand:").unwrap_or(note);
        left.iter().for_each(|&i| set(run, i, ItemState::Skipped, Some(note)));
        self.done_with_group(run);
        false
    }
}

/// Looks at the folders of the programs while they are removed. In its own thread, because a large game takes
/// longer to add up than an answer of the person may wait.
struct Shrinks {
    stop: Arc<AtomicBool>,
    /// At the beginning and now, in kB.
    sizes: Arc<Mutex<Option<(u64, u64)>>>,
}

impl Shrinks {
    fn watch(folders: Vec<PathBuf>) -> Self {
        let this = Self { stop: Arc::default(), sizes: Arc::default() };
        if folders.is_empty() {
            return this;
        }
        let (stop, sizes) = (this.stop.clone(), this.sizes.clone());
        std::thread::spawn(move || loop {
            let start = Instant::now();
            let now = folders.iter().filter_map(|f| folder_kb(f, &stop)).sum();
            if stop.load(Ordering::Relaxed) {
                return;
            }
            {
                let mut sizes = sizes.lock().unwrap_or_else(PoisonError::into_inner);
                let first = sizes.map_or(now, |(first, _)| first);
                *sizes = Some((first, now));
            }
            // Never more than a fifth of the time goes into looking.
            let rest = Duration::from_millis(400).max(start.elapsed() * 4);
            let until = Instant::now() + rest;
            while Instant::now() < until {
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        });
        this
    }

    fn live(&self) -> Option<Live> {
        let sizes = *self.sizes.lock().unwrap_or_else(PoisonError::into_inner);
        let (first, now) = sizes.filter(|(first, _)| *first > 0)?;
        Some(Live { step: Doing::Removing, done_kb: first.saturating_sub(now), total_kb: first })
    }
}

impl Drop for Shrinks {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn stop(run: &mut Run, answer: Answer) -> bool {
    let stop = matches!(answer, Answer::Pause | Answer::StopAll | Answer::Cancel);
    run.pausing |= stop;
    stop
}

fn set(run: &mut Run, i: usize, state: ItemState, note: Option<&str>) {
    run.items[i].state = state;
    run.items[i].note = note.map(str::to_string);
}
