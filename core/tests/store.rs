mod common;
use common::program;
use janitor_core::model::Program;
use janitor_core::store::{keep, Package};

fn at(location: &str) -> Program {
    Program { location: Some(location.into()), ..program("hklm64:Probe") }
}

#[test]
fn selection() {
    let good = Package { start_menu: true, ..Package::default() };
    assert!(keep(&good, &[], &[]));
    for bad in [
        Package { system: true, ..good.clone() },
        Package { framework: true, ..good.clone() },
        Package { resource: true, ..good.clone() },
        Package { optional: true, ..good.clone() },
        Package { start_menu: false, ..good.clone() },
    ] {
        assert!(!keep(&bad, &[], &[]), "{bad:?}");
    }
    let store = Package { package_name: "Microsoft.WindowsStore".into(), ..good.clone() };
    assert!(!keep(&store, &["Microsoft.WindowsStore".into()], &[]));
}

#[test]
fn program_that_registers_twice_appears_once() {
    let package = |place: &str| Package { places: vec![place.into()], start_menu: true, ..Package::default() };
    let known = [at(r"C:\Program Files\Probe")];
    assert!(!keep(&package(r"C:\Program Files\Probe\app"), &[], &known));
    assert!(keep(&package(r"C:\Program Files\Probe2"), &[], &known));
}
