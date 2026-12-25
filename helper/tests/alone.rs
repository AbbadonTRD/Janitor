//! Changes the PC it runs on, so only for one that is thrown away afterwards.

use janitor_helper::point::{ask, make};
use janitor_helper::trust;
use std::time::Instant;

/// `cargo test -p janitor-helper --test alone -- --ignored --nocapture`
#[test]
#[ignore = "makes a restore point"]
fn windows_makes_a_restore_point_once_a_day() {
    assert!(trust::is_administrator());
    for name in ["Janitor test 1", "Janitor test 2"] {
        let start = Instant::now();
        println!("{name}: {:?} after {:?}", ask(name), start.elapsed());
    }
    println!("third: {:?}", make("Janitor test 3"));
}
