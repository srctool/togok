mod common;
use common::*;
use togok::rules::{Config, Kategori, Kategori::*, Level};
use togok::running::{cocokkan_terbuka, potret_baru, urai_lsof};
use togok::safety::*;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

fn tolak(p: impl Into<PathBuf>, k: Kategori, c: &Config) -> Option<String> {
    alasan_tolak(&item(p, k), c).map(|t| t.to_string())
}

fn ditolak(p: impl Into<PathBuf>, k: Kategori, c: &Config, isi: &str) {
    let p = p.into();
    let s = tolak(&p, k, c).unwrap_or_else(|| panic!("seharusnya ditolak: {}", p.display()));
    assert!(s.contains(isi), "{}: {s}", p.display());
}

#[test]
fn artefak_ignored_lolos() {
    let r = Rumah::baru();
    assert_eq!(tolak(r.proyek("lama").join("node_modules"), Dev, &r.cfg()), None);
}

#[test]
fn proyek_aktif_dan_worktree_dilindungi() {
    let r = Rumah::baru();
    for n in ["github/kerja/api", "gitlab.tim/mobile", "worktrees/x"] {
        let p = r.proyek(n);
        ditolak(p.join("node_modules"), Dev, &r.cfg(), "protected folder");
    }
}

#[test]
fn dilindungi_tidak_peka_huruf() {
    let r = Rumah::baru();
    r.proyek("github/kerja/api");
    let p = r.dev.join("GitHub/Kerja/api/node_modules");
    if p.exists() {
        ditolak(p, Dev, &r.cfg(), "protected folder");
    }
}

#[test]
fn induk_folder_dilindungi_ditolak() {
    let r = Rumah::baru();
    r.proyek("github/kerja/api");
    ditolak(r.dev.join("github"), Project, &r.cfg(), "contains a protected folder");
}

#[test]
fn folder_penting_ditolak_di_semua_kategori() {
    let r = Rumah::baru();
    let c = r.cfg();
    let mut semua: Vec<PathBuf> = ["", "Development", "Library", "Library/Caches", "Library/Application Support", ".gradle",
        "Library/Developer/Xcode/DerivedData", "Documents", "Desktop", "Library/Keychains", ".ssh", ".ssh/kunci", ".gnupg",
        ".aws", ".claude", ".togok", ".togok/stash", ".togok-dev", ".togok-dev/stash", "Library/Mobile Documents/x",
        "Library/Application Support/MobileSync/Backup", ".cargo", ".config", ".local/share"]
        .iter().map(|x| r.home.join(x)).collect();
    for p in &semua {
        fs::create_dir_all(p).unwrap();
    }
    semua.extend(["/", "/usr/bin", "/Applications", "/Library"].map(PathBuf::from));
    for p in semua {
        for k in Kategori::SEMUA {
            assert!(tolak(&p, k, &c).is_some(), "{} {k:?}", p.display());
        }
    }
}

#[test]
fn symlink_ditolak() {
    let r = Rumah::baru();
    let asli = r.proyek("github/kerja/api").join("node_modules");
    fs::create_dir(r.dev.join("lama")).unwrap();
    symlink(asli, r.dev.join("lama/node_modules")).unwrap();
    ditolak(r.dev.join("lama/node_modules"), Dev, &r.cfg(), "symlink");
}

#[test]
fn lewat_induk_symlink_ke_folder_dilindungi_ditolak() {
    let r = Rumah::baru();
    r.proyek("github/kerja/api");
    symlink(r.dev.join("github/kerja"), r.dev.join("alias")).unwrap();
    ditolak(r.dev.join("alias/api/node_modules"), Dev, &r.cfg(), "protected folder");
}

#[test]
fn file_ter_track_ditolak() {
    let r = Rumah::baru();
    ditolak(r.proyek_dengan("lama", "").join("node_modules"), Dev, &r.cfg(), "tracked by git");
}

#[test]
fn build_aktif_hanya_lewat_kategori_aktif() {
    let r = Rumah::baru();
    let p = r.proyek("github/kerja/mobile");
    tulis(p.join("pubspec.yaml"), "");
    tulis(p.join("build/app-debug.apk"), "x");
    let c = r.cfg();
    ditolak(p.join("build"), Dev, &c, "protected folder");
    assert_eq!(tolak(p.join("build"), Active, &c), None);
    ditolak(p.join("node_modules"), Active, &c, "protected folder");
}

#[test]
fn proses_berjalan_memblokir() {
    let r = Rumah::baru();
    let p = r.home.join("Library/Caches/pip");
    tulis(p.join("x"), "x");
    let c = r.cfg();
    let mut i = item(&p, Cache);
    assert_eq!(alasan_tolak(&i, &c), None);
    let _s = Anak::baru(Command::new("/bin/sleep").arg("31.4"));
    for (pola, kena) in [("sleep 31.4", true), ("=sleep", true), ("=slee", false)] {
        i.proses = vec![pola.into()];
        assert_eq!(alasan_tolak(&i, &c).is_some_and(|s| s.to_string().contains("in use by")), kena, "{pola}");
    }
}

#[test]
fn lsof_gagal_berarti_ditolak() {
    assert!(cocokkan_terbuka(None, Path::new("/a")).unwrap_err().to_string().contains("could not check"));
    let d = urai_lsof("p1\ncx\nn/a/b\nn->x\n", &Default::default());
    assert!(cocokkan_terbuka(Some(&d), Path::new("/a")).unwrap().unwrap().contains("PID 1"));
    assert_eq!(cocokkan_terbuka(Some(&d), Path::new("/c")), Ok(None));
}

#[test]
fn worktree_proyek_dilindungi_di_sisa_ditolak() {
    let r = Rumah::baru();
    let (api, lain) = (r.proyek("github/kerja/api"), r.proyek("lama"));
    fs::create_dir_all(r.home.join(".alat/wt")).unwrap();
    fs::create_dir(r.home.join(".bebas")).unwrap();
    git(&api, &["worktree", "add", r.home.join(".alat/wt/a/uji").to_str().unwrap(), "-b", "uji"]);
    git(&lain, &["worktree", "add", r.home.join(".bebas/uji").to_str().unwrap(), "-b", "uji"]);
    let c = r.cfg();
    ditolak(r.home.join(".alat"), Leftover, &c, "worktree");
    assert_eq!(tolak(r.home.join(".bebas"), Leftover, &c), None);
}

#[test]
fn folder_titik_hanya_untuk_sisa() {
    let r = Rumah::baru();
    for n in [".hilang", ".ssh", ".config/x", ".local/share/x", ".pub-cache", "Documents"] {
        tulis(r.home.join(n).join("data"), "x");
    }
    let c = r.cfg();
    assert_eq!(tolak(r.home.join(".hilang"), Leftover, &c), None);
    assert_eq!(tolak(r.home.join(".config/x"), Leftover, &c), None);
    ditolak(r.home.join(".hilang"), Cache, &c, "outside the allowed");
    assert_eq!(tolak(r.home.join(".pub-cache"), Cache, &c), None);
    for n in [".ssh", ".config", ".local", ".local/share", "Documents", ".hilang/..", ".hilang/data", ".pub-cache"] {
        assert!(tolak(r.home.join(n), Leftover, &c).is_some(), "{n}");
    }
}

#[test]
fn file_terbuka_memblokir_sisa() {
    let r = Rumah::baru();
    let f = tulis(r.home.join(".hilang/data"), "x");
    let _s = Anak::baru(Command::new("/usr/bin/tail").arg("-f").arg(f).current_dir("/"));
    potret_baru();
    ditolak(r.home.join(".hilang"), Leftover, &r.cfg(), "a process is working");
}

#[test]
fn proses_di_folder_memblokir() {
    let r = Rumah::baru();
    let p = r.proyek("lama");
    let _s = Anak::baru(Command::new("/bin/sleep").arg("30").current_dir(&p));
    potret_baru();
    ditolak(p.join("node_modules"), Dev, &r.cfg(), "a process is working");
}

#[test]
fn catatan_dan_lokasi_tanpa_aturan_ditolak() {
    let r = Rumah::baru();
    let c = r.cfg();
    let p = tulis(r.home.join("Library/Caches/pip/x"), "x").parent().unwrap().to_path_buf();
    assert_eq!(alasan_tolak(&item_level(&p, Cache, Level::Catatan), &c).unwrap().to_string(), "info only");
    let lain = tulis(r.home.join("Library/Caches/lain/x"), "x").parent().unwrap().to_path_buf();
    ditolak(&lain, Cache, &c, "outside the allowed");
    ditolak(&lain, Dev, &c, "outside the allowed");
    ditolak(r.home.join("tidak-ada"), Cache, &c, "no longer exists");
}

#[test]
fn aturan_tidak_bisa_membuka_folder_penting() {
    let r = Rumah::baru();
    let f = r.home.join(togok::channel::DATA_DIR).join("rules/x.toml");
    let lokasi = |p: &str| format!("[[location]]\npath = \"{p}\"\nlevel = \"safe\"\nreason = \"x\"\n");
    for p in ["~/.ssh", "~/.ssh/*", "~/*", "~/Documents", "~/Documents/x", "~/Library", "~/.config", "~/.togok/stash",
        "/etc", "~/../x", "~/x/../.ssh", "~/", "Documents"] {
        tulis(&f, lokasi(p));
        assert!(Config::muat_dari(&r.home).is_err(), "{p}");
    }
    // bintang yang terlalu lebar lolos dibaca, tetapi folder pentingnya tetap ditolak satu per satu
    tulis(&f, lokasi("~/Library/*"));
    let c = r.cfg();
    for p in ["Caches", "Keychains", "Application Support", "Preferences"] {
        fs::create_dir_all(r.home.join("Library").join(p)).unwrap();
        assert!(tolak(r.home.join("Library").join(p), Cache, &c).is_some(), "{p}");
    }
    for isi in ["[[artifact]]\nname = \"src\"", "[[artifact]]\nname = \"../x\"\nmarkers = [\"a\"]", "[[artifact]]\nname = \".git\"\nmarkers = [\"a\"]",
        "salah_ketik = 1", "[[location]]\npath = \"~/x\"\ncategory = \"dev\"\nlevel = \"safe\"\nreason = \"x\""] {
        tulis(&f, isi);
        assert!(Config::muat_dari(&r.home).is_err(), "{isi}");
    }
}
