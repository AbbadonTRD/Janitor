//! Only reads. Shows how long the look before the click takes on this PC.
use janitor_core::merge::{scan, Context};
use janitor_core::registry::Roots;
use janitor_safety::backup::Backups;
use janitor_safety::search::{settings_of, Places, Source};
use std::time::Instant;

#[test]
#[ignore = "reads the real programs"]
fn sizes_are_known_quickly() {
    let programs = scan(&Context::system()).programs;
    let start = Instant::now();
    let places = Places::system();
    println!("places {:?}", start.elapsed());
    let backups = Backups::new(
        std::env::temp_dir().join("janitor-none"),
        Places::system(),
        Roots::system(),
    );
    let mut slow = Vec::new();
    for p in &programs {
        let start = Instant::now();
        let sources = settings_of(p, &places);
        let found = start.elapsed();
        let start = Instant::now();
        let kb = backups.settings_kb(p);
        slow.push((
            start.elapsed(),
            found,
            p.name.len(),
            kb,
            sources
                .iter()
                .filter(|s| matches!(s, Source::Folder(_)))
                .count(),
        ));
    }
    slow.sort_by_key(|s| std::cmp::Reverse(s.0));
    println!(
        "all {:?}",
        slow.iter().map(|s| s.0).sum::<std::time::Duration>()
    );
    for s in &slow[..12] {
        println!(
            "total {:?}, find {:?}, name length {}, {:?} KB, {} folders",
            s.0, s.1, s.2, s.3, s.4
        );
    }
}
