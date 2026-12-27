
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
