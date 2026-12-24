//! Writes how long the start took, only when `JANITOR_BENCH` names a file.

use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

/// Appends `name=milliseconds since JANITOR_T0`.
pub fn mark(name: &str) {
    let Some(file) = std::env::var_os("JANITOR_BENCH") else { return };
    let start: u128 = std::env::var("JANITOR_T0").ok().and_then(|t| t.parse().ok()).unwrap_or(0);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = writeln!(file, "{name}={}", now.saturating_sub(start));
    }
}
