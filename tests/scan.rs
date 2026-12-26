mod common;
use common::*;
use togok::git::masalah;
use togok::leftovers::AplikasiTerpasang;
use togok::rules::{Config, Kategori, Kategori::*, Level};
use togok::running::{cocokkan_proses, potret_baru};
use togok::safety::{alasan_tolak, tandai_terpakai, terlarang};
use togok::scan::{Item, pindai_semua, pindai_sisa};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

fn pindai(c: &Config, k: Kategori) -> BTreeMap<String, Item> {
    pindai_semua(c, &[k], 0, &|_| {}).into_iter().map(|i| (c.singkat(&i.path), i)).collect()
}

fn kunci(h: &BTreeMap<String, Item>, awalan: &str) -> Vec<String> {
    h.keys().map(|k| k.trim_start_matches(awalan).to_string()).collect()
}

#[test]
fn level_artefak() {
    let r = Rumah::baru();
    r.proyek("bersih");
    r.proyek_dengan("lacak", "");
    fs::remove_file(r.proyek("tanpalock").join("package-lock.json")).unwrap();
    r.proyek("github/kerja/api");
    tulis(r.dev.join("catatan/build/penting.txt"), "x"); // 'build' tanpa penanda proyek
    tulis(r.dev.join("py/venv/pyvenv.cfg"), "x");
    let h = pindai(&r.cfg(), Dev);
    assert_eq!(kunci(&h, "~/Development/"), ["bersih/node_modules", "py/venv", "tanpalock/node_modules"]);
    let level = |n: &str| h[&format!("~/Development/{n}")].level;
    assert_eq!(level("bersih/node_modules"), Level::Aman);
    assert_eq!(level("tanpalock/node_modules"), Level::Tinjau);
    assert_eq!(level("py/venv"), Level::Tinjau);
}

#[test]
fn dampak_artefak_ikuti_aturan_dan_keraguan() {
    let r = Rumah::baru();
    r.proyek("bersih"); // node_modules: dependensi, unduh lagi
    r.proyek_dengan("karat", "target\n");
    tulis(r.dev.join("karat/Cargo.toml"), "{}");
    tulis(r.dev.join("karat/target/x"), "x"); // hasil build, dibuat ulang
    tulis(r.home.join(".m2/repository/a/b.jar"), "x"); // aturan: unduh + data-loss
    tulis(r.dev.join("keraguan/Cargo.toml"), "{}");
    tulis(r.dev.join("keraguan/target/a"), "x"); // tanpa git: isinya tak pasti
    let h = pindai(&r.cfg(), Dev);
    let m2 = pindai(&r.cfg(), Cache);
    let d = |n: &str| h[&format!("~/Development/{n}")].dampak;
    assert_eq!(d("bersih/node_modules"), togok::impact::Dampak { bangun: false, unduh: true, data: false });
    assert_eq!(d("karat/target"), togok::impact::Dampak { bangun: true, unduh: false, data: false });
    // target tanpa git bisa memuat apa saja, jadi risikonya data lokal
    assert_eq!(d("keraguan/target"), togok::impact::Dampak { bangun: true, unduh: false, data: true });
    assert_eq!(m2["~/.m2/repository"].dampak, togok::impact::Dampak { bangun: false, unduh: true, data: true });
}

#[test]
fn tanpa_config_tidak_ada_artefak_yang_terpilih_otomatis() {
    let r = Rumah::baru();
    r.proyek("bersih");
    fs::remove_file(r.home.join(togok::channel::DATA_DIR).join("config.toml")).unwrap();
    let c = r.cfg();
    assert!(!c.proyek.kini().diketahui);
    assert_eq!(c.proyek.kini().dev_roots, [r.dev.clone()]);
    let h = pindai(&c, Dev);
    assert_eq!(h["~/Development/bersih/node_modules"].level, Level::Tinjau);
    // --init membuat config yang sah dan tidak menimpa
    c.buat_awal().unwrap();
    let c = r.cfg();
    assert!(c.proyek.kini().diketahui && c.proyek.kini().aktif.is_empty());
    assert_eq!(c.proyek.kini().dev_roots, [r.dev.clone()]);
    assert!(c.buat_awal().is_err());
}

#[test]
fn aturan_tambahan_dan_yang_dimatikan() {
    let r = Rumah::baru();
    tulis(r.home.join(".cache/alat/x"), vec![0; 4096]);
    tulis(r.home.join("Library/Caches/pip/x"), vec![0; 4096]);
    let p = r.proyek_dengan("lama", "node_modules\nhasil\n");
    tulis(p.join("hasil/x"), "x");
    tulis(p.join("bangun.toml"), "x");
    tulis(r.home.join(togok::channel::DATA_DIR).join("rules/kantor.toml"),
        "[[location]]\npath = \"~/.cache/al*\"\nlevel = \"review\"\nreason = \"x\"\n[[artifact]]\nname = \"hasil\"\nmarkers = [\"bangun.toml\"]\n");
    tulis(r.home.join(togok::channel::DATA_DIR).join("config.toml"), format!("{CONFIG}\ndisable = [\"node_modules\", \"~/Library/Caches/pip\"]"));
    let c = r.cfg();
    let (cache, dev) = (pindai(&c, Cache), pindai(&c, Dev));
    assert_eq!(kunci(&cache, ""), ["~/.cache/alat"]);
    assert_eq!(kunci(&dev, ""), ["~/Development/lama/hasil"]);
    for i in cache.values().chain(dev.values()) {
        assert_eq!(alasan_tolak(i, &c), None);
    }
}

/// Config yang ditulis sebelum nama kolomnya berbahasa Inggris harus berarti sama persis.
#[test]
fn nama_kolom_lama_tetap_terbaca() {
    const LAMA: &str = r#"
dev_root = "~/Development"
aktif = ["a"]
dilindungi = ["b"]
lewati = ["c"]
umur_sisa_app_hari = 1
umur_masih_dipakai_hari = 2
umur_proyek_hari = 3
sisa_catatan_mb = 4
matikan = [".turbo"]
[[dev_tambahan]]
path = "x"
jenis = "Python"
alasan = "r"
[[artefak]]
nama = "out"
jenis = "G"
penanda = ["m"]
isi_wajib = "i"
butuh = ["n"]
butuh_sampai_akar = true
jika_tanpa = "t"
ragu_tanpa_git = true
telusuri = true
aktif = true
alasan_aktif = "ra"
proses = ["p"]
[[lokasi]]
path = "~/.cache/x"
jenis = "G"
kategori = "junk"
level = "aman"
alasan = "r"
proses = ["p"]
cek = "fvm"
hari = 5
[[lokasi]]
path = "~/.cache/y"
level = "tinjau"
alasan = "r"
[[catatan]]
path = "~/n"
jenis = "G"
alasan = "r"
[[aplikasi]]
id = "com.a.b"
data = ["~/Library/Application Support/x"]
[sisa]
aplikasi = ["~/a"]
perintah = ["~/c"]
nama_aplikasi = ["N"]
bukan_sisa = ["B"]
"#;
    const BARU: &str = r#"
dev_root = "~/Development"
active = ["a"]
protected = ["b"]
skip = ["c"]
leftover_age_days = 1
still_used_days = 2
project_age_days = 3
leftover_note_mb = 4
disable = [".turbo"]
[[dev_extra]]
path = "x"
group = "Python"
reason = "r"
[[artifact]]
name = "out"
group = "G"
markers = ["m"]
contains = "i"
needs = ["n"]
needs_in_parents = true
if_missing = "t"
review_without_git = true
search_inside = true
active = true
active_reason = "ra"
processes = ["p"]
[[location]]
path = "~/.cache/x"
group = "G"
category = "junk"
level = "safe"
reason = "r"
processes = ["p"]
check = "fvm"
unchanged_days = 5
[[location]]
path = "~/.cache/y"
level = "review"
reason = "r"
[[note]]
path = "~/n"
group = "G"
reason = "r"
[[app]]
id = "com.a.b"
data = ["~/Library/Application Support/x"]
[leftover]
apps = ["~/a"]
commands = ["~/c"]
app_names = ["N"]
not_apps = ["B"]
"#;
    let r = Rumah::baru();
    let baca = |config: &str| {
        tulis(r.home.join(togok::channel::DATA_DIR).join("config.toml"), config);
        let c = r.cfg();
        format!("{:?}", (&c.aturan, &c.proyek.kini(), &c.lewati, &c.dev_tambahan, (c.umur_sisa_app_hari, c.umur_masih_dipakai_hari, c.umur_proyek_hari, c.sisa_catatan_mb)))
    };
    let baru = baca(BARU);
    assert_eq!(baca(LAMA), baru);
    assert!(baru.contains("(1, 2, 3, 4)") && !baru.contains("\".turbo\""), "{baru}");
    // file rules juga: jenis untuk seluruh file, dan [berkas]
    let baca = |isi: &str| {
        tulis(r.home.join(togok::channel::DATA_DIR).join("rules/x.toml"), isi);
        format!("{:?}", r.cfg().aturan)
    };
    assert_eq!(baca("jenis = \"G\"\n[[catatan]]\npath = \"~/z\"\nalasan = \"r\"\n[berkas]\npaket = [\"a\"]\nutuh = [\"b\"]\n[[berkas.jenis]]\nnama = \"N\"\nakhiran = [\"c\"]"),
        baca("group = \"G\"\n[[note]]\npath = \"~/z\"\nreason = \"r\"\n[files]\npackages = [\"a\"]\nwhole = [\"b\"]\n[[files.type]]\nname = \"N\"\nextensions = [\"c\"]"));
}

#[test]
fn masalah_proyek() {
    let r = Rumah::baru();
    let c = r.cfg();
    let p = r.proyek_dengan("lama", "node_modules\n.env\n");
    let ada = |s: &str| assert!(masalah(&p, &c).iter().any(|m| m.to_string().contains(s)), "{s}: {:?}", masalah(&p, &c));
    ada("no remote");
    let remote = r.home.join("remote.git");
    assert!(Command::new("git").args(["init", "-q", "--bare"]).arg(&remote).status().unwrap().success());
    git(&p, &["remote", "add", "origin", remote.to_str().unwrap()]);
    ada("unpushed commits: 1");
    git(&p, &["push", "origin", "HEAD:refs/heads/main"]);
    assert_eq!(masalah(&p, &c), vec![]);
    // commit di luar branch juga hanya ada di sini, termasuk yang dibuat di worktree; tag saja tidak dihitung
    let wt = r.home.join("wt");
    git(&p, &["worktree", "add", "-q", "--detach", wt.to_str().unwrap()]);
    assert_eq!(masalah(&p, &c), vec![]);
    git(&wt, &["commit", "-q", "--allow-empty", "-m", "lepas"]);
    ada("unpushed commits: 1");
    git(&wt, &["tag", "arsip"]);
    git(&p, &["worktree", "remove", "--force", wt.to_str().unwrap()]);
    assert_eq!(masalah(&p, &c), vec![]);
    tulis(p.join(".env"), "x");
    ada(".env");
    fs::remove_file(p.join(".env")).unwrap();
    tulis(p.join(".git/info/exclude"), "rahasia\n");
    tulis(p.join("rahasia/kunci.txt"), "x"); // tersembunyi di folder yang di-ignore seluruhnya
    ada("rahasia/");
    tulis(p.join("baru.txt"), "x");
    ada("uncommitted changes: 1");
    assert!(!masalah(Path::new("/tidak/ada"), &c).is_empty());
}

#[test]
fn proyek_lama_yang_memuat_proyek_terlindung_hanya_disebut_dengan_alasannya() {
    let r = Rumah::baru();
    let p = r.proyek("mono");
    let web = p.join("apps/web");
    tulis(web.join("package.json"), "{}");
    let biasa = r.proyek("biasa");
    let mut c = r.cfg();
    (c.min_mb, c.umur_proyek_hari) = (0, -1);
    let cari = |c: &togok::rules::Config, p: &Path| pindai_semua(c, &[Kategori::Project], 0, &|_| ()).into_iter().find(|i| i.path == p).unwrap();
    assert!(cari(&c, &p).bisa());
    for tanda in [togok::projects::Tanda::Aktif, togok::projects::Tanda::Dilindungi] {
        c.proyek.tandai(&[(web.clone(), tanda)]).unwrap();
        let i = cari(&c, &p);
        assert!(!i.bisa() && !i.berisiko && i.ukuran > 0 && !i.terakhir.is_empty());
        assert!(i.alasan.to_string().contains("contains an active or protected project") && i.alasan.to_string().ends_with("mono/apps/web"), "{}", i.alasan);
        assert!(cari(&c, &biasa).bisa());
    }
    c.proyek.tandai(&[(web, togok::projects::Tanda::Biasa)]).unwrap();
    assert!(cari(&c, &p).bisa());
}

fn aplikasi(folder: &Path, nama: &str, id: &str) {
    let mut d = plist::Dictionary::new();
    d.insert("CFBundleIdentifier".into(), id.into());
    let f = tulis(folder.join(format!("{nama}.app/Contents/Info.plist")), "");
    plist::Value::Dictionary(d).to_file_xml(f).unwrap();
}

#[test]
fn sisa_aplikasi() {
    let r = Rumah::baru();
    let apps = r.home.join("Applications");
    aplikasi(&apps, "Cursor", "com.todesktop.abc");
    aplikasi(&apps, "Zoom", "us.zoom.xos");
    let mut t = AplikasiTerpasang::baru(&[apps]);
    for n in ["Cursor", "us.zoom.updater", "com.apple.dt.Xcode", "zoom.us"] {
        assert!(t.kenal(n), "{n}");
    }
    t.tambah_id("com.apple.audio.audiomidisetup");
    for n in ["Spotify", "com.docker.vmnetd", "PaloAltoNetworks", "TVRemoteAudio", "MSTeamsAudioDevice"] {
        assert!(!t.kenal(n), "{n}");
    }
    for (n, hari) in [("Spotify", 400), ("AppBaru", 0), ("Cursor", 400)] {
        umur(&tulis(r.home.join("Library/Application Support").join(n).join("data"), vec![1; 6 * MB]), hari);
    }
    let h = pindai_sisa(&r.cfg(), &t);
    assert_eq!(h.iter().map(|i| i.path.file_name().unwrap().to_str().unwrap()).collect::<Vec<_>>(), ["Spotify"]);
    assert_eq!(h[0].level, Level::Tinjau);
}

#[test]
fn sisa_di_folder_titik() {
    let r = Rumah::baru();
    for (n, hari) in [(".hilang", 400), (".barusan", 59), (".aktif", 0), (".alatku", 400), (".ssh", 400), (".claude.bak", 400),
        (".local/share/hilang-server", 400), (".local/share/opentui", 400), (".npm/_cacache", 400)] {
        umur(&tulis(r.home.join(n).join("data"), vec![1; 6 * MB]), hari);
    }
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(tulis(r.home.join("bin/alatku"), "x"), fs::Permissions::from_mode(0o755)).unwrap();
    let mut c = r.cfg();
    c.sisa_catatan_mb = 5;
    let h: BTreeMap<_, _> = pindai_sisa(&c, &AplikasiTerpasang::default()).into_iter().map(|i| (c.singkat(&i.path), i)).collect();
    assert_eq!(kunci(&h, "~/"), [".aktif", ".barusan", ".claude.bak", ".hilang", ".local/share/hilang-server"]);
    assert_eq!((h["~/.hilang"].level, h["~/.aktif"].level), (Level::Tinjau, Level::Catatan));
    assert!(h["~/.barusan"].alasan.to_string().contains("59 days ago"));
    for (n, i) in h.iter().filter(|(n, _)| *n != "~/.aktif") {
        assert_eq!(alasan_tolak(i, &c), None, "{n}");
    }
}

#[test]
fn system_image_yang_dipakai_avd_tidak_muncul() {
    let r = Rumah::baru();
    let sdk = r.home.join("Library/Android/sdk/system-images");
    for v in ["android-28/google", "android-28/google_play", "android-35/google"] {
        tulis(sdk.join(v).join("arm64-v8a/system.img"), "x");
    }
    tulis(r.home.join(".android/avd/A.avd/config.ini"), "image.sysdir.1=system-images/android-28/google/arm64-v8a/\n");
    let c = r.cfg();
    let h = pindai(&c, Android);
    assert_eq!(kunci(&h, "~/Library/Android/sdk/system-images/"), ["android-28/google_play", "android-35/google"]);
    for mut i in h.into_values() {
        i.proses.clear(); // emulator yang sedang terbuka di Mac ini tidak boleh memengaruhi tes
        assert_eq!(alasan_tolak(&i, &c), None);
    }
}

#[test]
fn ndk_yang_dibutuhkan_tidak_muncul() {
    let r = Rumah::baru();
    for v in ["1.0.1", "2.0.2", "3.0.3"] {
        tulis(r.home.join("Library/Android/sdk/ndk").join(v).join("source.properties"), "x");
    }
    tulis(r.dev.join("gitlab.tim/mobile/android/app/build.gradle.kts"), "ndkVersion = \"2.0.2\"\n");
    tulis(r.home.join("fvm/versions/9/packages/flutter_tools/gradle/src/main/kotlin/FlutterExtension.kt"), "val ndkVersion: String = \"3.0.3\"\n");
    assert_eq!(kunci(&pindai(&r.cfg(), Android), "~/Library/Android/sdk/ndk/"), ["1.0.1"]);
}

#[test]
fn daemon_ide_bukan_build() {
    let r = Rumah::baru();
    let c = r.cfg();
    let pola = &c.aturan.artefak.iter().find(|a| a.nama == "build").unwrap().proses;
    for (perintah, tertahan) in [("daemon", false), ("run --machine", true), ("build apk", true)] {
        let ps = format!("11 /x/dart /x/flutter_tools.snapshot {perintah}\n");
        assert_eq!(cocokkan_proses(&ps, pola).is_some(), tertahan, "{perintah}");
    }
}

#[test]
fn ukuran_menghitung_hard_link_sekali_dan_tidak_mengikuti_symlink() {
    let r = Rumah::baru();
    let a = tulis(r.home.join("x/a"), vec![1; MB]);
    fs::hard_link(&a, r.home.join("x/b")).unwrap();
    std::os::unix::fs::symlink(tulis(r.home.join("luar/c"), vec![1; MB]).parent().unwrap(), r.home.join("x/tautan")).unwrap();
    let u = togok::util::ukur(&r.home.join("x")).0;
    assert!((MB as u64..MB as u64 + 65536).contains(&u), "{u}");
}

#[test]
fn jenis_proyek_dari_aturan() {
    let r = Rumah::baru();
    r.proyek("web");
    let f = r.proyek("hp");
    for d in ["build", ".dart_tool"] {
        tulis(f.join(d).join("x"), "x");
    }
    tulis(f.join(".gitignore"), "node_modules\nbuild\n.dart_tool\n");
    tulis(f.join("pubspec.yaml"), "");
    for (n, penanda) in [("karat", "Cargo.toml"), ("kopi", "pom.xml")] {
        tulis(r.dev.join(n).join(penanda), "");
        tulis(r.dev.join(n).join("target/x"), "x");
    }
    tulis(r.dev.join("gim/Library/x"), "x");
    tulis(r.dev.join("gim/ProjectSettings"), "");
    tulis(r.home.join(".gradle/caches/x"), "x");
    tulis(r.home.join(".cache/huggingface/x"), "x");
    // jenis baru cukup ditulis di aturan; tanpa `jenis`, hasil build masuk "Other"
    tulis(r.home.join(togok::channel::DATA_DIR).join("rules/gim.toml"), "group = \"Unity\"\n[[artifact]]\nname = \"Library\"\nmarkers = [\"ProjectSettings\"]");
    let c = r.cfg();
    let semua: BTreeMap<_, _> = pindai_semua(&c, &[Dev, Android, Cache], 0, &|_| {}).into_iter().map(|i| (c.singkat(&i.path), i.jenis)).collect();
    let harap = [("~/.cache/huggingface", ""), ("~/.gradle/caches", "Android"), ("~/Development/gim/Library", "Unity"),
        ("~/Development/hp/.dart_tool", "Flutter"), ("~/Development/hp/build", "Flutter"), ("~/Development/hp/node_modules", "JavaScript"),
        ("~/Development/karat/target", "Rust"), ("~/Development/kopi/target", "Java"), ("~/Development/web/node_modules", "JavaScript")];
    assert_eq!(semua.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect::<Vec<_>>(), harap);
    assert!(["Flutter", "Unity", "Other"].iter().all(|j| c.jenis().iter().any(|x| x == j)));
}

#[test]
fn log_dan_cache_web() {
    let r = Rumah::baru();
    let data = r.home.join("Library/Application Support");
    for p in ["Kopi/Cache", "Kopi/Code Cache", "Kopi/Partitions/a/Cache", "Kopi/Partitions/a/Code Cache", "Kopi/logs", "Kopi/Users/logs",
        "Kopi/Local Storage", "Teh/Cache", "Cursor/logs", "Cursor/User", "AddressBook/logs"] {
        tulis(data.join(p).join("x"), "x");
    }
    let c = r.cfg();
    let h = pindai(&c, Junk);
    let level: Vec<_> = h.iter().map(|(p, i)| (p.trim_start_matches("~/Library/Application Support/"), i.level)).collect();
    // "Teh/Cache" tidak punya bukti cache web, dan AddressBook ada di daftar terlarang
    assert_eq!(level, [("Cursor/logs", Level::Aman), ("Kopi/Cache", Level::Aman), ("Kopi/Code Cache", Level::Aman),
        ("Kopi/Partitions/a/Cache", Level::Aman), ("Kopi/Partitions/a/Code Cache", Level::Aman), ("Kopi/Users/logs", Level::Tinjau), ("Kopi/logs", Level::Tinjau)]);
    // Cursor asli di komputer ini bisa saja sedang terbuka
    for (p, i) in h.iter().filter(|x| x.0.contains("/Kopi/")) {
        assert_eq!(alasan_tolak(i, &c), None, "{p}");
    }
    assert_eq!(togok::quarantine::jenis(&data.join("Kopi/Cache"), &c).to_string(), "Kopi logs and cache");
}

#[test]
fn cache_aplikasi_yang_terbuka_ditolak() {
    let r = Rumah::baru();
    let data = r.home.join("Library/Application Support/Kopi");
    tulis(data.join("Code Cache/x"), "x");
    let kunci = tulis(data.join("SingletonLock"), "x");
    let c = r.cfg();
    let _buka = Anak::baru(Command::new("/usr/bin/tail").arg("-f").arg(&kunci)); // file lain di folder data yang sama
    let h = pindai(&c, Junk);
    potret_baru(); // uji lain mungkin sudah memotret sebelum file ini dibuka
    let sebab = alasan_tolak(&h["~/Library/Application Support/Kopi/Code Cache"], &c).unwrap().to_string();
    assert!(sebab.contains("tail (PID"), "{sebab}");
}

fn pasang(r: &Rumah, nama: &str, id: &str) {
    let info = format!(r#"<?xml version="1.0"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>{id}</string></dict></plist>"#);
    tulis(r.home.join(format!("Applications/{nama}.app/Contents/Info.plist")), info);
}

fn sebab(h: &BTreeMap<String, Item>, p: &str) -> String {
    h[p].alasan.to_string()
}

#[test]
fn cache_browser_dan_aplikasi_terpasang() {
    let r = Rumah::baru();
    pasang(&r, "Kopi", "com.warung.Kopi");
    pasang(&r, "Teh", "com.warung.Teh");
    for p in ["Google/Chrome/Default/Cache", "Firefox/Profiles/a/cache2", "BraveSoftware/Brave-Browser/Default/Cache", "Microsoft Edge/Default/Cache",
        "Arc/User Data", "com.warung.Kopi", "Warung/Teh", "com.apple.Kopi", "com.hilang.app", "Homebrew"] {
        tulis(r.home.join("Library/Caches").join(p).join("x"), "x");
    }
    let c = r.cfg();
    let h = pindai(&c, Cache);
    let level: Vec<_> = h.iter().map(|(p, i)| (p.trim_start_matches("~/Library/Caches/"), i.level)).collect();
    // milik macOS dan milik aplikasi yang sudah tidak ada tidak ikut; yang terakhir ada di App leftovers
    assert_eq!(level, [("Arc", Level::Aman), ("BraveSoftware/Brave-Browser", Level::Aman), ("Firefox", Level::Aman), ("Google/Chrome", Level::Aman),
        ("Homebrew", Level::Aman), ("Microsoft Edge", Level::Aman), ("Warung/Teh", Level::Tinjau), ("com.warung.Kopi", Level::Tinjau)]);
    assert!(sebab(&h, "~/Library/Caches/com.warung.Kopi").starts_with("Kopi: app cache"));
    let mut i = h["~/Library/Caches/com.warung.Kopi"].clone();
    assert_eq!(alasan_tolak(&i, &c), None);
    // pola umumnya cocok dengan semua cache, tetapi hanya yang pemiliknya terpasang boleh dipindah
    for p in ["com.apple.Kopi", "com.hilang.app", "Warung"] {
        i.path = r.home.join("Library/Caches").join(p);
        assert_eq!(alasan_tolak(&i, &c).unwrap().to_string(), "outside the allowed locations", "{p}");
    }
    i.path = r.home.join("Library/Caches/com.warung.Kopi");
    fs::remove_dir_all(r.home.join("Applications/Kopi.app")).unwrap();
    assert!(alasan_tolak(&i, &c).is_some(), "aplikasinya baru saja dihapus");
    // pola umum untuk aplikasi terpasang tidak menyembunyikan sisa aplikasi yang sudah hilang
    let calon = togok::leftovers::calon(&togok::leftovers::AplikasiTerpasang::baru(&c.folder_aplikasi), &c);
    assert!(calon.iter().any(|x| x.0.ends_with("com.hilang.app")) && !calon.iter().any(|x| x.0.ends_with("Google")));
}

#[test]
fn halaman_offline_harus_ditinjau() {
    let r = Rumah::baru();
    let data = r.home.join("Library/Application Support");
    for p in ["Kopi/Service Worker/CacheStorage", "Kopi/Service Worker/Database", "Kopi/Partitions/a/Service Worker/CacheStorage", "Kopi/WebStorage/7/CacheStorage",
        "Kopi/WebStorage/7/IndexedDB", "Google/Chrome/Profile 1/Service Worker/CacheStorage", "Google/Chrome/Profile 1/IndexedDB"] {
        tulis(data.join(p).join("x"), "x");
    }
    let c = r.cfg();
    let semua: Vec<_> = [Junk, Cache].into_iter().flat_map(|k| pindai(&c, k)).collect();
    let nama: Vec<_> = semua.iter().map(|(p, _)| p.trim_start_matches("~/Library/Application Support/")).collect();
    assert_eq!(nama, ["Kopi/Partitions/a/Service Worker/CacheStorage", "Kopi/Service Worker/CacheStorage", "Kopi/WebStorage/7/CacheStorage", "Google/Chrome/Profile 1/Service Worker/CacheStorage"]);
    assert!(semua.iter().all(|(_, i)| i.level == Level::Tinjau));
}

#[test]
fn cache_capcut_tanpa_proyeknya() {
    let r = Rumah::baru();
    let u = r.home.join("Movies/CapCut/User Data");
    for p in ["Cache/x", "Projects/com.lveditor.draft/a/draft_info.json", "Config/x"] {
        tulis(u.join(p), "x");
    }
    let c = r.cfg();
    let h = pindai(&c, Cache);
    assert_eq!(h.keys().collect::<Vec<_>>(), ["~/Movies/CapCut/User Data/Cache"]);
    let mut i = h.into_values().next().unwrap();
    assert_eq!((i.level, alasan_tolak(&i, &c)), (Level::Tinjau, None));
    for p in ["Projects", "Projects/com.lveditor.draft", "Projects/com.lveditor.draft/a", "Config", "", "..", "Cache/../Projects"] {
        i.path = u.join(p);
        assert!(alasan_tolak(&i, &c).is_some(), "{p}");
        assert!(terlarang(&r.home, &i.path).is_some() || p.contains(".."), "{p}");
    }
    // aturan buatan sendiri pun tidak bisa membukanya
    tulis(r.home.join(togok::channel::DATA_DIR).join("rules/x.toml"), "[[location]]\npath = \"~/Movies/CapCut/User Data/Projects\"\nlevel = \"safe\"\nreason = \"x\"");
    assert!(Config::muat_dari(&r.home).is_err());
    // satu file di dalam draf juga tidak lewat Big files
    i.path = u.join("Projects/com.lveditor.draft/a/draft_info.json");
    i.kategori = Besar;
    assert!(alasan_tolak(&i, &c).is_some());
}

#[test]
fn aplikasi_yang_terbuka_ditandai_sejak_dipindai() {
    let r = Rumah::baru();
    pasang(&r, "Kopi", "com.warung.kopi");
    let program = r.home.join("Applications/Kopi.app/Contents/MacOS/Kopi");
    tulis(&program, "");
    fs::copy("/bin/sleep", &program).unwrap();
    for p in ["Library/Caches/com.warung.kopi/x", "Library/Application Support/Kopi/Code Cache/x", "Library/Caches/Homebrew/x"] {
        tulis(r.home.join(p), "x");
    }
    let c = r.cfg();
    assert!(pindai_semua(&c, &[Junk, Cache], 0, &|_| {}).iter().all(Item::bisa));
    let buka = Anak::baru(Command::new(&program).arg("30"));
    let mut items = pindai_semua(&c, &[Junk, Cache], 0, &|_| {});
    for i in &items {
        assert_eq!(i.bisa(), i.path.ends_with("Homebrew"), "{}", i.path.display());
        assert!(i.bisa() || i.dipakai.as_ref().unwrap().to_string().contains("in use by Kopi (PID"), "{:?}", i.dipakai);
    }
    // yang sedang dipakai tidak bisa dipilih di terminal, juga lewat nomornya
    assert_eq!(togok::terminal::pilih("safe,1-3", &items).unwrap().len(), 1);
    // aplikasi yang mengganti namanya sendiri saat diperbarui: ps masih menyebut lokasi lamanya
    let baru = r.home.join("Applications/Seduh.app");
    fs::rename(r.home.join("Applications/Kopi.app"), &baru).unwrap();
    for i in items.iter_mut().filter(|i| !i.path.ends_with("Homebrew")) {
        i.proses = vec![togok::apps::pola_proses(&baru)];
    }
    tandai_terpakai(&mut items, &c);
    let pakai: Vec<_> = items.iter().filter_map(|i| i.dipakai.as_ref()).map(|s| s.to_string()).collect();
    assert!(pakai.len() == 2 && pakai.iter().all(|s| s.starts_with("in use by Seduh (PID")), "{pakai:?}");
    drop(buka);
    tandai_terpakai(&mut items, &c);
    assert!(items.iter().all(Item::bisa));
}

#[test]
fn folder_yang_ditutup_disebut() {
    use std::os::unix::fs::PermissionsExt;
    let r = Rumah::baru();
    let l = r.home.join("Library");
    tulis(l.join("Application Support/Google/Chrome/Default/Service Worker/CacheStorage/x"), "x");
    tulis(l.join("Containers/com.apple.Safari/Data/Library/Caches/a/x"), "x");
    tulis(l.join("Application Support/Rahasia/a/logs/x"), "x");
    tulis(l.join("Caches/com.apple.Safari/x"), "x");
    let tutup = ["Application Support/Google/Chrome", "Containers/com.apple.Safari/Data/Library/Caches", "Application Support/Rahasia", "Caches/com.apple.Safari"].map(|p| l.join(p));
    let izin = |m: u32| tutup.iter().for_each(|p| fs::set_permissions(p, fs::Permissions::from_mode(m)).unwrap());
    izin(0o000);
    let c = r.cfg();
    let items = pindai_semua(&c, &[Junk, Cache], 20, &|_| {});
    izin(0o755);
    let mut nama: Vec<_> = items.iter().filter(|i| i.terkunci && !i.bisa()).map(|i| c.singkat(&i.path)).collect();
    nama.sort();
    // pola umum tidak menyebut folder yang tidak dikenal
    assert_eq!(nama, ["~/Library/Application Support/Google/Chrome", "~/Library/Caches/com.apple.Safari", "~/Library/Containers/com.apple.Safari/Data/Library/Caches"]);
    assert_eq!(items.len(), 3);
}

#[test]
fn flutter_yang_dipakai_tidak_muncul() {
    let r = Rumah::baru();
    for v in ["1.0", "2.0", "3.0", "4.0", "5.0"] {
        tulis(r.home.join("fvm/versions").join(v).join("bin/flutter"), "x");
    }
    tulis(r.dev.join("gitlab.tim/mobile/.fvmrc"), r#"{"flutter": "2.0"}"#);
    tulis(r.dev.join("gitlab.tim/lain/app/.fvm/fvm_config.json"), r#"{"flutterSdkVersion": "3.0"}"#);
    let luar = r.home.join("luar");
    tulis(luar.join(".fvmrc"), r#"{"flutter": "4.0"}"#);
    tulis(r.home.join("fvm/projects.json"), format!(r#"{{"projects": ["{}"]}}"#, luar.display()));
    std::os::unix::fs::symlink(r.home.join("fvm/versions/5.0"), r.home.join("fvm/default")).unwrap();
    assert_eq!(kunci(&pindai(&r.cfg(), Cache), "~/fvm/versions/"), ["1.0"]);
}

#[test]
fn lokasi_dengan_batas_umur_hanya_yang_lama() {
    let r = Rumah::baru();
    let di = |n: &str| r.home.join(".local/share/opencode/snapshot").join(n);
    umur(&tulis(di("lama/objects/a"), "x"), 40);
    umur(&tulis(di("campur/objects/a"), "x"), 40);
    tulis(di("campur/objects/b"), "x");
    let c = r.cfg();
    let h = pindai(&c, Cache);
    assert_eq!(kunci(&h, "~/.local/share/opencode/snapshot/"), ["lama"]);
    let i = &h["~/.local/share/opencode/snapshot/lama"];
    assert_eq!((i.level, alasan_tolak(i, &c)), (Level::Tinjau, None));
    // dipakai lagi setelah dipindai
    tulis(di("lama/objects/b"), "x");
    assert_eq!(alasan_tolak(i, &c).unwrap().to_string(), "changed 0 days ago, may still be needed");
}

#[test]
fn kelompok_proyek_mengikuti_repo_terdekat_dan_memisahkan_cache() {
    let r = Rumah::baru();
    let api = r.proyek("team/api");
    let web = r.proyek("other/api");
    let mono = r.proyek("mono");
    tulis(r.dev.join("team/cli/Cargo.toml"), "");
    tulis(r.dev.join("team/cli/target/x"), "a");
    tulis(mono.join("mobile/Cargo.toml"), "");
    tulis(mono.join("mobile/target/x"), "a");
    tulis(r.dev.join("py/venv/pyvenv.cfg"), "x");
    tulis(r.home.join(".gradle/caches/x"), "x");
    let c = r.cfg();
    let h = pindai(&c, Dev);
    for (lokasi, proyek) in [("team/api/node_modules", api), ("other/api/node_modules", web),
        ("mono/mobile/target", mono), ("team/cli/target", r.dev.join("team/cli")), ("py/venv", r.dev.join("py"))] {
        assert_eq!(h[&format!("~/Development/{lokasi}")].proyek.as_ref(), Some(&proyek));
    }
    assert_eq!(pindai(&c, Android)["~/.gradle/caches"].proyek, None);
}

#[test]
fn aktivitas_proyek_mengikuti_file_terbaru_tanpa_mencampur_repo() {
    use std::time::{Duration, UNIX_EPOCH};
    let r = Rumah::baru();
    let app = r.proyek("team/app");
    let lain = r.proyek("team/lain");
    tulis(app.join("pubspec.yaml"), "");
    tulis(app.join("build/app.apk"), "build");
    let waktu = |p: &Path, detik: u64| {
        fs::File::options().write(true).open(p).unwrap().set_modified(UNIX_EPOCH + Duration::from_secs(detik)).unwrap();
    };
    let terbaru = 2_200_000_000;
    waktu(&tulis(app.join("src/ui/main.ts"), "sumber"), terbaru);
    waktu(&tulis(app.join(".DS_Store"), "x"), terbaru + 500);
    waktu(&tulis(lain.join("src/main.ts"), "x"), terbaru + 100);
    let h = pindai(&r.cfg(), Dev);
    let deps = &h["~/Development/team/app/node_modules"];
    let build = &h["~/Development/team/app/build"];
    assert!(deps.dependensi && !build.dependensi);
    assert_eq!(deps.aktivitas, terbaru as i64);
    assert_eq!(build.aktivitas, deps.aktivitas);
    assert_eq!(h["~/Development/team/lain/node_modules"].aktivitas, terbaru as i64 + 100);
    waktu(&app.join("build/app.apk"), terbaru + 200);
    assert_eq!(pindai(&r.cfg(), Dev)["~/Development/team/app/node_modules"].aktivitas, terbaru as i64 + 200);
}

#[test]
fn dependensi_aktif_terukur_tetapi_tidak_bisa_dipilih() {
    let r = Rumah::baru();
    let root = r.proyek("github/kerja/api");
    let h = pindai(&r.cfg(), Active);
    let i = &h["~/Development/github/kerja/api/node_modules"];
    assert_eq!(i.proyek.as_ref(), Some(&root));
    assert!(i.dependensi && !i.bisa() && i.aktivitas > 0);
}
