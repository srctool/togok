mod common;
use common::*;
use togok::git::masalah;
use togok::leftovers::AplikasiTerpasang;
use togok::rules::{Config, Kategori, Kategori::*, Level};
use togok::safety::{alasan_tolak, cocokkan_proses};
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
fn tanpa_config_tidak_ada_artefak_yang_terpilih_otomatis() {
    let r = Rumah::baru();
    r.proyek("bersih");
    fs::remove_file(r.home.join(".togok/config.toml")).unwrap();
    let c = r.cfg();
    assert!(!c.ada_config);
    assert_eq!(c.dev_root, r.dev);
    let h = pindai(&c, Dev);
    assert_eq!(h["~/Development/bersih/node_modules"].level, Level::Tinjau);
    // --init membuat config yang sah dan tidak menimpa
    c.buat_awal().unwrap();
    let c = r.cfg();
    assert!(c.ada_config && c.aktif.is_empty());
    assert_eq!(c.dev_root, r.dev);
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
    tulis(r.home.join(".togok/rules/kantor.toml"),
        "[[location]]\npath = \"~/.cache/al*\"\nlevel = \"review\"\nreason = \"x\"\n[[artifact]]\nname = \"hasil\"\nmarkers = [\"bangun.toml\"]\n");
    tulis(r.home.join(".togok/config.toml"), format!("{CONFIG}\ndisable = [\"node_modules\", \"~/Library/Caches/pip\"]"));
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
        tulis(r.home.join(".togok/config.toml"), config);
        let c = r.cfg();
        format!("{:?}", (&c.aturan, &c.aktif, &c.dilindungi, &c.lewati, &c.dev_tambahan, (c.umur_sisa_app_hari, c.umur_masih_dipakai_hari, c.umur_proyek_hari, c.sisa_catatan_mb)))
    };
    let baru = baca(BARU);
    assert_eq!(baca(LAMA), baru);
    assert!(baru.contains("(1, 2, 3, 4)") && !baru.contains("\".turbo\""), "{baru}");
    // file rules juga: jenis untuk seluruh file, dan [berkas]
    let baca = |isi: &str| {
        tulis(r.home.join(".togok/rules/x.toml"), isi);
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
    tulis(r.home.join(".togok/rules/gim.toml"), "group = \"Unity\"\n[[artifact]]\nname = \"Library\"\nmarkers = [\"ProjectSettings\"]");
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
        ("Kopi/Partitions/a/Cache", Level::Aman), ("Kopi/Users/logs", Level::Tinjau), ("Kopi/logs", Level::Tinjau)]);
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
    togok::safety::potret_baru(); // uji lain mungkin sudah memotret sebelum file ini dibuka
    let sebab = alasan_tolak(&h["~/Library/Application Support/Kopi/Code Cache"], &c).unwrap().to_string();
    assert!(sebab.contains("tail (PID"), "{sebab}");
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
