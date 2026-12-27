//! Updates and new apps through winget. Reads over COM, installs with `winget.exe`.

pub mod apps;
pub mod catalog;
pub mod codes;
pub mod extras;
pub mod index;
pub mod run;
pub mod signature;
pub mod version;
pub mod window;

/// Generated from `winmd/Microsoft.Management.Deployment.winmd` with windows-bindgen 0.65.
#[allow(warnings, clippy::all, clippy::pedantic)]
#[rustfmt::skip]
mod bindings;
