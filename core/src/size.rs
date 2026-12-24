//! Adds up folders when Windows does not know the size.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// Size of all files in kB. Never follows links. `None` if the folder is missing or `stop` was set.
pub fn folder_kb(path: &Path, stop: &AtomicBool) -> Option<u64> {
    let mut open = vec![std::fs::read_dir(path).ok()?];
    let mut bytes = 0;
    while let Some(folder) = open.pop() {
        for entry in folder.filter_map(Result::ok) {
            if stop.load(Ordering::Relaxed) {
                return None;
            }
            // Links and junctions are neither file nor folder here.
            match entry.file_type() {
                Ok(t) if t.is_dir() => open.extend(std::fs::read_dir(entry.path())),
                Ok(t) if t.is_file() => bytes += entry.metadata().map_or(0, |m| m.len()),
                _ => {}
            }
        }
    }
    Some(bytes / 1024).filter(|&kb| kb > 0)
}
