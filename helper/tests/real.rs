//! Only looks at this PC. Starts nothing.

use janitor_core::merge::{scan, Context};
use janitor_helper::trust;
use janitor_helper::work::{command, winget_file};
use janitor_removal::plan::needs_administrator;

/// `cargo test -p janitor-helper --test real -- --ignored --nocapture`
#[test]
#[ignore = "counts what is installed here"]
fn how_many_the_helper_takes() {
    let programs = scan(&Context::system()).programs;
    let whole_pc: Vec<_> = programs.iter().filter(|p| needs_administrator(p)).collect();
    let start = std::time::Instant::now();
    let takes = whole_pc.iter().filter(|p| command(p).is_ok()).count();
    println!("{takes} of {} programs of the whole PC, {:?}", whole_pc.len(), start.elapsed());
    println!("winget: {:?}", winget_file().map(|f| trust::hold(&f).map(drop)));
    assert!(takes > 0);
}
