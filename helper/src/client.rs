//! The side of the app. What the helper started looks like any other job from here.

use crate::order::{read, write, Answer, Order, Refusal};
use crate::pipe::Listener;
use janitor_core::environment::data_dir;
use janitor_core::model::ProgramId;
use janitor_core::run::Live;
use janitor_removal::flow::Job;
use janitor_removal::process::{Look, StartError, Tree, LOST};
use janitor_removal::system::Administrator;
use std::fs::{File, OpenOptions};
use std::io::{self, Write as _};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use windows::core::HRESULT;
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;

/// From the click on Yes until the helper is there.
const COMES_WITHIN: Duration = Duration::from_secs(30);

#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    /// The person said no when Windows asked.
    #[error("denied")]
    Denied,
    #[error("{0}")]
    Failed(String),
}

impl From<Refusal> for StartError {
    fn from(why: Refusal) -> Self {
        let code = match why {
            Refusal::Windows(code) => code as u32,
            Refusal::Lost | Refusal::Late => LOST,
            Refusal::Gone => 0x8007_0002,
            Refusal::Busy => 0x8007_00AA,
            Refusal::Invalid | Refusal::NotMine(_) => 0x8007_0057,
        };
        StartError::Windows(HRESULT(code as i32).into())
    }
}

/// One line per order and per question of Windows, next to the other data of the app. Without it nobody could tell afterwards why
/// Windows asked once more.
pub fn note(what: &str) {
    const LONGEST: u64 = 64 << 10;
    let file = data_dir().join("helper.log");
    let long = std::fs::metadata(&file).is_ok_and(|m| m.len() > LONGEST);
    let seconds = std::time::UNIX_EPOCH.elapsed().map_or(0, |t| t.as_secs());
    if let Ok(mut to) = OpenOptions::new().create(true).write(true).append(!long).truncate(long).open(file) {
        let _ = writeln!(to, "{seconds} {what}");
    }
}

struct Line {
    /// `None` once it broke. It never comes back.
    pipe: Option<File>,
    process: u32,
}

#[derive(Clone)]
pub struct Helper(Arc<Mutex<Line>>);

impl Helper {
    /// Windows asks the person. Waits for the answer and for the helper.
    pub fn open(program: &Path) -> Result<Self, OpenError> {
        let failed = |e: &dyn std::fmt::Display| OpenError::Failed(e.to_string());
        let listener = Listener::new().map_err(|e| failed(&e))?;
        let tree = Tree::start_as_administrator(&program.to_string_lossy(), listener.name()).map_err(|e| match e {
            StartError::Denied => OpenError::Denied,
            StartError::Windows(e) => failed(&e),
        })?;
        let pipe =
            listener.accept(tree.id(), &|| tree.exit_code().is_none(), COMES_WITHIN).map_err(|e| failed(&e))?;
        let helper = Self::over(pipe);
        helper.line(|line| line.process = tree.id());
        Ok(helper)
    }

    /// Over a connection that exists already.
    pub fn over(pipe: File) -> Self {
        Self(Arc::new(Mutex::new(Line { pipe: Some(pipe), process: 0 })))
    }

    fn line<T>(&self, work: impl FnOnce(&mut Line) -> T) -> T {
        work(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn ask(&self, order: &Order) -> Result<Answer, Refusal> {
        self.line(|line| {
            let pipe = line.pipe.as_mut().ok_or(Refusal::Lost)?;
            let answer: io::Result<Answer> = write(pipe, order).and_then(|()| read(pipe));
            match answer {
                Ok(Answer::Refused { why }) => Err(why),
                Ok(answer) => Ok(answer),
                Err(_) => {
                    line.pipe = None;
                    Err(Refusal::Lost)
                }
            }
        })
    }

    /// A run begins. False if the helper is gone or its time is up.
    pub fn begin(&self) -> bool {
        self.ask(&Order::Begin).is_ok()
    }

    /// Whether it still answers, so that Windows would not ask for it again.
    pub fn is_there(&self) -> bool {
        !matches!(self.ask(&Order::Look), Err(Refusal::Lost))
    }

    /// The run is over. The helper stays a while for another try.
    pub fn end(&self) {
        let _ = self.ask(&Order::End);
    }

    /// The helper ends.
    pub fn close(&self) {
        self.line(|line| line.pipe = None);
    }

    pub fn remove(&self, id: &ProgramId) -> Result<Box<dyn Job>, Refusal> {
        self.start(&Order::Remove { id: id.to_string() })
    }

    pub fn update(&self, id: &str) -> Result<Box<dyn Job>, Refusal> {
        self.start(&Order::Update { id: id.into() })
    }

    pub fn install(&self, id: &str) -> Result<Box<dyn Job>, Refusal> {
        self.start(&Order::Install { id: id.into() })
    }

    fn start(&self, order: &Order) -> Result<Box<dyn Job>, Refusal> {
        let result = self.ask(order);
        // Only one that Windows let in, not the ones of the tests.
        let real = self.line(|line| line.process != 0);
        real.then(|| note(&match &result {
            Ok(_) => format!("{order:?}: started"),
            Err(why) => format!("{order:?}: {why:?}"),
        }));
        result?;
        Ok(Box::new(Remote { helper: self.clone(), code: None, live: None }))
    }
}

/// Something the helper started. Keeps what the last look brought.
struct Remote {
    helper: Helper,
    code: Option<u32>,
    live: Option<Live>,
}

impl Drop for Remote {
    /// What it left running must not keep the next one waiting.
    fn drop(&mut self) {
        let _ = self.helper.ask(&Order::LetGo);
    }
}

impl Administrator for Helper {
    fn remove(&self, id: &ProgramId) -> Option<Result<Box<dyn Job>, StartError>> {
        match Helper::remove(self, id) {
            Err(Refusal::NotMine(_)) => None,
            result => Some(result.map_err(StartError::from)),
        }
    }
}

impl Job for Remote {
    fn look(&mut self) -> Look {
        match self.helper.ask(&Order::Look) {
            Ok(Answer::Look { running, idle_ms, window, code, live }) => {
                (self.code, self.live) = (code, live);
                Look { running, idle: Duration::from_millis(idle_ms), window }
            }
            _ => {
                (self.code, self.live) = (Some(LOST), None);
                Look { running: false, idle: Duration::ZERO, window: false }
            }
        }
    }

    fn exit_code(&self) -> Option<u32> {
        self.code
    }

    fn show(&self) -> bool {
        // Only the program in front may hand that place on.
        let process = self.helper.line(|line| line.process);
        // SAFETY: plain call, a wrong number only makes it fail.
        let _ = unsafe { AllowSetForegroundWindow(process) };
        matches!(self.helper.ask(&Order::Show), Ok(Answer::Shown { yes: true }))
    }

    fn end(&mut self) {
        let _ = self.helper.ask(&Order::Stop);
    }

    fn live(&self) -> Option<Live> {
        self.live
    }
}
