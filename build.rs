fn main() {
    println!("cargo:rerun-if-changed=src/ui/accessibility.m");
    println!("cargo:rerun-if-changed=src/ui/context_menu.m");
    println!("cargo:rerun-if-changed=src/ui/volumes.m");
    println!("cargo:rerun-if-changed=src/ui/status.m");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        cc::Build::new().files(["src/ui/accessibility.m", "src/ui/context_menu.m", "src/ui/volumes.m", "src/ui/status.m"]).flag("-fobjc-arc").flag("-fblocks").compile("togok_accessibility");
        println!("cargo:rustc-link-lib=framework=AppKit");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=windows/togok.manifest");
        let manifest = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("windows/togok.manifest");
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", manifest.display());
    }
}
