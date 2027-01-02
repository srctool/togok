fn main() {
    println!("cargo:rerun-if-changed=src/ui/accessibility.m");
    println!("cargo:rerun-if-changed=src/ui/context_menu.m");
    println!("cargo:rerun-if-changed=src/ui/volumes.m");
    println!("cargo:rerun-if-changed=src/ui/status.m");
    println!("cargo:rerun-if-changed=src/ui/icon.m");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        cc::Build::new().files(["src/ui/accessibility.m", "src/ui/context_menu.m", "src/ui/volumes.m", "src/ui/status.m", "src/ui/icon.m"]).flag("-fobjc-arc").flag("-fblocks").compile("togok_accessibility");
        println!("cargo:rustc-link-lib=framework=AppKit");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=windows/togok.manifest");
        let manifest = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("windows/togok.manifest");
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", manifest.display());
        embed_windows_icon();
    }
}

fn embed_windows_icon() {
    let root = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let icon = root.join(if std::env::var("CARGO_FEATURE_PRODUCTION").is_ok() { "assets/icon.ico" } else { "assets/icon-dev.ico" });
    println!("cargo:rerun-if-changed={}", icon.display());
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let rc = out.join("togok.rc");
    let res = out.join("togok.res");
    // GPUI loads the window icon from resource 1.
    std::fs::write(&rc, format!("1 ICON \"{}\"\n", icon.display().to_string().replace('\\', "\\\\"))).unwrap();
    let status = std::process::Command::new(rc_exe()).args(["/nologo", "/fo"]).arg(&res).arg(&rc).status().expect("rc.exe");
    assert!(status.success(), "rc.exe failed to compile the app icon");
    println!("cargo:rustc-link-arg-bins={}", res.display());
}

fn rc_exe() -> std::path::PathBuf {
    if let Some(rc) = std::env::var_os("RC") {
        return rc.into();
    }
    let kits = std::path::PathBuf::from(std::env::var_os("ProgramFiles(x86)").unwrap_or_else(|| r"C:\Program Files (x86)".into())).join("Windows Kits\\10\\bin");
    let mut found = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&kits) {
        for entry in entries.flatten() {
            let rc = entry.path().join("x64").join("rc.exe");
            if rc.is_file() {
                found.push(rc);
            }
        }
    }
    found.sort();
    found.pop().expect("rc.exe from the Windows SDK")
}
