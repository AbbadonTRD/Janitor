//! Lets a package manager install, renew or remove something, out of sight, as one job of a run.

use super::ask::{call, shell, text, Desk};
use super::find::{find, freshen, make_known, Spots};
use super::{linux, scoop, Manager};
use janitor_core::run::{Live, RunKind, Step};
use janitor_removal::flow::Job;
use janitor_removal::process::{Look, StartError, Tree};
use regex::Regex;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// No connection. The run tries it again after a moment.
pub const OFFLINE: u32 = 0x8A15_0008;
/// It did not work, and what the tool said is the reason.
pub const FAILED: u32 = 1603;
const RESTART: u32 = 3010;

struct Work {
    tree: Tree,
    desk: Desk,
}

/// Everything for administrators goes through the helper and never through here.
pub fn start(kind: RunKind, manager: Manager, name: &str) -> Result<Box<dyn Job>, StartError> {
    freshen();
    let nowhere = || StartError::Windows(std::io::Error::from(ErrorKind::NotFound).into());
    let spots = Spots::system().ok_or_else(nowhere)?;
    if (kind, manager, name) == (RunKind::Install, Manager::Scoop, "scoop") {
        return get_scoop(&spots);
    }
    let file = find(manager, &spots).ok_or_else(nowhere)?;
    if manager == Manager::Wsl && !linux::has_wsl(&spots) {
        // Windows has to switch something on first, and that needs its question and a restart. Linux itself follows.
        let tree = Tree::start_as_administrator(&file.to_string_lossy(), "--install --no-distribution")?;
        return Ok(Box::new(Setup(tree)));
    }
    prepare(kind, manager, &spots);
    let what = line(kind, manager, name, &file, &spots).ok_or_else(nowhere)?;
    begin(&what)
}

/// One line out of sight, for `Desk::line`. Its end tells what came of it, and why it did not work.
pub fn begin(what: &str) -> Result<Box<dyn Job>, StartError> {
    begin_at(Desk::new().map_err(|e| StartError::Windows(e.into()))?, what)
}

fn begin_at(desk: Desk, what: &str) -> Result<Box<dyn Job>, StartError> {
    let tree = Tree::start(&shell(), &desk.line(what), true)?;
    Ok(Box::new(Work { tree, desk }))
}

/// Scoop itself, Git if there is none, and the collection with the apps that have a window.
fn get_scoop(spots: &Spots) -> Result<Box<dyn Job>, StartError> {
    let problem = |e: std::io::Error| StartError::Windows(e.into());
    let root = super::find::scoop_root(spots);
    scoop::clear_half(&root);
    let desk = Desk::new().map_err(problem)?;
    let script = desk.file("scoop-install.ps1");
    std::fs::write(&script, scoop::SCRIPT).map_err(problem)?;
    begin_at(desk, &scoop_line(spots, &script, &root))
}

fn scoop_line(spots: &Spots, script: &Path, root: &Path) -> String {
    let shell = spots.windows.join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let where_is = spots.windows.join(r"System32\where.exe");
    let own = root.join(r"shims\scoop.cmd");
    let first = call(&shell, &format!("-NoProfile -ExecutionPolicy Bypass -File \"{}\"", script.display()));
    format!("{first}&&({} >nul 2>&1||{})&&{}", call(&where_is, "/q git"), call(&own, "install git"), call(&own, "bucket add extras"))
}

/// What is installed has to be found afterwards, or it only looks as if it had worked.
fn prepare(kind: RunKind, manager: Manager, spots: &Spots) {
    match manager {
        Manager::Bun if kind == RunKind::Install => make_known(&spots.named("BUN_INSTALL").map_or_else(|| spots.home.join(".bun"), Path::to_path_buf).join("bin")),
        Manager::Pnpm => {
            let home = pnpm_home(spots);
            let path = std::env::var_os("PATH").unwrap_or_default();
            let all = [home.join("bin"), home.clone()].into_iter().chain(std::env::split_paths(&path));
            // SAFETY: on Windows the system itself guards these variables against several threads.
            unsafe {
                if let Ok(path) = std::env::join_paths(all) {
                    std::env::set_var("PATH", path);
                }
                std::env::set_var("PNPM_HOME", home);
            }
        }
        _ => {}
    }
}

fn pnpm_home(spots: &Spots) -> PathBuf {
    spots.named("PNPM_HOME").map_or_else(|| spots.local.join("pnpm"), Path::to_path_buf)
}

fn line(kind: RunKind, manager: Manager, name: &str, file: &Path, spots: &Spots) -> Option<String> {
    let command = manager.command(kind, name)?;
    if (manager, kind) == (Manager::Apt, RunKind::Install) {
        return Some(call(file, &format!("{}{}", linux::chosen()?, linux::install_line(name))));
    }
    if let Some(inside) = linux::line(manager, &command.arguments) {
        return Some(call(file, &format!("{}{inside}", linux::chosen()?)));
    }
    let one = call(file, &command.arguments);
    Some(match manager {
        // The first time it makes its folder and tells Windows about it.
        Manager::Pnpm if kind == RunKind::Install && spots.named("PNPM_HOME").is_none() => format!("{}&{one}", call(file, "setup")),
        // The same, but it only says so. Whether that works does not change what was installed.
        Manager::Uv if kind == RunKind::Install => format!("{one}&&({}&exit 0)", call(file, "tool update-shell")),
        _ => one,
    })
}

/// Switches on what a Linux in Windows needs. It only counts after a restart.
struct Setup(Tree);

impl Job for Setup {
    fn look(&mut self) -> Look {
        self.0.look()
    }
    fn exit_code(&self) -> Option<u32> {
        Some(if self.0.exit_code()? == 0 { RESTART } else { FAILED })
    }
    fn show(&self) -> bool {
        self.0.show()
    }
    fn end(&mut self) {
        self.0.end();
    }
}

impl Work {
    fn all(&self) -> (String, String) {
        let read = |p: PathBuf| std::fs::read(p).map(|b| text(&b)).unwrap_or_default();
        (read(self.desk.out()), read(self.desk.err()))
    }
}

impl Job for Work {
    fn look(&mut self) -> Look {
        self.tree.look()
    }

    fn exit_code(&self) -> Option<u32> {
        Some(match self.tree.exit_code()? {
            // Installers behind Chocolatey say it like this.
            code @ (0 | 1641 | RESTART) => code,
            _ => {
                let (out, err) = self.all();
                if sounds_offline(&out) || sounds_offline(&err) { OFFLINE } else { FAILED }
            }
        })
    }

    fn show(&self) -> bool {
        false
    }

    fn end(&mut self) {
        self.tree.end();
    }

    fn live(&self) -> Option<Live> {
        Some(Live { step: Step::Installing, done_kb: 0, total_kb: 0 })
    }

    fn said(&self) -> Option<String> {
        let (out, err) = self.all();
        if matches!(self.exit_code(), Some(0 | 1641 | RESTART)) { None } else { reason(&out, &err) }
    }
}

/// Whether it was the connection, in the words of all these tools.
pub fn sounds_offline(said: &str) -> bool {
    static WORDS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?i)ENOTFOUND|EAI_AGAIN|ECONNREFUSED|ECONNRESET|ETIMEDOUT|ERR_SOCKET_TIMEOUT|ConnectionRefused|FailedToOpenSocket|NewConnectionError|Failed to establish a new connection|getaddrinfo failed|Read timed out|ConnectTimeout|could not resolve host|spurious network error|SSL connect error|timeout was reached|NU1301|unable to load the service index|no such host is known|remote name could not be resolved|unable to connect to the remote server|dns error|error sending request|unable to resolve package source|temporary failure in name resolution",
        )
        .expect("it is tested")
    });
    WORDS.is_match(said)
}

/// The one line that says why, out of all that a tool writes when it fails.
pub fn reason(out: &str, err: &str) -> Option<String> {
    static COLOUR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\x1B\[[0-9;?]*[A-Za-z]").expect("it is tested"));
    // npm puts this before each line, and first the number of the error and where it was.
    static BEFORE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(npm (error|ERR!)|\[?ERROR\]?:?|error:|×)\s*").expect("it is tested"));
    static NOISE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(code|errno|syscall|path|dest|cwd|command|node|spawn)\b [^ ]+$|^(code|errno|syscall|path|dest) |complete log of this run|see the log for details|^\[notice\]|^hint:|^warn(ing)?\b|^(npm )?warn |^at .+:\d+|^[^\p{L}]*$").expect("it is tested")
    });
    let plain = |text: &str| COLOUR.replace_all(text, "").replace('\r', "\n");
    let mut last = None;
    for text in [plain(err), plain(out)] {
        for line in text.lines().map(str::trim) {
            let rest = BEFORE.replace(line, "");
            if NOISE.is_match(&rest) {
                continue;
            }
            // The first line that is marked as an error says more than what follows.
            if rest.len() < line.len() {
                return Some(short(&rest));
            }
            last = Some(short(&rest));
        }
        if last.is_some() {
            break;
        }
    }
    last
}

/// This can get into a report that everybody reads.
fn short(line: &str) -> String {
    static SECRET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"://[^/\s@]+@").expect("it is tested"));
    static HOME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)(\\\\\?\\)?[a-z]:[\\/]+Users[\\/]+[^\\/"'<>|:*?]+|(/mnt)?/[a-z]/Users/[^/\s"']+|/home/[^/\s"']+"#).expect("it is tested"));
    static MAIL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)[a-z0-9._%+-]+@[a-z0-9-]+(\.[a-z0-9-]+)*\.[a-z]{2,}").expect("it is tested"));
    static QUERY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(https?://[^\s?'"]+)\?[^\s'"]+"#).expect("it is tested"));
    let line = SECRET.replace_all(line, "://");
    let line = QUERY.replace_all(&line, "$1");
    let line = HOME.replace_all(&line, "~");
    let line = MAIL.replace_all(&line, "…");
    match line.char_indices().nth(200) {
        Some((at, _)) => format!("{}…", line[..at].trim_end()),
        None => line.into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// The code and what it said.
    fn run(what: &str) -> (u32, Option<String>) {
        let mut job = begin(what).unwrap();
        let start = Instant::now();
        loop {
            job.look();
            if let Some(code) = job.exit_code() {
                return (code, job.said());
            }
            assert!(start.elapsed() < Duration::from_secs(20));
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn script(text: &str) -> (tempfile::TempDir, PathBuf) {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("a tool.cmd");
        std::fs::write(&file, text).unwrap();
        (folder, file)
    }

    #[test]
    fn a_tool_runs_and_says_why_it_failed() {
        let (_keep, file) = script("@if %1==good exit /b 0\r\n@if %1==net echo npm error code ENOTFOUND 1>&2\r\n@echo error: no %1 1>&2\r\n@exit /b 4");
        assert_eq!(run(&call(&file, "good")).0, 0);
        assert_eq!(run(&call(&file, "way")), (FAILED, Some("no way".into())));
        assert_eq!(run(&call(&file, "net")).0, OFFLINE);
        // The second part does not change what the first one said.
        let two = |first: &str, second: &str| format!("{}&&({}&exit 0)", call(&file, first), call(&file, second));
        assert_eq!((run(&two("good", "bad")).0, run(&two("bad", "good")).0), (0, FAILED));
        // And after a script the rest of the line still counts.
        assert_eq!(run(&format!("{}&{}", call(&file, "bad"), call(&file, "good"))).0, 0);
    }

    #[test]
    fn pnpm_and_uv_make_their_folder_known_the_first_time() {
        let mut spots = Spots { local: r"C:\l".into(), ..Default::default() };
        let get = |kind, m, spots: &Spots| line(kind, m, "x", Path::new(r"C:\t\t.exe"), spots).unwrap();
        assert_eq!(get(RunKind::Install, Manager::Pnpm, &spots), r#""C:\t\t.exe" setup&"C:\t\t.exe" add -g x@latest"#);
        assert_eq!(get(RunKind::Uninstall, Manager::Pnpm, &spots), r#""C:\t\t.exe" remove -g x"#);
        spots.named = vec![("PNPM_HOME".into(), r"C:\p".into())];
        assert_eq!(get(RunKind::Install, Manager::Pnpm, &spots), r#""C:\t\t.exe" add -g x@latest"#);
        assert_eq!(pnpm_home(&spots), PathBuf::from(r"C:\p"));
        assert!(get(RunKind::Install, Manager::Uv, &spots).ends_with(r#"&&("C:\t\t.exe" tool update-shell&exit 0)"#));
        assert_eq!(line(RunKind::Install, Manager::Npm, "-g", Path::new("x"), &spots), None);
    }

    #[test]
    fn scoop_comes_with_what_it_needs() {
        let spots = Spots { windows: r"C:\W".into(), ..Default::default() };
        assert_eq!(
            scoop_line(&spots, Path::new(r"C:\d\s.ps1"), Path::new(r"C:\h\scoop")),
            r#""C:\W\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "C:\d\s.ps1"&&("C:\W\System32\where.exe" /q git >nul 2>&1||"C:\h\scoop\shims\scoop.cmd" install git)&&"C:\h\scoop\shims\scoop.cmd" bucket add extras"#
        );
    }

    #[test]
    fn the_connection_is_the_reason_in_the_words_of_every_tool() {
        for said in [
            "npm error code ENOTFOUND\nnpm error network request to https://registry.npmjs.org/cowsay failed",
            "WARNING: Retrying after connection broken by 'NewConnectionError('<pip._vendor...>: Failed to establish a new connection: [Errno 11001] getaddrinfo failed')'",
            "error: failed to download from `https://index.crates.io/config.json`\nCaused by:\n  [6] Could not resolve hostname (Could not resolve host: index.crates.io)",
            "error NU1301: Unable to load the service index for source https://api.nuget.org/v3/index.json.",
            "error: Request failed after 3 retries\n  Caused by: error sending request for url (https://pypi.org/simple/x/)",
            "Unable to resolve package source 'https://www.powershellgallery.com/api/v2'.",
            "error: ConnectionRefused downloading package manifest cowsay",
        ] {
            assert!(sounds_offline(said), "{said}");
        }
        for said in ["npm error code E404", "error: package `x` cannot be built", "No match was found for the specified search criteria and module name 'x'.", ""] {
            assert!(!sounds_offline(said), "{said}");
        }
    }

    #[test]
    fn finds_the_line_that_says_why() {
        let npm = "npm error code E404\nnpm error 404 Not Found - GET https://registry.npmjs.org/xyz - Not found\nnpm error 404\nnpm error 404  'xyz@latest' is not in this registry.\nnpm error A complete log of this run can be found in: C:\\Users\\Max\\x.log";
        assert_eq!(reason("", npm).unwrap(), "404 Not Found - GET https://registry.npmjs.org/xyz - Not found");
        let held = "npm error code EPERM\nnpm error syscall rename\nnpm error path C:\\Program Files\\nodejs\\x\nnpm error errno -4048\nnpm error Error: EPERM: operation not permitted, rename 'C:\\Program Files\\nodejs\\x'";
        assert_eq!(reason("", held).unwrap(), "Error: EPERM: operation not permitted, rename 'C:\\Program Files\\nodejs\\x'");
        let pip = "ERROR: Could not find a version that satisfies the requirement xyz (from versions: none)\nERROR: No matching distribution found for xyz\n[notice] A new release of pip";
        assert_eq!(reason("Collecting xyz", pip).unwrap(), "Could not find a version that satisfies the requirement xyz (from versions: none)");
        assert_eq!(reason("", "    Updating crates.io index\n\u{1b}[31merror\u{1b}[0m: there is nothing to install in `serde v1.0.200`, because it has no binaries\n").unwrap(), "there is nothing to install in `serde v1.0.200`, because it has no binaries");
        assert_eq!(reason("", "Zugriff verweigert\r\n\r\n").unwrap(), "Zugriff verweigert");
        // Some only write to the other side.
        assert_eq!(reason("step one\nit is not there\n---\n", " \n").unwrap(), "it is not there");
        assert_eq!(reason("", ""), None);
    }

    #[test]
    fn what_a_tool_said_names_nobody() {
        for (said, wanted) in [
            (r"cannot open C:\Users\Max Muster\AppData\x.log", r"cannot open ~\AppData\x.log"),
            ("cannot open C:/Users/max/AppData/x and c:\\\\users\\\\max\\\\y", "cannot open ~/AppData/x and ~\\\\y"),
            (r"rename '\\?\C:\Users\max'", "rename '~'"),
            ("open /home/max/.npmrc", "open ~/.npmrc"),
            ("GET https://max:geheim@intern.example.org/x", "GET https://intern.example.org/x"),
            ("bash: /mnt/c/Users/max/x: no", "bash: ~/x: no"),
            ("/c/Users/max/x", "~/x"),
            ("GET https://example.org/x?sig=geheim&a=1 failed", "GET https://example.org/x failed"),
            ("written by max.muster@example.co.uk, cowsay@1.5.0", "written by …, cowsay@1.5.0"),
        ] {
            assert_eq!(short(said), wanted);
        }
        assert_eq!(short(&"ä".repeat(500)).chars().count(), 201);
    }
}
