mod common;
use common::*;
use togok::history::{self, Aksi};
use togok::rules::{Kategori::*, Level};
use std::io::Write;
use togok::quarantine::{self, daftar, jenis, pindahkan, pindahkan_folder_lama};
use togok::state::Pusat;
use togok::terminal::pilih;
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

#[test]
fn karantina_pulihkan_hapus() {
    let r = Rumah::baru();
    let c = r.cfg();
    let (nm, lindung) = (r.proyek("lama").join("node_modules"), r.proyek("github/kerja/api").join("node_modules"));
    let h = pindahkan(&[item(&nm, Dev), item(&lindung, Dev)], &c).unwrap();
    let sesi = h.sesi.unwrap();
    assert!(!nm.exists() && lindung.exists());
    assert_eq!((h.pindah.len(), h.dilewati.len()), (1, 1));
    let mut isi: Vec<_> = fs::read_dir(&sesi).unwrap().map(|e| e.unwrap().file_name()).collect();
    isi.sort();
    assert_eq!(isi, ["1", "manifest.json"]);
    assert_eq!(pulihkan(&sesi, None, &c).unwrap().0.len(), 1);
    assert!(nm.join("a/index.js").exists() && !sesi.exists());

    fs::set_permissions(nm.join("a"), fs::Permissions::from_mode(0o500)).unwrap(); // folder hanya-baca tetap harus bisa dihapus
    let sesi = pindahkan(&[item(&nm, Dev)], &c).unwrap().sesi.unwrap();
    hapus(&sesi, None, &c).unwrap();
    assert!(!sesi.exists() && !nm.exists());
}

#[test]
fn karantina_buatan_versi_python_terbaca() {
    let r = Rumah::baru();
    let c = r.cfg();
    let sesi = c.karantina().join("20261224-194422-440066");
    let isi = tulis(sesi.join("3/uv/x"), "x").parent().unwrap().to_path_buf();
    let asal = r.home.join(".cache/uv");
    tulis(sesi.join("manifest.json"), format!("[\n {{\"asal\": {asal:?}, \"karantina\": {isi:?}, \"ukuran\": 5}}\n]"));
    assert_eq!(daftar(&c).len(), 1);
    assert_eq!(pulihkan(&sesi, None, &c).unwrap().0.len(), 1);
    assert!(asal.join("x").exists());
}

/// Folder Stash dulu bernama `karantina`, dan catatannya memakai path serta nama kolom lama.
#[test]
fn stash_di_folder_lama_ikut_pindah() {
    let r = Rumah::baru();
    let c = r.cfg();
    let (lama, baru) = (r.home.join(togok::channel::DATA_DIR).join("karantina"), c.karantina());
    assert_eq!(baru, r.home.join(togok::channel::DATA_DIR).join("stash"));
    pindahkan_folder_lama(&c).unwrap();
    assert!(!baru.exists(), "tidak ada yang perlu dipindah");

    let catat = |sesi: &str, n: &str| {
        let isi = tulis(lama.join(sesi).join(format!("1/{n}/x")), "x").parent().unwrap().to_path_buf();
        let asal = r.home.join(".cache").join(n);
        tulis(lama.join(sesi).join("manifest.json"), format!("[{{\"asal\": {asal:?}, \"karantina\": {isi:?}, \"ukuran\": 5, \"jenis\": \"uv\", \"alasan\": \"a\", \"berisiko\": true}}]"));
    };
    catat("20261224-100000-000001", "uv");
    catat("20261224-100000-000002", "pip");
    catat("20261224-100000-000003", "npm");
    tulis(lama.join(".DS_Store"), "");
    let kembar = tulis(baru.join("20261224-100000-000003/ada"), "x"); // nama sama: yang lama tidak boleh menimpa
    pindahkan_folder_lama(&c).unwrap();
    pindahkan_folder_lama(&c).unwrap();
    assert!(lama.join("20261224-100000-000003/1/npm/x").exists() && kembar.exists());

    let isi = daftar(&c);
    assert_eq!(isi.len(), 2);
    assert!(isi.iter().all(|(sesi, d)| sesi.starts_with(&baru) && d[0].karantina.starts_with(sesi) && d[0].karantina.exists() && d[0].berisiko && d[0].jenis == "uv"));
    assert_eq!(pulihkan(&isi[0].0, None, &c).unwrap().0.len(), 1);
    assert!(r.home.join(".cache/uv/x").exists() && !isi[0].0.exists());
    hapus(&isi[1].0, None, &c).unwrap();
    assert!(!isi[1].0.exists() && !r.home.join(".cache/pip").exists());
}

#[test]
fn catatan_stash_berbahasa_inggris() {
    let r = Rumah::baru();
    let c = r.cfg();
    let sesi = pindahkan(&[item(r.proyek("lama").join("node_modules"), Dev)], &c).unwrap().sesi.unwrap();
    let isi: serde_json::Value = serde_json::from_slice(&fs::read(sesi.join("manifest.json")).unwrap()).unwrap();
    let mut kolom: Vec<_> = isi[0].as_object().unwrap().keys().cloned().collect();
    kolom.sort();
    assert_eq!(kolom, ["kind", "origin", "reason", "size", "stashed"]);
}

#[test]
fn container_yang_dilindungi_macos() {
    let r = Rumah::baru();
    let p = r.home.join("Library/Containers/com.contoh.app");
    tulis(p.join("data"), "x");
    let induk = p.parent().unwrap();
    fs::set_permissions(induk, fs::Permissions::from_mode(0o500)).unwrap();
    let c = r.cfg();
    let h = pindahkan(&[item(&p, Leftover)], &c).unwrap();
    fs::set_permissions(induk, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(h.sesi.is_none() && h.pindah.is_empty());
    assert!(h.dilewati[0].1.to_string().contains("Finder"), "{}", h.dilewati[0].1);
    assert!(p.join("data").exists() && daftar(&c).is_empty());
}

#[test]
fn pulihkan_tidak_menimpa() {
    let r = Rumah::baru();
    let c = r.cfg();
    let nm = r.proyek("lama").join("node_modules");
    let sesi = pindahkan(&[item(&nm, Dev)], &c).unwrap().sesi.unwrap();
    tulis(nm.join("baru.js"), "x");
    let (pulih, lewat) = pulihkan(&sesi, None, &c).unwrap();
    assert_eq!((pulih.len(), lewat.len()), (0, 1));
    assert!(nm.join("baru.js").exists());
    assert_eq!(daftar(&c).len(), 1);
}

#[test]
fn hapus_tidak_mengikuti_symlink() {
    let r = Rumah::baru();
    let c = r.cfg();
    let nm = r.proyek("lama").join("node_modules");
    let luar = tulis(r.home.join("Documents/penting.txt"), "x");
    symlink(luar.parent().unwrap(), nm.join("tautan")).unwrap();
    fs::set_permissions(nm.join("a"), fs::Permissions::from_mode(0o500)).unwrap();
    let sesi = pindahkan(&[item(&nm, Dev)], &c).unwrap().sesi.unwrap();
    hapus(&sesi, None, &c).unwrap();
    assert!(luar.exists());
}

#[test]
fn hapus_hanya_di_karantina_dan_menolak_catatan_yang_diubah() {
    let r = Rumah::baru();
    let c = r.cfg();
    let penting = tulis(r.home.join("Documents/a/penting.txt"), "x");
    tulis(r.dev.join("manifest.json"), "[]");
    assert!(hapus(&r.dev, None, &c).is_err());
    let sesi = pindahkan(&[item(r.proyek("lama").join("node_modules"), Dev), item(r.proyek("lain").join("node_modules"), Dev)], &c).unwrap().sesi.unwrap();
    let asli = fs::read_to_string(sesi.join("manifest.json")).unwrap();
    for palsu in [penting.clone(), sesi.join("1/../../../../Documents/a"), sesi.join("1")] {
        let mut d: Vec<quarantine::Isi> = serde_json::from_str(&asli).unwrap();
        d[0].karantina = palsu.clone();
        fs::write(sesi.join("manifest.json"), serde_json::to_string(&d).unwrap()).unwrap();
        for hanya in [None, Some(std::slice::from_ref(&palsu))] {
            assert!(hapus(&sesi, hanya, &c).is_err(), "{palsu:?}");
            assert!(pulihkan(&sesi, hanya, &c).is_err(), "{palsu:?}");
        }
    }
    assert!(penting.exists() && r.dev.exists() && sesi.join("1/node_modules").exists() && sesi.join("2/node_modules").exists());
}

#[test]
fn penghapusan_yang_terhenti_tidak_bisa_dipulihkan_tetapi_bisa_diulang() {
    let r = Rumah::baru();
    let c = r.cfg();
    let nm = r.proyek("lama").join("node_modules");
    let sesi = pindahkan(&[item(&nm, Dev)], &c).unwrap().sesi.unwrap();
    let mut d = daftar(&c)[0].1.clone();
    d[0].terhapus_sebagian = true;
    fs::write(sesi.join("manifest.json"), serde_json::to_string(&d).unwrap()).unwrap();
    assert_eq!(pulihkan(&sesi, None, &c).unwrap().0.len(), 0);
    assert!(!nm.exists() && daftar(&c).len() == 1);
    hapus(&sesi, None, &c).unwrap();
    assert!(daftar(&c).is_empty());
}

#[test]
fn jenis_dari_lokasi_asal() {
    let r = Rumah::baru();
    let c = r.cfg();
    for (asal, harap) in [("Development/a/node_modules", "node_modules (project)"), ("Library/Developer/Xcode/DerivedData/R-x", "Xcode DerivedData"),
        ("Library/Android/sdk/ndk/1", "Android SDK"), (".gradle/caches", "Gradle"), (".cache/uv", "uv cache"), ("Library/Application Support/Spotify", "App leftovers")] {
        assert_eq!(jenis(&r.home.join(asal), &c).to_string(), harap);
    }
}

#[test]
fn pilih_nomor() {
    let l = [item_level("/a", Dev, Level::Aman), item_level("/a/b", Dev, Level::Tinjau), item_level("/c", Dev, Level::Catatan), item_level("/d", Dev, Level::Tinjau)];
    let nama = |t: &str| pilih(t, &l).map(|v| v.iter().map(|i| i.path.display().to_string()).collect::<Vec<_>>());
    assert_eq!(nama("safe").unwrap(), ["/a"]);
    assert_eq!(nama("1-4").unwrap(), ["/a", "/d"]); // anak ikut induk, catatan tidak pernah terpilih
    assert!(nama("").unwrap().is_empty());
    for salah in ["0", "5", "x", "3-1", "semua", "-1"] {
        assert!(nama(salah).is_err(), "{salah}");
    }
}

// ---------- keadaan UI ----------

fn pusat(r: &Rumah) -> Arc<Pusat> {
    let mut c = r.cfg();
    c.min_mb = 0;
    Pusat::baru(c)
}

fn id(p: &Pusat, akhiran: &str) -> u64 {
    *p.lihat().items.iter().find(|(_, i)| i.path.ends_with(akhiran)).unwrap_or_else(|| panic!("tidak ada {akhiran}")).0
}

fn di_karantina(p: &Pusat, akhiran: &str) -> PathBuf {
    p.lihat().karantina.iter().find(|c| c.isi.asal.ends_with(akhiran)).unwrap().isi.karantina.clone()
}

#[test]
fn alur_ui_per_item() {
    let r = Rumah::baru();
    let [a, b, c] = ["satu", "dua", "tiga"].map(|n| r.proyek(n).join("node_modules"));
    let aktif = r.proyek("github/kerja/api").join("node_modules");
    let p = pusat(&r);
    assert!(p.pindai());
    tunggu(&p);
    assert!(p.lihat().items.values().all(|i| i.level == Level::Catatan || !i.path.starts_with(r.dev.join("github/kerja"))));
    let ids = ["satu", "dua", "tiga"].map(|n| id(&p, &format!("{n}/node_modules"))).to_vec();
    assert!(p.bersihkan(ids));
    tunggu(&p);
    assert_eq!(p.lihat().hasil.as_ref().unwrap().1.jumlah, 3);
    assert!(!a.exists() && !b.exists() && !c.exists());
    p.pulihkan(vec![di_karantina(&p, "satu/node_modules")]);
    tunggu(&p);
    assert!(a.join("a/index.js").exists());
    p.hapus(vec![di_karantina(&p, "dua/node_modules")]);
    tunggu(&p);
    assert_eq!(p.lihat().karantina.len(), 1);
    p.pulihkan(vec![di_karantina(&p, "tiga/node_modules")]);
    tunggu(&p);
    assert!(c.exists() && aktif.exists() && !b.exists());
    assert!(p.lihat().karantina.is_empty() && daftar(&p.cfg).is_empty());
}

#[test]
fn item_tertahan_dilaporkan_di_ui() {
    let r = Rumah::baru();
    let c = r.home.join("Library/Caches/pip");
    tulis(c.join("x"), "x");
    let p = pusat(&r);
    p.pindai();
    tunggu(&p);
    let n = id(&p, "Caches/pip");
    p.lihat().items.get_mut(&n).unwrap().proses = vec!["launchd".into()];
    p.bersihkan(vec![n, 9999]);
    tunggu(&p);
    let k = p.lihat();
    assert!(c.exists() && k.tertahan[&n].to_string().contains("launchd"));
    let h = &k.hasil.as_ref().unwrap().1;
    assert_eq!((h.jumlah, h.lewat.len()), (0, 1));
}

#[test]
fn folder_aktif_tampil_tetapi_tidak_pernah_aman() {
    let r = Rumah::baru();
    let x = r.proyek("github/kerja/mobile");
    tulis(x.join("pubspec.yaml"), "");
    tulis(x.join("build/app-debug.apk"), "x");
    let p = pusat(&r);
    p.pindai();
    assert!(!p.pindai(), "hanya satu pekerjaan pada satu waktu");
    tunggu(&p);
    let isi: BTreeMap<_, _> = p.lihat().items.iter().map(|(n, i)| (i.path.clone(), (*n, i.level, i.jenis.clone()))).collect();
    let level = |n: &str| (isi[&x.join(n)].1, isi[&x.join(n)].2.as_str());
    assert_eq!((isi.len(), level("build"), level("node_modules")), (2, (Level::Tinjau, "Flutter"), (Level::Catatan, "JavaScript")));
    // build yang sedang berjalan di Mac ini tidak boleh memengaruhi tes
    p.lihat().items.values_mut().for_each(|i| i.proses.clear());
    // dependensi proyek aktif hanya info: diminta pun tidak dipindah
    p.bersihkan(isi.values().map(|v| v.0).collect());
    tunggu(&p);
    let tertahan: Vec<_> = p.lihat().tertahan.values().map(|t| t.to_string()).collect();
    assert!(x.join("node_modules").exists() && !x.join("build").exists(), "{tertahan:?}");
}

#[test]
fn riwayat_mencatat_setiap_tindakan() {
    let r = Rumah::baru();
    let c = r.cfg();
    let (a, b) = (r.proyek("a").join("node_modules"), r.proyek("b").join("node_modules"));
    let sesi = pindahkan(&[item(&a, Dev), item(&b, Dev), item(r.dev.join("tidakada"), Dev)], &c).unwrap().sesi.unwrap();
    pulihkan(&sesi, Some(&[sesi.join("1/node_modules")]), &c).unwrap();
    hapus(&sesi, None, &c).unwrap();
    fs::OpenOptions::new().append(true).open(history::file(&c)).unwrap().write_all(b"rusak\n").unwrap();
    let d = history::baca(&c);
    let ringkas: Vec<_> = d.iter().map(|t| (t.aksi, t.isi.iter().map(|b| b.path.clone()).collect::<Vec<_>>())).collect();
    assert_eq!(ringkas, [(Aksi::Stash, vec![a.clone(), b.clone()]), (Aksi::Restore, vec![a.clone()]), (Aksi::Delete, vec![b.clone()])]);
    assert_eq!(d[0].judul(), "Stash 2 items: node_modules (project)");
    assert!(d[0].id != d[1].id && d[0].isi[0].reason == "uji");
    assert_eq!((history::setelahnya(&d, 0, &a), history::setelahnya(&d, 0, &b)), (Some(Aksi::Restore), Some(Aksi::Delete)));
}

#[test]
fn tanpa_riwayat_tidak_ada_yang_disentuh() {
    let r = Rumah::baru();
    let c = r.cfg();
    let nm = r.proyek("lama").join("node_modules");
    fs::create_dir_all(history::file(&c)).unwrap(); // tidak bisa dibuka sebagai file
    assert!(pindahkan(&[item(&nm, Dev)], &c).is_err());
    assert!(nm.exists() && daftar(&c).is_empty());
}

#[test]
fn proyek_yang_belum_di_push_bisa_dipilih_dengan_tanda() {
    let r = Rumah::baru();
    let p = r.proyek("lama");
    let mut c = r.cfg();
    (c.min_mb, c.umur_proyek_hari) = (0, -1);
    let d = togok::scan::pindai_semua(&c, &[Project], 0, &|_| ());
    let i = d.iter().find(|i| i.path == p).unwrap();
    assert!(i.berisiko && i.level == Level::Tinjau && i.alasan.to_string().contains("only on this Mac: no remote"), "{}", i.alasan);
    let mut lupa = i.clone(); // dianggap aman saat dipindai, ternyata tidak
    lupa.berisiko = false;
    assert!(pindahkan(&[lupa], &c).unwrap().dilewati[0].1.to_string().contains("no remote") && p.exists());
    let h = pindahkan(std::slice::from_ref(i), &c).unwrap();
    assert!(h.dilewati.is_empty(), "{}", h.dilewati[0].1);
    let isi = h.pindah;
    assert!(isi[0].berisiko && isi[0].jenis == "Whole project" && !p.exists());
    assert!(daftar(&c)[0].1[0].berisiko); // tandanya bertahan sampai dialog hapus permanen
}

#[test]
fn tanda_terbuka_mengikuti_aplikasinya() {
    let r = Rumah::baru();
    let program = r.home.join("Applications/Kopi.app/Contents/MacOS/Kopi");
    tulis(r.home.join("Applications/Kopi.app/Contents/Info.plist"), r#"<?xml version="1.0"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.warung.kopi</string></dict></plist>"#);
    tulis(&program, "");
    fs::copy("/bin/sleep", &program).unwrap();
    tulis(r.home.join("Library/Caches/com.warung.kopi/x"), vec![1; 21 * MB]);
    let p = pusat(&r);
    p.pindai();
    tunggu(&p);
    let n = id(&p, "com.warung.kopi");
    let bisa = || p.lihat().items[&n].bisa();
    assert!(bisa());
    p.periksa_terbuka(false);
    tunggu(&p);
    let buka = Anak::baru(Command::new(&program).arg("30"));
    p.periksa_terbuka(false); // cukup karena ada aplikasi baru yang terbuka
    tunggu(&p);
    assert!(!bisa());
    // tetap ditolak walau pilihannya terlanjur dikirim
    assert!(p.bersihkan(vec![n]));
    tunggu(&p);
    assert!(p.lihat().tertahan[&n].to_string().contains("in use by Kopi"));
    drop(buka);
    p.periksa_terbuka(true);
    tunggu(&p);
    assert!(bisa());
}

#[test]
fn alasan_git_lengkap_termasuk_repo_bertingkat_tersimpan_di_stash() {
    let r = Rumah::baru();
    let p = r.proyek_dengan("lama", "node_modules\n.env*\n");
    tulis(p.join("package.json"), "perubahan");
    git(&p, &["stash", "push", "-q"]);
    tulis(p.join("baru.txt"), "baru");
    for n in 1..=4 { tulis(p.join(format!(".env{n}")), "jangan tampilkan isinya"); }
    r.proyek("lama/tim/api");
    let mut c = r.cfg();
    (c.min_mb, c.umur_proyek_hari) = (0, -1);
    let items = togok::scan::pindai_semua(&c, &[Project], 0, &|_| ());
    let i = items.iter().find(|i| i.path == p).unwrap();
    let alasan = i.alasan.to_string();
    for teks in ["no remote", "uncommitted changes", "unpushed commits", "Git stashes: 1", "Git-ignored local files or folders (4)", ".env", "tim/api"] {
        assert!(alasan.contains(teks), "{teks} tidak ada dalam {alasan}");
    }
    assert!(!alasan.contains("jangan tampilkan isinya"));
    assert!(i.berisiko && i.level == Level::Tinjau);
    assert!(pindahkan(std::slice::from_ref(i), &c).unwrap().dilewati.is_empty());
    assert_eq!(daftar(&c)[0].1[0].alasan, alasan);
}
