//! What the setup brings along. The remover that stays on the PC is the same program without it.

use crate::place::File;
use std::io::Read;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Name, size and the packed content.
type Packed = (&'static str, usize, &'static [u8]);

include!(concat!(env!("OUT_DIR"), "/payload.rs"));

/// Whether this one installs. If not, it removes.
pub fn is_there() -> bool {
    PACKED.is_some()
}

pub fn size_kb() -> u64 {
    PACKED.into_iter().flatten().map(|(_, size, _)| *size as u64).sum::<u64>() / 1024
}

/// Only unpacked in memory. A copy on the way could be swapped.
pub fn files() -> Option<Vec<File>> {
    PACKED?.iter().map(|&(name, size, packed)| {
        let mut content = Vec::with_capacity(size);
        brotli::Decompressor::new(packed, 1 << 16).read_to_end(&mut content).ok()?;
        (content.len() == size).then_some(File { name, content })
    }).collect()
}

/// `None` for a version that cannot be read.
pub fn compare(a: &str, b: &str) -> Option<std::cmp::Ordering> {
    let parts = |v: &str| v.split('.').map(|n| n.parse::<u32>().ok()).collect::<Option<Vec<_>>>();
    Some(parts(a)?.cmp(&parts(b)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::place::FILES;
    use std::cmp::Ordering::*;

    #[test]
    fn brings_exactly_what_it_would_remove() {
        // Only in the finished setup, see ui/setup.js.
        let Some(files) = files() else { return assert!(!is_there()) };
        assert_eq!(files.iter().map(|f| f.name).collect::<Vec<_>>(), FILES);
        assert!(files.iter().all(|f| !f.content.is_empty()));
    }

    #[test]
    fn compares_numbers_and_not_letters() {
        assert_eq!(compare("0.10.0", "0.9.0"), Some(Greater));
        assert_eq!(compare("0.1.0", "0.1.0"), Some(Equal));
        assert_eq!(compare("0.1.0", "0.2.0"), Some(Less));
        assert_eq!(compare("0.1.0", "new"), None);
    }
}
