use janitor_core::command::split;
use janitor_core::location::{clean, is_program_folder, Protected};

#[test]
fn commands() {
    for (raw, file, arguments) in [
        (r#""C:\A B\un.exe" /x"#, r"C:\A B\un.exe", "/x"),
        (r"C:\Program Files\A B\un.exe /x", r"C:\Program Files\A B\un.exe", "/x"),
        (r"C:\tools.exe.d\Un.EXE", r"C:\tools.exe.d\Un.EXE", ""),
        (r#""C:\no end.exe /x"#, r"C:\no end.exe", "/x"),
        ("MsiExec.exe /X{AB}", "MsiExec.exe", "/X{AB}"),
        (r"rundll32.exe C:\a.dll,Remove", "rundll32.exe", r"C:\a.dll,Remove"),
        ("winget uninstall --product-code X", "winget", "uninstall --product-code X"),
    ] {
        let command = split(raw).unwrap();
        assert_eq!((command.file.as_str(), command.arguments.as_str()), (file, arguments), "{raw}");
    }
    for nothing in ["", "   ", r#""""#] {
        assert!(split(nothing).is_none(), "{nothing}");
    }
}

#[test]
fn locations() {
    assert_eq!(clean(r"C:\").as_deref(), Some(r"C:\"));
    assert_eq!(clean(r#" "C:\Games\X\" "#).as_deref(), Some(r"C:\Games\X"));
    assert_eq!(clean(r"C:/Games//X/.\Y\..").as_deref(), Some(r"C:\Games\X"));
    for same in [r"\\?\C:\Windows\x.dll", r"\\server\share\App"] {
        assert_eq!(clean(same).as_deref(), Some(same));
    }
    for none in ["", "C:", r"relative\x", ".", r"C:\.."] {
        assert_eq!(clean(none), None, "{none}");
    }
}

#[test]
fn main_folders_are_not_program_folders() {
    let protected = Protected {
        folders: vec![r"C:\Program Files".into(), r"C:\Program Files (x86)".into(), r"C:\Users\You".into()],
        trees: vec![r"C:\Windows".into()],
    };
    for no in [
        r"C:\",
        r"D:\",
        r"c:\program files",
        r"C:\Program Files (x86)\",
        r"C:\Program Files\App\..",
        r"C:\Users",
        r"C:\Windows",
        r"C:\Windows\System32",
        "",
    ] {
        assert!(!is_program_folder(no, &protected), "{no}");
    }
    for yes in [r"C:\Program Files\App", r"C:\Windows2", r"C:\Users\You\App"] {
        assert!(is_program_folder(yes, &protected), "{yes}");
    }
}

#[test]
fn this_pc_protects_its_main_folders() {
    let protected = Protected::system();
    for no in [r"C:\Program Files", r"C:\Program Files (x86)", r"C:\ProgramData", r"C:\Windows\System32"] {
        assert!(!is_program_folder(no, &protected), "{no}");
    }
    assert!(is_program_folder(r"C:\Program Files\Example", &protected));
    let shared = protected.with_shared();
    for no in [r"C:\Program Files\Common Files\Maker", r"C:\Program Files (x86)\Common Files\Maker", r"C:\ProgramData\Package Cache\{0}"] {
        assert!(!is_program_folder(no, &shared), "{no}");
    }
    assert!(is_program_folder(r"C:\Program Files\Example", &shared));
}
