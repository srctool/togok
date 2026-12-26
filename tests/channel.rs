//! Cek kedua profil dari HOME yang sama tanpa menyentuh data pengguna.
mod common;
use common::{Rumah, tulis};
use std::fs;
use std::process::Command;
use togok::{channel, history, quarantine, rules::Config, update::Sumber};

#[test]
fn profil_terpisah_dari_config_hingga_stash() {
    let r = Rumah::baru();
    let (aktif, lain, nama, id) = if cfg!(feature = "production") {
        (".togok", ".togok-dev", "Togok", "local.togok")
    } else {
        (".togok-dev", ".togok", "Togok Dev", "local.togok.dev")
    };
    let data = r.home.join(aktif);
    let lain = r.home.join(lain);
    for file in ["config.toml", "projects.json", "settings.json", "exclude", "rules/test.toml", "history.jsonl", "karantina/old/test"] {
        tulis(lain.join(file), "invalid");
    }
    let cfg = r.cfg();
    assert_eq!(cfg.file_config, data.join("config.toml"));
    assert_eq!(cfg.karantina(), data.join("stash"));
    assert_eq!(history::file(&cfg), data.join("history.jsonl"));
    assert_eq!(cfg.sumber.kerja, data.join("update"));
    assert!(cfg.setelan.perlu_sambutan()); // profil lain yang sudah dipakai tidak ikut dihitung
    cfg.setelan.atur_min_besar(250).unwrap();
    cfg.kecuali.tambah(&r.dev.join("skip")).unwrap();
    cfg.proyek.tandai(&[(r.dev.join("app"), togok::projects::Tanda::Aktif)]).unwrap();
    quarantine::pindahkan_folder_lama(&cfg).unwrap();
    for file in ["projects.json", "settings.json", "exclude"] {
        assert!(data.join(file).is_file());
        assert_eq!(fs::read_to_string(lain.join(file)).unwrap(), "invalid");
    }
    assert!(lain.join("karantina/old/test").exists());
    if !channel::PRODUCTION {
        assert!(!togok::state::Pusat::baru(cfg).periksa_pembaruan());
    }
    let app = r.home.join(format!("{nama}.app"));
    assert_eq!(Sumber::baru(&r.home, Some(app.clone())).app, channel::PRODUCTION.then_some(app));
    let out = Command::new(env!("CARGO_BIN_EXE_togok")).env("HOME", &r.home).arg("--version").output().unwrap();
    assert!(out.status.success());
    assert_eq!(String::from_utf8(out.stdout).unwrap().trim(), format!("{nama} {} ({id}, ~/{aktif})", env!("CARGO_PKG_VERSION")));
}

#[test]
fn profil_yang_menunjuk_ke_tempat_sama_ditolak() {
    let r = Rumah::baru();
    let lain = if channel::PRODUCTION { ".togok-dev" } else { ".togok" };
    std::os::unix::fs::symlink(r.home.join(channel::DATA_DIR), r.home.join(lain)).unwrap();
    assert!(Config::muat_dari(&r.home).is_err());
}
