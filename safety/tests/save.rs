//! Saves the settings of one real program into an empty folder. Only reads outside of it.
use janitor_core::merge::{scan, Context};
use janitor_core::registry::Roots;
use janitor_safety::backup::Backups;
use janitor_safety::search::Places;

#[test]
#[ignore = "reads a real program, named in PROGRAM"]
fn a_real_program_is_saved() {
    let name = std::env::var("PROGRAM").unwrap();
    let programs: Vec<_> = scan(&Context::system()).programs.into_iter().filter(|p| p.name == name).collect();
    assert_eq!(programs.len(), 1);
    let folder = tempfile::tempdir().unwrap();
    let backups = Backups::new(folder.path().join("Backups"), Places::system(), Roots::system());
    let report = backups.create(1, "2026-12-24T12:00:00", &programs, &mut |_, _, _| {}).unwrap();
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    assert_eq!(report.size_kb, backups.settings_kb(&programs[0]).unwrap());
}
