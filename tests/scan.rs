mod common;
use common::*;
use togok::git::problem;
use togok::leftovers::AppInstalled;
use togok::rules::{Config, Category, Category::*, Level};
use togok::running::{matches_process, snapshot_new};
use togok::safety::{reason_reject, mark_used, forbidden};
use togok::scan::{Item, scan_all, scan_leftover};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

fn scan(c: &Config, k: Category) -> BTreeMap<String, Item> {
    scan_all(c, &[k], 0, &|_| {}).into_iter().map(|i| (c.short(&i.path), i)).collect()
}

fn key(h: &BTreeMap<String, Item>, prefix: &str) -> Vec<String> {
    h.keys().map(|k| k.trim_start_matches(prefix).to_string()).collect()
}

#[test]
fn level_artifact() {
    let r = Home::new();
    r.project("bersih");
    r.project_with("lacak", "");
    fs::remove_file(r.project("tanpalock").join("package-lock.json")).unwrap();
    r.project("github/kerja/api");
    write(r.dev.join("catatan/build/penting.txt"), "x"); 
    write(r.dev.join("py/venv/pyvenv.cfg"), "x");
    let h = scan(&r.cfg(), Dev);
    assert_eq!(key(&h, "~/Development/"), ["bersih/node_modules", "py/venv", "tanpalock/node_modules"]);
    let level = |n: &str| h[&format!("~/Development/{n}")].level;
    assert_eq!(level("bersih/node_modules"), Level::Safe);
    assert_eq!(level("tanpalock/node_modules"), Level::Review);
    assert_eq!(level("py/venv"), Level::Review);
}

#[test]
fn impact_artifact_follow_rule_and_doubt() {
    let r = Home::new();
    r.project("bersih"); 
    r.project_with("karat", "target\n");
    write(r.dev.join("karat/Cargo.toml"), "{}");
    write(r.dev.join("karat/target/x"), "x"); 
    write(r.home.join(".m2/repository/a/b.jar"), "x"); 
    write(r.dev.join("keraguan/Cargo.toml"), "{}");
    write(r.dev.join("keraguan/target/a"), "x"); 
    let h = scan(&r.cfg(), Dev);
    let m2 = scan(&r.cfg(), Cache);
    let d = |n: &str| h[&format!("~/Development/{n}")].impact;
    assert_eq!(d("bersih/node_modules"), togok::impact::Impact { rebuild: false, fetch: true, data: false });
    assert_eq!(d("karat/target"), togok::impact::Impact { rebuild: true, fetch: false, data: false });
    
    assert_eq!(d("keraguan/target"), togok::impact::Impact { rebuild: true, fetch: false, data: true });
    assert_eq!(m2["~/.m2/repository"].impact, togok::impact::Impact { rebuild: false, fetch: true, data: true });
}

#[test]
fn without_config_not_exists_artifact_which_selected_automatic() {
    let r = Home::new();
    r.project("bersih");
    fs::remove_file(r.home.join(togok::channel::DATA_DIR).join("config.toml")).unwrap();
    let c = r.cfg();
    assert!(!c.project.current().known);
    assert_eq!(c.project.current().dev_roots, [r.dev.clone()]);
    let h = scan(&c, Dev);
    assert_eq!(h["~/Development/bersih/node_modules"].level, Level::Review);
    
    c.create_cursor().unwrap();
    let c = r.cfg();
    assert!(c.project.current().known && c.project.current().active.is_empty());
    assert_eq!(c.project.current().dev_roots, [r.dev.clone()]);
    assert!(c.create_cursor().is_err());
}

#[test]
fn rule_extra_and_which_turned_off() {
    let r = Home::new();
    write(r.home.join(".cache/alat/x"), vec![0; 4096]);
    write(r.home.join("Library/Caches/pip/x"), vec![0; 4096]);
    let p = r.project_with("lama", "node_modules\nhasil\n");
    write(p.join("hasil/x"), "x");
    write(p.join("bangun.toml"), "x");
    write(r.home.join(togok::channel::DATA_DIR).join("rules/kantor.toml"),
        "[[location]]\npath = \"~/.cache/al*\"\nlevel = \"review\"\nreason = \"x\"\n[[artifact]]\nname = \"hasil\"\nmarkers = [\"bangun.toml\"]\n");
    write(r.home.join(togok::channel::DATA_DIR).join("config.toml"), format!("{CONFIG}\ndisable = [\"node_modules\", \"~/Library/Caches/pip\"]"));
    let c = r.cfg();
    let (cache, dev) = (scan(&c, Cache), scan(&c, Dev));
    assert_eq!(key(&cache, ""), ["~/.cache/alat"]);
    assert_eq!(key(&dev, ""), ["~/Development/lama/hasil"]);
    for i in cache.values().chain(dev.values()) {
        assert_eq!(reason_reject(i, &c), None);
    }
}


#[test]
fn name_column_old_stays_readable() {
    const OLD: &str = r#"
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
    const NEW: &str = r#"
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
    let r = Home::new();
    let read = |config: &str| {
        write(r.home.join(togok::channel::DATA_DIR).join("config.toml"), config);
        let c = r.cfg();
        format!("{:?}", (&c.rule, &c.project.current(), &c.skip, &c.dev_extra, (c.age_leftover_app_days, c.age_still_used_days, c.age_project_days, c.leftover_note_mb)))
    };
    let new = read(NEW);
    assert_eq!(read(OLD), new);
    assert!(new.contains("(1, 2, 3, 4)") && !new.contains("\".turbo\""), "{new}");
    
    let read = |content: &str| {
        write(r.home.join(togok::channel::DATA_DIR).join("rules/x.toml"), content);
        format!("{:?}", r.cfg().rule)
    };
    assert_eq!(read("jenis = \"G\"\n[[catatan]]\npath = \"~/z\"\nalasan = \"r\"\n[berkas]\npaket = [\"a\"]\nutuh = [\"b\"]\n[[berkas.jenis]]\nnama = \"N\"\nakhiran = [\"c\"]"),
        read("group = \"G\"\n[[note]]\npath = \"~/z\"\nreason = \"r\"\n[files]\npackages = [\"a\"]\nwhole = [\"b\"]\n[[files.type]]\nname = \"N\"\nextensions = [\"c\"]"));
}

#[test]
fn problem_project() {
    let r = Home::new();
    let c = r.cfg();
    let p = r.project_with("lama", "node_modules\n.env\n");
    let exists = |s: &str| assert!(problem(&p, &c).iter().any(|m| m.to_string().contains(s)), "{s}: {:?}", problem(&p, &c));
    exists("no remote");
    let remote = r.home.join("remote.git");
    assert!(Command::new("git").args(["init", "-q", "--bare"]).arg(&remote).status().unwrap().success());
    git(&p, &["remote", "add", "origin", &togok::sys::for_git(&remote)]);
    exists("unpushed commits: 1");
    git(&p, &["push", "origin", "HEAD:refs/heads/main"]);
    assert_eq!(problem(&p, &c), vec![]);
    
    let wt = r.home.join("wt");
    git(&p, &["worktree", "add", "-q", "--detach", wt.to_str().unwrap()]);
    assert_eq!(problem(&p, &c), vec![]);
    git(&wt, &["commit", "-q", "--allow-empty", "-m", "lepas"]);
    exists("unpushed commits: 1");
    git(&wt, &["tag", "arsip"]);
    git(&p, &["worktree", "remove", "--force", wt.to_str().unwrap()]);
    assert_eq!(problem(&p, &c), vec![]);
    write(p.join(".env"), "x");
    exists(".env");
    fs::remove_file(p.join(".env")).unwrap();
    write(p.join(".git/info/exclude"), "rahasia\n");
    write(p.join("rahasia/kunci.txt"), "x"); 
    exists("rahasia/");
    write(p.join("baru.txt"), "x");
    exists("uncommitted changes: 1");
    assert!(!problem(Path::new("/tidak/ada"), &c).is_empty());
}

#[test]
fn project_old_which_loading_project_protected_only_called_with_reason() {
    let r = Home::new();
    let p = r.project("mono");
    let web = p.join("apps/web");
    write(web.join("package.json"), "{}");
    let normal = r.project("biasa");
    let mut c = r.cfg();
    (c.min_mb, c.age_project_days) = (0, -1);
    let find = |c: &togok::rules::Config, p: &Path| scan_all(c, &[Category::Project], 0, &|_| ()).into_iter().find(|i| i.path == p).unwrap();
    assert!(find(&c, &p).can());
    for mark in [togok::projects::Mark::InUse, togok::projects::Mark::Protected] {
        c.project.mark(&[(web.clone(), mark)]).unwrap();
        let i = find(&c, &p);
        assert!(!i.can() && !i.at_risk && i.size > 0 && !i.last.is_empty());
        assert!(i.reason.to_string().contains("contains an active or protected project") && i.reason.to_string().ends_with("mono/apps/web"), "{}", i.reason);
        assert!(find(&c, &normal).can());
    }
    c.project.mark(&[(web, togok::projects::Mark::Normal)]).unwrap();
    assert!(find(&c, &p).can());
}

fn app(folder: &Path, name: &str, id: &str) {
    let mut d = plist::Dictionary::new();
    d.insert("CFBundleIdentifier".into(), id.into());
    let f = write(folder.join(format!("{name}.app/Contents/Info.plist")), "");
    plist::Value::Dictionary(d).to_file_xml(f).unwrap();
}

#[test]
fn leftover_app() {
    let r = Home::new();
    let apps = r.home.join("Applications");
    app(&apps, "Cursor", "com.todesktop.abc");
    app(&apps, "Zoom", "us.zoom.xos");
    let mut t = AppInstalled::new(&[apps]);
    for n in ["Cursor", "us.zoom.updater", "com.apple.dt.Xcode", "zoom.us"] {
        assert!(t.known(n), "{n}");
    }
    t.add_id("com.apple.audio.audiomidisetup");
    for n in ["Spotify", "com.docker.vmnetd", "PaloAltoNetworks", "TVRemoteAudio", "MSTeamsAudioDevice"] {
        assert!(!t.known(n), "{n}");
    }
    for (n, days) in [("Spotify", 400), ("AppBaru", 0), ("Cursor", 400)] {
        age(&write(r.home.join("Library/Application Support").join(n).join("data"), vec![1; 6 * MB]), days);
    }
    let h = scan_leftover(&r.cfg(), &t);
    assert_eq!(h.iter().map(|i| i.path.file_name().unwrap().to_str().unwrap()).collect::<Vec<_>>(), ["Spotify"]);
    assert_eq!(h[0].level, Level::Review);
}

#[test]
fn leftover_at_folder_point() {
    let r = Home::new();
    for (n, days) in [(".hilang", 400), (".barusan", 59), (".aktif", 0), (".alatku", 400), (".ssh", 400), (".claude.bak", 400),
        (".local/share/hilang-server", 400), (".local/share/opentui", 400), (".npm/_cacache", 400)] {
        age(&write(r.home.join(n).join("data"), vec![1; 6 * MB]), days);
    }
    chmod(write(r.home.join("bin/alatku"), "x"), 0o755);
    let mut c = r.cfg();
    c.leftover_note_mb = 5;
    let h: BTreeMap<_, _> = scan_leftover(&c, &AppInstalled::default()).into_iter().map(|i| (c.short(&i.path), i)).collect();
    assert_eq!(key(&h, "~/"), [".aktif", ".barusan", ".claude.bak", ".hilang", ".local/share/hilang-server"]);
    assert_eq!((h["~/.hilang"].level, h["~/.aktif"].level), (Level::Review, Level::Note));
    assert!(h["~/.barusan"].reason.to_string().contains("59 days ago"));
    for (n, i) in h.iter().filter(|(n, _)| *n != "~/.aktif") {
        assert_eq!(reason_reject(i, &c), None, "{n}");
    }
}

#[test]
fn system_image_which_used_avd_not_appears() {
    let r = Home::new();
    let sdk = r.home.join("Library/Android/sdk/system-images");
    for v in ["android-28/google", "android-28/google_play", "android-35/google"] {
        write(sdk.join(v).join("arm64-v8a/system.img"), "x");
    }
    write(r.home.join(".android/avd/A.avd/config.ini"), "image.sysdir.1=system-images/android-28/google/arm64-v8a/\n");
    let c = r.cfg();
    let h = scan(&c, Android);
    assert_eq!(key(&h, "~/Library/Android/sdk/system-images/"), ["android-28/google_play", "android-35/google"]);
    for mut i in h.into_values() {
        i.process.clear(); 
        assert_eq!(reason_reject(&i, &c), None);
    }
}

#[test]
fn ndk_which_needed_not_appears() {
    let r = Home::new();
    for v in ["1.0.1", "2.0.2", "3.0.3"] {
        write(r.home.join("Library/Android/sdk/ndk").join(v).join("source.properties"), "x");
    }
    write(r.dev.join("gitlab.tim/mobile/android/app/build.gradle.kts"), "ndkVersion = \"2.0.2\"\n");
    write(r.home.join("fvm/versions/9/packages/flutter_tools/gradle/src/main/kotlin/FlutterExtension.kt"), "val ndkVersion: String = \"3.0.3\"\n");
    assert_eq!(key(&scan(&r.cfg(), Android), "~/Library/Android/sdk/ndk/"), ["1.0.1"]);
}

#[test]
fn daemon_idea_not_build() {
    let r = Home::new();
    let c = r.cfg();
    let pattern = &c.rule.artifact.iter().find(|a| a.name == "build").unwrap().process;
    for (command, held) in [("daemon", false), ("run --machine", true), ("build apk", true)] {
        let ps = format!("11 /x/dart /x/flutter_tools.snapshot {command}\n");
        assert_eq!(matches_process(&ps, pattern).is_some(), held, "{command}");
    }
}

#[test]
fn size_counting_hard_link_once_and_not_following_symlink() {
    let r = Home::new();
    let bytes = 10 * MB;
    let a = write(r.home.join("x/a"), vec![1; bytes]);
    fs::hard_link(&a, r.home.join("x/b")).unwrap();
    symlink(write(r.home.join("luar/c"), vec![1; bytes]).parent().unwrap(), r.home.join("x/tautan"));
    let u = togok::util::measure(&r.home.join("x")).0;
    assert!((bytes as u64..bytes as u64 + 65536).contains(&u), "{u}");
}

#[test]
fn kind_project_from_rule() {
    let r = Home::new();
    r.project("web");
    let f = r.project("hp");
    for d in ["build", ".dart_tool"] {
        write(f.join(d).join("x"), "x");
    }
    write(f.join(".gitignore"), "node_modules\nbuild\n.dart_tool\n");
    write(f.join("pubspec.yaml"), "");
    for (n, marker) in [("karat", "Cargo.toml"), ("kopi", "pom.xml")] {
        write(r.dev.join(n).join(marker), "");
        write(r.dev.join(n).join("target/x"), "x");
    }
    write(r.dev.join("gim/Library/x"), "x");
    write(r.dev.join("gim/ProjectSettings"), "");
    write(r.home.join(".gradle/caches/x"), "x");
    write(r.home.join(".cache/huggingface/x"), "x");
    
    write(r.home.join(togok::channel::DATA_DIR).join("rules/gim.toml"), "group = \"Unity\"\n[[artifact]]\nname = \"Library\"\nmarkers = [\"ProjectSettings\"]");
    let c = r.cfg();
    let all: BTreeMap<_, _> = scan_all(&c, &[Dev, Android, Cache], 0, &|_| {}).into_iter().map(|i| (c.short(&i.path), i.kind)).collect();
    let hope = [("~/.cache/huggingface", ""), ("~/.gradle/caches", "Android"), ("~/Development/gim/Library", "Unity"),
        ("~/Development/hp/.dart_tool", "Flutter"), ("~/Development/hp/build", "Flutter"), ("~/Development/hp/node_modules", "JavaScript"),
        ("~/Development/karat/target", "Rust"), ("~/Development/kopi/target", "Java"), ("~/Development/web/node_modules", "JavaScript")];
    assert_eq!(all.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect::<Vec<_>>(), hope);
    assert!(["Flutter", "Unity", "Other"].iter().all(|j| c.kind().iter().any(|x| x == j)));
}

#[test]
fn log_and_cache_web() {
    let r = Home::new();
    let data = r.home.join("Library/Application Support");
    for p in ["Kopi/Cache", "Kopi/Code Cache", "Kopi/Partitions/a/Cache", "Kopi/Partitions/a/Code Cache", "Kopi/logs", "Kopi/Users/logs",
        "Kopi/Local Storage", "Teh/Cache", "Cursor/logs", "Cursor/User", "AddressBook/logs"] {
        write(data.join(p).join("x"), "x");
    }
    let c = r.cfg();
    let h = scan(&c, Junk);
    let level: Vec<_> = h.iter().map(|(p, i)| (p.trim_start_matches("~/Library/Application Support/"), i.level)).collect();
    
    assert_eq!(level, [("Cursor/logs", Level::Safe), ("Kopi/Cache", Level::Safe), ("Kopi/Code Cache", Level::Safe),
        ("Kopi/Partitions/a/Cache", Level::Safe), ("Kopi/Partitions/a/Code Cache", Level::Safe), ("Kopi/Users/logs", Level::Review), ("Kopi/logs", Level::Review)]);
    
    for (p, i) in h.iter().filter(|x| x.0.contains("/Kopi/")) {
        assert_eq!(reason_reject(i, &c), None, "{p}");
    }
    assert_eq!(togok::quarantine::kind(&data.join("Kopi/Cache"), &c).to_string(), "Kopi logs and cache");
}

#[test]
fn cache_app_which_open_rejected() {
    let r = Home::new();
    let data = r.home.join("Library/Application Support/Kopi");
    write(data.join("Code Cache/x"), "x");
    let key = write(data.join("SingletonLock"), "x");
    let c = r.cfg();
    let _open = Proc::new(&mut hold_file(&key)); 
    let h = scan(&c, Junk);
    snapshot_new(); 
    let reason = reason_reject(&h["~/Library/Application Support/Kopi/Code Cache"], &c).unwrap().to_string();
    assert!(reason.contains(if cfg!(windows) { "sleep.exe (PID" } else { "tail (PID" }), "{reason}");
}

fn install(r: &Home, name: &str, id: &str) {
    let info = format!(r#"<?xml version="1.0"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>{id}</string></dict></plist>"#);
    write(r.home.join(format!("Applications/{name}.app/Contents/Info.plist")), info);
}

fn reason(h: &BTreeMap<String, Item>, p: &str) -> String {
    h[p].reason.to_string()
}

#[test]
fn cache_browser_and_app_installed() {
    let r = Home::new();
    install(&r, "Kopi", "com.warung.Kopi");
    install(&r, "Teh", "com.warung.Teh");
    for p in ["Google/Chrome/Default/Cache", "Firefox/Profiles/a/cache2", "BraveSoftware/Brave-Browser/Default/Cache", "Microsoft Edge/Default/Cache",
        "Arc/User Data", "com.warung.Kopi", "Warung/Teh", "com.apple.Kopi", "com.hilang.app", "Homebrew"] {
        write(r.home.join("Library/Caches").join(p).join("x"), "x");
    }
    let c = r.cfg();
    let h = scan(&c, Cache);
    let level: Vec<_> = h.iter().map(|(p, i)| (p.trim_start_matches("~/Library/Caches/"), i.level)).collect();
    
    assert_eq!(level, [("Arc", Level::Safe), ("BraveSoftware/Brave-Browser", Level::Safe), ("Firefox", Level::Safe), ("Google/Chrome", Level::Safe),
        ("Homebrew", Level::Safe), ("Microsoft Edge", Level::Safe), ("Warung/Teh", Level::Review), ("com.warung.Kopi", Level::Review)]);
    assert!(reason(&h, "~/Library/Caches/com.warung.Kopi").starts_with("Kopi: app cache"));
    let mut i = h["~/Library/Caches/com.warung.Kopi"].clone();
    assert_eq!(reason_reject(&i, &c), None);
    
    for p in ["com.apple.Kopi", "com.hilang.app", "Warung"] {
        i.path = r.home.join("Library/Caches").join(p);
        assert_eq!(reason_reject(&i, &c).unwrap().to_string(), "outside the allowed locations", "{p}");
    }
    i.path = r.home.join("Library/Caches/com.warung.Kopi");
    fs::remove_dir_all(r.home.join("Applications/Kopi.app")).unwrap();
    assert!(reason_reject(&i, &c).is_some(), "aplikasinya baru saja dihapus");
    
    let candidate = togok::leftovers::candidate(&togok::leftovers::AppInstalled::new(&c.folder_app), &c);
    assert!(candidate.iter().any(|x| x.0.ends_with("com.hilang.app")) && !candidate.iter().any(|x| x.0.ends_with("Google")));
}

#[test]
fn page_offline_must_reviewed() {
    let r = Home::new();
    let data = r.home.join("Library/Application Support");
    for p in ["Kopi/Service Worker/CacheStorage", "Kopi/Service Worker/Database", "Kopi/Partitions/a/Service Worker/CacheStorage", "Kopi/WebStorage/7/CacheStorage",
        "Kopi/WebStorage/7/IndexedDB", "Google/Chrome/Profile 1/Service Worker/CacheStorage", "Google/Chrome/Profile 1/IndexedDB"] {
        write(data.join(p).join("x"), "x");
    }
    let c = r.cfg();
    let all: Vec<_> = [Junk, Cache].into_iter().flat_map(|k| scan(&c, k)).collect();
    let name: Vec<_> = all.iter().map(|(p, _)| p.trim_start_matches("~/Library/Application Support/")).collect();
    assert_eq!(name, ["Kopi/Partitions/a/Service Worker/CacheStorage", "Kopi/Service Worker/CacheStorage", "Kopi/WebStorage/7/CacheStorage", "Google/Chrome/Profile 1/Service Worker/CacheStorage"]);
    assert!(all.iter().all(|(_, i)| i.level == Level::Review));
}

#[test]
fn cache_capcut_without_project() {
    let r = Home::new();
    let u = r.home.join("Movies/CapCut/User Data");
    for p in ["Cache/x", "Projects/com.lveditor.draft/a/draft_info.json", "Config/x"] {
        write(u.join(p), "x");
    }
    let c = r.cfg();
    let h = scan(&c, Cache);
    assert_eq!(h.keys().collect::<Vec<_>>(), ["~/Movies/CapCut/User Data/Cache"]);
    let mut i = h.into_values().next().unwrap();
    assert_eq!((i.level, reason_reject(&i, &c)), (Level::Review, None));
    for p in ["Projects", "Projects/com.lveditor.draft", "Projects/com.lveditor.draft/a", "Config", "", "..", "Cache/../Projects"] {
        i.path = u.join(p);
        assert!(reason_reject(&i, &c).is_some(), "{p}");
        assert!(forbidden(&r.home, &i.path).is_some() || p.contains(".."), "{p}");
    }
    
    write(r.home.join(togok::channel::DATA_DIR).join("rules/x.toml"), "[[location]]\npath = \"~/Movies/CapCut/User Data/Projects\"\nlevel = \"safe\"\nreason = \"x\"");
    assert!(Config::load_from(&r.home).is_err());
    
    i.path = u.join("Projects/com.lveditor.draft/a/draft_info.json");
    i.category = Big;
    assert!(reason_reject(&i, &c).is_some());
}

#[test]
fn app_which_open_marked_since_scanned() {
    let r = Home::new();
    install(&r, "Kopi", "com.warung.kopi");
    let program = r.home.join("Applications/Kopi.app/Contents/MacOS/Kopi");
    write(&program, "");
    install_sleeper(&program);
    for p in ["Library/Caches/com.warung.kopi/x", "Library/Application Support/Kopi/Code Cache/x", "Library/Caches/Homebrew/x"] {
        write(r.home.join(p), "x");
    }
    let c = r.cfg();
    assert!(scan_all(&c, &[Junk, Cache], 0, &|_| {}).iter().all(Item::can));
    let mut open_cmd = if cfg!(windows) {
        let mut c = Command::new(program.with_extension("exe"));
        c.args(["--ignored", "--exact", "common::sleep_until_killed", "30"]);
        c
    } else {
        let mut c = Command::new(&program);
        c.arg("30");
        c
    };
    let open = Proc::new(&mut open_cmd);
    let mut items = scan_all(&c, &[Junk, Cache], 0, &|_| {});
    for i in &items {
        assert_eq!(i.can(), i.path.ends_with("Homebrew"), "{}", i.path.display());
        assert!(i.can() || i.used.as_ref().unwrap().to_string().contains("in use by Kopi (PID"), "{:?}", i.used);
    }
    
    assert_eq!(togok::terminal::select("safe,1-3", &items).unwrap().len(), 1);
    
    #[cfg(unix)]
    {
        let new = r.home.join("Applications/Seduh.app");
        fs::rename(r.home.join("Applications/Kopi.app"), &new).unwrap();
        for i in items.iter_mut().filter(|i| !i.path.ends_with("Homebrew")) {
            i.process = vec![togok::apps::pattern_process(&new)];
        }
        mark_used(&mut items, &c);
        let use_: Vec<_> = items.iter().filter_map(|i| i.used.as_ref()).map(|s| s.to_string()).collect();
        assert!(use_.len() == 2 && use_.iter().all(|s| s.starts_with("in use by Seduh (PID")), "{use_:?}");
    }
    drop(open);
    mark_used(&mut items, &c);
    assert!(items.iter().all(Item::can));
}

#[test]
#[cfg(unix)]
fn folder_which_closed_called() {
    use std::os::unix::fs::PermissionsExt;
    let r = Home::new();
    let l = r.home.join("Library");
    write(l.join("Application Support/Google/Chrome/Default/Service Worker/CacheStorage/x"), "x");
    write(l.join("Containers/com.apple.Safari/Data/Library/Caches/a/x"), "x");
    write(l.join("Application Support/Rahasia/a/logs/x"), "x");
    write(l.join("Caches/com.apple.Safari/x"), "x");
    let close = ["Application Support/Google/Chrome", "Containers/com.apple.Safari/Data/Library/Caches", "Application Support/Rahasia", "Caches/com.apple.Safari"].map(|p| l.join(p));
    let permission = |m: u32| close.iter().for_each(|p| fs::set_permissions(p, fs::Permissions::from_mode(m)).unwrap());
    permission(0o000);
    let c = r.cfg();
    let items = scan_all(&c, &[Junk, Cache], 20, &|_| {});
    permission(0o755);
    let mut name: Vec<_> = items.iter().filter(|i| i.locked && !i.can()).map(|i| c.short(&i.path)).collect();
    name.sort();
    
    assert_eq!(name, ["~/Library/Application Support/Google/Chrome", "~/Library/Caches/com.apple.Safari", "~/Library/Containers/com.apple.Safari/Data/Library/Caches"]);
    assert_eq!(items.len(), 3);
}

#[test]
fn flutter_which_used_not_appears() {
    let r = Home::new();
    for v in ["1.0", "2.0", "3.0", "4.0", "5.0"] {
        write(r.home.join("fvm/versions").join(v).join("bin/flutter"), "x");
    }
    write(r.dev.join("gitlab.tim/mobile/.fvmrc"), r#"{"flutter": "2.0"}"#);
    write(r.dev.join("gitlab.tim/lain/app/.fvm/fvm_config.json"), r#"{"flutterSdkVersion": "3.0"}"#);
    let outside = r.home.join("luar");
    write(outside.join(".fvmrc"), r#"{"flutter": "4.0"}"#);
    write(r.home.join("fvm/projects.json"), format!(r#"{{"projects": ["{}"]}}"#, togok::sys::for_git(&outside)));
    symlink(r.home.join("fvm/versions/5.0"), r.home.join("fvm/default"));
    assert_eq!(key(&scan(&r.cfg(), Cache), "~/fvm/versions/"), ["1.0"]);
}

#[test]
fn location_with_limit_age_only_which_old() {
    let r = Home::new();
    let at = |n: &str| r.home.join(".local/share/opencode/snapshot").join(n);
    age(&write(at("lama/objects/a"), "x"), 40);
    age(&write(at("campur/objects/a"), "x"), 40);
    write(at("campur/objects/b"), "x");
    let c = r.cfg();
    let h = scan(&c, Cache);
    assert_eq!(key(&h, "~/.local/share/opencode/snapshot/"), ["lama"]);
    let i = &h["~/.local/share/opencode/snapshot/lama"];
    assert_eq!((i.level, reason_reject(i, &c)), (Level::Review, None));
    
    write(at("lama/objects/b"), "x");
    assert_eq!(reason_reject(i, &c).unwrap().to_string(), "changed 0 days ago, may still be needed");
}

#[test]
fn group_project_following_repo_nearest_and_separating_cache() {
    let r = Home::new();
    let api = r.project("team/api");
    let web = r.project("other/api");
    let mono = r.project("mono");
    write(r.dev.join("team/cli/Cargo.toml"), "");
    write(r.dev.join("team/cli/target/x"), "a");
    write(mono.join("mobile/Cargo.toml"), "");
    write(mono.join("mobile/target/x"), "a");
    write(r.dev.join("py/venv/pyvenv.cfg"), "x");
    write(r.home.join(".gradle/caches/x"), "x");
    let c = r.cfg();
    let h = scan(&c, Dev);
    for (location, project) in [("team/api/node_modules", api), ("other/api/node_modules", web),
        ("mono/mobile/target", mono), ("team/cli/target", r.dev.join("team/cli")), ("py/venv", r.dev.join("py"))] {
        assert_eq!(h[&format!("~/Development/{location}")].project.as_ref(), Some(&project));
    }
    assert_eq!(scan(&c, Android)["~/.gradle/caches"].project, None);
}

#[test]
fn activity_project_following_file_latest_without_mixing_repo() {
    use std::time::{Duration, UNIX_EPOCH};
    let r = Home::new();
    let app = r.project("team/app");
    let other = r.project("team/lain");
    write(app.join("pubspec.yaml"), "");
    write(app.join("build/app.apk"), "build");
    let time = |p: &Path, secs: u64| {
        fs::File::options().write(true).open(p).unwrap().set_modified(UNIX_EPOCH + Duration::from_secs(secs)).unwrap();
    };
    let latest = 2_200_000_000;
    time(&write(app.join("src/ui/main.ts"), "sumber"), latest);
    time(&write(app.join(".DS_Store"), "x"), latest + 500);
    time(&write(other.join("src/main.ts"), "x"), latest + 100);
    let h = scan(&r.cfg(), Dev);
    let deps = &h["~/Development/team/app/node_modules"];
    let build = &h["~/Development/team/app/build"];
    assert!(deps.dependency && !build.dependency);
    assert_eq!(deps.activity, latest as i64);
    assert_eq!(build.activity, deps.activity);
    assert_eq!(h["~/Development/team/lain/node_modules"].activity, latest as i64 + 100);
    time(&app.join("build/app.apk"), latest + 200);
    assert_eq!(scan(&r.cfg(), Dev)["~/Development/team/app/node_modules"].activity, latest as i64 + 200);
}

#[test]
fn dependency_active_measured_but_not_can_chosen() {
    let r = Home::new();
    let root = r.project("github/kerja/api");
    let h = scan(&r.cfg(), Active);
    let i = &h["~/Development/github/kerja/api/node_modules"];
    assert_eq!(i.project.as_ref(), Some(&root));
    assert!(i.dependency && !i.can() && i.activity > 0);
}
