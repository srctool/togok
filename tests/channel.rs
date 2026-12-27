
mod common;
use common::{Home, write};
use std::fs;
use std::process::Command;
use togok::{channel, history, quarantine, rules::Config, update::Source};

#[test]
fn profile_separate_from_config_until_stash() {
    let r = Home::new();
    let (active, other, name, id) = if cfg!(feature = "production") {
        (".togok", ".togok-dev", "Togok", "local.togok")
    } else {
        (".togok-dev", ".togok", "Togok Dev", "local.togok.dev")
    };
    let data = r.home.join(active);
    let other = r.home.join(other);
    for file in ["config.toml", "projects.json", "settings.json", "exclude", "rules/test.toml", "history.jsonl", "karantina/old/test"] {
        write(other.join(file), "invalid");
    }
    let cfg = r.cfg();
    assert_eq!(cfg.file_config, data.join("config.toml"));
    assert_eq!(cfg.quarantine(), data.join("stash"));
    assert_eq!(history::file(&cfg), data.join("history.jsonl"));
    assert_eq!(cfg.source.job, data.join("update"));
    assert!(cfg.settings.needs_welcome()); 
    cfg.settings.set_min_big(250).unwrap();
    cfg.except.add(&r.dev.join("skip")).unwrap();
    cfg.project.mark(&[(r.dev.join("app"), togok::projects::Mark::InUse)]).unwrap();
    quarantine::relocate_folder_old(&cfg).unwrap();
    for file in ["projects.json", "settings.json", "exclude"] {
        assert!(data.join(file).is_file());
        assert_eq!(fs::read_to_string(other.join(file)).unwrap(), "invalid");
    }
    assert!(other.join("karantina/old/test").exists());
    if !channel::PRODUCTION {
        assert!(!togok::state::Hub::new(cfg).check_update_progress());
    }
    let app = r.home.join(format!("{name}.app"));
    assert_eq!(Source::new(&r.home, Some(app.clone())).app, channel::PRODUCTION.then_some(app));
    let out = Command::new(env!("CARGO_BIN_EXE_togok")).env("HOME", &r.home).arg("--version").output().unwrap();
    assert!(out.status.success());
    assert_eq!(String::from_utf8(out.stdout).unwrap().trim(), format!("{name} {} ({id}, ~/{active})", env!("CARGO_PKG_VERSION")));
}

#[test]
fn profile_which_point_to_place_same_rejected() {
    let r = Home::new();
    let other = if channel::PRODUCTION { ".togok-dev" } else { ".togok" };
    std::os::unix::fs::symlink(r.home.join(channel::DATA_DIR), r.home.join(other)).unwrap();
    assert!(Config::load_from(&r.home).is_err());
}

#[test]
#[ignore = "requires the packaged universal release"]
fn packaged_identity_and_help_leave_a_fresh_home_untouched() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    fs::create_dir(&home).unwrap();
    let version = env!("CARGO_PKG_VERSION");
    let zip = format!("dist/Togok-{version}-macos-universal.zip");
    assert!(Command::new("ditto").args(["-x", "-k", &zip]).arg(temp.path()).status().unwrap().success());
    let app = temp.path().join("Togok.app");
    let exe = app.join("Contents/MacOS/togok");
    assert!(Command::new("codesign").args(["--verify", "--strict", "--all-architectures"]).arg(&app)
        .status().unwrap().success());
    for cpu in ["arm64", "x86_64"] {
        assert!(Command::new("lipo").arg(&exe).args(["-verify_arch", cpu]).status().unwrap().success());
    }

    let native = if cfg!(target_arch = "aarch64") { "arm64" } else { "x86_64" };
    let arch = std::env::var("TOGOK_TEST_ARCH").unwrap_or_else(|_| native.to_owned());
    assert!(matches!(arch.as_str(), "arm64" | "x86_64"));
    let run = |flag: &str| {
        let output = Command::new("/usr/bin/arch").arg(format!("-{arch}")).arg(&exe).arg(flag)
            .env("HOME", &home).output().unwrap();
        assert!(output.status.success(), "{arch} {flag}: {}", String::from_utf8_lossy(&output.stderr));
        assert!(fs::read_dir(&home).unwrap().next().is_none(), "{flag} wrote to HOME");
        String::from_utf8(output.stdout).unwrap()
    };
    assert_eq!(run("--version").trim(), format!("Togok {version} (local.togok, ~/.togok)"));
    let help = run("--help");
    assert!(help.contains("--scan") && help.contains("--restore"));
}
