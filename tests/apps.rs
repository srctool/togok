//! Halaman Apps: data mana yang ikut, mana yang ditahan, dan uninstall yang utuh atau tidak sama sekali.
mod common;
use common::*;
use togok::apps::{Aplikasi, daftar as aplikasi, pemilik_data};
use togok::history::{self, Aksi};
use togok::quarantine::{copot, daftar};
use togok::rules::{Config, Kategori::App};
use togok::safety::alasan_tolak;
use togok::state::Pusat;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

fn pasang(r: &Rumah, file: &str, id: &str, nama: &str) -> PathBuf {
    let p = r.home.join("Applications").join(file);
    tulis(p.join("Contents/Info.plist"), format!("<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>{id}</string><key>CFBundleName</key><string>{nama}</string></dict></plist>"));
    tulis(p.join("Contents/MacOS/x"), "x");
    p
}

fn isi(r: &Rumah, daftar: &[&str]) {
    for d in daftar {
        tulis(r.home.join(d).join("a"), "x");
    }
}

fn cari(c: &Config, nama: &str) -> Aplikasi {
    let mut a = aplikasi(c).into_iter().find(|a| a.nama == nama).unwrap_or_else(|| panic!("tidak ada {nama}"));
    a.ukur();
    a.data.sort();
    a.ditahan.sort_by(|x, y| x.0.cmp(&y.0));
    a.review.sort_by(|x, y| x.0.cmp(&y.0));
    a
}

fn singkat<'a>(c: &Config, d: impl Iterator<Item = &'a PathBuf>) -> Vec<String> {
    d.map(|p| c.singkat(p)).collect()
}

#[test]
fn data_dikenali_dari_id_dan_nama_yang_persis() {
    let r = Rumah::baru();
    pasang(&r, "Kopi.app", "com.contoh.Kopi", "Kopi Susu");
    pasang(&r, "Lain.app", "com.contoh.Kopiah", "Lain");
    pasang(&r, "Safari.app", "com.apple.Safari", "Safari");
    pasang(&r, ".update-1/helper.app", "com.contoh.Kopi", "Kopi Susu");
    isi(&r, &["Library/Application Support/kopi", "Library/Application Support/Kopi Susu", "Library/Application Support/Kopi Pahit",
        "Library/Application Support/Contoh/Kopi", "Library/Caches/com.contoh.kopi.ShipIt", "Library/Containers/com.contoh.Kopi",
        "Library/Containers/Kopi", "Library/Group Containers/ABCDE12345.com.contoh.Kopi", "Library/Group Containers/group.com.contoh.Kopi",
        "Library/Saved Application State/com.contoh.Kopi.savedState", ".kopi", ".kopipahit", "Library/Preferences/com.contoh.Kopi"]);
    for f in ["com.contoh.Kopi.plist", "com.contoh.Kopiah.plist", "com.lain.plist"] {
        tulis(r.home.join("Library/Preferences").join(f), "x");
    }
    let c = r.cfg();
    let nama: Vec<String> = aplikasi(&c).into_iter().map(|a| a.nama).collect();
    assert_eq!(nama, ["Kopi", "Lain"]); // tanpa Apple dan tanpa sisa updater
    let a = cari(&c, "Kopi");
    assert_eq!(singkat(&c, a.data.iter().map(|d| &d.0)), ["~/Library/Application Support/Contoh/Kopi",
        "~/Library/Application Support/Kopi Susu", "~/Library/Application Support/kopi", "~/Library/Caches/com.contoh.kopi.ShipIt",
        "~/Library/Containers/com.contoh.Kopi", "~/Library/Group Containers/ABCDE12345.com.contoh.Kopi",
        "~/Library/Group Containers/group.com.contoh.Kopi", "~/Library/Preferences/com.contoh.Kopi.plist",
        "~/Library/Saved Application State/com.contoh.Kopi.savedState"]);
    assert_eq!(singkat(&c, a.ditahan.iter().map(|d| &d.0)), ["~/Library/Preferences/com.contoh.Kopi"]);
    // folder titik di rumah hanya cocok namanya, jadi menunggu diperiksa
    assert_eq!(singkat(&c, a.review.iter().map(|d| &d.0)), ["~/.kopi"]);
    for i in a.items() {
        assert_eq!(alasan_tolak(&i, &c), None, "{}", i.path.display());
    }
    assert_eq!(singkat(&c, cari(&c, "Lain").data.iter().map(|d| &d.0)), ["~/Library/Preferences/com.contoh.Kopiah.plist"]);
}

#[test]
fn data_yang_dinamai_menurut_nama_aplikasi() {
    let r = Rumah::baru();
    pasang(&r, "Kopi.app", "me.warung.seduh", "Kopi");
    pasang(&r, "Teh.app", "com.github.orang.teh", "Teh");
    pasang(&r, "Obrolan.app", "com.contoh.pesan", "Obrolan");
    isi(&r, &["Library/Application Support/me.warung.kopi", "Library/Application Support/me.warung.kopi.run", "Library/Caches/me.warung.kopi",
        "Library/Caches/me.warung.lain", "Library/Caches/me.lain.kopi", "Library/Caches/com.github.teh", "Library/Caches/Pesan", "Library/Application Support/Pesan"]);
    let c = r.cfg();
    assert_eq!(singkat(&c, cari(&c, "Kopi").data.iter().map(|d| &d.0)), ["~/Library/Application Support/me.warung.kopi", "~/Library/Application Support/me.warung.kopi.run", "~/Library/Caches/me.warung.kopi"]);
    // akhir ID saja cukup untuk cache, tetapi tidak untuk data yang ikut di-uninstall
    assert!(cari(&c, "Teh").data.is_empty() && cari(&c, "Obrolan").data.is_empty());
    let mut cache: Vec<_> = pemilik_data(&c).into_iter().filter(|m| c.singkat(&m.data).contains("/Caches/")).map(|m| (c.singkat(&m.data), m.nama)).collect();
    cache.sort();
    assert_eq!(cache, [("~/Library/Caches/Pesan".into(), "Obrolan".into()), ("~/Library/Caches/me.warung.kopi".into(), "Kopi".to_string())]);
}

#[test]
fn data_bersama_milik_perintah_dan_rahasia_ditahan() {
    let r = Rumah::baru();
    let a = pasang(&r, "Satu.app", "com.contoh.satu", "Sama");
    pasang(&r, "Dua.app", "com.contoh.dua", "Sama");
    pasang(&r, "Claude.app", "com.contoh.claude", "Claude");
    pasang(&r, "Alat.app", "com.contoh.alat", "Alat");
    isi(&r, &["Library/Application Support/Sama", ".claude", ".alat", ".satu"]);
    for (n, tujuan) in [("alat", None), ("satu", Some(a.join("Contents/MacOS/x")))] {
        let p = r.home.join("bin").join(n);
        tulis(r.home.join("bin/kosong"), "");
        match tujuan {
            Some(t) => { // tautan ke dalam aplikasinya sendiri, seperti perintah `code`
                fs::set_permissions(&t, fs::Permissions::from_mode(0o755)).unwrap();
                symlink(t, p).unwrap();
            }
            None => {
                tulis(&p, "x");
                fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
            }
        }
    }
    let c = r.cfg();
    let tahan = |n: &str| cari(&c, n).ditahan.iter().map(|(p, s)| format!("{} {s}", c.singkat(p))).collect::<Vec<_>>();
    assert_eq!(tahan("Satu"), ["~/Library/Application Support/Sama also used by Dua"]);
    assert_eq!(tahan("Claude"), ["~/.claude keys, settings, or personal data"]);
    assert_eq!(tahan("Alat"), ["~/.alat also used by the alat command"]);
    // folder titik di rumah menunggu diperiksa, bukan dipilih sendiri
    assert_eq!(singkat(&c, cari(&c, "Satu").review.iter().map(|d| &d.0)), ["~/.satu"]);
    assert!(cari(&c, "Satu").data.is_empty());
}

#[test]
fn uninstall_utuh_lalu_bisa_dipulihkan() {
    let r = Rumah::baru();
    let app = pasang(&r, "Kopi.app", "com.contoh.Kopi", "Kopi");
    isi(&r, &["Library/Application Support/Kopi"]);
    let pusat = Pusat::baru(r.cfg());
    pusat.muat_aplikasi(true);
    tunggu(&pusat);
    assert!(pusat.lihat().aplikasi.as_ref().unwrap()[0].terukur);
    assert!(pusat.copot(vec![app.clone()]));
    tunggu(&pusat);
    {
        let k = pusat.lihat();
        let h = &k.hasil.as_ref().unwrap().1;
        assert_eq!((h.jumlah, h.lewat.len(), h.gagal.is_none()), (2, 0, true));
        assert!(k.aplikasi.as_ref().unwrap().is_empty() && !app.exists());
        assert!(k.karantina.iter().all(|c| c.jenis.to_string() == "Kopi (app)"));
        assert_eq!((k.riwayat[0].aksi, k.riwayat[0].judul()), (Aksi::Uninstall, "Uninstall Kopi: 2 items".to_string()));
    }
    let semua = pusat.lihat().karantina.iter().map(|c| c.isi.karantina.clone()).collect();
    pusat.pulihkan(semua);
    tunggu(&pusat);
    assert!(app.join("Contents/Info.plist").exists() && r.home.join("Library/Application Support/Kopi/a").exists());
    assert_eq!(history::setelahnya(&pusat.lihat().riwayat, 0, &app), Some(Aksi::Restore));
}

#[test]
fn clean_data_leaves_app_and_settings_in_place() {
    let r = Rumah::baru();
    let app = pasang(&r, "Kopi.app", "com.contoh.Kopi", "Kopi");
    isi(&r, &["Library/Application Support/Kopi", "Library/Caches/com.contoh.Kopi", "Library/Logs/Kopi"]);
    tulis(r.home.join("Library/Preferences/com.contoh.Kopi.plist"), "x");
    let pusat = Pusat::baru(r.cfg());
    pusat.muat_aplikasi(true);
    tunggu(&pusat);
    assert!(pusat.lihat().aplikasi.as_ref().unwrap()[0].terukur);
    assert!(pusat.clean_data(app.clone()));
    tunggu(&pusat);
    {
        let k = pusat.lihat();
        let h = &k.hasil.as_ref().unwrap().1;
        assert_eq!((h.jumlah, h.lewat.len(), h.gagal.is_none()), (2, 0, true));
        assert!(app.join("Contents/Info.plist").exists(), "bundel harus tetap utuh");
        assert!(!r.home.join("Library/Caches/com.contoh.Kopi").exists() && !r.home.join("Library/Logs/Kopi").exists());
        assert!(r.home.join("Library/Application Support/Kopi/a").exists() && r.home.join("Library/Preferences/com.contoh.Kopi.plist").exists());
        assert!(k.karantina.iter().all(|c| c.jenis.to_string() == "Kopi (app cache)"));
        assert_eq!((k.riwayat[0].aksi, k.riwayat[0].judul()), (Aksi::Cleanup, "Clean Kopi: 2 items".to_string()));
    }
}

/// Bukan uji: dijalankan oleh uji di bawah sebagai aplikasi yang sedang terbuka.
#[test]
#[ignore]
fn tidur() {
    std::thread::sleep(Duration::from_secs(60));
}

#[test]
fn aplikasi_yang_berjalan_tidak_disentuh_sama_sekali() {
    let r = Rumah::baru();
    let app = pasang(&r, "Kopi.app", "com.contoh.Kopi", "Kopi");
    isi(&r, &["Library/Application Support/Kopi"]);
    let program = app.join("Contents/MacOS/tidur");
    fs::copy(std::env::current_exe().unwrap(), &program).unwrap(); // program bawaan macOS tidak bisa disalin lalu dijalankan
    let c = r.cfg();
    let mut jalan = Anak::baru(Command::new(&program).args(["--ignored", "--exact", "tidur"]));
    assert!(jalan.0.try_wait().unwrap().is_none(), "program uji tidak berjalan");
    let h = copot("Kopi", &cari(&c, "Kopi").items(), &c).unwrap();
    assert!(h.pindah.is_empty() && h.dilewati.len() == 1, "{:?}", h.dilewati);
    assert!(h.dilewati[0].1.to_string().starts_with("in use by Kopi (PID"), "{}", h.dilewati[0].1);
    assert!(app.exists() && r.home.join("Library/Application Support/Kopi").exists() && daftar(&c).is_empty());
}

#[test]
fn data_menyusul_setelah_aplikasi_dibuang_lewat_finder() {
    let r = Rumah::baru();
    let app = pasang(&r, "Kopi.app", "com.contoh.Kopi", "Kopi");
    isi(&r, &["Library/Application Support/Kopi"]);
    let pusat = Pusat::baru(r.cfg());
    pusat.muat_aplikasi(true);
    tunggu(&pusat);
    fs::rename(&app, r.home.join("dibuang")).unwrap();
    pusat.muat_aplikasi(true); // Refresh tidak melupakan data yang tertinggal
    tunggu(&pusat);
    assert_eq!(pusat.lihat().aplikasi.as_ref().unwrap().len(), 1);
    pusat.copot(vec![app]);
    tunggu(&pusat);
    assert_eq!(pusat.lihat().hasil.as_ref().unwrap().1.jumlah, 1);
    assert!(!r.home.join("Library/Application Support/Kopi").exists() && pusat.lihat().aplikasi.as_ref().unwrap().is_empty());
}

#[test]
fn hanya_lokasi_aplikasi_yang_lolos() {
    let r = Rumah::baru();
    let c = r.cfg();
    let apple = pasang(&r, "Safari.app", "com.apple.Safari", "Safari");
    let liar = r.home.join("Library/Application Support/Liar.app");
    tulis(liar.join("Contents/Info.plist"), "x");
    isi(&r, &["Documents/Kopi", "Library/Preferences/com.contoh.Kopi", "Library/Kopi"]);
    tulis(r.home.join("Library/Preferences/com.apple.finder.plist"), "x");
    let per_mesin = tulis(r.home.join("Library/Preferences/ByHost/com.contoh.kopi.x.plist"), "x");
    assert_eq!(alasan_tolak(&item(per_mesin, App), &c), None);
    tulis(r.home.join("Library/Preferences/Lain/com.contoh.kopi.x.plist"), "x");
    tulis(r.home.join(".zshrc"), "x");
    for p in [apple, r.home.join("Applications"), r.home.join("Documents/Kopi"), r.home.join("Library/Preferences"),
        r.home.join("Library/Preferences/com.contoh.Kopi"), r.home.join("Library/Preferences/com.apple.finder.plist"),
        r.home.join("Library/Preferences/Lain/com.contoh.kopi.x.plist"), r.home.join("Library/Preferences/ByHost"), r.home.join("Library/Kopi"),
        r.home.join("Library/Application Support"), Path::new("/Applications").into(), Path::new("/usr/bin").into(), r.home.join(".zshrc"), r.proyek("lama")] {
        assert!(alasan_tolak(&item(&p, App), &c).is_some(), "{}", p.display());
    }
}

#[test]
fn uninstall_membawa_log_crash_dan_sisa_updater() {
    let r = Rumah::baru();
    let app = pasang(&r, "Kopi.app", "com.contoh.Kopi", "Kopi");
    pasang(&r, "Kopiah.app", "com.lain.Kopiah", "Kopiah");
    let l = r.home.join("Library");
    let ikut = ["Caches/Kopi/a", "Caches/kopi-updater/a", "Caches/com.contoh.Kopi/a", "Logs/Kopi.log", "Logs/Kopi/a", "HTTPStorages/com.contoh.Kopi/a",
        "HTTPStorages/com.contoh.Kopi.binarycookies", "WebKit/com.contoh.Kopi/a", "Application Scripts/com.contoh.Kopi/a",
        "Preferences/com.contoh.Kopi.plist", "Preferences/ByHost/com.contoh.Kopi.1A2B.plist", "Logs/DiagnosticReports/Kopi-2026-12-01-101010.ips",
        "Logs/DiagnosticReports/Kopi Helper (GPU)-2026-12-01-101010.ips", "Logs/DiagnosticReports/Kopi_2026-12-01-101010_Mac.crash",
        "Application Support/CrashReporter/Kopi_9A1B2C3D-0000.plist"];
    let tetap = ["Logs/Kopiah.log", "Logs/DiagnosticReports/Kopiah-2026-12-01-101010.ips", "Logs/DiagnosticReports/kernel.panic", "Caches/Kopi Pahit/a"];
    ikut.iter().chain(&tetap).for_each(|f| _ = tulis(l.join(f), "x"));
    let pusat = Pusat::baru(r.cfg());
    pusat.muat_aplikasi(true);
    tunggu(&pusat);
    pusat.copot(vec![app]);
    tunggu(&pusat);
    let h = pusat.lihat().hasil.clone().unwrap().1;
    assert!(h.gagal.is_none() && h.lewat.is_empty(), "{h:?}");
    assert_eq!(h.jumlah, 1 + ikut.len());
    for f in ikut {
        assert!(!l.join(f).exists(), "{f} tertinggal");
    }
    assert!(tetap.iter().all(|f| l.join(f).exists()));
    assert_eq!(pusat.lihat().aplikasi.as_ref().unwrap().iter().map(|a| a.nama.clone()).collect::<Vec<_>>(), ["Kopiah"]);
}

#[test]
fn shared_group_containers_and_documents_wait_for_review() {
    let r = Rumah::baru();
    pasang(&r, "Kopi.app", "com.contoh.seduh", "Kopi"); // data dinamai nama app, bukan ID-nya
    pasang(&r, "Susu.app", "com.contoh.Susu", "Susu"); // satu pembuat, dua aplikasi
    pasang(&r, "Lain.app", "me.lain.Lain", "Lain");
    isi(&r, &["Library/Group Containers/group.com.contoh.kopi", "Library/Containers/com.contoh.Kopi/Data/Documents",
        "Library/Application Support/Kopi", "Library/Application Support/Lain"]);
    let c = r.cfg();
    let a = cari(&c, "Kopi");
    // wadah grup milik pembuat yang sama dan folder dokumen tidak dipilih sendiri
    assert_eq!(a.review.iter().map(|d| (c.singkat(&d.0).to_string(), d.2.to_string())).collect::<Vec<_>>(),
        [("~/Library/Containers/com.contoh.Kopi".into(), "may hold your documents".into()),
            ("~/Library/Group Containers/group.com.contoh.kopi".into(), "same vendor, named after the app".into())]);
    // nama aplikasi di Application Support tetap dianggap miliknya
    assert_eq!(singkat(&c, a.data.iter().map(|d| &d.0)), ["~/Library/Application Support/Kopi"]);
    // data yang diklaim dua aplikasi tetap ditahan
    assert_eq!(singkat(&c, cari(&c, "Lain").data.iter().map(|d| &d.0)), ["~/Library/Application Support/Lain"]);
    // di tab Removed pengguna memilih sendiri, jadi yang perlu diperiksa ikut bisa dipindah
    let mut bekas = a.clone();
    bekas.bekas = true;
    assert_eq!(bekas.items().iter().filter(|i| i.kategori == App).count(), 4);
    assert_eq!(bekas.moving_total(), bekas.data.iter().map(|d| d.1).sum::<u64>() + bekas.review.iter().map(|d| d.1).sum::<u64>());
}

#[test]
fn related_files_show_kind_reason_and_total() {
    let r = Rumah::baru();
    let _app = pasang(&r, "Kopi.app", "com.contoh.Kopi", "Kopi");
    isi(&r, &["Library/Caches/com.contoh.Kopi", "Library/Logs/Kopi",
        "Library/Application Support/Kopi", "Library/Containers/com.contoh.Kopi", "Library/Group Containers/ABCDE12345.com.contoh.Kopi",
        "Library/Saved Application State/com.contoh.Kopi.savedState"]);
    tulis(r.home.join("Library/Preferences/com.contoh.Kopi.plist"), "x");
    tulis(r.home.join("Library/LaunchAgents/com.contoh.Kopi.plist"), "x");
    let c = r.cfg();
    let kind = |p: &str| togok::apps::kind(&r.home.join(p), &c).to_string();
    assert_eq!(kind("Library/Caches/com.contoh.Kopi"), "Caches");
    assert_eq!(kind("Library/Logs/Kopi"), "Logs");
    assert_eq!(kind("Library/Preferences/ByHost/com.contoh.Kopi.1A2B.plist"), "Preferences");
    assert_eq!(kind("Library/Application Support/Kopi"), "Application Support");
    assert_eq!(kind("Library/Containers/com.contoh.Kopi"), "Containers");
    assert_eq!(kind("Library/Group Containers/ABCDE12345.com.contoh.Kopi"), "Group Containers");
    assert_eq!(kind("Library/LaunchAgents/com.contoh.Kopi.plist"), "Launch Agents");
    assert_eq!(kind("Library/Saved Application State/com.contoh.Kopi.savedState"), "Saved Application State");
    let alasan = |p: &str| cari(&c, "Kopi").reasons.get(&r.home.join(p)).map(|s| s.to_string());
    assert_eq!(alasan("Library/Caches/com.contoh.Kopi").as_deref(), Some("named after the bundle ID"));
    assert_eq!(alasan("Library/Application Support/Kopi").as_deref(), Some("named after the app"));
    assert_eq!(alasan("Library/Logs/Kopi").as_deref(), Some("named after the app"));
    assert_eq!(alasan("Library/Preferences/com.contoh.Kopi.plist").as_deref(), Some("named after the bundle ID"));
    assert_eq!(alasan("Library/LaunchAgents/com.contoh.Kopi.plist").as_deref(), Some("named after the bundle ID"));
    let mut a = cari(&c, "Kopi");
    assert_eq!(a.moving_total(), a.ukuran + a.data.iter().map(|d| d.1).sum::<u64>());
}

#[test]
fn yang_tertinggal_disebut_beserta_alasannya() {
    let r = Rumah::baru();
    let app = pasang(&r, "Kopi.app", "com.contoh.Kopi", "Kopi");
    isi(&r, &["Library/Application Support/Kopi", "Library/Caches/com.contoh.Kopi"]);
    let c = r.cfg();
    c.kecuali.tambah(&r.home.join("Library/Application Support/Kopi")).unwrap();
    let pusat = Pusat::baru(c);
    pusat.muat_aplikasi(true);
    tunggu(&pusat);
    pusat.copot(vec![app.clone()]);
    tunggu(&pusat);
    let h = pusat.lihat().hasil.clone().unwrap().1;
    assert_eq!(h.jumlah, 2);
    let lewat: Vec<String> = h.lewat.iter().map(|(p, s)| format!("{p}: {s}")).collect();
    assert_eq!(lewat, ["~/Library/Application Support/Kopi: ignored, on your Exclude list"]);
    assert!(!app.exists() && r.home.join("Library/Application Support/Kopi/a").exists());
}

#[test]
fn aplikasi_yang_dikecualikan_tidak_bisa_dicopot() {
    let r = Rumah::baru();
    let app = pasang(&r, "Kopi.app", "com.contoh.Kopi", "Kopi");
    isi(&r, &["Library/Application Support/Kopi"]);
    let pusat = Pusat::baru(r.cfg());
    pusat.muat_aplikasi(true);
    tunggu(&pusat);
    assert!(pusat.kecualikan(&[app.clone()]).is_empty());
    tunggu(&pusat);
    assert!(pusat.lihat().aplikasi.as_ref().unwrap()[0].kunci.is_some());
    pusat.copot(vec![app.clone()]);
    tunggu(&pusat);
    assert!(pusat.lihat().hasil.as_ref().unwrap().1.gagal.as_ref().unwrap().to_string().contains("Exclude list"));
    assert!(app.exists() && r.home.join("Library/Application Support/Kopi/a").exists());
    // Undo: bisa dicopot lagi
    pusat.batal_kecuali(&[app.clone()]).unwrap();
    tunggu(&pusat);
    assert!(pusat.lihat().aplikasi.as_ref().unwrap()[0].kunci.is_none());
}

#[test]
fn data_aplikasi_terhapus_bisa_dikecualikan_lalu_dikembalikan() {
    let r = Rumah::baru();
    isi(&r, &["Library/Containers/com.toko.kasir"]);
    let data = r.home.join("Library/Containers/com.toko.kasir");
    let pusat = Pusat::baru(r.cfg());
    pusat.muat_aplikasi(true);
    tunggu(&pusat);
    let app = || pusat.lihat().aplikasi.as_ref().unwrap().iter().find(|a| a.bekas).cloned().unwrap();
    assert_eq!((app().data.len(), app().ditahan.len()), (1, 0));
    assert!(pusat.kecualikan(&[data.clone()]).is_empty());
    tunggu(&pusat);
    // tetap tampil sebagai yang dibiarkan, bukan hilang diam-diam
    assert_eq!((app().data.len(), &app().ditahan[0].0), (0, &data));
    pusat.copot(vec![app().path]);
    tunggu(&pusat);
    assert!(data.exists());
    pusat.batal_kecuali(&[data.clone()]).unwrap();
    tunggu(&pusat);
    assert_eq!((app().data[0].0.clone(), app().ditahan.len()), (data, 0));
}

#[test]
fn ikon_diambil_dari_icns() {
    let r = Rumah::baru();
    let icns = |bagian: &[(&[u8; 4], &[u8])]| {
        let mut b = b"icns\0\0\0\0".to_vec();
        for (jenis, isi) in bagian {
            b.extend_from_slice(*jenis);
            b.extend((isi.len() as u32 + 8).to_be_bytes());
            b.extend_from_slice(isi);
        }
        b
    };
    let png = |n: u8| [b"\x89PNG\r\n\x1a\n".as_slice(), &[n]].concat();
    let mut putus = icns(&[(b"ic12", &png(1))]);
    putus.truncate(20);
    let daftar: [(&str, Vec<u8>, Option<Vec<u8>>); 5] = [
        ("Besar", icns(&[(b"ic10", &png(9)), (b"TOC ", &[0; 16]), (b"ic12", &png(3))]), Some(png(3))),
        ("Lama", icns(&[(b"ic07", b"\0\0\0\x0cjP  \r\n")]), None),
        ("Putus", putus, None),
        ("Nol", b"icns\0\0\0\x18ic12\0\0\0\0\x89PNG1234".to_vec(), None),
        ("Kosong", vec![], None),
    ];
    for (n, isi, _) in &daftar {
        let p = pasang(&r, &format!("{n}.app"), &format!("com.contoh.{n}"), n);
        let info = fs::read_to_string(p.join("Contents/Info.plist")).unwrap().replace("<dict>", "<dict><key>CFBundleIconFile</key><string>gambar</string>");
        tulis(p.join("Contents/Info.plist"), info);
        tulis(p.join("Contents/Resources/gambar.icns"), isi);
    }
    let semua = aplikasi(&r.cfg());
    for (n, _, harap) in &daftar {
        assert_eq!(semua.iter().find(|a| a.nama == *n).unwrap().ikon.as_deref(), harap.as_ref(), "{n}");
    }
}

#[test]
fn kedua_versi_togok_tidak_ditawarkan_untuk_dihapus() {
    let r = Rumah::baru();
    let c = r.cfg();
    for (nama, id) in [("Togok", "local.togok"), ("Togok Dev", "local.togok.dev")] {
        let app = pasang(&r, &format!("{nama}.app"), id, nama);
        assert!(!togok::apps::bundel_sah(&app, &c));
    }
    assert!(aplikasi(&c).is_empty());
}
