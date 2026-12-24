//! What the helper needs to start, and what Windows shows about the helper when it asks for permission.

fn main() {
    // Without it the helper looks for a file of Microsoft in folders that anybody may write to.
    static_vcruntime::metabuild();
    println!("cargo:rerun-if-changed=../app/icons/icon.ico");
    let mut about = tauri_winres::WindowsResource::new();
    about.set_icon("../app/icons/icon.ico");
    about.set("FileDescription", "Janitor").set("ProductName", "Janitor");
    about.compile_for(&["janitor-helper"]).expect("the version information compiles");
}
