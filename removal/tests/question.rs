//! The question of Windows belongs to a program of the system, and about those Windows tells little.
//! A made-up one is not enough here: with those everything worked, while no real question was ever seen.

use janitor_removal::process::{processes, question_in, session, Process};

/// Runs in every session, belongs to the system like the question itself.
fn of_the_system() -> Vec<Process> {
    processes().into_iter().filter(|p| p.name.eq_ignore_ascii_case("winlogon.exe")).collect()
}

#[test]
fn knows_the_session_of_a_program_of_the_system() {
    let own = session(std::process::id());
    assert!(own.is_some());
    assert!(of_the_system().iter().any(|p| session(p.id) == own));
}

#[test]
fn sees_a_question_although_it_belongs_to_the_system() {
    let own = session(std::process::id());
    let asks = |p: &Process| question_in(&[Process { id: p.id, parent: p.parent, name: "consent.exe".into() }]).is_some();
    let system = of_the_system();
    assert!(system.iter().any(asks));
    // The one of somebody else who is signed in too is not for this person.
    assert!(system.iter().all(|p| asks(p) == (session(p.id) == own)));
}
