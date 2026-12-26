//! What a program without a window writes on its screen. winget only tells how far it is where it has one,
//! and the size of its file says nothing: Windows takes the whole room for it before the first byte is there.

use windows::core::{w, Owned};
use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
use windows::Win32::Storage::FileSystem::{CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows::Win32::System::Console::*;

/// More than winget ever shows of one app.
const LINES: usize = 40;

/// Lets go again, whatever happens in between. A process can only have one.
struct Attached;

impl Drop for Attached {
    fn drop(&mut self) {
        // SAFETY: plain call.
        let _ = unsafe { FreeConsole() };
    }
}

/// The last lines on the screen of this process. `None` if it has none or is gone.
pub fn read(process: u32) -> Option<String> {
    // SAFETY: every buffer is as long as the call is told, and the handle is closed before the console goes.
    unsafe {
        AttachConsole(process).ok()?;
        let _attached = Attached;
        let access = (GENERIC_READ | GENERIC_WRITE).0;
        let shared = FILE_SHARE_READ | FILE_SHARE_WRITE;
        let screen = Owned::new(CreateFileW(w!("CONOUT$"), access, shared, None, OPEN_EXISTING, Default::default(), None).ok()?);
        let mut info = CONSOLE_SCREEN_BUFFER_INFO::default();
        GetConsoleScreenBufferInfo(*screen, &mut info).ok()?;
        let (width, last) = (usize::try_from(info.dwSize.X).ok()?, usize::try_from(info.dwCursorPosition.Y).ok()?);
        let first = last.saturating_sub(LINES);
        let mut cells = vec![0u16; width * (last - first + 1)];
        let mut got = 0;
        ReadConsoleOutputCharacterW(*screen, &mut cells, COORD { X: 0, Y: first as i16 }, &mut got).ok()?;
        let seen = &cells[..cells.len().min(got as usize)];
        Some(seen.chunks(width.max(1)).map(String::from_utf16_lossy).collect::<Vec<_>>().join("\n"))
    }
}
