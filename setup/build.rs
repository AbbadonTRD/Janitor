use std::fmt::Write;
use std::path::PathBuf;

/// The same as in src/place.rs, a test compares them.
const FILES: [&str; 4] =
    ["janitor.exe", "janitor-helper.exe", "Microsoft.Management.Deployment.winmd", "uninstall.exe"];

fn main() {
    println!("cargo:rerun-if-env-changed=JANITOR_PAYLOAD");
    let mut text = String::from("static PACKED: Option<&[Packed]> = ");
    match std::env::var_os("JANITOR_PAYLOAD").filter(|p| !p.is_empty()).map(PathBuf::from) {
        None => text.push_str("None;"),
        Some(folder) => {
            text.push_str("Some(&[");
            for name in FILES {
                let packed = folder.join(format!("{name}.br"));
                println!("cargo:rerun-if-changed={}", packed.display());
                let size = std::fs::metadata(folder.join(name)).expect("ui/setup.js puts the files there").len();
                write!(text, "({name:?}, {size}, include_bytes!({:?})),", packed.display().to_string()).unwrap();
            }
            text.push_str("]);");
        }
    }
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("payload.rs");
    std::fs::write(out, text).unwrap();

    // A setup lies in the downloads, next to anything. Windows must not take a library from there.
    println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    let manifest = include_str!("app.manifest");
    let windows = tauri_build::WindowsAttributes::new().app_manifest(manifest);
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows)).expect("the setup is complete");
}
