fn main() {
    if !std::path::Path::new("tauri.conf.json").exists() {
        return;
    }
    // DLLs come from Windows' own folder, never from beside the program (a portable copy may sit in Downloads).
    println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    let win = tauri_build::WindowsAttributes::new().app_manifest(include_str!("app.manifest"));
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(win)).expect("build script");
}
