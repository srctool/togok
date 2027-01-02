mod common;
use common::*;
use togok::history::{self, Follow, Kind};
use togok::rules::{Category::*, Level};
use std::io::Write;
use togok::quarantine::{self, list, kind, relocate, relocate_folder_old};
use togok::state::Hub;
use togok::terminal::select;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

#[test]
fn quarantine_restore_delete() {
    let r = Home::new();
    let c = r.cfg();
    let (nm, protect) = (r.project("lama").join("node_modules"), r.project("github/kerja/api").join("node_modules"));
    let h = relocate(&[item(&nm, Dev), item(&protect, Dev)], &c).unwrap();
    let session = h.session.unwrap();
    assert!(!nm.exists() && protect.exists());
    assert_eq!((h.move_.len(), h.skipped.len()), (1, 1));
    let mut content: Vec<_> = fs::read_dir(&session).unwrap().map(|e| e.unwrap().file_name()).collect();
    content.sort();
    assert_eq!(content, ["1", "manifest.json"]);
    assert_eq!(restore(&session, None, &c).unwrap().0.len(), 1);
    assert!(nm.join("a/index.js").exists() && !session.exists());

    chmod(nm.join("a"), 0o500);
    let session = relocate(&[item(&nm, Dev)], &c).unwrap().session.unwrap();
    delete(&session, None, &c).unwrap();
    assert!(!session.exists() && !nm.exists());
}

#[test]
fn quarantine_made_version_python_readable() {
    let r = Home::new();
    let c = r.cfg();
    let session = c.quarantine().join("20261224-194422-440066");
    let content = write(session.join("3/uv/x"), "x").parent().unwrap().to_path_buf();
    let origin = r.home.join(".cache/uv");
    write(session.join("manifest.json"), format!("[\n {{\"asal\": {origin:?}, \"karantina\": {content:?}, \"ukuran\": 5}}\n]"));
    assert_eq!(list(&c).len(), 1);
    assert_eq!(restore(&session, None, &c).unwrap().0.len(), 1);
    assert!(origin.join("x").exists());
}


#[test]
fn stash_at_folder_old_join_move() {
    let r = Home::new();
    let c = r.cfg();
    let (old, new) = (r.home.join(togok::channel::DATA_DIR).join("karantina"), c.quarantine());
    assert_eq!(new, r.home.join(togok::channel::DATA_DIR).join("stash"));
    relocate_folder_old(&c).unwrap();
    assert!(!new.exists(), "tidak ada yang perlu dipindah");

    let record = |session: &str, n: &str| {
        let content = write(old.join(session).join(format!("1/{n}/x")), "x").parent().unwrap().to_path_buf();
        let origin = r.home.join(".cache").join(n);
        write(old.join(session).join("manifest.json"), format!("[{{\"asal\": {origin:?}, \"karantina\": {content:?}, \"ukuran\": 5, \"jenis\": \"uv\", \"alasan\": \"a\", \"berisiko\": true}}]"));
    };
    record("20261224-100000-000001", "uv");
    record("20261224-100000-000002", "pip");
    record("20261224-100000-000003", "npm");
    write(old.join(".DS_Store"), "");
    let duplicate = write(new.join("20261224-100000-000003/ada"), "x"); 
    relocate_folder_old(&c).unwrap();
    relocate_folder_old(&c).unwrap();
    assert!(old.join("20261224-100000-000003/1/npm/x").exists() && duplicate.exists());

    let content = list(&c);
    assert_eq!(content.len(), 2);
    assert!(content.iter().all(|(session, d)| session.starts_with(&new) && d[0].quarantine.starts_with(session) && d[0].quarantine.exists() && d[0].at_risk && d[0].kind == "uv"));
    assert_eq!(restore(&content[0].0, None, &c).unwrap().0.len(), 1);
    assert!(r.home.join(".cache/uv/x").exists() && !content[0].0.exists());
    delete(&content[1].0, None, &c).unwrap();
    assert!(!content[1].0.exists() && !r.home.join(".cache/pip").exists());
}

#[test]
fn note_stash_language_english() {
    let r = Home::new();
    let c = r.cfg();
    let session = relocate(&[item(r.project("lama").join("node_modules"), Dev)], &c).unwrap().session.unwrap();
    let content: serde_json::Value = serde_json::from_slice(&fs::read(session.join("manifest.json")).unwrap()).unwrap();
    let mut column: Vec<_> = content[0].as_object().unwrap().keys().cloned().collect();
    column.sort();
    assert_eq!(column, ["kind", "origin", "reason", "size", "stashed"]);
}

#[test]
#[cfg(unix)]
fn container_which_protected_macos() {
    let r = Home::new();
    let p = r.home.join("Library/Containers/com.contoh.app");
    write(p.join("data"), "x");
    let parent = p.parent().unwrap();
    chmod(parent, 0o500);
    let c = r.cfg();
    let h = relocate(&[item(&p, Leftover)], &c).unwrap();
    chmod(parent, 0o700);
    assert!(h.session.is_none() && h.move_.is_empty());
    assert!(h.skipped[0].1.to_string().contains("Finder"), "{}", h.skipped[0].1);
    assert!(p.join("data").exists() && list(&c).is_empty());
}

#[test]
fn restore_not_overwrite() {
    let r = Home::new();
    let c = r.cfg();
    let nm = r.project("lama").join("node_modules");
    let session = relocate(&[item(&nm, Dev)], &c).unwrap().session.unwrap();
    write(nm.join("baru.js"), "x");
    let (recover, via) = restore(&session, None, &c).unwrap();
    assert_eq!((recover.len(), via.len()), (0, 1));
    assert!(nm.join("baru.js").exists());
    assert_eq!(list(&c).len(), 1);
}

#[test]
fn delete_not_following_symlink() {
    let r = Home::new();
    let c = r.cfg();
    let nm = r.project("lama").join("node_modules");
    let outside = write(r.home.join("Documents/penting.txt"), "x");
    symlink(outside.parent().unwrap(), nm.join("tautan"));
    chmod(nm.join("a"), 0o500);
    let session = relocate(&[item(&nm, Dev)], &c).unwrap().session.unwrap();
    delete(&session, None, &c).unwrap();
    assert!(outside.exists());
}

#[test]
fn delete_only_at_quarantine_and_rejecting_note_which_changed() {
    let r = Home::new();
    let c = r.cfg();
    let important = write(r.home.join("Documents/a/penting.txt"), "x");
    write(r.dev.join("manifest.json"), "[]");
    assert!(delete(&r.dev, None, &c).is_err());
    let session = relocate(&[item(r.project("lama").join("node_modules"), Dev), item(r.project("lain").join("node_modules"), Dev)], &c).unwrap().session.unwrap();
    let pristine = fs::read_to_string(session.join("manifest.json")).unwrap();
    for fake in [important.clone(), session.join("1/../../../../Documents/a"), session.join("1")] {
        let mut d: Vec<quarantine::Content> = serde_json::from_str(&pristine).unwrap();
        d[0].quarantine = fake.clone();
        fs::write(session.join("manifest.json"), serde_json::to_string(&d).unwrap()).unwrap();
        for only in [None, Some(std::slice::from_ref(&fake))] {
            assert!(delete(&session, only, &c).is_err(), "{fake:?}");
            assert!(restore(&session, only, &c).is_err(), "{fake:?}");
        }
    }
    assert!(important.exists() && r.dev.exists() && session.join("1/node_modules").exists() && session.join("2/node_modules").exists());
}

#[test]
fn deletion_which_stopped_not_can_restored_but_can_repeated() {
    let r = Home::new();
    let c = r.cfg();
    let nm = r.project("lama").join("node_modules");
    let session = relocate(&[item(&nm, Dev)], &c).unwrap().session.unwrap();
    let mut d = list(&c)[0].1.clone();
    d[0].deleted_partial = true;
    fs::write(session.join("manifest.json"), serde_json::to_string(&d).unwrap()).unwrap();
    assert_eq!(restore(&session, None, &c).unwrap().0.len(), 0);
    assert!(!nm.exists() && list(&c).len() == 1);
    delete(&session, None, &c).unwrap();
    assert!(list(&c).is_empty());
}

#[test]
fn kind_from_location_origin() {
    let r = Home::new();
    let c = r.cfg();
    for (origin, hope) in [("Development/a/node_modules", "node_modules (project)"), ("Library/Developer/Xcode/DerivedData/R-x", "Xcode DerivedData"),
        ("Library/Android/sdk/ndk/1", "Android SDK"), (".gradle/caches", "Gradle"), (".cache/uv", "uv cache"), ("Library/Application Support/Spotify", "App leftovers")] {
        assert_eq!(kind(&r.home.join(origin), &c).to_string(), hope);
    }
}

#[test]
fn select_number() {
    let l = [item_level("/a", Dev, Level::Safe), item_level("/a/b", Dev, Level::Review), item_level("/c", Dev, Level::Note), item_level("/d", Dev, Level::Review)];
    let name = |t: &str| select(t, &l).map(|v| v.iter().map(|i| i.path.display().to_string()).collect::<Vec<_>>());
    assert_eq!(name("safe").unwrap(), ["/a"]);
    assert_eq!(name("1-4").unwrap(), ["/a", "/d"]); 
    assert!(name("").unwrap().is_empty());
    for wrong in ["0", "5", "x", "3-1", "semua", "-1"] {
        assert!(name(wrong).is_err(), "{wrong}");
    }
}



fn hub(r: &Home) -> Arc<Hub> {
    let mut c = r.cfg();
    c.min_mb = 0;
    Hub::new(c)
}

fn id(p: &Hub, suffix: &str) -> u64 {
    *p.view().items.iter().find(|(_, i)| i.path.ends_with(suffix)).unwrap_or_else(|| panic!("tidak ada {suffix}")).0
}

fn at_quarantine(p: &Hub, suffix: &str) -> PathBuf {
    p.view().quarantine.iter().find(|c| c.content.origin.ends_with(suffix)).unwrap().content.quarantine.clone()
}

#[test]
fn flow_ui_per_item() {
    let r = Home::new();
    let [a, b, c] = ["satu", "dua", "tiga"].map(|n| r.project(n).join("node_modules"));
    let active = r.project("github/kerja/api").join("node_modules");
    let p = hub(&r);
    assert!(p.scan());
    wait(&p);
    assert!(p.view().items.values().all(|i| i.level == Level::Note || !i.path.starts_with(r.dev.join("github/kerja"))));
    let ids = ["satu", "dua", "tiga"].map(|n| id(&p, &format!("{n}/node_modules"))).to_vec();
    assert!(p.clean(ids));
    wait(&p);
    let clean = p.view().outcome.as_ref().unwrap().1.clone();
    assert_eq!(clean.count, 3);
    assert!(clean.free.is_some_and(|(a, b)| a > 0 && b > 0));
    assert!(!a.exists() && !b.exists() && !c.exists());
    p.restore(vec![at_quarantine(&p, "satu/node_modules")]);
    wait(&p);
    assert!(a.join("a/index.js").exists());
    p.delete(vec![at_quarantine(&p, "dua/node_modules")]);
    wait(&p);
    let delete = p.view().outcome.as_ref().unwrap().1.clone();
    assert_eq!((delete.count, delete.free.is_some_and(|(a, b)| a > 0 && b > 0)), (1, true));
    assert_eq!(p.view().quarantine.len(), 1);
    p.restore(vec![at_quarantine(&p, "tiga/node_modules")]);
    wait(&p);
    assert!(c.exists() && active.exists() && !b.exists());
    assert!(p.view().quarantine.is_empty() && list(&p.cfg).is_empty());
}

#[test]
fn item_held_reported_at_ui() {
    let r = Home::new();
    let c = r.home.join("Library/Caches/pip");
    write(c.join("x"), "x");
    let p = hub(&r);
    p.scan();
    wait(&p);
    let n = id(&p, "Caches/pip");
    let pattern = if cfg!(windows) { "launchd" } else { "launchd" };
    let mut hold_cmd = sleeper("launchd");
    let _hold = cfg!(windows).then(|| Proc::new(&mut hold_cmd));
    p.view().items.get_mut(&n).unwrap().process = vec![pattern.into()];
    p.clean(vec![n, 9999]);
    wait(&p);
    let k = p.view();
    assert!(c.exists() && k.held[&n].to_string().contains("launchd"));
    let h = &k.outcome.as_ref().unwrap().1;
    assert_eq!((h.count, h.via.len()), (0, 1));
}

#[test]
fn folder_active_shown_but_not_past_safe() {
    let r = Home::new();
    let x = r.project("github/kerja/mobile");
    write(x.join("pubspec.yaml"), "");
    write(x.join("build/app-debug.apk"), "x");
    let p = hub(&r);
    p.scan();
    assert!(!p.scan(), "hanya satu pekerjaan pada satu waktu");
    wait(&p);
    let content: BTreeMap<_, _> = p.view().items.iter().map(|(n, i)| (i.path.clone(), (*n, i.level, i.kind.clone()))).collect();
    let level = |n: &str| (content[&x.join(n)].1, content[&x.join(n)].2.as_str());
    assert_eq!((content.len(), level("build"), level("node_modules")), (2, (Level::Review, "Flutter"), (Level::Note, "JavaScript")));
    
    p.view().items.values_mut().for_each(|i| i.process.clear());
    
    p.clean(content.values().map(|v| v.0).collect());
    wait(&p);
    let held: Vec<_> = p.view().held.values().map(|t| t.to_string()).collect();
    assert!(x.join("node_modules").exists() && !x.join("build").exists(), "{held:?}");
}

#[test]
fn history_recording_every_operation() {
    let r = Home::new();
    let c = r.cfg();
    let (a, b) = (r.project("a").join("node_modules"), r.project("b").join("node_modules"));
    let session = relocate(&[item(&a, Dev), item(&b, Dev), item(r.dev.join("tidakada"), Dev)], &c).unwrap().session.unwrap();
    restore(&session, Some(&[session.join("1/node_modules")]), &c).unwrap();
    delete(&session, None, &c).unwrap();
    fs::OpenOptions::new().append(true).open(history::file(&c)).unwrap().write_all(b"rusak\n").unwrap();
    let d = history::read(&c);
    let brief: Vec<_> = d.iter().map(|t| (t.action, t.content.iter().map(|b| b.path.clone()).collect::<Vec<_>>())).collect();
    assert_eq!(brief, [(Kind::Stash, vec![a.clone(), b.clone()]), (Kind::Restore, vec![a.clone()]), (Kind::Delete, vec![b.clone()])]);
    assert_eq!(d[0].title(), "Stash 2 items: node_modules (project)");
    assert!(d[0].id != d[1].id && d[0].content[0].reason == "uji");
    let row = |p: &Path| d[0].content.iter().find(|x| x.path == *p).unwrap();
    assert_eq!((history::afterwards(&d, 0, row(&a)), history::afterwards(&d, 0, row(&b))), (Some(Follow::Restored), Some(Follow::Deleted)));
}

#[test]
fn history_groups_interleaved_records_without_merging_reused_ids() {
    let home = Home::new();
    let cfg = home.cfg();
    write(history::file(&cfg), r#"{"id":"a1","time":10,"action":"quarantine","path":"/first","size":1,"kind":"Build"}
{"id":"a1","time":10,"action":"restore","path":"/first","size":1,"kind":"Build"}
{"id":"a1","time":11,"action":"stash","path":"/later","size":2,"kind":"Build"}
{"id":"a1","time":10,"action":"stash","path":"/second","size":3,"kind":"Build"}
"#);
    let history = history::read(&cfg);
    let entries: Vec<_> = history.iter().map(|x| (x.action, x.time, x.size())).collect();
    assert_eq!(entries, [(Kind::Stash, 10, 4), (Kind::Restore, 10, 1), (Kind::Stash, 11, 2)]);
    assert_eq!(history[0].content[0].path, PathBuf::from("/second"));
    assert_eq!(history::afterwards(&history, 0, &history[0].content[1]), Some(Follow::Restored));
}

#[test]
fn history_distinguishes_versions_of_one_path_by_session() {
    let r = Home::new();
    let c = r.cfg();
    let target = r.project("kopi").join("node_modules");
    write(target.join("v1"), "x");
    let s1 = relocate(&[item(&target, Dev)], &c).unwrap().session.unwrap();
    write(target.join("v2"), "y");
    let s2 = relocate(&[item(&target, Dev)], &c).unwrap().session.unwrap();
    restore(&s1, None, &c).unwrap();
    let d = history::read(&c);
    assert_eq!(d.iter().map(|t| t.action).collect::<Vec<_>>(), [Kind::Stash, Kind::Stash, Kind::Restore]);
    let name = |s: &Path| s.file_name().unwrap().to_str().unwrap().to_string();
    let (v1, v2) = (&d[0].content[0], &d[1].content[0]);
    assert_eq!((v1.session.as_deref(), v2.session.as_deref()), (Some(name(&s1).as_str()), Some(name(&s2).as_str())));
    assert!(v1.item.as_deref().unwrap().starts_with(&s1) && v2.item.as_deref().unwrap().starts_with(&s2));
    assert_eq!(history::afterwards(&d, 0, v1), Some(Follow::Restored));
    assert_eq!(history::afterwards(&d, 1, v2), None, "versi kedua belum dipulihkan, masih di Stash");
    assert_eq!(history::restored_to(&d, 0, v1).as_deref(), Some(target.as_path()));
    assert_eq!(history::restored_to(&d, 1, v2), None);
    delete(&s2, None, &c).unwrap();
    let d = history::read(&c);
    assert_eq!(history::afterwards(&d, 1, &d[1].content[0]), Some(Follow::Deleted));
    assert_eq!(history::afterwards(&d, 0, &d[0].content[0]), Some(Follow::Restored));
}

#[test]
fn history_reports_restore_destination_when_moved_elsewhere() {
    use togok::quarantine::RestoreMode;
    let r = Home::new();
    let project = r.dev.join("kopi");
    write(project.join("Cargo.toml"), "[package]\nname = \"kopi\"\n");
    let target = project.join("target");
    write(target.join("v1"), "first");
    let p = hub(&r);
    let s1 = relocate(&[item(&target, Dev)], &p.cfg).unwrap();
    assert!(s1.skipped.is_empty(), "{:?}", s1.skipped);
    write(target.join("v2"), "second");
    let s2 = relocate(&[item(&target, Dev)], &p.cfg).unwrap();
    assert!(s2.skipped.is_empty(), "{:?}", s2.skipped);
    p.reload();
    let first = p.view().quarantine.iter().find(|c| Some(&c.session) == s1.session.as_ref()).cloned().unwrap();
    let rescue = r.home.join("Rescue");
    fs::create_dir_all(&rescue).unwrap();
    assert!(p.restore_reviewed(vec![first], RestoreMode::Folder(rescue.clone())));
    wait(&p);
    let d = history::read(&p.cfg);
    let (v1, v2) = (&d[0].content[0], &d[1].content[0]);
    assert_eq!(history::afterwards(&d, 0, v1), Some(Follow::Restored));
    assert_eq!(history::restored_to(&d, 0, v1), Some(rescue.join("target")));
    assert_eq!(history::afterwards(&d, 1, v2), None);
    let listed = list(&p.cfg);
    let items: Vec<_> = listed.iter().flat_map(|(session, content)| {
        let name = session.file_name().unwrap().to_str().unwrap().to_string();
        content.iter().map(move |x| (name.clone(), x.quarantine.clone(), x.origin.clone())).collect::<Vec<_>>()
    }).collect();
    let view: Vec<_> = items.iter().map(|(s, q, o)| (s.as_str(), q.as_path(), o.as_path())).collect();
    assert_eq!(history::remaining(v2, view.iter().copied()), v2.item.as_deref());
    assert_eq!(history::remaining(v1, view.iter().copied()), None);
    assert!(s2.session.unwrap().exists());
}

#[test]
fn history_marks_old_ambiguous_versions_unconfirmed() {
    let r = Home::new();
    let c = r.cfg();
    write(history::file(&c), r#"{"id":"s1","time":10,"action":"stash","path":"/kopi/node_modules","size":1,"kind":"Build"}
{"id":"s2","time":20,"action":"stash","path":"/kopi/node_modules","size":2,"kind":"Build"}
{"id":"r1","time":30,"action":"restore","path":"/kopi/node_modules","size":1,"kind":"Build"}
{"id":"s3","time":40,"action":"stash","path":"/kopi/build","size":3,"kind":"Build"}
{"id":"r2","time":50,"action":"restore","path":"/kopi/build","size":3,"kind":"Build"}
"#);
    let d = history::read(&c);
    assert_eq!((history::afterwards(&d, 0, &d[0].content[0]), history::afterwards(&d, 2, &d[2].content[0])), (Some(Follow::Unconfirmed), Some(Follow::Unconfirmed)));
    assert_eq!(history::afterwards(&d, 3, &d[3].content[0]), Some(Follow::Restored), "versi tunggal tetap terbaca lewat path");
}

#[test]
fn without_history_not_exists_which_touched() {
    let r = Home::new();
    let c = r.cfg();
    let nm = r.project("lama").join("node_modules");
    fs::create_dir_all(history::file(&c)).unwrap(); 
    assert!(relocate(&[item(&nm, Dev)], &c).is_err());
    assert!(nm.exists() && list(&c).is_empty());
}

#[test]
fn project_which_pending_at_push_can_chosen_with_mark() {
    let r = Home::new();
    let p = r.project("lama");
    let mut c = r.cfg();
    (c.min_mb, c.age_project_days) = (0, -1);
    let d = togok::scan::scan_all(&c, &[Project], 0, &|_| ());
    let i = d.iter().find(|i| i.path == p).unwrap();
    assert!(i.at_risk && i.level == Level::Review && i.reason.to_string().contains("only on this Mac: no remote"), "{}", i.reason);
    let mut forget = i.clone(); 
    forget.at_risk = false;
    assert!(relocate(&[forget], &c).unwrap().skipped[0].1.to_string().contains("no remote") && p.exists());
    let h = relocate(std::slice::from_ref(i), &c).unwrap();
    assert!(h.skipped.is_empty(), "{}", h.skipped[0].1);
    let content = h.move_;
    assert!(content[0].at_risk && content[0].kind == "Whole project" && !p.exists());
    assert!(list(&c)[0].1[0].at_risk); 
}

#[test]
fn mark_open_following_app() {
    let r = Home::new();
    let program = r.home.join("Applications/Kopi.app/Contents/MacOS/Kopi");
    write(r.home.join("Applications/Kopi.app/Contents/Info.plist"), r#"<?xml version="1.0"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.warung.kopi</string></dict></plist>"#);
    write(&program, "");
    install_sleeper(&program);
    write(r.home.join("Library/Caches/com.warung.kopi/x"), vec![1; 21 * MB]);
    let p = hub(&r);
    p.scan();
    wait(&p);
    let n = id(&p, "com.warung.kopi");
    let can = || p.view().items[&n].can();
    assert!(can());
    p.check_open(false);
    wait(&p);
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
    p.check_open(false); 
    wait(&p);
    assert!(!can());
    
    assert!(p.clean(vec![n]));
    wait(&p);
    assert!(p.view().held[&n].to_string().contains("in use by Kopi"));
    drop(open);
    p.check_open(true);
    wait(&p);
    assert!(can());
}

#[test]
fn reason_git_complete_including_repo_nested_saved_at_stash() {
    let r = Home::new();
    let p = r.project_with("lama", "node_modules\n.env*\n");
    write(p.join("package.json"), "perubahan");
    git(&p, &["stash", "push", "-q"]);
    write(p.join("baru.txt"), "baru");
    for n in 1..=4 { write(p.join(format!(".env{n}")), "jangan tampilkan isinya"); }
    r.project("lama/tim/api");
    let mut c = r.cfg();
    (c.min_mb, c.age_project_days) = (0, -1);
    let items = togok::scan::scan_all(&c, &[Project], 0, &|_| ());
    let i = items.iter().find(|i| i.path == p).unwrap();
    let reason = i.reason.to_string();
    for text in ["no remote", "uncommitted changes", "unpushed commits", "Git stashes: 1", "Git-ignored local files or folders (4)", ".env", "tim/api"] {
        assert!(reason.contains(text), "{text} tidak ada dalam {reason}");
    }
    assert!(!reason.contains("jangan tampilkan isinya"));
    assert!(i.at_risk && i.level == Level::Review);
    assert!(relocate(std::slice::from_ref(i), &c).unwrap().skipped.is_empty());
    assert_eq!(list(&c)[0].1[0].reason, reason);
}

#[test]
fn restore_error_listed_as_failed_not_skipped() {
    let r = Home::new();
    let _a = r.project("satu").join("node_modules");
    let p = hub(&r);
    p.scan();
    wait(&p);
    assert!(p.clean(vec![id(&p, "satu/node_modules")]));
    wait(&p);
    let stash = at_quarantine(&p, "satu/node_modules");
    let session = p.view().quarantine[0].session.clone();
    fs::remove_file(session.join("manifest.json")).unwrap();
    p.restore(vec![stash]);
    wait(&p);
    let h = p.view().outcome.as_ref().unwrap().1.clone();
    assert_eq!((h.count, h.via.len(), h.failed_items.len()), (0, 0, 1), "{h:?}");
    assert!(!h.failed_items[0].1.to_string().is_empty());
}

#[test]
fn restore_conflicts_preserve_both_versions_and_record_destination() {
    use quarantine::RestoreMode;
    let r = Home::new();
    let a = r.project("a").join("node_modules");
    let b = r.project("b").join("node_modules");
    let p = hub(&r);
    relocate(&[item(&a, Dev), item(&b, Dev)], &p.cfg).unwrap();
    p.scan();
    wait(&p);
    let entries = p.view().quarantine.clone();
    assert_eq!(entries.len(), 2);
    write(a.join("new"), "current");
    write(a.with_file_name("node_modules (restored)").join("prior"), "prior");
    fs::create_dir_all(&b).unwrap();
    assert!(p.restore_reviewed(entries.clone(), RestoreMode::Skip));
    wait(&p);
    assert_eq!(p.view().outcome.as_ref().unwrap().1.via.len(), 2);
    assert!(p.restore_reviewed(entries[..1].to_vec(), RestoreMode::KeepBoth));
    wait(&p);
    let copy = a.with_file_name("node_modules (restored 2)");
    assert!(copy.join("a/index.js").exists());
    assert_eq!(fs::read_to_string(a.join("new")).unwrap(), "current");
    assert!(a.with_file_name("node_modules (restored)").join("prior").exists());
    let folder = r.home.join("Rescue");
    write(folder.join("node_modules"), "existing");
    assert!(p.restore_reviewed(entries[1..].to_vec(), RestoreMode::Folder(folder.clone())));
    wait(&p);
    let recovered = folder.join("node_modules (restored)");
    assert!(recovered.join("a/index.js").exists());
    assert_eq!(fs::read_to_string(folder.join("node_modules")).unwrap(), "existing");
    assert_eq!(fs::read_dir(&b).unwrap().count(), 0);
    let operations = history::read(&p.cfg);
    for (i, origin, dest) in [(1, a, copy), (2, b, recovered)] {
        assert_eq!(operations[0].content.iter().find(|x| x.path == origin).map(|x| history::afterwards(&operations, 0, x)), Some(Some(Follow::Restored)));
        assert_eq!(operations[i].content[0].path, dest);
        assert_eq!(operations[i].content[0].restored_from, Some(origin.clone()));
    }
    assert!(list(&p.cfg).is_empty());
}

#[test]
fn restore_review_rejects_changed_record_and_both_profile_destinations() {
    use quarantine::RestoreMode;
    let r = Home::new();
    let origin = r.project("local").join("node_modules");
    let p = hub(&r);
    let result = relocate(&[item(&origin, Dev)], &p.cfg).unwrap();
    let session = result.session.unwrap();
    let manifest = session.join("manifest.json");
    p.reload();
    let reviewed = p.view().quarantine.clone();
    let mut changed = result.move_.clone();
    changed[0].origin = r.home.join("unexpected");
    fs::write(&manifest, serde_json::to_vec(&changed).unwrap()).unwrap();
    assert!(p.restore_reviewed(reviewed.clone(), RestoreMode::KeepBoth));
    wait(&p);
    assert!(!changed[0].origin.exists() && !origin.exists());
    assert_eq!(p.view().outcome.as_ref().unwrap().1.failed_items.len(), 1);
    changed.push(result.move_[0].clone());
    fs::write(&manifest, serde_json::to_vec(&changed).unwrap()).unwrap();
    assert!(p.restore_reviewed(reviewed.clone(), RestoreMode::KeepBoth));
    wait(&p);
    assert_eq!(p.view().outcome.as_ref().unwrap().1.failed_items.len(), 1);
    assert!(delete(&session, None, &p.cfg).is_err());
    assert!(!changed[0].origin.exists() && !origin.exists());
    assert!(result.move_[0].quarantine.join("a/index.js").exists());
    fs::write(&manifest, serde_json::to_vec(&result.move_).unwrap()).unwrap();
    for profile in [".togok", ".togok-dev"] {
        let folder = r.home.join(profile);
        fs::create_dir_all(&folder).unwrap();
        assert!(p.restore_reviewed(reviewed.clone(), RestoreMode::Folder(folder.clone())));
        wait(&p);
        assert_eq!(p.view().outcome.as_ref().unwrap().1.failed_items.len(), 1);
        assert!(!folder.join("node_modules").exists());
        assert!(result.move_[0].quarantine.join("a/index.js").exists());
    }
    assert!(p.restore_reviewed(reviewed, RestoreMode::Skip));
    wait(&p);
    assert!(origin.join("a/index.js").exists());
}

#[test]
fn compare_real_scans_honours_excludes_and_retention() {
    let r = Home::new();
    let project = r.project("local");
    let p = hub(&r);
    p.manage_measurements(Some(2)).unwrap();
    assert!(p.scan());
    wait(&p);
    write(project.join("node_modules/a/new"), vec![7u8; 1024 * 1024]);
    assert!(p.scan());
    wait(&p);
    {
        let k = p.view();
        assert_eq!(togok::measurements::comparable(&k.measurements, 1), [0]);
        let growth = togok::measurements::growth(&k.measurements[0].projects, &k.measurements[1].projects);
        assert_eq!(growth[0].0, &project);
        assert!(growth[0].2 > growth[0].1);
    }
    p.cfg.except.add(&project).unwrap();
    assert!(p.scan());
    wait(&p);
    let scans = togok::measurements::read(&p.cfg).unwrap();
    assert_eq!(scans.len(), 2);
    assert!(togok::measurements::comparable(&scans, 1).is_empty());
}
