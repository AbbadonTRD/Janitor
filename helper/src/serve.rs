//! Answers one order after the other. Whoever is on the other end, it only does what stands here.

use crate::order::{is_keeping, program_id, read, write, Answer, Chore, Keeping, Order, Refusal};
use janitor_core::model::ProgramId;
use janitor_core::run::RestorePoint;
use janitor_packages::managers::Manager;
use janitor_packages::run::is_id;
use janitor_removal::flow::Job;
use std::io::{self, Read, Write};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// What really happens, replaceable in tests. Ids are checked before they get here.
pub trait Work {
    fn remove(&self, id: &ProgramId) -> Result<Box<dyn Job>, Refusal>;
    fn window(&self, id: &ProgramId) -> Result<Box<dyn Job>, Refusal>;
    fn update(&self, id: &str) -> Result<Box<dyn Job>, Refusal>;
    fn install(&self, id: &str) -> Result<Box<dyn Job>, Refusal>;
    fn choco(&self, what: Chore, name: &str) -> Result<Box<dyn Job>, Refusal>;
    /// Whether something was in the way of its installer and is not any more.
    fn free(&self, id: &ProgramId) -> bool;
    /// Says with a code why something stays where it is.
    fn keep(&self, backup: i64, what: &Keeping) -> Result<(), String>;
    fn point(&self) -> RestorePoint;
}

/// How long the rights last: during a run, and a while after it for another try.
pub struct Life {
    after: Duration,
    /// Nothing starts later than this, whatever the app says.
    most: Duration,
    born: Instant,
    state: Mutex<State>,
}

struct State {
    running: bool,
    since: Instant,
    /// Something that was started still runs, as far as anybody has looked.
    leaves: bool,
}

impl Life {
    pub fn new(after: Duration, most: Duration) -> Self {
        let now = Instant::now();
        Self { after, most, born: now, state: Mutex::new(State { running: false, since: now, leaves: false }) }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn over_in(&self, state: &State) -> bool {
        !state.running && (state.since.elapsed() >= self.after || self.too_old())
    }

    fn too_old(&self) -> bool {
        self.born.elapsed() >= self.most
    }

    fn may_start(&self) -> bool {
        self.state().running && !self.too_old()
    }

    fn set_leaves(&self, yes: bool) {
        self.state().leaves = yes;
    }

    /// Whether something still needs the temp folder.
    pub fn leaves(&self) -> bool {
        self.state().leaves
    }

    pub fn over(&self) -> bool {
        self.over_in(&self.state())
    }

    /// False if the time was up already.
    pub fn begin(&self) -> bool {
        let mut state = self.state();
        state.running = !self.over_in(&state);
        state.running
    }

    pub fn end(&self) {
        let mut state = self.state();
        (state.running, state.since) = (false, Instant::now());
    }
}

#[derive(Default)]
struct Jobs {
    last: Option<Box<dyn Job>>,
    /// Nobody waits for these any more, but they still run.
    old: Vec<Box<dyn Job>>,
}

impl Jobs {
    fn let_go(&mut self) {
        self.old.extend(self.last.take());
        self.old.retain_mut(|job| job.look().running);
    }
}

/// Until the other side is gone or says something that is no order.
pub fn serve(line: &mut (impl Read + Write), work: &dyn Work, life: &Life) -> io::Result<()> {
    let mut jobs = Jobs::default();
    let result = talk(line, &mut jobs, work, life);
    jobs.let_go();
    life.set_leaves(!jobs.old.is_empty());
    result
}

fn talk(line: &mut (impl Read + Write), jobs: &mut Jobs, work: &dyn Work, life: &Life) -> io::Result<()> {
    loop {
        let order: Order = read(line)?;
        let answer = obey(order, jobs, work, life).unwrap_or_else(|why| Answer::Refused { why });
        write(line, &answer)?;
    }
}

fn obey(order: Order, jobs: &mut Jobs, work: &dyn Work, life: &Life) -> Result<Answer, Refusal> {
    let Jobs { last: job, old } = jobs;
    let running = |job: &mut Option<Box<dyn Job>>| job.as_mut().is_some_and(|j| j.look().running);
    let mut free = || match () {
        _ if !life.may_start() => Err(Refusal::Late),
        _ if running(job) => Err(Refusal::Busy),
        _ => Ok(()),
    };
    match order {
        Order::Begin if life.begin() => Ok(Answer::Done),
        Order::Begin => Err(Refusal::Late),
        Order::End => {
            if !life.over() {
                life.end();
            }
            Ok(Answer::Done)
        }
        Order::Remove { id } => {
            free()?;
            let id = program_id(&id).ok_or(Refusal::Invalid)?;
            *job = Some(work.remove(&id)?);
            life.set_leaves(true);
            Ok(Answer::Done)
        }
        Order::Window { id } => {
            free()?;
            let id = program_id(&id).ok_or(Refusal::Invalid)?;
            *job = Some(work.window(&id)?);
            life.set_leaves(true);
            Ok(Answer::Done)
        }
        Order::Update { id } => {
            free()?;
            if !is_id(&id) {
                return Err(Refusal::Invalid);
            }
            *job = Some(work.update(&id)?);
            life.set_leaves(true);
            Ok(Answer::Done)
        }
        Order::Install { id } => {
            free()?;
            if !is_id(&id) {
                return Err(Refusal::Invalid);
            }
            *job = Some(work.install(&id)?);
            life.set_leaves(true);
            Ok(Answer::Done)
        }
        Order::Choco { what, name } => {
            free()?;
            // Also says no to Chocolatey itself, which would leave its packages behind.
            if Manager::Choco.command(what.kind(), &name).is_none() {
                return Err(Refusal::Invalid);
            }
            *job = Some(work.choco(what, &name)?);
            life.set_leaves(true);
            Ok(Answer::Done)
        }
        Order::Free { id } => {
            free()?;
            let id = program_id(&id).ok_or(Refusal::Invalid)?;
            Ok(Answer::Freed { yes: work.free(&id) })
        }
        Order::Keep { backup, what } => {
            free()?;
            if !is_keeping(backup, &what) {
                return Err(Refusal::Invalid);
            }
            Ok(work.keep(backup, &what).map_or_else(|why| Answer::Stays { why }, |()| Answer::Done))
        }
        Order::Point => {
            free()?;
            Ok(Answer::Point { point: work.point() })
        }
        Order::LetGo => {
            jobs.let_go();
            life.set_leaves(!jobs.old.is_empty());
            Ok(Answer::Done)
        }
        Order::Look => {
            let job = job.as_mut().ok_or(Refusal::Gone)?;
            let look = job.look();
            life.set_leaves(look.running || !old.is_empty());
            Ok(Answer::Look {
                running: look.running,
                idle_ms: u64::try_from(look.idle.as_millis()).unwrap_or(u64::MAX),
                window: look.window,
                code: job.exit_code(),
                live: job.live(),
                // Never longer than one line, see `managers::act::reason`.
                said: job.exit_code().and_then(|_| job.said()),
            })
        }
        Order::Show => Ok(Answer::Shown { yes: job.as_ref().ok_or(Refusal::Gone)?.show() }),
        Order::Stop => {
            job.as_mut().ok_or(Refusal::Gone)?.end();
            Ok(Answer::Done)
        }
    }
}
