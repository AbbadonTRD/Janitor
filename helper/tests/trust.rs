//! What a normal account can swap must never run with administrator rights.

use janitor_helper::trust::{hold, others_may_change, Part};
use std::path::Path;

const OWNER: &str = "O:BAG:BA";

fn open(dacl: &str, part: Part) -> bool {
    others_may_change(&format!("{OWNER}D:{dacl}"), part)
}

#[test]
fn only_administrators_and_windows_may_change_it() {
    // Taken from C:\Program Files\Git and from msiexec.exe.
    let program = "AI(A;ID;FA;;;SY)(A;ID;FA;;;BA)(A;ID;0x1200a9;;;BU)(A;OICIIOID;GA;;;CO)(A;ID;0x1200a9;;;AC)";
    let windows = "P(A;;0x1200a9;;;SY)(A;;0x1200a9;;;BU)(A;;FA;;;S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464)";
    for part in [Part::Itself, Part::Above] {
        assert!(!open(program, part));
        assert!(!open(windows, part));
    }
}

#[test]
fn every_way_to_change_it_counts() {
    for right in ["FA", "GA", "GW", "WD", "WO", "SD", "0x2", "0x4", "0x40", "0x1301bf"] {
        for who in ["BU", "AU", "WD", "IU", "S-1-5-21-1-2-3-1001"] {
            assert!(open(&format!("P(A;;FA;;;BA)(A;;{right};;;{who})"), Part::Itself), "{right} {who}");
        }
    }
    // Rules with a condition count as if it were met.
    assert!(open(r#"P(XA;;FA;;;BU;(WIN://SYSAPPID Contains "x"))"#, Part::Itself));
    // A refusal in front does not make it safe, that would take a closer look at every account.
    assert!(open("P(D;;FA;;;BU)(A;;FA;;;BU)", Part::Itself));
}

#[test]
fn nobody_else_owns_it_and_there_are_rules_at_all() {
    assert!(others_may_change("O:S-1-5-21-1-2-3-1001G:BAD:P(A;;FA;;;BA)", Part::Itself));
    assert!(others_may_change("O:BAG:BAD:NO_ACCESS_CONTROL", Part::Itself));
    assert!(others_may_change("O:BAG:BA", Part::Itself));
    assert!(others_may_change("no rules", Part::Itself));
}

#[test]
fn a_new_folder_next_to_it_only_matters_right_there() {
    // C:\ lets everybody create folders. That swaps nothing below Program Files.
    let drive = "PAI(A;;LC;;;AU)(A;OICIIO;SDGXGWGR;;;AU)(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)";
    assert!(!open(drive, Part::Above));
    assert!(open(drive, Part::Itself));
    // Renaming or emptying a folder further up does.
    for right in ["SD", "0x40", "WD", "WO", "GA", "GW"] {
        assert!(open(&format!("P(A;;{right};;;BU)"), Part::Above), "{right}");
    }
}

#[test]
fn real_files() {
    let held = hold(Path::new(r"C:\Windows\System32\msiexec.exe")).unwrap();
    assert!(held.path().ends_with("msiexec.exe"));

    let folder = tempfile::tempdir().unwrap();
    let own = folder.path().join("uninstall.exe");
    std::fs::write(&own, "x").unwrap();
    assert!(hold(&own).is_err());
    assert!(hold(&folder.path().join("missing.exe")).is_err());
    assert!(hold(Path::new("msiexec.exe")).is_err());
    assert!(hold(Path::new(r"\\localhost\c$\Windows\System32\msiexec.exe")).is_err());
}
