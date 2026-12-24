//! `janitor-check list` and `janitor-check compare <export.json>`. Only reads.

use janitor_core::merge::{scan, Context};
use janitor_core::model::Program;
use janitor_core::store;
use std::collections::BTreeMap;
use std::fmt::Debug;
use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["list"] => println!("{}", serde_json::to_string_pretty(&programs()?)?),
        ["compare", file] => {
            let report = janitor_check::compare(&programs()?, &std::fs::read_to_string(file)?)?;
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        _ => eprintln!("janitor-check list\njanitor-check compare <export.json>"),
    }
    Ok(())
}

/// The list as the app would show it. The summary goes to stderr.
fn programs() -> Result<Vec<Program>, janitor_core::Error> {
    let start = Instant::now();
    let context = Context::system();
    let snapshot = scan(&context);
    let mut programs = snapshot.programs;
    let (registry, time) = (programs.len(), start.elapsed());
    let store = store::read(&context.rules, &programs)?;
    eprintln!("registry {registry} in {time:.0?}, store {} in {:.0?}", store.len(), start.elapsed() - time);
    eprintln!("unreadable: {:?}", snapshot.unreadable);
    eprintln!("on removal (registry): {:?}", count(&programs, |p| p.removal));
    programs.extend(store);
    eprintln!("groups: {:?}", count(&programs, |p| p.group));
    Ok(programs)
}

fn count<T: Debug>(programs: &[Program], of: impl Fn(&Program) -> T) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for program in programs {
        *counts.entry(format!("{:?}", of(program))).or_default() += 1;
    }
    counts
}
