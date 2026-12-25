//! Aplikasi yang sudah dihapus: datanya ditemukan, dan milik yang masih ada tidak ikut.
mod common;
use common::*;
use togok::apps::Aplikasi;
use togok::history::Aksi;
use togok::leftovers::{self, Cara, IsiRoot, SisaRoot};
use togok::removed_apps;
use togok::rules::Config;
use togok::safety::alasan_tolak;
use togok::state::Pusat;
use togok::t;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

fn pasang(r: &Rumah, nama: &str, id: &str) -> PathBuf {
    let p = r.home.join("Applications").join(format!("{nama}.app"));
    tulis(p.join("Contents/Info.plist"), format!("<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>{id}</string></dict></plist>"));
    p
}

/// File berumur 30 hari di ~/Library.
fn data(r: &Rumah, daftar: &[&str]) {
    for d in daftar {
        umur(&tulis(r.home.join("Library").join(d), "x"), 30);
    }
}

fn pernah(r: &Rumah, daftar: &[(&str, &str)]) {
    let isi: String = daftar.iter().map(|(n, id)| format!("<dict><key>displayName</key><string>{n}</string><key>packageIdentifiers</key><array><string>{id}</string></array></dict>")).collect();
    tulis(r.home.join("InstallHistory.plist"), format!("<?xml version=\"1.0\"?><plist version=\"1.0\"><array>{isi}</array></plist>"));
}

fn hilang(c: &Config) -> Vec<Aplikasi> {
    let mut v = removed_apps::hilang(c, &[]);
    v.iter_mut().for_each(|a| {
        a.ukur();
        a.data.sort();
    });
    v
}

fn isi(c: &Config, a: &Aplikasi) -> Vec<String> {
    a.data.iter().map(|d| c.singkat(&d.0).replace("~/Library/", "")).collect()
}

#[test]
fn data_dikelompokkan_per_aplikasi_yang_hilang() {
    let r = Rumah::baru();
    pasang(&r, "Kopi", "com.contoh.Kopi");
    data(&r, &["Preferences/com.parallels.Parallels Desktop.plist", "Preferences/com.parallels.desktop.console.plist", "Logs/parallels.log",
        "Caches/com.parallels.desktop.console/a", "Group Containers/ABCDE12345.com.parallels.x/a", "Application Support/Parallels/a",
        "Containers/com.spotify.client/a", "Application Scripts/com.spotify.client/a", "HTTPStorages/com.spotify.client.binarycookies",
        // milik yang masih terpasang, atau pembuatnya masih punya aplikasi di sini
        "Containers/com.contoh.Kopi.Widget/a", "Containers/com.contoh.Teh/a",
        // bukan aplikasi
        "Preferences/com.apple.finder.plist", "Group Containers/group.com.apple.notes/a", "Preferences/org.python.python.plist",
        "Caches/org.swift.swiftpm/a", "Application Support/tanpa-id/a", "Preferences/dua.bagian.plist"]);
    tulis(r.home.join("Library/Preferences/Parallels/a"), "x");
    let c = r.cfg();
    let v = hilang(&c);
    assert_eq!(v.iter().map(|a| a.nama.as_str()).collect::<Vec<_>>(), ["Parallels Desktop", "Spotify"]);
    assert_eq!(isi(&c, &v[0]), ["Application Support/Parallels", "Caches/com.parallels.desktop.console", "Group Containers/ABCDE12345.com.parallels.x",
        "Logs/parallels.log", "Preferences/com.parallels.Parallels Desktop.plist", "Preferences/com.parallels.desktop.console.plist"]);
    // folder di Preferences tidak pernah dipindah, tetapi disebut
    assert_eq!(v[0].ditahan.iter().map(|d| c.singkat(&d.0)).collect::<Vec<_>>(), ["~/Library/Preferences/Parallels"]);
    assert_eq!(isi(&c, &v[1]), ["Application Scripts/com.spotify.client", "Containers/com.spotify.client", "HTTPStorages/com.spotify.client.binarycookies"]);
    for i in v.iter().flat_map(|a| a.items()) {
        assert_eq!(alasan_tolak(&i, &c), None, "{}", i.path.display());
    }
}

#[test]
fn cache_di_dalamnya_tidak_menyembunyikan_folder_sisa() {
    let r = Rumah::baru();
    data(&r, &["Application Support/Lama/Cache/a", "Application Support/Lama/logs/a", "Application Support/Lama/data", "Developer/Xcode/DerivedData/a/b"]);
    tulis(r.home.join(".gradle/caches/a"), "x");
    // nama foldernya beda, tetapi rules menyebutnya milik aplikasi yang masih terpasang
    pasang(&r, "Suara", "com.toko.suara");
    data(&r, &["Application Support/Rekaman/a"]);
    tulis(r.home.join(togok::channel::DATA_DIR).join("rules/x.toml"), "[[aplikasi]]\nid = \"com.toko.Suara\"\ndata = [\"~/Library/Application Support/Rekaman\"]\n");
    let c = r.cfg();
    let calon: Vec<_> = leftovers::calon(&leftovers::AplikasiTerpasang::baru(&c.folder_aplikasi), &c).into_iter().map(|x| c.singkat(&x.0)).collect();
    // alat yang punya aturan sendiri tetap dianggap dikenal
    assert_eq!(calon, ["~/Library/Application Support/Lama"]);
}

#[test]
fn catatan_instalasi_menentukan_untuk_pembuat_yang_masih_ada() {
    let r = Rumah::baru();
    pasang(&r, "Word", "com.pembuat.Word");
    pasang(&r, "Ganti Nama", "com.pembuat.excel");
    data(&r, &["Caches/com.pembuat.edgemac/a", "Preferences/com.pembuat.edgemac.plist", "Caches/com.pembuat.lain/a", "Caches/com.pembuat.excel/a", "Caches/com.toko.kasir/a"]);
    pernah(&r, &[("Edge", "com.pembuat.edgemac"), ("Excel", "com.pembuat.excel"), ("Kasir Pintar", "com.toko.kasir.pkg")]);
    let c = r.cfg();
    let v = hilang(&c);
    assert_eq!(v.iter().map(|a| (a.nama.as_str(), isi(&c, a))).collect::<Vec<_>>(), [
        ("Edge", vec!["Caches/com.pembuat.edgemac".to_string(), "Preferences/com.pembuat.edgemac.plist".into()]),
        ("Kasir Pintar", vec!["Caches/com.toko.kasir".to_string()])]);
}

#[test]
fn milik_perintah_proyek_aktif_dan_exclude_dibiarkan() {
    let r = Rumah::baru();
    let p = tulis(r.home.join("bin/vercel"), "x");
    fs::set_permissions(p, fs::Permissions::from_mode(0o755)).unwrap();
    data(&r, &["Application Support/com.vercel.cli/a", "Containers/com.aku.kerja.staging/a", "Containers/com.toko.kasir/a", "Caches/com.toko.kasir/a"]);
    let c = r.cfg();
    c.kecuali.tambah(&r.home.join("Library/Containers/com.toko.kasir")).unwrap();
    let v = hilang(&c);
    assert_eq!(v.iter().map(|a| a.nama.as_str()).collect::<Vec<_>>(), ["Kasir"]);
    assert_eq!(isi(&c, &v[0]), ["Caches/com.toko.kasir"]);
    assert_eq!(v[0].ditahan[0].1.to_string(), "ignored, on your Exclude list");
}

#[test]
fn yang_meragukan_tidak_ikut() {
    let r = Rumah::baru();
    pasang(&r, "Pembersih", "unik.bersih.x5");
    pasang(&r, "Obrolan", "unik.obrolan");
    pasang(&r, "Word", "com.pembuat.Word");
    data(&r, &["Containers/com.lama.Pembersih-mas/a", "Application Scripts/group.net.obrolan.family/a", "Preferences/ByHost/com.obrolan.x.ShipIt.1A2B.plist",
        "Application Support/com.alat.cli/a", "Preferences/com.google.Keystone.Agent.plist", "Caches/com.pembuat.pandu/a", "Caches/pandu/a",
        "Caches/com.toko.kasir/a", "Application Support/kasir/a", "Containers/com.example.coba/a"]);
    umur(&tulis(r.home.join(".pandu/a"), "x"), 30);
    tulis(r.home.join(".toko/a"), "x"); // baru dipakai
    pernah(&r, &[("Pandu", "com.pembuat.pandu"), ("Drive", "com.google.Keystone")]);
    let c = r.cfg();
    let v = hilang(&c);
    assert_eq!(v.iter().map(|a| (a.nama.as_str(), isi(&c, a))).collect::<Vec<_>>(), [
        ("Coba", vec!["Containers/com.example.coba".to_string()]),
        ("Kasir", vec!["Application Support/kasir".to_string(), "Caches/com.toko.kasir".into()]),
        ("Pandu", vec!["Caches/com.pembuat.pandu".to_string()])]);
    assert!(v[0].catatan.is_some() && v[1].catatan.is_none());
    assert_eq!(v[1].ditahan.iter().map(|(p, s)| format!("{} {s}", c.singkat(p))).collect::<Vec<_>>(), ["~/.toko changed 0 days ago, may belong to something else"]);
}

#[test]
fn stash_beberapa_sekaligus_lalu_pulihkan() {
    let r = Rumah::baru();
    let app = pasang(&r, "Kopi", "com.contoh.Kopi");
    data(&r, &["Containers/com.satu.aplikasi/a", "Preferences/com.satu.aplikasi.plist", "Caches/com.dua.program/a", "Caches/com.tiga.barang/a", "Caches/com.contoh.Kopi/a"]);
    tulis(r.home.join("Library/Caches/com.tiga.barang/b"), "baru");
    let pusat = Pusat::baru(r.cfg());
    pusat.muat_aplikasi(true);
    tunggu(&pusat);
    let cari = |n: &str| pusat.lihat().aplikasi.iter().flatten().find(|a| a.nama == n).cloned();
    let (satu, dua, tiga) = (cari("Aplikasi").unwrap(), cari("Program").unwrap(), cari("Barang").unwrap());
    assert!(satu.catatan.is_none() && tiga.catatan.unwrap().to_string().contains("Changed 0 days ago"));
    // aplikasinya dipasang lagi setelah daftar dibuat
    pasang(&r, "Program", "com.dua.program");
    pusat.copot(vec![satu.path, dua.path, cari("Barang").unwrap().path]);
    tunggu(&pusat);
    {
        let k = pusat.lihat(); // satu tindakan dan satu sesi, bukan satu per aplikasi
        assert_eq!((k.riwayat.len(), k.riwayat[0].aksi), (1, Aksi::Stash));
        assert!(k.karantina.iter().all(|c| c.sesi == k.karantina[0].sesi));
        assert_eq!(k.karantina.iter().filter(|c| c.jenis.to_string() == "Aplikasi (app data)").count(), 2);
    }
    let h = pusat.lihat().hasil.clone().unwrap().1;
    assert_eq!((h.jumlah, h.gagal.unwrap().to_string()), (3, "Program is installed again; refresh the list first".to_string()));
    let l = r.home.join("Library");
    assert!(!l.join("Containers/com.satu.aplikasi").exists() && !l.join("Preferences/com.satu.aplikasi.plist").exists());
    assert!(l.join("Caches/com.dua.program/a").exists() && l.join("Caches/com.contoh.Kopi/a").exists() && app.exists());
    assert!(cari("Aplikasi").is_none() && !cari("Program").unwrap().bekas);
    let semua = pusat.lihat().karantina.iter().map(|c| c.isi.karantina.clone()).collect();
    pusat.pulihkan(semua);
    tunggu(&pusat);
    assert!(l.join("Containers/com.satu.aplikasi/a").exists() && l.join("Preferences/com.satu.aplikasi.plist").exists());
}

#[test]
fn folder_sistem_mac_ini_tidak_ikut_dengan_home_tiruan() {
    let r = Rumah::baru();
    assert!(removed_apps::root(&r.cfg()).is_empty());
}

#[test]
fn folder_yang_dinamai_menurut_aplikasinya_ikut_ditemukan() {
    let r = Rumah::baru();
    pasang(&r, "Kopi Susu", "com.contoh.KopiSusu");
    pasang(&r, "Lain", "com.github.lain");
    fs::set_permissions(tulis(r.home.join("bin/alatku"), "x"), fs::Permissions::from_mode(0o755)).unwrap();
    let electron = |n: &str| ["Local Storage/a", "Preferences", "Cookies", "Cache/a", "Code Cache/a"].map(|x| format!("Application Support/{n}/{x}"));
    for n in ["balenaEtcher", "GitHub Desktop", "Kopi Susu", "alatku", "Electron"] {
        data(&r, &electron(n).each_ref().map(|x| x.as_str()));
    }
    data(&r, &["Application Support/LibreOffice/4/user/a", "Preferences/org.libreoffice.script.plist", "Saved Application State/org.libreoffice.script.savedState/a",
        "Application Support/OpenOffice/4/user/a", "Caches/OpenOffice/a", "Preferences/io.balena.etcher.plist", "Logs/balenaEtcher/a",
        // milik macOS atau tidak jelas: tidak ada buktinya
        "Application Support/SyncServices/a", "Application Support/Local Storage/a"]);
    for x in electron("Baru Dipakai") {
        tulis(r.home.join("Library").join(x), "x");
    }
    let c = r.cfg();
    let v = hilang(&c);
    let ringkas: Vec<_> = v.iter().map(|a| (a.nama.as_str(), isi(&c, a))).collect();
    let teks = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(ringkas, [
        ("Etcher", teks(&["Application Support/balenaEtcher", "Logs/balenaEtcher", "Preferences/io.balena.etcher.plist"])),
        ("GitHub Desktop", teks(&["Application Support/GitHub Desktop"])),
        ("LibreOffice", teks(&["Application Support/LibreOffice", "Preferences/org.libreoffice.script.plist", "Saved Application State/org.libreoffice.script.savedState"])),
        ("OpenOffice", teks(&["Application Support/OpenOffice", "Caches/OpenOffice"]))]);
    for i in v.iter().flat_map(|a| a.items()) {
        assert_eq!(alasan_tolak(&i, &c), None, "{}", i.path.display());
    }
}

fn akar(nama: &str, isi: &[(&str, Cara)]) -> SisaRoot {
    let isi = isi.iter().map(|(p, cara)| IsiRoot { path: p.to_string(), jenis: t!("system-wide app data"), ukuran: 10, cara: *cara }).collect();
    SisaRoot { nama: nama.into(), isi, catatan: None }
}

#[test]
fn sisa_yang_butuh_root_masuk_daftar_aplikasinya() {
    let r = Rumah::baru();
    data(&r, &["Preferences/com.kopisusu.app.plist", "Preferences/com.uno.app.plist"]);
    pernah(&r, &[("Teh Botol", "com.tehbotol.app")]);
    let root = [
        akar("Kopisusu", &[("/Library/LaunchDaemons/com.kopisusu.d.plist", Cara::HentikanLaluPindah)]),
        akar("Tehbotol", &[("/Library/Tehbotol", Cara::Pindah)]),
        akar("Uno", &[("/Library/Application Support/Uno", Cara::Pindah)]), // nama pendek harus persis sama
        akar("Unotuk", &[("/Library/Application Support/Unotuk", Cara::Pindah)]),
        akar("Kunci", &[("/Library/Security/SecurityAgentPlugins/Kunci.bundle", Cara::Tidak)]),
        akar("/usr/local/bin", &[("/usr/local/bin/putus", Cara::Hapus)]),
    ];
    let mut v = removed_apps::hilang(&r.cfg(), &root);
    v.iter_mut().for_each(|a| a.ukur());
    let ringkas: Vec<_> = v.iter().map(|a| (a.nama.as_str(), a.data.len(), a.isi_root().count(), a.bisa_dibereskan())).collect();
    assert_eq!(ringkas, [("Kopisusu", 1, 1, true), ("Kunci", 0, 1, false), ("Teh Botol", 0, 1, true), ("Uno", 1, 1, true), ("Unotuk", 0, 1, true)]);
    assert!(v.iter().all(|a| a.total() >= 10));
    // togok sendiri hanya memindah milik pengguna
    let pindah: Vec<_> = v.iter().flat_map(|a| a.items()).map(|i| i.path).collect();
    assert!(pindah.len() == 2 && pindah.iter().all(|p| p.starts_with(&r.home)), "{pindah:?}");
}

#[test]
fn satu_perintah_untuk_semua_sisa_yang_dipilih() {
    let dua = [
        akar("A", &[("/Library/LaunchDaemons/com.a.d.plist", Cara::HentikanLaluPindah), ("/Library/Caches/Sama", Cara::Pindah), ("/Library/Security/x.bundle", Cara::Tidak)]),
        akar("B", &[("/Library/Application Support/Sama", Cara::Pindah), ("/Library/Caches/It's", Cara::Pindah), ("/usr/local/bin/putus", Cara::Hapus)]),
    ];
    let x = leftovers::perintah(dua.iter().flat_map(|r| &r.isi)).unwrap();
    let w = format!("{}/Library", togok::channel::ROOT_DIR);
    assert_eq!(x, format!("sudo launchctl bootout system /Library/LaunchDaemons/com.a.d.plist; \
        sudo mkdir -p '{w}/Application Support' {w}/Caches {w}/LaunchDaemons && \
        sudo mv -n '/Library/Application Support/Sama' '{w}/Application Support' && \
        sudo mv -n /Library/Caches/Sama '/Library/Caches/It'\"'\"'s' {w}/Caches && \
        sudo mv -n /Library/LaunchDaemons/com.a.d.plist {w}/LaunchDaemons && \
        sudo rm /usr/local/bin/putus"));
    assert_eq!(leftovers::perintah(&akar("C", &[("/Library/Security/x.bundle", Cara::Tidak)]).isi), None);
}
