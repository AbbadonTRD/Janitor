//! Asks a package manager something, out of sight and never longer than allowed.

use janitor_removal::process::{StartError, Tree};
use janitor_removal::system::system_folder;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub code: u32,
    pub out: String,
    pub err: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Problem {
    #[error("not there")]
    Missing,
    #[error("no answer")]
    TimedOut,
    #[error("did not start: {0}")]
    Start(String),
}

/// So that every answer is plain text in one language, without questions and without news about new versions.
const PLAIN: [(&str, &str); 18] = [
    ("NO_COLOR", "1"),
    ("NO_UPDATE_NOTIFIER", "1"),
    ("npm_config_fund", "false"),
    ("npm_config_audit", "false"),
    ("npm_config_update_notifier", "false"),
    ("npm_config_yes", "true"),
    ("CI", "1"),
    ("PYTHONUTF8", "1"),
    ("PIP_NO_COLOR", "1"),
    ("PIP_NO_INPUT", "1"),
    ("UV_NO_PROGRESS", "1"),
    ("CARGO_TERM_COLOR", "never"),
    ("DOTNET_NOLOGO", "1"),
    ("DOTNET_CLI_TELEMETRY_OPTOUT", "1"),
    ("DOTNET_CLI_UI_LANGUAGE", "en"),
    ("POWERSHELL_TELEMETRY_OPTOUT", "1"),
    ("POWERSHELL_UPDATECHECK", "Off"),
    ("WSL_UTF8", "1"),
];

/// A folder of its own for one question. Python and others also look for their parts where they are started.
pub struct Desk(PathBuf);

impl Desk {
    pub fn new() -> std::io::Result<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let folder = std::env::temp_dir().join(format!("janitor-ask-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        // What an earlier one left there could be read as the answer.
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("empty"))?;
        Ok(Self(folder))
    }

    /// A place for a file that is needed only as long as this lives.
    pub fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    pub fn out(&self) -> PathBuf {
        self.0.join("out.txt")
    }

    pub fn err(&self) -> PathBuf {
        self.0.join("err.txt")
    }

    /// For `cmd.exe`: many of these managers are no programs but scripts, and only it can start those.
    /// `what` can be several commands. Each file in it stands between quotes.
    pub fn line(&self, what: &str) -> String {
        let plain: String = PLAIN.iter().map(|(name, value)| format!("set \"{name}={value}\"&")).collect();
        let (empty, out, err) = (self.0.join("empty"), self.out(), self.err());
        format!(
            // The first part makes PowerShell and others write UTF-8 instead of the old letters of this language.
            // With its whole path, because the helper also starts lines like this one.
            "/d /s /c \"\"{}\\chcp.com\" 65001 >nul&{plain}cd /d \"{}\"&({what}) >\"{}\" 2>\"{}\" <nul\"",
            system_folder(), empty.display(), out.display(), err.display()
        )
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// One file with what it is told, for `Desk::line`.
pub fn call(file: &Path, arguments: &str) -> String {
    format!("\"{}\" {arguments}", file.display())
}

pub fn shell() -> String {
    format!(r"{}\cmd.exe", system_folder())
}

pub fn ask(file: &Path, arguments: &str, limit: Duration) -> Result<Answer, Problem> {
    if std::fs::symlink_metadata(file).is_err() {
        return Err(Problem::Missing);
    }
    let desk = Desk::new().map_err(|e| Problem::Start(e.to_string()))?;
    let mut tree = Tree::start(&shell(), &desk.line(&call(file, arguments)), true).map_err(|e| match e {
        StartError::Denied => Problem::Start("denied".into()),
        StartError::Windows(e) => Problem::Start(format!("{:08X}", e.code().0)),
    })?;
    let start = Instant::now();
    let code = loop {
        if let Some(code) = tree.exit_code() {
            break code;
        }
        if start.elapsed() >= limit {
            tree.end();
            return Err(Problem::TimedOut);
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let read = |p: PathBuf| std::fs::read(p).map(|b| text(&b)).unwrap_or_default();
    Ok(Answer { code, out: read(desk.out()), err: read(desk.err()) })
}

/// Most write UTF-8. Tools of Windows itself, such as the one for Linux, use two bytes per letter.
pub fn text(bytes: &[u8]) -> String {
    let wide = |b: &[u8]| String::from_utf16_lossy(&b.as_chunks().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>());
    match bytes {
        [0xFF, 0xFE, rest @ ..] => wide(rest),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        [first, 0, ..] if *first != 0 => wide(bytes),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: Duration = Duration::from_secs(20);

    fn script(name: &str, text: &str) -> (tempfile::TempDir, PathBuf) {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(name);
        std::fs::write(&file, text).unwrap();
        (folder, file)
    }

    #[test]
    fn asks_out_of_sight_and_gets_both_answers() {
        let (_keep, file) = script("a b (c).cmd", "@echo hello %1 %NO_COLOR%\r\n@echo oh no 1>&2\r\n@exit 7");
        let answer = ask(&file, "there", LONG).unwrap();
        assert_eq!((answer.code, answer.out.trim(), answer.err.trim()), (7, "hello there 1", "oh no"));
        assert_eq!(ask(&file.with_file_name("gone.exe"), "", LONG), Err(Problem::Missing));
    }

    /// Any other one could be somebody else's, and the helper has administrator rights.
    #[test]
    fn starts_nothing_that_is_only_called_by_its_name() {
        let line = Desk::new().unwrap().line("x");
        assert!(line.starts_with(&format!("/d /s /c \"\"{}\\chcp.com\" 65001 >nul&set ", system_folder())), "{line}");
    }

    /// Whoever waits for an answer gets none, and nothing of the person lies where it is started.
    #[test]
    fn nobody_can_answer_and_the_folder_is_empty() {
        let (_keep, file) = script("q.cmd", "@set /p x=sure?\r\n@echo [%x%]\r\n@dir /b /a");
        assert_eq!(ask(&file, "", LONG).unwrap().out.trim(), "sure?[]");
    }

    #[test]
    fn a_script_for_powershell_arrives_whole() {
        let shell = PathBuf::from(system_folder()).join(r"WindowsPowerShell\v1.0\powershell.exe");
        let say = |what: &str| ask(&shell, &crate::managers::script(what), LONG).unwrap();
        let good = say("if (-not (1 -gt 2)) { 'a','b' | ForEach-Object { $_ + '!' } }");
        assert_eq!((good.code, good.out.split_whitespace().collect::<Vec<_>>()), (0, vec!["a!", "b!"]));
        let bad = say("throw 'Zürich'");
        assert_eq!((bad.code, bad.err.trim()), (1, "Zürich"));
    }

    #[test]
    fn gives_up_after_the_limit_and_ends_what_it_started() {
        let (keep, file) = script("slow.cmd", "@ping -n 30 127.0.0.1 >nul\r\n@echo x>late.txt");
        let start = Instant::now();
        assert_eq!(ask(&file, "", Duration::from_millis(500)), Err(Problem::TimedOut));
        assert!(start.elapsed() < Duration::from_secs(5));
        // Nothing holds the file any more.
        std::thread::sleep(Duration::from_millis(300));
        std::fs::rename(&file, keep.path().join("other.cmd")).unwrap();
    }

    #[test]
    fn an_answer_in_utf16_is_read() {
        let wide = |t: &str| t.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>();
        assert_eq!(text(&wide("Ubuntu\r\n")), "Ubuntu\r\n");
        assert_eq!(text(&[vec![0xFF, 0xFE], wide("Zürich")].concat()), "Zürich");
        assert_eq!(text("Zürich".as_bytes()), "Zürich");
        assert_eq!(text(&[0xEF, 0xBB, 0xBF, b'a']), "a");
        assert_eq!(text(b""), "");
    }
}
