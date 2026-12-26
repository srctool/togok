//! Pilihan proyek dari aplikasi digabung dengan config.toml, tanpa mengubah config.toml.
mod common;
use common::*;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use togok::channel::DATA_DIR;
use togok::projects::Tanda::*;
use togok::rules::{Config, Kategori, Kategori::*, Level};
use togok::safety::alasan_tolak;
use togok::scan::pindai_semua;

fn pindai(c: &Config, k: Kategori) -> BTreeMap<String, Level> {
    pindai_semua(c, &[k], 0, &|_| {}).into_iter().map(|i| (c.singkat(&i.path), i.level)).collect()
}

fn tolak(p: impl Into<PathBuf>, k: Kategori, c: &Config) -> String {
    alasan_tolak(&item(p, k), c).map_or("boleh".into(), |t| t.to_string())
}

/// Proyek dengan hasil build yang boleh ditawarkan walau proyeknya aktif.
fn berbuild(r: &Rumah, nama: &str) -> PathBuf {
    let p = r.proyek(nama);
    tulis(p.join("pubspec.yaml"), "");
    tulis(p.join("build/app-debug.apk"), "x");
    p
}

fn data(r: &Rumah, f: &str) -> PathBuf {
    r.home.join(DATA_DIR).join(f)
}

#[test]
fn config_lama_dan_aturan_khusus_tetap_utuh() {
    let r = Rumah::baru();
    // nama kolom lama, komentar, dan aturan sendiri
    let isi = "# catatan saya\ndev_root = \"~/Development\"\naktif = [\"kerja\"]   # kantor\ndilindungi = [\"arsip\"]\n\n[[artifact]]\nname = \"hasil\"\nmarkers = [\"bangun.toml\"]\n";
    let config = tulis(data(&r, "config.toml"), isi);
    let p = r.proyek_dengan("lama", "hasil\n");
    tulis(p.join("hasil/x"), "x");
    tulis(p.join("bangun.toml"), "x");
    let c = r.cfg();
    c.proyek.tandai(&[(r.dev.join("app"), Aktif), (r.dev.join("rahasia"), Dilindungi)]).unwrap();
    assert_eq!(fs::read_to_string(&config).unwrap(), isi);
    for c in [&c, &r.cfg()] { // langsung berlaku, dan masih ada setelah dibuka ulang
        let k = c.proyek.kini();
        assert_eq!(k.aktif, ["kerja", "app"].map(|n| r.dev.join(n)));
        assert_eq!(k.dilindungi, ["arsip", "rahasia", "kerja", "app"].map(|n| r.dev.join(n)));
        assert_eq!(pindai(c, Dev)["~/Development/lama/hasil"], Level::Aman);
    }
    let aturan = Command::new(env!("CARGO_BIN_EXE_togok")).env("HOME", &r.home).arg("--rules").output().unwrap();
    let aturan = String::from_utf8(aturan.stdout).unwrap();
    assert!(aturan.contains(&format!("from the app  ~/{DATA_DIR}/projects.json")) && aturan.contains("~/Development/kerja, ~/Development/app\n"), "{aturan}");
}

#[test]
fn perlindungan_langsung_berlaku_pada_hasil_pindai() {
    let r = Rumah::baru();
    let p = r.proyek("lama");
    let c = r.cfg();
    let nm = p.join("node_modules");
    assert_eq!(tolak(&nm, Dev, &c), "boleh");
    for t in [Aktif, Dilindungi] {
        c.proyek.tandai(&[(p.clone(), t)]).unwrap();
        assert_eq!(tolak(&nm, Dev, &c), "protected folder");
        assert!(!pindai(&c, Dev).contains_key("~/Development/lama/node_modules"));
    }
    assert_eq!(c.proyek.kini().aktif.len(), 2); // tandanya berganti, bukan bertambah
    c.proyek.tandai(&[(r.home.join("development/LAMA"), Biasa)]).unwrap();
    assert_eq!(tolak(&nm, Dev, &c), "boleh");
}

#[test]
fn yang_paling_ketat_berlaku() {
    let r = Rumah::baru(); // config: aktif github/kerja dan gitlab.tim, dilindungi worktrees
    let [api, web, x] = ["github/kerja/api", "github/kerja/web", "worktrees/x"].map(|n| berbuild(&r, n));
    let c = r.cfg();
    assert_eq!([&api, &web].map(|p| tolak(p.join("build"), Active, &c)), ["boleh"; 2]);

    // satu proyek di dalam folder aktif dilindungi sepenuhnya, tetangganya tidak ikut
    c.proyek.tandai(&[(api.clone(), Dilindungi)]).unwrap();
    assert_eq!([&api, &web].map(|p| tolak(p.join("build"), Active, &c)), ["protected folder", "boleh"]);
    let h = pindai(&c, Active);
    assert!(h.contains_key("~/Development/github/kerja/web/build") && !h.keys().any(|k| k.contains("/api/")), "{h:?}");

    // ditandai aktif di kedua file: tetap satu baris
    c.proyek.tandai(&[(web.clone(), Aktif)]).unwrap();
    let ada = pindai_semua(&c, &[Active], 0, &|_| {}).iter().filter(|i| i.path == web.join("build")).count();
    assert_eq!(ada, 1);

    // yang dilindungi config.toml tidak bisa dilonggarkan dari aplikasi
    for t in [Aktif, Biasa] {
        c.proyek.tandai(&[(x.clone(), t), (r.dev.join("worktrees"), t)]).unwrap();
        assert_eq!([Active, Dev].map(|k| tolak(x.join("build"), k, &c)), ["protected folder"; 2], "{t:?}");
        assert!(!pindai(&c, Active).keys().any(|k| k.contains("worktrees")));
    }
    // folder yang sama: aktif di config.toml, dilindungi di aplikasi
    c.proyek.tandai(&[(r.dev.join("github/kerja"), Dilindungi)]).unwrap();
    assert_eq!(tolak(web.join("build"), Active, &c), "boleh"); // di file yang sama, tanda milik proyeknya sendiri yang berlaku
    c.proyek.tandai(&[(web.clone(), Biasa)]).unwrap();
    assert_eq!(tolak(web.join("build"), Active, &c), "protected folder");
    // versi alat yang dipakai proyek itu tetap dihitung dari semua proyek aktif
    assert!(c.proyek.kini().aktif.contains(&r.dev.join("github/kerja")));
}

#[test]
fn folder_lama_tetap_dilindungi_setelah_diganti() {
    let r = Rumah::baru();
    tulis(data(&r, "config.toml"), format!("{CONFIG}\n[[dev_extra]]\npath = \"alat/keluaran\"\nreason = \"x\"\n"));
    tulis(r.dev.join("alat/keluaran/x"), "x");
    let kode = r.home.join("Kode");
    for n in ["Development/github/kerja/a.txt", "Kode/github/kerja/a.txt", "Kode/alat/keluaran/x"] {
        tulis(r.home.join(n), "x");
    }
    let c = r.cfg();
    assert!(pindai(&c, Dev).contains_key("~/Development/alat/keluaran"));
    c.proyek.atur_folder(&[&kode]).unwrap();
    for c in [&c, &r.cfg()] {
        let k = c.proyek.kini();
        assert_eq!(k.dev_roots, [kode.clone()]);
        for p in [r.dev.join("github/kerja"), r.dev.join("gitlab.tim"), r.dev.join("worktrees"), kode.join("github/kerja")] {
            assert!(k.dilindungi.contains(&p), "{}", p.display());
        }
        assert!(!k.dilindungi.contains(&kode.join("worktrees"))); // tidak ada di sana
        assert!(pindai(c, Dev).is_empty()); // aturan sendiri tidak pindah ke folder bernama sama
        assert!(!k.boleh_build(&r.dev.join("github/kerja")) && k.boleh_build(&kode.join("github/kerja")));
    }
    c.proyek.atur_folder(&[]).unwrap();
    assert_eq!(c.proyek.kini().dev_roots, [r.dev.clone()]);
}

#[test]
fn folder_yang_tidak_aman_ditolak() {
    let r = Rumah::baru();
    let c = r.cfg();
    c.proyek.atur_folder(&[&r.home.join("Documents/GitHub")]).unwrap();
    let sebelum = fs::read(data(&r, "projects.json")).unwrap();
    std::os::unix::fs::symlink(r.home.join("Library"), r.home.join("pintas")).unwrap();
    fs::create_dir_all(r.home.join("Library/x")).unwrap();
    for p in ["", "Library", "library/x", "pintas/x", ".config/x", "Applications", "Pictures", ".togok/stash", ".togok-dev", "Kode/../Library"] {
        assert!(c.proyek.atur_folder(&[&r.home.join(p)]).is_err(), "{p}");
    }
    for p in ["/", "/Applications", "/Volumes", "/Users/Shared/togok-root", "/usr/local", "kode"] {
        assert!(c.proyek.atur_folder(&[Path::new(p)]).is_err(), "{p}");
    }
    assert_eq!(c.proyek.kini().dev_roots, [r.home.join("Documents/GitHub")]);
    assert_eq!(fs::read(data(&r, "projects.json")).unwrap(), sebelum);
    c.proyek.atur_folder(&[Path::new("/Volumes/Tidak Terpasang/kode")]).unwrap();
    assert_eq!(r.cfg().proyek.kini().dev_roots, [Path::new("/Volumes/Tidak Terpasang/kode")]);
}

#[test]
fn memilih_folder_saja_belum_menjawab_proyek_aktif() {
    let r = Rumah::baru();
    r.proyek("lama");
    fs::remove_file(data(&r, "config.toml")).unwrap();
    let c = r.cfg();
    let level = |c: &Config| pindai(c, Dev)["~/Development/lama/node_modules"];
    c.proyek.atur_folder(&[&r.dev]).unwrap();
    assert!(!c.proyek.kini().diketahui && level(&c) == Level::Tinjau);
    c.proyek.tandai(&[]).unwrap(); // sudah dijawab: tidak ada yang aktif
    for c in [&c, &r.cfg()] {
        assert!(c.proyek.kini().diketahui && level(c) == Level::Aman);
    }
    c.buat_awal().unwrap(); // --init masih bisa dipakai sesudahnya
    assert_eq!(r.cfg().proyek.kini().dev_roots, [r.dev.clone()]);
}

#[test]
fn file_yang_rusak_tidak_diabaikan_atau_ditimpa() {
    let r = Rumah::baru();
    let c = r.cfg();
    let file = data(&r, "projects.json");
    c.proyek.tandai(&[(r.dev.join("a"), Dilindungi)]).unwrap();
    // diubah dengan editor selagi aplikasinya terbuka
    tulis(&file, r#"{"protected": ["~/Development/a", "~/Development/b"]}"#);
    c.proyek.tandai(&[(r.dev.join("c"), Dilindungi)]).unwrap();
    let lindung = |c: &Config| ["a", "b", "c"].map(|n| c.proyek.kini().dilindungi.contains(&r.dev.join(n)));
    assert_eq!((lindung(&c), lindung(&r.cfg())), ([true; 3], [true; 3]));

    for rusak in ["{", r#"{"protectd": ["~/Development/a"]}"#, r#"{"protected": ["Development/a"]}"#, r#"{"protected": ["~/../x"]}"#, r#"{"dev_root": "~/Library"}"#] {
        tulis(&file, rusak);
        let e = Config::muat_dari(&r.home).err().unwrap_or_else(|| panic!("seharusnya ditolak: {rusak}"));
        assert!(e.contains("projects.json"), "{e}");
        assert!(c.proyek.tandai(&[(r.dev.join("a"), Biasa)]).is_err(), "{rusak}");
        assert_eq!(fs::read_to_string(&file).unwrap(), rusak);
        assert_eq!(lindung(&c), [true; 3]);
    }

    fs::remove_file(&file).unwrap();
    fs::create_dir(file.with_extension("tmp")).unwrap();
    assert!(c.proyek.tandai(&[(r.dev.join("a"), Biasa)]).unwrap_err().to_string().starts_with("could not save the projects"));
    assert!(!file.exists() && lindung(&c) == [true; 3]);
}

#[test]
fn lokasi_bertumpuk_dan_alias_tidak_menggandakan_proyek() {
    let r = Rumah::baru();
    let mono = r.proyek("tim/app");
    let anak = mono.join("packages");
    tulis(anak.join("web/package.json"), "{}");
    tulis(anak.join("web/node_modules/x"), "x");
    let kode = r.home.join("Kode Saya");
    let kedua = r.proyek("kedua");
    fs::create_dir(&kode).unwrap();
    fs::rename(kedua, kode.join("app")).unwrap();
    let alias = r.home.join("pintas");
    std::os::unix::fs::symlink(&kode, &alias).unwrap();
    let mut c = r.cfg();
    (c.min_mb, c.umur_proyek_hari) = (0, -1);
    for daftar in [[&anak, &kode, &r.dev, &alias, &r.dev], [&r.dev, &anak, &kode, &r.dev, &alias]] {
        c.proyek.atur_folder(&daftar.map(PathBuf::as_path)).unwrap();
        assert_eq!(c.proyek.kini().dev_roots.len(), 3);
        assert_eq!(r.cfg().proyek.kini().dev_roots, c.proyek.kini().dev_roots);
        let items = pindai_semua(&c, &[Dev, Project], 0, &|_| {});
        let dev: Vec<_> = items.iter().filter(|i| i.kategori == Dev).collect();
        assert_eq!(dev.len(), 3, "{dev:?}");
        for (p, pemilik) in [
            (mono.join("node_modules"), mono.clone()),
            (anak.join("web/node_modules"), mono.clone()),
            (kode.join("app/node_modules"), kode.join("app")),
        ] {
            let i = dev.iter().find(|i| i.path == p).unwrap();
            assert_eq!(i.proyek.as_ref(), Some(&pemilik));
            assert_eq!(i.level, Level::Aman, "{}", i.alasan);
            assert_eq!(tolak(&p, Dev, &c), "boleh");
        }
        assert_eq!(items.iter().filter(|i| i.kategori == Project).count(), 2);
        for p in [&r.dev, &kode, &anak, &mono] {
            assert!(tolak(p, Project, &c).contains("shared parent"));
        }
    }
    let hasil = Command::new(env!("CARGO_BIN_EXE_togok")).env("HOME", &r.home).arg("--rules").output().unwrap();
    let teks = String::from_utf8(hasil.stdout).unwrap();
    assert!(hasil.status.success() && teks.contains("~/Kode Saya") && teks.contains("~/Development/tim/app/packages"));
    c.proyek.atur_folder(&[&anak]).unwrap();
    assert_eq!(pindai(&c, Dev).len(), 1);
    assert_eq!(tolak(kode.join("app/node_modules"), Dev, &c), "outside the allowed locations");
}

#[test]
fn pilihan_lama_migrasi_dan_perlindungan_di_lokasi_kedua() {
    let r = Rumah::baru();
    let file = data(&r, "projects.json");
    tulis(&file, r#"{"dev_root":"~/Kode","protected":["~/Kode/arsip"]}"#);
    let kode = r.home.join("Kode");
    let p = berbuild(&r, "mobile");
    fs::create_dir_all(kode.join("github/kerja")).unwrap();
    let mobile = kode.join("github/kerja/mobile");
    fs::rename(p, &mobile).unwrap();
    let c = r.cfg();
    assert_eq!(c.proyek.kini().dev_roots, [kode.clone()]);
    c.proyek.atur_folder(&[&r.dev, &kode]).unwrap();
    let isi = fs::read_to_string(&file).unwrap();
    assert!(isi.contains("\"dev_roots\"") && !isi.contains("\"dev_root\""));
    assert!(c.proyek.atur_folder(&[&r.dev, &r.home.join("Library")]).is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), isi);
    for cfg in [&c, &r.cfg()] {
        let k = cfg.proyek.kini();
        assert!(k.dilindungi.contains(&kode.join("arsip")));
        assert!(k.boleh_build(&mobile));
        assert!(pindai(cfg, Dev).is_empty());
        assert_eq!(pindai(cfg, Active)["~/Kode/github/kerja/mobile/build"], Level::Tinjau);
        assert_eq!(tolak(mobile.join("build"), Active, cfg), "boleh");
        assert_eq!(tolak(mobile.join("node_modules"), Dev, cfg), "protected folder");
    }
    tulis(&file, r#"{"dev_roots":[]}"#);
    assert_eq!(r.cfg().proyek.kini().dev_roots, [r.dev]);
}

#[test]
fn lokasi_bernama_seperti_artefak_tetap_ditelusuri() {
    let r = Rumah::baru();
    let app = r.proyek("mono");
    tulis(app.join("pubspec.yaml"), "");
    let build = app.join("build");
    let web = r.proyek("mono/build/web");
    let mut c = r.cfg();
    (c.min_mb, c.umur_proyek_hari) = (0, -1);
    c.proyek.atur_folder(&[&r.dev, &build]).unwrap();
    let hasil = pindai_semua(&c, &[Dev, Project], 0, &|_| {});
    assert!(!hasil.iter().any(|i| i.path == build));
    assert!(hasil.iter().any(|i| i.path == web.join("node_modules") && i.proyek.as_ref() == Some(&web)));
    assert!(hasil.iter().any(|i| i.path == app && !i.bisa()));
}
