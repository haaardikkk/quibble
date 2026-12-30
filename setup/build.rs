//! Puts the page together (one file: script, fonts and all) and finds the installer to carry.
use std::{env, fs, path::Path};

fn main() {
    // An installer is started from the Downloads folder; a stray DLL lying there must not be loaded with it.
    println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    let out = env::var("OUT_DIR").unwrap();
    let read = |p: &str| {
        println!("cargo:rerun-if-changed={p}");
        fs::read(p).unwrap_or_else(|e| panic!("{p}: {e}"))
    };
    let page = String::from_utf8(read("page.html")).unwrap().replace("/*orb.js*/", &String::from_utf8(read("../site/orb.js")).unwrap());
    fs::write(Path::new(&out).join("page.html"), page).unwrap();
    for (name, file) in [("bricolage", "bricolage-grotesque"), ("hanken", "hanken-grotesk")] {
        fs::write(Path::new(&out).join(format!("{name}.woff2")), read(&format!("../node_modules/@fontsource-variable/{file}/files/{file}-latin-wght-normal.woff2"))).unwrap();
    }
    println!("cargo:rerun-if-env-changed=QUIBBLE_PAYLOAD");
    let payload = env::var("QUIBBLE_PAYLOAD").expect("QUIBBLE_PAYLOAD: the installer made by `npm run tauri build` (scripts/portable.ps1 sets it)");
    println!("cargo:rerun-if-changed={payload}");
    fs::copy(&payload, Path::new(&out).join("payload.exe")).unwrap();

    let mut r = tauri_winres::WindowsResource::new();
    r.set_icon("../src-tauri/icons/icon.ico").set("ProductName", "Quibble").set("FileDescription", "Quibble Setup").set("LegalCopyright", "Quibble, free and open source (MIT)");
    r.set_manifest(
        r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
<dependency><dependentAssembly><assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/></dependentAssembly></dependency>
<trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security></trustInfo>
</assembly>"#,
    );
    r.compile().unwrap();
}
