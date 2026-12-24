//! The setup: installs Janitor for the whole PC, updates it and removes it.
//!
//! It is one program with two roles. The window runs without administrator rights. For the work it
//! starts itself once more, Windows asks, and that second one has no window and takes only one word.

pub mod place;
pub mod payload;
pub mod window;
pub mod work;
