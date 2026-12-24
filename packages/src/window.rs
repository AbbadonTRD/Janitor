//! One PowerShell window that installs in plain sight. It shows every command before it runs it.
//! The window gets one app after the other through a folder, so stopping in between works.

use janitor_core::run::{Live, Step as Doing};
use janitor_removal::flow::Job;
use janitor_removal::process::{bring_forward, Look, StartError, Tree};
use regex::Regex;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

/// What the window says around the commands, in the language of the app.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Words {
    pub title: String,
    pub intro: String,
    /// Everything worked, the window closes by itself.
    pub done: String,
    /// Something failed, the window stays until Enter.
    pub failed: String,
}

/// What Windows itself reports for a console that was closed or stopped with Ctrl+C.
const CLOSED: u32 = 0xC000_013A;

pub struct Window {
    winget: String,
    folder: PathBuf,
    words: Words,
    hidden: bool,
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    tree: Option<Arc<Mutex<Open>>>,
    count: u32,
}

struct Open {
    tree: Tree,
    /// By Janitor, because the person wanted to go on without this app.
    ended: bool,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Window {
    /// `folder` must be new and empty. `hidden` for updates, which nobody has to watch.
    pub fn new(
        winget: String,
        folder: PathBuf,
        words: Words,
        hidden: bool,
    ) -> std::io::Result<Self> {
        std::fs::create_dir(&folder)?;
        Ok(Self {
            winget,
            folder,
            words,
            hidden,
            inner: Mutex::default(),
        })
    }

    /// Runs one line of arguments. The first one opens the window.
    pub fn start(&self, arguments: &str) -> Result<Box<dyn Job>, StartError> {
        let mut inner = lock(&self.inner);
        if inner.tree.as_ref().is_some_and(|t| lock(t).ended) {
            inner.tree = None;
        }
        inner.count += 1;
        let number = inner.count;
        hand_over(&self.folder.join(format!("{number}.job")), arguments)
            .map_err(windows::core::Error::from)?;
        let tree = match &inner.tree {
            // Also when the person closed it. The step then reports that, and no new window comes up.
            Some(tree) => tree.clone(),
            None => {
                let shell = format!(
                    r"{}\System32\WindowsPowerShell\v1.0\powershell.exe",
                    windows_folder()
                );
                let open = Arc::new(Mutex::new(Open {
                    tree: Tree::start(&shell, &self.script(number), self.hidden)?,
                    ended: false,
                }));
                inner.tree.insert(open).clone()
            }
        };
        Ok(Box::new(Step {
            tree,
            answer: self.folder.join(format!("{number}.code")),
            screen: self.folder.join(format!("{number}.screen")),
            title: self.words.title.clone(),
            winget: runs_as(&self.winget),
        }))
    }

    /// Nothing follows any more. Out of sight nobody could press Enter.
    pub fn finish(&self, worked: bool) {
        let worked = worked || self.hidden;
        let inner = lock(&self.inner);
        if inner.tree.is_some() {
            let _ = hand_over(
                &self.folder.join(format!("{}.job", inner.count + 1)),
                if worked { "done" } else { "failed" },
            );
        }
    }

    /// For tests: the window goes away without Janitor wanting it.
    #[doc(hidden)]
    pub fn close_like_a_person(&self) {
        if let Some(open) = &lock(&self.inner).tree {
            lock(open).tree.end();
        }
    }

    /// No double quotes in here, the whole script is one argument.
    fn script(&self, first: u32) -> String {
        let text = |t: &str| {
            // PowerShell also takes the curly ones for quotes.
            let clean: String = t
                .chars()
                .filter(|c| !matches!(c, '"' | '“' | '”' | '„' | '\r' | '\n'))
                .collect();
            let doubled = clean.chars().flat_map(|c| {
                let twice = matches!(c, '\'' | '‘' | '’' | '‚' | '‛');
                std::iter::repeat_n(c, if twice { 2 } else { 1 })
            });
            format!("'{}'", doubled.collect::<String>())
        };
        let script = [
            &format!("$folder = {}", text(&self.folder.to_string_lossy())),
            &format!("$winget = {}", text(&self.winget)),
            &format!("$Host.UI.RawUI.WindowTitle = {}", text(&self.words.title)),
            &format!("Write-Host; Write-Host {}", text(&self.words.intro)),
            "[Console]::OutputEncoding = [Text.Encoding]::UTF8",
            &format!("$n = {}", first - 1),
            WATCH,
            "while ($true) { $n++",
            "$job = $folder + '\\' + $n + '.job'",
            // If Janitor is gone, nobody hands over anything any more.
            &format!("while (-not (Test-Path -LiteralPath $job)) {{ if (-not (Get-Process -Id {} -ErrorAction SilentlyContinue)) {{ exit }}; Start-Sleep -Milliseconds 100 }}", std::process::id()),
            "$line = [IO.File]::ReadAllText($job)",
            &format!("if ($line -eq 'done') {{ Write-Host; Write-Host {} -ForegroundColor Green; Start-Sleep -Seconds 4; exit }}", text(&self.words.done)),
            &format!("if ($line -eq 'failed') {{ Write-Host; Write-Host {} -ForegroundColor Yellow; $null = Read-Host; exit }}", text(&self.words.failed)),
            "Write-Host; Write-Host ('> winget ' + $line) -ForegroundColor Cyan",
            "$words = $line.Split(' ')",
            "$now.file = $folder + '\\' + $n",
            "& $winget @words",
            "$code = '{0:X8}' -f $LASTEXITCODE",
            "$now.file = ''",
            "[IO.File]::WriteAllText($folder + '\\' + $n + '.code', $code) }",
        ]
        .join("; ");
        format!("-NoLogo -NoProfile -Command \"{script}\"")
    }
}

/// Looks at the own window a few times per second and writes down what stands there. What winget shows
/// stays untouched that way: once its output goes anywhere else, it shows no progress at all.
/// The mark at the end says that the text is complete.
const WATCH: &str = "$now = [hashtable]::Synchronized(@{ file = '' }); \
    $eye = [PowerShell]::Create().AddScript({ param($ui, $now) while ($true) { Start-Sleep -Milliseconds 250; try { \
    $file = $now.file; if (-not $file) { continue }; \
    $y = $ui.CursorPosition.Y; $w = $ui.BufferSize.Width; \
    $area = New-Object System.Management.Automation.Host.Rectangle 0, ([Math]::Max(0, $y - 40)), ($w - 1), $y; \
    $cells = $ui.GetBufferContents($area); $text = New-Object Text.StringBuilder; \
    for ($r = 0; $r -lt $cells.GetLength(0); $r++) { \
    for ($c = 0; $c -lt $w; $c++) { $cell = $cells[$r, $c]; $null = $text.Append($cell.Character) }; $null = $text.Append([char]10) }; \
    $null = $text.Append('#'); [IO.File]::WriteAllText($file + '.screen', $text.ToString()) } catch { } } }).\
    AddArgument($Host.UI.RawUI).AddArgument($now); $null = $eye.BeginInvoke()";

/// How far the last command on the screen is. Sizes look the same in every language, so only they count.
pub fn read_screen(text: &str) -> Option<Live> {
    let text = text.strip_suffix('#')?;
    let own = text.rfind("> winget ").map_or(text, |at| &text[at..]);
    static SIZES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(\d+(?:[.,]\d+)?) ?([KMG]?B) / (\d+(?:[.,]\d+)?) ?([KMG]?B)").expect("a constant")
    });
    let Some(found) = SIZES.captures_iter(own).last() else {
        return Some(Live { step: Doing::Preparing, done_kb: 0, total_kb: 0 });
    };
    let kb = |number: usize, unit: usize| {
        let factor = match &found[unit] {
            "GB" => 1024.0 * 1024.0,
            "MB" => 1024.0,
            "KB" => 1.0,
            _ => 1.0 / 1024.0,
        };
        found[number].replace(',', ".").parse::<f64>().map_or(0, |n| (n * factor).round() as u64)
    };
    let (done_kb, total_kb) = (kb(1, 2), kb(3, 4));
    let below = &own[found.get(0).expect("the whole").end()..];
    let over = done_kb >= total_kb || !below.trim().is_empty();
    Some(Live { step: if over { Doing::Installing } else { Doing::Downloading }, done_kb, total_kb })
}

impl Drop for Window {
    fn drop(&mut self) {
        // The window may still read its last line.
        let folder = self.folder.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(3));
            let _ = std::fs::remove_dir_all(folder);
        });
    }
}

/// The name of its process. A batch file, as in the tests, runs in the command prompt.
fn runs_as(winget: &str) -> String {
    let path = Path::new(winget);
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("cmd")) {
        return "cmd.exe".into();
    }
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// On Windows 11 the window belongs to Windows Terminal and not to PowerShell, so only its title leads there.
fn by_title(title: &str) -> bool {
    // Without a title any window would do.
    if title.is_empty() {
        return false;
    }
    // SAFETY: plain call, the text lives until it returns.
    let found = unsafe {
        windows::Win32::UI::WindowsAndMessaging::FindWindowW(
            None,
            &windows::core::HSTRING::from(title),
        )
    };
    found.is_ok_and(bring_forward)
}

/// Complete or not there at all.
fn hand_over(file: &Path, text: &str) -> std::io::Result<()> {
    let draft = file.with_extension("draft");
    std::fs::write(&draft, text)?;
    std::fs::rename(draft, file)
}

fn windows_folder() -> String {
    std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())
}

/// One app in the window.
struct Step {
    tree: Arc<Mutex<Open>>,
    answer: PathBuf,
    screen: PathBuf,
    title: String,
    winget: String,
}

impl Job for Step {
    fn look(&mut self) -> Look {
        lock(&self.tree).tree.look()
    }

    fn exit_code(&self) -> Option<u32> {
        // Asked first, so that an answer written just before the end still counts.
        let running = lock(&self.tree).tree.look().running;
        let text = std::fs::read_to_string(&self.answer)
            .ok()
            .filter(|t| t.len() == 8);
        text.and_then(|t| u32::from_str_radix(&t, 16).ok())
            .or((!running).then_some(CLOSED))
    }

    fn show(&self) -> bool {
        // An installer in front comes first.
        lock(&self.tree).tree.show() || by_title(&self.title)
    }

    fn end(&mut self) {
        let mut open = lock(&self.tree);
        open.ended = true;
        open.tree.end();
    }

    fn live(&self) -> Option<Live> {
        let live = read_screen(&std::fs::read_to_string(&self.screen).ok()?)?;
        // Some installers begin without any numbers before them, from the cache for example.
        let begun = live.step == Doing::Preparing && lock(&self.tree).tree.works_for(&self.winget);
        Some(if begun { Live { step: Doing::Installing, ..live } } else { live })
    }
}
