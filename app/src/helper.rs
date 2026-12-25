//! Brings in the helper with administrator rights, at most once per run, and sends it away again.

use crate::removal::{report, Runs};
use janitor_core::run::{Run, RunPhase};
use janitor_helper::client::{Helper, OpenError};
use janitor_helper::{trust, HELPER, KEPT};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use tauri::{AppHandle, Manager};
use windows_registry::LOCAL_MACHINE;

/// The person said no when Windows asked.
#[derive(Debug)]
pub struct Denied;

#[derive(Default)]
pub struct Rights {
    helper: Mutex<Option<Helper>>,
    /// It did not come. Asking again would only be another question for nothing.
    failed: AtomicBool,
}

/// Only where nobody else can swap it, so only in an installed Janitor.
fn program() -> Option<&'static PathBuf> {
    static FILE: OnceLock<Option<PathBuf>> = OnceLock::new();
    let find = || std::env::current_exe().ok().map(|me| me.with_file_name(HELPER)).filter(|f| trust::hold(f).is_ok());
    FILE.get_or_init(find).as_ref()
}

/// Where it keeps leftovers of the whole PC. Everybody may look there.
pub fn kept() -> Option<PathBuf> {
    program().map(|helper| helper.with_file_name(KEPT))
}

impl Rights {
    fn helper(&self) -> MutexGuard<'_, Option<Helper>> {
        self.helper.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether there is one that can be brought in. If it did not come before, Windows asks for each
    /// program, and the preview has to say so.
    pub fn usable(&self) -> bool {
        self.usable_with(program().is_some())
    }

    fn usable_with(&self, installed: bool) -> bool {
        installed && !self.failed.load(Relaxed)
    }

    /// Whether Windows would ask now. If it would not, Janitor asks itself.
    pub fn asks(&self) -> bool {
        let quiet = || {
            let rules = LOCAL_MACHINE.open(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System");
            rules.and_then(|r| r.get_u32("ConsentPromptBehaviorAdmin")).is_ok_and(|n| n == 0)
        };
        !trust::is_administrator() && !quiet() && !self.helper().as_ref().is_some_and(Helper::is_there)
    }

    /// The one from the last run, or a new one. `None` if there is none here, or it does not come.
    pub fn open(&self) -> Result<Option<Helper>, Denied> {
        if let Some(helper) = self.helper().as_ref().filter(|h| h.begin()) {
            return Ok(Some(helper.clone()));
        }
        let Some(program) = program().filter(|_| self.usable()) else { return Ok(None) };
        let helper = match Helper::open(program) {
            Ok(helper) if helper.begin() => helper,
            Err(OpenError::Denied) => return Err(Denied),
            // Everything still works without it, Windows then asks for each program.
            _ => {
                self.failed.store(true, Relaxed);
                return Ok(None);
            }
        };
        *self.helper() = Some(helper.clone());
        Ok(Some(helper))
    }

    /// The person is done with the result.
    pub fn give_back(&self) {
        if let Some(helper) = self.helper().take() {
            helper.close();
        }
    }
}

/// Before anything happens. After a no the run is over, and nothing has changed.
pub fn ask(app: &AppHandle, run: &Run, wanted: bool) -> Result<Option<Helper>, Denied> {
    let rights = app.state::<Rights>();
    if !wanted || !rights.usable() {
        return Ok(None);
    }
    if rights.asks() {
        report(app, &Run { phase: RunPhase::Consent, ..run.clone() });
    }
    rights.open().inspect_err(|Denied| {
        report(app, &Run { phase: RunPhase::Denied, ..run.clone() });
        app.state::<Runs>().end(run.id);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_that_did_not_come_is_not_promised_again() {
        let rights = Rights::default();
        assert!(rights.usable_with(true) && !rights.usable_with(false));
        rights.failed.store(true, Relaxed);
        assert!(!rights.usable_with(true));
    }
}
