#![windows_subsystem = "windows"]
//! Started by the app through the question of Windows, never by hand. There is no switch here that
//! turns one of the checks off.

use janitor_helper::pipe::{connect, Process};
use janitor_helper::place::{clean_variables, Temp};
use janitor_helper::serve::{serve, Life};
use janitor_helper::work::Machine;
use janitor_helper::{trust, APP};
use std::cell::Cell;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use windows::Win32::System::LibraryLoader::{SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_SYSTEM32};

/// How long it stays after a run, so that another try does not ask again.
const STAYS: Duration = Duration::from_secs(15 * 60);
/// Then nothing starts any more, also in the middle of a run.
const MOST: Duration = Duration::from_secs(6 * 60 * 60);

fn main() {
    std::process::exit(run().err().unwrap_or(0));
}

fn run() -> Result<(), i32> {
    // Files of Windows only from Windows, whatever lies in the folder it was started in.
    // SAFETY: plain call.
    unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) }.map_err(|_| 1)?;
    if !trust::is_administrator() {
        return Err(2);
    }
    let me = std::env::current_exe().map_err(|_| 3)?;
    let _me = trust::hold(&me).map_err(|_| 3)?;
    let app = me.with_file_name(APP);
    let _app = trust::hold(&app).map_err(|_| 3)?;
    let mut arguments = std::env::args().skip(1);
    let (Some(name), None) = (arguments.next(), arguments.next()) else { return Err(4) };

    let home = me.parent().ok_or(5)?.to_path_buf();
    let temp = Temp::new(&home).map_err(|_| 5)?;
    let path = temp.path.clone();
    let temp = Arc::new(Mutex::new(temp));
    let life = Arc::new(Life::new(STAYS, MOST));
    let clear = {
        let life = life.clone();
        // Whatever still runs needs its files. The next helper sweeps them up.
        move || {
            if !life.leaves() {
                temp.lock().unwrap_or_else(PoisonError::into_inner).clear();
            }
        }
    };
    let result = clean_variables(&path).map_err(|_| 5).and_then(|()| {
        let janitor = Cell::new(None);
        let trusts = |id| {
            let process = Process::of(id, &app);
            let right = process.is_some();
            janitor.set(process);
            right
        };
        let mut line = connect(&name, &trusts).map_err(|_| 6)?;
        let janitor = janitor.take().ok_or(6)?;
        let gone = clear.clone();
        // Another program could have copied its end of the line. Without Janitor it is worth nothing.
        std::thread::spawn(move || {
            janitor.wait();
            gone();
            std::process::exit(0);
        });
        let (watched, clear) = (life.clone(), clear.clone());
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(5));
            if watched.over() {
                clear();
                std::process::exit(0);
            }
        });
        // It ends when the app lets go of the line, whether on purpose or not.
        let _ = serve(&mut line, &Machine { temp: path.clone(), home }, &life);
        Ok(())
    });
    clear();
    result
}
