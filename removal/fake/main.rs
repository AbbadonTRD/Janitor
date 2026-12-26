//! `fake-uninstaller <way> <key below HKCU> [folder]`. Touches only what the test names.

use std::os::windows::process::CommandExt;
use std::process::{exit, Command};
use std::thread::sleep;
use std::time::Duration;
use windows::core::w;
use windows::Win32::System::Diagnostics::Debug::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_registry::CURRENT_USER;

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let (way, key) = (arguments[0].as_str(), arguments[1].as_str());
    assert!(key.starts_with(r"Software\JanitorTest\"), "only test keys");
    let folder = arguments.get(2);
    let entry = || CURRENT_USER.remove_tree(key).unwrap();
    let files = || {
        if let Some(folder) = folder {
            std::fs::remove_dir_all(folder).unwrap();
        }
    };
    match way {
        "works" => {
            files();
            entry();
        }
        "window" => {
            window(1500);
            entry();
        }
        "lies" => {}
        "fails" => exit(1603),
        // Something keeps its files open, until the test takes this away.
        "held" => match CURRENT_USER.open(key).unwrap().get_string("Held") {
            Ok(_) => exit(1603),
            Err(_) => entry(),
        },
        "works-but-complains" => {
            entry();
            exit(7);
        }
        "half" => files(),
        "restart" => exit(3010),
        "hangs" => sleep(Duration::from_secs(60)),
        "crashes" => {
            // Where a debugger is registered, it would ask somebody first.
            // SAFETY: only sets a mode of this process.
            unsafe { SetErrorMode(SEM_NOGPFAULTERRORBOX | SEM_FAILCRITICALERRORS) };
            std::process::abort()
        }
        // Like NSIS: a copy in the temp folder does the work, the first process ends at once.
        "copies-itself" => copy(&["late", key]),
        "late" => {
            sleep(Duration::from_millis(900));
            entry();
        }
        // Takes only its own file, not the rest of the folder and not the entry.
        "leaves" => copy(&["late-file", key, folder.unwrap()]),
        "late-file" => {
            sleep(Duration::from_millis(900));
            std::fs::remove_file(format!(r"{}\u.exe", folder.unwrap())).unwrap();
        }
        other => match other.strip_prefix("exit-") {
            Some(code) => exit(code.parse().unwrap()),
            None => panic!("unknown way {other}"),
        },
    }
}

fn copy(arguments: &[&str]) {
    let copy = std::env::temp_dir().join("janitor-fake");
    std::fs::create_dir_all(&copy).unwrap();
    let copy = copy.join(format!("{}.exe", std::process::id()));
    std::fs::copy(std::env::current_exe().unwrap(), &copy).unwrap();
    #[expect(clippy::zombie_processes, reason = "ending first is the point")]
    let _child = Command::new(copy).args(arguments).creation_flags(0x0800_0000).spawn().unwrap();
}

/// A real window, far outside every screen, that never takes the focus.
fn window(milliseconds: u64) {
    // SAFETY: a plain window of a class Windows brings along.
    unsafe {
        let window = CreateWindowExW(
            WS_EX_NOACTIVATE,
            w!("STATIC"),
            w!("Probe"),
            WS_POPUP | WS_VISIBLE,
            -20000,
            -20000,
            10,
            10,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        sleep(Duration::from_millis(milliseconds));
        let _ = DestroyWindow(window);
    }
}
