//! The small program with administrator rights, and the side of the app that talks to it.
//!
//! The app never has these rights itself. It starts the helper once per run, so Windows asks once,
//! and may then only name what is to be done: a key of the uninstall list or a package of winget.
//! Commands, paths and arguments never travel, the helper finds them itself.

pub mod client;
pub mod free;
pub mod order;
pub mod pipe;
pub mod msi;
pub mod place;
pub mod point;
pub mod screen;
pub mod serve;
pub mod trust;
pub mod work;

/// File name of the helper and of the only program it obeys. Both lie in the same folder.
pub const HELPER: &str = "janitor-helper.exe";
pub const APP: &str = "janitor.exe";
/// Folder next to them for the leftovers of the whole PC.
pub const KEPT: &str = "Kept";
