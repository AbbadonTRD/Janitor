//! Starts an uninstaller and follows everything it starts. Many copy themselves to the temp folder
//! and go on there, so the first process ending means nothing.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};
use windows::core::{w, Owned, BOOL, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_BAD_LENGTH, ERROR_CANCELLED, ERROR_ELEVATION_REQUIRED, ERROR_INVALID_PARAMETER,
    FILETIME, HANDLE, HWND, LPARAM, WAIT_TIMEOUT, WPARAM,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Module32FirstW, Module32NextW, Process32FirstW, Process32NextW, MODULEENTRY32W, PROCESSENTRY32W,
    TH32CS_SNAPMODULE, TH32CS_SNAPMODULE32, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::JobObjects::*;
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX2};
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::System::RemoteDesktop::{WTSEnumerateProcessesW, WTSFreeMemory};
use windows::Win32::System::StationsAndDesktops::{CloseDesktop, OpenInputDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::*;

/// A page an uninstaller opens as goodbye does not count as part of it.
const NOT_PART: [&str; 11] = [
    "msedge.exe", "chrome.exe", "firefox.exe", "zen.exe", "brave.exe", "opera.exe", "vivaldi.exe", "arc.exe",
    "librewolf.exe", "iexplore.exe", "explorer.exe",
];
/// Less processor time than this per second counts as asleep.
const ASLEEP: f64 = 0.03;
/// What a job reports as its code when the helper that ran it is gone: a pipe with nobody at the other end.
pub const LOST: u32 = 0x8007_00E9;

#[derive(Debug, thiserror::Error)]
pub enum StartError {
    /// The person said no when Windows asked.
    #[error("denied")]
    Denied,
    #[error("{0}")]
    Windows(#[from] windows::core::Error),
}

/// The note for something that did not start.
pub fn start_note(e: &windows::core::Error) -> String {
    match e.code().0 as u32 {
        LOST => "helperLost".into(),
        code => format!("start:{code:08X}"),
    }
}

struct Member {
    handle: Option<Owned<HANDLE>>,
    created: u64,
    parent: u32,
    name: String,
    /// It ended before it could be opened, and this is when that was seen. Windows keeps a number only for as long
    /// as somebody has the process open, so this one may belong to a stranger by now.
    gone: Option<u64>,
}

pub struct Tree {
    first: Owned<HANDLE>,
    /// When the first one was created. Nothing older belongs to it.
    began: u64,
    job: Option<Owned<HANDLE>>,
    members: HashMap<u32, Member>,
    work: Work,
    checked: Instant,
    active: Instant,
}

// SAFETY: process and job handles belong to the whole process, any thread may use them.
unsafe impl Send for Tree {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub running: bool,
    /// How long nothing has happened.
    pub idle: Duration,
    /// At least one window is visible.
    pub window: bool,
}

#[derive(Default, Clone, Copy, PartialEq)]
struct Work {
    cpu: u64,
    written: u64,
}

impl Tree {
    /// With administrator rights. Windows asks the person and names the program.
    pub fn start_as_administrator(file: &str, arguments: &str) -> Result<Self, StartError> {
        // Programs also look for their files where they are started, so not in a folder of the account.
        Self::start_elevated(file, arguments, &crate::system::system_folder())
    }

    /// `file` must be a full path. It is always quoted, so Windows cannot take a shorter name for it.
    /// `hidden` keeps the black window of console programs away. One that asks something needs it.
    pub fn start(file: &str, arguments: &str, hidden: bool) -> Result<Self, StartError> {
        let folder = std::env::temp_dir();
        match create(file, arguments, &folder.to_string_lossy(), hidden) {
            Ok(tree) => Ok(tree),
            Err(e) if e.code() == ERROR_ELEVATION_REQUIRED.to_hresult() => {
                Self::start_as_administrator(file, arguments)
            }
            Err(e) => Err(e.into()),
        }
    }

    /// Windows asks the person. The new process does not belong to our job.
    fn start_elevated(file: &str, arguments: &str, folder: &str) -> Result<Self, StartError> {
        let (file, arguments, folder) = (HSTRING::from(file), HSTRING::from(arguments), HSTRING::from(folder));
        // Without a window of ours Windows takes the question for one from the background, and it only blinks.
        let owner = front_window().or_else(|| windows_of(&[std::process::id()]).first().copied()).unwrap_or_default();
        let mut info = SHELLEXECUTEINFOW {
            hwnd: owner,
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI,
            lpVerb: windows::core::w!("runas"),
            lpFile: PCWSTR(file.as_ptr()),
            lpParameters: PCWSTR(arguments.as_ptr()),
            lpDirectory: PCWSTR(folder.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        // SAFETY: all texts live until the call returns.
        unsafe { ShellExecuteExW(&mut info) }.map_err(|e| {
            if e.code() == ERROR_CANCELLED.to_hresult() { StartError::Denied } else { StartError::Windows(e) }
        })?;
        if info.hProcess.is_invalid() {
            return Err(windows::core::Error::from(ERROR_ELEVATION_REQUIRED).into());
        }
        // SAFETY: Windows gave us this handle, we close it once.
        Ok(unsafe { Self::new(Owned::new(info.hProcess), None) })
    }

    unsafe fn new(first: Owned<HANDLE>, job: Option<Owned<HANDLE>>) -> Self {
        let id = GetProcessId(*first);
        let mut own = HANDLE::default();
        let me = GetCurrentProcess();
        let access = PROCESS_QUERY_LIMITED_INFORMATION.0;
        let copied = windows::Win32::Foundation::DuplicateHandle(
            me, *first, me, &mut own, access, false, Default::default(),
        );
        let handle = copied.ok().map(|()| Owned::new(own));
        let began = created(*first);
        let member = Member { handle, created: began, parent: 0, name: String::new(), gone: None };
        let now = Instant::now();
        Self { first, began, job, members: HashMap::from([(id, member)]), work: Work::default(), checked: now, active: now }
    }

    /// Finds new members and looks what they do. Call it several times per second.
    pub fn look(&mut self) -> Look {
        self.look_at(processes)
    }

    fn look_at(&mut self, mut list: impl FnMut() -> Vec<Process>) -> Look {
        let mut find = |tree: &mut Self| {
            let processes = list();
            let found = tree.adopt(&processes);
            (found, tree.running(&processes.iter().map(|p| (p.id, p)).collect()))
        };
        let (mut changed, mut running) = find(self);
        // The list is a moment older than the answer who still runs. In between one may have started its copy and
        // ended. Only a list from after the end shows that nobody took over.
        while running.is_empty() {
            let (found, now) = find(self);
            changed |= found;
            running = now;
            if !found {
                break;
            }
        }
        let mut work = Work::default();
        for id in &running {
            if let Some(handle) = self.members.get(id).and_then(|m| m.handle.as_ref()) {
                let one = measure(**handle);
                work.cpu += one.cpu;
                work.written += one.written;
            }
        }
        // Everything that ended is forgotten together with its work.
        let seconds = self.checked.elapsed().as_secs_f64();
        if seconds >= 1.0 {
            let used = work.cpu.abs_diff(self.work.cpu) as f64 / 10_000_000.0;
            changed |= used / seconds > ASLEEP || work.written != self.work.written;
            self.work = work;
            self.checked = Instant::now();
        }
        if changed {
            self.active = Instant::now();
        }
        Look { running: !running.is_empty(), idle: self.active.elapsed(), window: !windows_of(&running).is_empty() }
    }

    fn adopt(&mut self, processes: &[Process]) -> bool {
        let mut found = false;
        let in_job = self.job.as_ref().map(|job| job_members(**job)).unwrap_or_default();
        loop {
            let new: Vec<&Process> = processes
                .iter()
                .filter(|p| !self.members.contains_key(&p.id))
                .filter(|p| in_job.contains(&p.id) || self.members.contains_key(&p.parent))
                .filter(|p| !NOT_PART.iter().any(|n| p.name.eq_ignore_ascii_case(n)))
                .collect();
            let before = self.members.len();
            for p in new {
                let (handle, gone) = match open(p.id, PROCESS_QUERY_LIMITED_INFORMATION) {
                    Ok(handle) => (Some(handle), None),
                    Err(e) => (None, (e.code() == ERROR_INVALID_PARAMETER.to_hresult()).then(now)),
                };
                let created = handle.as_ref().map_or(0, |h| created(**h));
                // A number is used again after a while. A child is never older than its parent, and it was not
                // started after its end.
                let (from, to) = self.members.get(&p.parent).map_or((0, None), |m| (m.created, m.gone));
                let fits = created == 0 || created >= from.max(self.began) && to.is_none_or(|to| created <= to);
                if !fits && !in_job.contains(&p.id) {
                    continue;
                }
                self.members.insert(p.id, Member { handle, created, parent: p.parent, name: p.name.clone(), gone });
            }
            if self.members.len() == before {
                return found;
            }
            found = true;
        }
    }

    fn running(&self, alive: &HashMap<u32, &Process>) -> Vec<u32> {
        let is_running = |(id, member): &(&u32, &Member)| {
            alive.get(id).is_some_and(|p| match &member.handle {
                Some(handle) => exit_code(**handle).is_none(),
                // This account may not open it, so only what the list says is left.
                None => member.gone.is_none() && p.parent == member.parent && p.name == member.name,
            })
        };
        self.members.iter().filter(is_running).map(|(id, _)| *id).collect()
    }

    /// Number of the first process.
    pub fn id(&self) -> u32 {
        // SAFETY: plain call with a valid handle.
        unsafe { GetProcessId(*self.first) }
    }

    /// What the first process returned. `None` while it runs.
    pub fn exit_code(&self) -> Option<u32> {
        exit_code(*self.first)
    }

    /// The program with this name has started another one that still runs.
    pub fn works_for(&self, name: &str) -> bool {
        let all = processes();
        let mine = |p: &&Process| self.members.contains_key(&p.id);
        let bosses: Vec<u32> = all.iter().filter(mine).filter(|p| p.name.eq_ignore_ascii_case(name)).map(|p| p.id).collect();
        all.iter().filter(mine).any(|p| bosses.contains(&p.parent) && !p.name.eq_ignore_ascii_case("conhost.exe"))
    }

    /// Brings its window to the front.
    pub fn show(&self) -> bool {
        let ids: Vec<u32> = self.members.keys().copied().collect();
        let Some(&window) = windows_of(&ids).first() else { return false };
        bring_forward(window)
    }

    /// Ends everything that still runs. The program may be half removed after that.
    pub fn end(&mut self) {
        let processes = processes();
        self.adopt(&processes);
        for (id, member) in &self.members {
            let Ok(handle) = open(*id, PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION) else { continue };
            // SAFETY: the creation time proves that it is still the same process.
            if member.created != 0 && created(*handle) == member.created {
                let _ = unsafe { TerminateProcess(*handle, 1) };
            }
        }
        if let Some(job) = &self.job {
            // SAFETY: the job only contains what we started.
            let _ = unsafe { TerminateJobObject(**job, 1) };
        }
    }
}

fn create(file: &str, arguments: &str, folder: &str, hidden: bool) -> windows::core::Result<Tree> {
    let mut line: Vec<u16> = format!("\"{file}\" {arguments}").trim_end().encode_utf16().chain([0]).collect();
    let folder = HSTRING::from(folder);
    let info = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
    let mut process = PROCESS_INFORMATION::default();
    // SAFETY: all buffers live until the calls return, every handle is closed exactly once.
    unsafe {
        CreateProcessW(
            None,
            Some(PWSTR(line.as_mut_ptr())),
            None,
            None,
            false,
            CREATE_SUSPENDED | if hidden { CREATE_NO_WINDOW } else { CREATE_NEW_CONSOLE },
            None,
            &folder,
            &info,
            &mut process,
        )?;
        let thread = Owned::new(process.hThread);
        // Without a job the children are still found by their parents.
        let job = job().ok().filter(|job| AssignProcessToJobObject(**job, process.hProcess).is_ok());
        let tree = Tree::new(Owned::new(process.hProcess), job);
        ResumeThread(*thread);
        Ok(tree)
    }
}

/// Children may leave the job, and closing the app never ends an uninstaller.
fn job() -> windows::core::Result<Owned<HANDLE>> {
    // SAFETY: the structure and its length belong together.
    unsafe {
        let job = Owned::new(CreateJobObjectW(None, None)?);
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_BREAKAWAY_OK;
        SetInformationJobObject(
            *job,
            JobObjectExtendedLimitInformation,
            &limits as *const _ as _,
            size_of_val(&limits) as u32,
        )?;
        Ok(job)
    }
}

fn job_members(job: HANDLE) -> HashSet<u32> {
    const MOST: usize = 256;
    #[repr(C)]
    struct List {
        head: JOBOBJECT_BASIC_PROCESS_ID_LIST,
        rest: [usize; MOST - 1],
    }
    let mut list = List { head: Default::default(), rest: [0; MOST - 1] };
    // SAFETY: Windows writes at most the length of the structure and says how many it wrote.
    unsafe {
        let length = size_of::<List>() as u32;
        if QueryInformationJobObject(Some(job), JobObjectBasicProcessIdList, &mut list as *mut _ as _, length, None)
            .is_err()
        {
            return HashSet::new();
        }
        let count = (list.head.NumberOfProcessIdsInList as usize).min(MOST);
        let first = std::ptr::addr_of!(list)
            .cast::<u8>()
            .add(std::mem::offset_of!(JOBOBJECT_BASIC_PROCESS_ID_LIST, ProcessIdList))
            .cast::<usize>();
        (0..count).map(|i| *first.add(i) as u32).collect()
    }
}

pub struct Process {
    pub id: u32,
    pub parent: u32,
    pub name: String,
}

pub fn processes() -> Vec<Process> {
    let mut list = Vec::new();
    // SAFETY: the entry carries its own length, the snapshot is closed once.
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return list };
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more {
            let end = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            list.push(Process {
                id: entry.th32ProcessID,
                parent: entry.th32ParentProcessID,
                name: String::from_utf16_lossy(&entry.szExeFile[..end]),
            });
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    list
}

/// Full paths of what a process has loaded. Empty if this account may not know it.
pub fn modules(id: u32) -> Vec<String> {
    let mut list = Vec::new();
    // Number 0 would mean this process here.
    if id == 0 {
        return list;
    }
    // Fails now and then while the process is loading something, and is meant to be asked again.
    // SAFETY: plain call, the snapshot is closed below.
    let ask = || unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, id) };
    let again = |e: &windows::core::Error| e.code() == ERROR_BAD_LENGTH.to_hresult();
    let mut taken = ask();
    for _ in 0..3 {
        if taken.as_ref().is_err_and(again) {
            taken = ask();
        }
    }
    let Ok(snapshot) = taken else { return list };
    // SAFETY: the entry carries its own length, the snapshot is closed once.
    unsafe {
        let mut entry = MODULEENTRY32W { dwSize: size_of::<MODULEENTRY32W>() as u32, ..Default::default() };
        let mut more = Module32FirstW(snapshot, &mut entry).is_ok();
        while more {
            let end = entry.szExePath.iter().position(|&c| c == 0).unwrap_or(entry.szExePath.len());
            list.push(String::from_utf16_lossy(&entry.szExePath[..end]));
            more = Module32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    list
}

/// Whether Windows itself is installing or removing something right now. It does that in a service, so what
/// asked for it has no program of its own running.
pub fn windows_installs() -> bool {
    is_taken(w!(r"Global\_MSIExecute"))
}

/// Whether somebody has this mark at the moment. One that is free is given back at once.
fn is_taken(name: PCWSTR) -> bool {
    // SAFETY: the handle is closed once, and this thread gives back what it took.
    unsafe {
        let Ok(mark) = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, name) else { return false };
        let mark = Owned::new(mark);
        if WaitForSingleObject(*mark, 0) == WAIT_TIMEOUT {
            return true;
        }
        let _ = ReleaseMutex(*mark);
        false
    }
}

fn open(id: u32, access: PROCESS_ACCESS_RIGHTS) -> windows::core::Result<Owned<HANDLE>> {
    // SAFETY: a new handle that is closed once.
    unsafe { OpenProcess(access, false, id).map(|h| Owned::new(h)) }
}

/// Like the time a process was created.
fn now() -> u64 {
    // SAFETY: plain call.
    number(unsafe { GetSystemTimeAsFileTime() })
}

fn exit_code(process: HANDLE) -> Option<u32> {
    const STILL_ACTIVE: u32 = 259;
    let mut code = 0;
    // SAFETY: plain call with a valid handle.
    unsafe { GetExitCodeProcess(process, &mut code) }.ok()?;
    (code != STILL_ACTIVE).then_some(code)
}

fn number(time: FILETIME) -> u64 {
    (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
}

fn times(process: HANDLE) -> [u64; 3] {
    let [mut created, mut ended, mut kernel, mut user] = [FILETIME::default(); 4];
    // SAFETY: Windows fills all four.
    match unsafe { GetProcessTimes(process, &mut created, &mut ended, &mut kernel, &mut user) } {
        Ok(()) => [number(created), number(kernel), number(user)],
        Err(_) => [0; 3],
    }
}

fn created(process: HANDLE) -> u64 {
    times(process)[0]
}

fn measure(process: HANDLE) -> Work {
    let [_, kernel, user] = times(process);
    let mut io = IO_COUNTERS::default();
    // SAFETY: plain call, zeros stay if it fails.
    let _ = unsafe { GetProcessIoCounters(process, &mut io) };
    Work { cpu: kernel + user, written: io.WriteOperationCount + io.OtherOperationCount / 64 }
}

/// Full path of a running program, if this account may know it.
pub fn image(id: u32) -> Option<String> {
    let process = open(id, PROCESS_QUERY_LIMITED_INFORMATION).ok()?;
    let mut buffer = vec![0u16; 32 * 1024];
    let mut length = buffer.len() as u32;
    // SAFETY: Windows writes at most `length` characters.
    unsafe { QueryFullProcessImageNameW(*process, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut length) }.ok()?;
    Some(String::from_utf16_lossy(&buffer[..length as usize]))
}

/// Memory nobody else shares, as the task manager shows it.
pub fn memory_kb(id: u32) -> Option<u64> {
    let process = open(id, PROCESS_QUERY_LIMITED_INFORMATION).ok()?;
    let mut counters = PROCESS_MEMORY_COUNTERS_EX2::default();
    let size = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
    // SAFETY: Windows writes at most `size` bytes into the structure.
    unsafe { GetProcessMemoryInfo(*process, (&raw mut counters).cast(), size) }.ok()?;
    Some(counters.PrivateWorkingSetSize as u64 / 1024)
}

/// Visible windows of these processes, the front one first.
pub fn windows_of(ids: &[u32]) -> Vec<HWND> {
    search(ids, Which::Named)
}

#[derive(Clone, Copy, PartialEq)]
enum Which {
    /// With a title, as in the taskbar.
    Named,
    /// Everything that can be seen.
    Visible,
    /// Also what a program next to the clock keeps for itself.
    All,
}

fn search(ids: &[u32], which: Which) -> Vec<HWND> {
    struct Search<'a> {
        ids: &'a [u32],
        which: Which,
        found: Vec<HWND>,
    }
    unsafe extern "system" fn each(window: HWND, data: LPARAM) -> BOOL {
        // SAFETY: the pointer comes from the call below and lives as long as it.
        let search = unsafe { &mut *(data.0 as *mut Search) };
        let mut id = 0;
        // SAFETY: plain calls with a window Windows just gave us.
        unsafe {
            GetWindowThreadProcessId(window, Some(&mut id));
            let shows = || {
                let tool = GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0;
                !tool && GetWindowTextLengthW(window) > 0
            };
            let visible = || IsWindowVisible(window).as_bool();
            let right = match search.which {
                Which::Named => visible() && shows(),
                Which::Visible => visible(),
                Which::All => true,
            };
            if right && search.ids.contains(&id) {
                search.found.push(window);
            }
        }
        true.into()
    }
    let mut search = Search { ids, which, found: Vec::new() };
    if !ids.is_empty() {
        // SAFETY: the callback only runs during this call.
        let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut search as *mut _ as isize)) };
    }
    search.found
}

/// The window the person works in, if it is one of ours.
fn front_window() -> Option<HWND> {
    let mut id = 0;
    // SAFETY: plain calls, a window that is gone only leaves the zero.
    let window = unsafe { GetForegroundWindow() };
    unsafe { GetWindowThreadProcessId(window, Some(&mut id)) };
    (id == std::process::id()).then_some(window)
}

/// Whether the person works in this program right now.
pub fn in_front() -> bool {
    front_window().is_some()
}

pub fn bring_forward(window: HWND) -> bool {
    // SAFETY: plain calls, a window that is gone only makes them fail.
    unsafe {
        if IsIconic(window).as_bool() {
            let _ = ShowWindow(window, SW_RESTORE);
        }
        SetForegroundWindow(window).as_bool()
    }
}

/// Puts a window of ours above all others again. Windows may refuse to give it the keyboard, the place
/// on top it does not refuse.
pub fn keep_on_top(window: isize) -> bool {
    let window = HWND(window as _);
    // SAFETY: plain calls, a window that is gone only makes them fail.
    unsafe {
        for place in [HWND_TOPMOST, HWND_NOTOPMOST] {
            let _ = SetWindowPos(window, Some(place), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
    bring_forward(window);
    in_front()
}

/// Windows asks for administrator rights. When the asking program is not in front, that question
/// only blinks in the taskbar, and everything waits for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// The file it is about, if its title says so.
    pub file: Option<String>,
    window: Option<isize>,
}

pub fn question() -> Option<Question> {
    question_in(&processes())
}

pub fn question_in(processes: &[Process]) -> Option<Question> {
    let own = session(std::process::id());
    let asking = processes.iter().filter(|p| p.name.eq_ignore_ascii_case("consent.exe"));
    let ids: Vec<u32> = asking.map(|p| p.id).filter(|id| session(*id) == own).collect();
    if ids.is_empty() {
        return None;
    }
    // Once the question fills the screen, its window is out of our sight.
    let window = windows_of(&ids).first().copied().or_else(|| search(&ids, Which::Visible).first().copied());
    Some(Question { file: window.and_then(|w| asked_about(&title(w))), window: window.map(|w| w.0 as isize) })
}

impl Question {
    /// Whether there is something to bring to the front.
    pub fn has_window(&self) -> bool {
        self.window.is_some()
    }

    /// Tries to bring it to the front. Windows decides, and only listens to the program in front.
    pub fn show(&self) -> bool {
        self.window.is_some_and(|w| {
            let window = HWND(w as _);
            bring_forward(window);
            // It belongs to the system, so nobody else may restore it. This is what the taskbar does.
            // SAFETY: plain calls, a window that is gone only makes them fail.
            unsafe {
                if IsIconic(window).as_bool() || GetForegroundWindow() != window {
                    SwitchToThisWindow(window, true);
                }
            }
            // Windows takes a moment to change to the locked screen on which it asks.
            (0..20).any(|_| {
                std::thread::sleep(Duration::from_millis(50));
                locked_screen() || unsafe { GetForegroundWindow() } == window
            })
        })
    }
}

/// Whether the person sees the screen on which Windows asks and that no program can reach.
fn locked_screen() -> bool {
    // SAFETY: plain call, the desktop is closed once.
    match unsafe { OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) } {
        Ok(desktop) => {
            let _ = unsafe { CloseDesktop(desktop) };
            false
        }
        Err(e) => e.code() == ERROR_ACCESS_DENIED.to_hresult(),
    }
}

/// The title is a sentence in the language of Windows, the name of the file in it is not.
pub fn asked_about(title: &str) -> Option<String> {
    static FILE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r#"(?i)[^\\/:*?"<>|«»„“”]*?\.(?:exe|msi|msix|bat|cmd)\b"#).expect("a constant")
    });
    FILE.find(title).map(|m| m.as_str().trim().to_string()).filter(|f| !f.is_empty())
}

fn title(window: HWND) -> String {
    let mut buffer = [0u16; 512];
    // SAFETY: Windows writes at most the length of the buffer.
    let length = unsafe { GetWindowTextW(window, &mut buffer) };
    String::from_utf16_lossy(&buffer[..usize::try_from(length).unwrap_or(0)])
}

/// The desktop session a process belongs to.
pub fn session(id: u32) -> Option<u32> {
    own_session(id).or_else(|| system_session(id))
}

/// The other way tells nothing about programs of the system, and the question of Windows is one of them.
fn system_session(id: u32) -> Option<u32> {
    let (mut list, mut count) = (std::ptr::null_mut(), 0);
    // SAFETY: Windows hands over `count` entries, they are only read here and freed once.
    unsafe {
        WTSEnumerateProcessesW(None, 0, 1, &mut list, &mut count).ok()?;
        let all = std::slice::from_raw_parts(list, count as usize);
        let session = all.iter().find(|p| p.ProcessId == id).map(|p| p.SessionId);
        WTSFreeMemory(list.cast());
        session
    }
}

fn own_session(id: u32) -> Option<u32> {
    let mut session = 0;
    // SAFETY: plain call.
    unsafe { windows::Win32::System::RemoteDesktop::ProcessIdToSessionId(id, &mut session) }.ok().map(|()| session)
}

/// winget runs one installation at a time on the whole PC. True if somebody else has its turn.
pub fn others_install(processes: &[Process], own: u32) -> bool {
    let parent = |id: u32| processes.iter().find(|p| p.id == id).map(|p| p.parent);
    let mine = |id: u32| {
        // Numbers are used again, so a chain could be a circle.
        std::iter::successors(Some(id), |id| parent(*id)).take(32).any(|id| id == own)
    };
    processes.iter().any(|p| p.name.eq_ignore_ascii_case("winget.exe") && !mine(p.id))
}

/// Asks these processes to close like a click on the X. Unsaved work can still be saved.
pub fn ask_to_close(ids: &[u32]) {
    for window in windows_of(ids) {
        // SAFETY: only posts a message.
        let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
}

/// For programs nobody sees: the same question and the same order as when Windows shuts down, so each can still save.
/// False if one objects.
pub fn ask_to_end(ids: &[u32]) -> bool {
    let windows = search(ids, Which::All);
    let send = |window: &HWND, message, yes: bool| {
        let mut answer = 0;
        let (yes, why) = (WPARAM(yes.into()), LPARAM(ENDSESSION_CLOSEAPP as isize));
        // SAFETY: both messages only carry numbers. A window that hangs is given up after two seconds.
        let came = unsafe { SendMessageTimeoutW(*window, message, yes, why, SMTO_ABORTIFHUNG, 2000, Some(&mut answer)) };
        came.0 == 0 || answer != 0
    };
    let agree = windows.iter().all(|w| send(w, WM_QUERYENDSESSION, false));
    for window in &windows {
        send(window, WM_ENDSESSION, agree);
    }
    agree
}

/// Without asking.
pub fn end(ids: &[u32]) {
    for id in ids {
        if let Ok(process) = open(*id, PROCESS_TERMINATE) {
            // SAFETY: plain call with a valid handle.
            let _ = unsafe { TerminateProcess(*process, 1) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Child, Command, Stdio};
    use std::sync::mpsc::channel;

    /// Waits until it is told to end.
    fn waiting() -> Child {
        Command::new("cmd.exe").args(["/d", "/c", "pause"]).stdin(Stdio::piped()).stdout(Stdio::null()).spawn().unwrap()
    }

    /// Many installers start helpers that live for a moment. One that ended before it could be opened leaves only
    /// its number, and Windows gives that to somebody else.
    #[test]
    fn a_number_that_was_given_away_is_no_member() {
        // Numbers are multiples of 4, and none is this high.
        const ENDED: u32 = 0x7FFF_FFF0;
        let process = |id, parent, name: &str| Process { id, parent, name: name.into() };
        let running = |tree: &Tree, list: &[Process]| {
            let mut ids = tree.running(&list.iter().map(|p| (p.id, p)).collect());
            ids.sort();
            ids
        };
        // Somebody who had that number long before may have left a child, too.
        let older = waiting();
        std::thread::sleep(Duration::from_millis(50));
        let mut tree = Tree::start(r"C:\Windows\System32\cmd.exe", "/d /c pause", true).unwrap();
        let first = tree.id();
        let mut child = waiting();
        std::thread::sleep(Duration::from_millis(50));
        tree.adopt(&[process(ENDED, first, "git.exe")]);
        std::thread::sleep(Duration::from_millis(50));
        let stranger = waiting();
        // The same number is a service now, which has just started something.
        let list = [
            process(first, 1, "cmd.exe"),
            process(ENDED, 1, "svchost.exe"),
            process(older.id(), ENDED, "cmd.exe"),
            process(child.id(), ENDED, "cmd.exe"),
            process(stranger.id(), ENDED, "cmd.exe"),
        ];
        tree.adopt(&list);
        let mut own = vec![first, child.id()];
        own.sort();
        assert_eq!(running(&tree, &list), own);
        tree.end();
        assert!(child.wait().is_ok_and(|code| !code.success()));
        for mut stranger in [older, stranger] {
            assert!(stranger.try_wait().unwrap().is_none(), "a stranger is never ended");
            stranger.kill().unwrap();
            stranger.wait().unwrap();
        }
    }

    /// The same way Windows marks that it installs something. A thread has it, so another one has to look.
    #[test]
    fn a_mark_counts_only_while_somebody_has_it() {
        let name = HSTRING::from(format!("JanitorTest-{}", std::process::id()));
        assert!(!is_taken(PCWSTR(name.as_ptr())), "there is none yet");
        let ((taken, is_there), (done, go_on), (free, is_free), (end, over)) = (channel(), channel::<()>(), channel(), channel::<()>());
        let own = name.clone();
        let other = std::thread::spawn(move || {
            // SAFETY: closed once, and given back by the thread that has it.
            unsafe {
                let mark = Owned::new(CreateMutexW(None, true, &own).unwrap());
                taken.send(()).unwrap();
                go_on.recv().unwrap();
                ReleaseMutex(*mark).unwrap();
                free.send(()).unwrap();
                over.recv().unwrap();
            }
        });
        let look = || is_taken(PCWSTR(name.as_ptr()));
        is_there.recv().unwrap();
        let during = look();
        done.send(()).unwrap();
        is_free.recv().unwrap();
        // Twice, because the first look must not keep it.
        let after = [look(), std::thread::spawn({ let name = name.clone(); move || is_taken(PCWSTR(name.as_ptr())) }).join().unwrap()];
        end.send(()).unwrap();
        other.join().unwrap();
        assert_eq!((during, after), (true, [false, false]));
    }

    /// The list that `look` takes first is the one from before the copy started.
    #[test]
    fn who_hands_over_in_the_middle_of_a_look_is_not_done() {
        let cmd = format!(r"{}\cmd.exe", crate::system::system_folder());
        let mut tree = Tree::start(&cmd, r#"/d /c start /b "" ping -n 4 127.0.0.1"#, true).unwrap();
        let first = Process { id: tree.id(), parent: 0, name: "cmd.exe".into() };
        let started = Instant::now();
        while tree.exit_code().is_none() {
            assert!(started.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut old = Some(vec![first]);
        assert!(tree.look_at(|| old.take().unwrap_or_else(processes)).running, "the copy still runs");
        while tree.look().running {
            assert!(started.elapsed() < Duration::from_secs(20));
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}
