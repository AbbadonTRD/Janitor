mod common;
use common::{program, FakeFiles};
use janitor_core::classify::RealFiles;
use janitor_core::icon::{load, plate, source};
use janitor_core::model::{Kind, Program};
use janitor_core::size::folder_kb;
use janitor_core::storage::Plate;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::AtomicBool;
use tempfile::tempdir;

#[test]
fn size_follows_no_junction() {
    let (dir, other) = (tempdir().unwrap(), tempdir().unwrap());
    fs::create_dir(dir.path().join("sub")).unwrap();
    fs::write(dir.path().join(r"sub\a.bin"), vec![0; 3 << 20]).unwrap();
    fs::write(other.path().join("b.bin"), vec![0; 5 << 20]).unwrap();
    let link = format!(r#"/c mklink /J "{}" "{}""#, dir.path().join("link").display(), other.path().display());
    assert!(Command::new("cmd").raw_arg(link).output().unwrap().status.success());
    assert_eq!(folder_kb(dir.path(), &AtomicBool::new(false)), Some(3 * 1024));
}

#[test]
fn size_stops_and_is_unknown_without_a_folder() {
    let dir = tempdir().unwrap();
    fs::write(dir.path().join("a.bin"), vec![0; 4096]).unwrap();
    assert_eq!(folder_kb(dir.path(), &AtomicBool::new(true)), None);
    assert_eq!(folder_kb(Path::new(r"C:\does not exist"), &AtomicBool::new(false)), None);
}

#[test]
fn icon_from_windows() {
    for source in
        [r"C:\Windows\explorer.exe,0", r"C:\Windows\explorer.exe", r#""C:\Windows\explorer.exe",0"#, r"C:\Windows\explorer.exe,-1"]
    {
        let icon = load(source, &RealFiles);
        if source.ends_with("-1") {
            continue; // Unknown resource ids may fail, but must not crash.
        }
        let png = icon.unwrap().png;
        let reader = png::Decoder::new(std::io::Cursor::new(&png)).read_info().unwrap();
        assert_eq!((reader.info().width, reader.info().height), (48, 48));
    }
    for none in [r"C:\does not exist.exe", "", r"\\server\x\a.exe", r"C:\Windows"] {
        assert!(load(none, &RealFiles).is_none(), "{none}");
    }
    let network = FakeFiles { network: vec!['N'], ..Default::default() };
    assert!(load(r"N:\a.exe", &network).is_none());
}

#[test]
fn icon_from_png() {
    let dir = tempdir().unwrap();
    let write = |name: &str, bytes: &[u8]| fs::write(dir.path().join(name), bytes).unwrap();
    let mut good = Vec::new();
    let mut encoder = png::Encoder::new(&mut good, 2, 2);
    encoder.set_color(png::ColorType::Rgba);
    encoder.write_header().unwrap().write_image_data(&[9; 16]).unwrap();
    write("Logo.scale-200.png", &good);
    write("fake.png", b"MZ no picture");
    let path = |name: &str| dir.path().join(name).display().to_string();
    // Store apps name a file that only exists in several scales.
    assert_eq!(load(&path("Logo.png"), &RealFiles).unwrap().png, good);
    assert!(load(&path("fake.png"), &RealFiles).is_none());
}

#[test]
fn icon_source() {
    let with = |icon: Option<&str>, command: &str, kind| {
        let p = Program { icon_source: icon.map(Into::into), command: Some(command.into()), kind, ..program("hkcu:a") };
        source(&p)
    };
    assert_eq!(with(Some("a.ico"), r"C:\un.exe", Kind::Other).as_deref(), Some("a.ico"));
    assert_eq!(with(None, r#""C:\A B\un.exe" /x"#, Kind::Other).as_deref(), Some(r"C:\A B\un.exe"));
    assert_eq!(with(None, "MsiExec.exe /X{AB}", Kind::Msi), None);
    assert_eq!(with(None, r"C:\Windows\System32\msiexec.exe /X{AB}", Kind::Other), None);
}

#[test]
fn plate_only_for_nearly_single_coloured_signs() {
    // 10 x 10 points, `covered` of them in one colour, the rest transparent.
    let sign = |covered: usize, grey: u8| -> Vec<u8> {
        (0..100).flat_map(|i| [grey, grey, grey, if i < covered { 255 } else { 0 }]).collect()
    };
    assert_eq!(plate(&sign(40, 250)), Plate::White);
    assert_eq!(plate(&sign(40, 10)), Plate::Black);
    assert_eq!(plate(&sign(40, 128)), Plate::None);
    assert_eq!(plate(&sign(100, 250)), Plate::None);
    assert_eq!(plate(&sign(0, 250)), Plate::None);
}
