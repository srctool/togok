
mod common;
use common::*;
use togok::apps::{AppEntry, list as app, owner_data};
use togok::history::{self, Follow, Kind};
use togok::quarantine::{detach, list};
use togok::rules::{Config, Category::App};
use togok::safety::reason_reject;
use togok::state::Hub;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

fn install(r: &Home, file: &str, id: &str, name: &str) -> PathBuf {
    let p = r.home.join("Applications").join(file);
    write(p.join("Contents/Info.plist"), format!("<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>{id}</string><key>CFBundleName</key><string>{name}</string></dict></plist>"));
    write(p.join("Contents/MacOS/x"), "x");
    p
}

fn content(r: &Home, list: &[&str]) {
    for d in list {
        write(r.home.join(d).join("a"), "x");
    }
}

fn find(c: &Config, name: &str) -> AppEntry {
    let mut a = app(c).into_iter().find(|a| a.name == name).unwrap_or_else(|| panic!("tidak ada {name}"));
    a.measure();
    a.data.sort();
    a.withheld.sort_by(|x, y| x.0.cmp(&y.0));
    a.review.sort_by(|x, y| x.0.cmp(&y.0));
    a
}

fn short<'a>(c: &Config, d: impl Iterator<Item = &'a PathBuf>) -> Vec<String> {
    d.map(|p| c.short(p)).collect()
}

#[test]
fn data_recognized_from_id_and_name_which_exact() {
    let r = Home::new();
    install(&r, "Kopi.app", "com.contoh.Kopi", "Kopi Susu");
    install(&r, "Lain.app", "com.contoh.Kopiah", "Lain");
    install(&r, "Safari.app", "com.apple.Safari", "Safari");
    install(&r, ".update-1/helper.app", "com.contoh.Kopi", "Kopi Susu");
    content(&r, &["Library/Application Support/kopi", "Library/Application Support/Kopi Susu", "Library/Application Support/Kopi Pahit",
        "Library/Application Support/Contoh/Kopi", "Library/Caches/com.contoh.kopi.ShipIt", "Library/Containers/com.contoh.Kopi",
        "Library/Containers/Kopi", "Library/Group Containers/ABCDE12345.com.contoh.Kopi", "Library/Group Containers/group.com.contoh.Kopi",
        "Library/Saved Application State/com.contoh.Kopi.savedState", ".kopi", ".kopipahit", "Library/Preferences/com.contoh.Kopi"]);
    for f in ["com.contoh.Kopi.plist", "com.contoh.Kopiah.plist", "com.lain.plist"] {
        write(r.home.join("Library/Preferences").join(f), "x");
    }
    let c = r.cfg();
    let name: Vec<String> = app(&c).into_iter().map(|a| a.name).collect();
    assert_eq!(name, ["Kopi", "Lain"]); 
    let a = find(&c, "Kopi");
    assert_eq!(short(&c, a.data.iter().map(|d| &d.0)), ["~/Library/Application Support/Contoh/Kopi",
        "~/Library/Application Support/Kopi Susu", "~/Library/Application Support/kopi", "~/Library/Caches/com.contoh.kopi.ShipIt",
        "~/Library/Containers/com.contoh.Kopi", "~/Library/Group Containers/ABCDE12345.com.contoh.Kopi",
        "~/Library/Group Containers/group.com.contoh.Kopi", "~/Library/Preferences/com.contoh.Kopi.plist",
        "~/Library/Saved Application State/com.contoh.Kopi.savedState"]);
    assert_eq!(short(&c, a.withheld.iter().map(|d| &d.0)), ["~/Library/Preferences/com.contoh.Kopi"]);
    
    assert_eq!(short(&c, a.review.iter().map(|d| &d.0)), ["~/.kopi"]);
    for i in a.items() {
        assert_eq!(reason_reject(&i, &c), None, "{}", i.path.display());
    }
    assert_eq!(short(&c, find(&c, "Lain").data.iter().map(|d| &d.0)), ["~/Library/Preferences/com.contoh.Kopiah.plist"]);
}

#[test]
fn data_which_named_by_name_app() {
    let r = Home::new();
    install(&r, "Kopi.app", "me.warung.seduh", "Kopi");
    install(&r, "Teh.app", "com.github.orang.teh", "Teh");
    install(&r, "Obrolan.app", "com.contoh.pesan", "Obrolan");
    content(&r, &["Library/Application Support/me.warung.kopi", "Library/Application Support/me.warung.kopi.run", "Library/Caches/me.warung.kopi",
        "Library/Caches/me.warung.lain", "Library/Caches/me.lain.kopi", "Library/Caches/com.github.teh", "Library/Caches/Pesan", "Library/Application Support/Pesan"]);
    let c = r.cfg();
    assert_eq!(short(&c, find(&c, "Kopi").data.iter().map(|d| &d.0)), ["~/Library/Application Support/me.warung.kopi", "~/Library/Application Support/me.warung.kopi.run", "~/Library/Caches/me.warung.kopi"]);
    
    assert!(find(&c, "Teh").data.is_empty() && find(&c, "Obrolan").data.is_empty());
    let mut cache: Vec<_> = owner_data(&c).into_iter().filter(|m| c.short(&m.data).contains("/Caches/")).map(|m| (c.short(&m.data), m.name)).collect();
    cache.sort();
    assert_eq!(cache, [("~/Library/Caches/Pesan".into(), "Obrolan".into()), ("~/Library/Caches/me.warung.kopi".into(), "Kopi".to_string())]);
}

#[test]
fn data_shared_owned_command_and_secret_withheld() {
    let r = Home::new();
    let a = install(&r, "Satu.app", "com.contoh.satu", "Sama");
    install(&r, "Dua.app", "com.contoh.dua", "Sama");
    install(&r, "Claude.app", "com.contoh.claude", "Claude");
    install(&r, "Alat.app", "com.contoh.alat", "Alat");
    content(&r, &["Library/Application Support/Sama", ".claude", ".alat", ".satu"]);
    for (n, target) in [("alat", None), ("satu", Some(a.join("Contents/MacOS/x")))] {
        let p = r.home.join("bin").join(n);
        write(r.home.join("bin/kosong"), "");
        match target {
            Some(t) => { 
                chmod(&t, 0o755);
                let _ = togok::sys::symlink(&t, &p);
            }
            None => {
                write(&p, "x");
                chmod(&p, 0o755);
            }
        }
    }
    let c = r.cfg();
    let hold = |n: &str| find(&c, n).withheld.iter().map(|(p, s)| format!("{} {s}", c.short(p))).collect::<Vec<_>>();
    assert_eq!(hold("Satu"), ["~/Library/Application Support/Sama also used by Dua"]);
    assert_eq!(hold("Claude"), ["~/.claude keys, settings, or personal data"]);
    assert_eq!(hold("Alat"), ["~/.alat also used by the alat command"]);
    
    assert_eq!(short(&c, find(&c, "Satu").review.iter().map(|d| &d.0)), ["~/.satu"]);
    assert!(find(&c, "Satu").data.is_empty());
}

#[test]
fn uninstall_whole_then_can_restored() {
    let r = Home::new();
    let app = install(&r, "Kopi.app", "com.contoh.Kopi", "Kopi");
    content(&r, &["Library/Application Support/Kopi"]);
    let hub = Hub::new(r.cfg());
    hub.load_app(true);
    wait(&hub);
    assert!(hub.view().app.as_ref().unwrap()[0].measured);
    assert!(hub.detach(vec![app.clone()]));
    wait(&hub);
    {
        let k = hub.view();
        let h = &k.outcome.as_ref().unwrap().1;
        assert_eq!((h.count, h.via.len(), h.failed.is_none()), (2, 0, true));
        assert!(k.app.as_ref().unwrap().is_empty() && !app.exists());
        assert!(k.quarantine.iter().all(|c| c.kind.to_string() == "Kopi (app)"));
        assert_eq!((k.history[0].action, k.history[0].title()), (Kind::Uninstall, "Uninstall Kopi: 2 items".to_string()));
    }
    let all = hub.view().quarantine.iter().map(|c| c.content.quarantine.clone()).collect();
    hub.restore(all);
    wait(&hub);
    assert!(app.join("Contents/Info.plist").exists() && r.home.join("Library/Application Support/Kopi/a").exists());
    let k = hub.view();
    let row = k.history[0].content.iter().find(|b| b.path == app).unwrap();
    assert_eq!(history::afterwards(&k.history, 0, row), Some(Follow::Restored));
}

#[test]
fn clean_data_leaves_app_and_settings_in_place() {
    let r = Home::new();
    let app = install(&r, "Kopi.app", "com.contoh.Kopi", "Kopi");
    content(&r, &["Library/Application Support/Kopi", "Library/Caches/com.contoh.Kopi", "Library/Logs/Kopi"]);
    write(r.home.join("Library/Preferences/com.contoh.Kopi.plist"), "x");
    let hub = Hub::new(r.cfg());
    hub.load_app(true);
    wait(&hub);
    assert!(hub.view().app.as_ref().unwrap()[0].measured);
    assert!(hub.clean_data(app.clone()));
    wait(&hub);
    {
        let k = hub.view();
        let h = &k.outcome.as_ref().unwrap().1;
        assert_eq!((h.count, h.via.len(), h.failed.is_none()), (2, 0, true));
        assert!(app.join("Contents/Info.plist").exists(), "bundel harus tetap utuh");
        assert!(!r.home.join("Library/Caches/com.contoh.Kopi").exists() && !r.home.join("Library/Logs/Kopi").exists());
        assert!(r.home.join("Library/Application Support/Kopi/a").exists() && r.home.join("Library/Preferences/com.contoh.Kopi.plist").exists());
        assert!(k.quarantine.iter().all(|c| c.kind.to_string() == "Kopi (app cache)"));
        assert_eq!((k.history[0].action, k.history[0].title()), (Kind::Cleanup, "Clean Kopi: 2 items".to_string()));
    }
}


#[test]
#[ignore]
fn sleep() {
    std::thread::sleep(Duration::from_secs(60));
}

#[test]
fn app_which_running_not_touched_same_once() {
    let r = Home::new();
    let app = install(&r, "Kopi.app", "com.contoh.Kopi", "Kopi");
    content(&r, &["Library/Application Support/Kopi"]);
    let program = app.join(if cfg!(windows) { "Contents/MacOS/tidur.exe" } else { "Contents/MacOS/tidur" });
    fs::copy(std::env::current_exe().unwrap(), &program).unwrap(); 
    let c = r.cfg();
    let mut run_cmd = Command::new(&program);
    run_cmd.args(["--ignored", "--exact", "sleep"]);
    let mut run = Proc::new(&mut run_cmd);
    assert!(run.0.try_wait().unwrap().is_none(), "program uji tidak berjalan");
    let h = detach("Kopi", &find(&c, "Kopi").items(), &c).unwrap();
    assert!(h.move_.is_empty() && h.skipped.len() == 1, "{:?}", h.skipped);
    assert!(h.skipped[0].1.to_string().starts_with("in use by Kopi (PID"), "{}", h.skipped[0].1);
    assert!(app.exists() && r.home.join("Library/Application Support/Kopi").exists() && list(&c).is_empty());
}

#[test]
fn quit_and_detach_idle_app_uninstalls_in_one_session() {
    let r = Home::new();
    let app = install(&r, "Kopi.app", "com.contoh.Kopi", "Kopi");
    content(&r, &["Library/Application Support/Kopi"]);
    let hub = Hub::new(r.cfg());
    hub.load_app(true);
    wait(&hub);
    assert!(hub.quit_and_detach("com.contoh.Kopi".into(), app.clone()));
    wait(&hub);
    let k = hub.view();
    let h = &k.outcome.as_ref().unwrap().1;
    assert_eq!((h.count, h.via.len(), h.failed.is_none()), (2, 0, true));
    assert!(!app.exists() && k.app.as_ref().unwrap().is_empty());
}

#[test]
fn data_followup_after_app_discarded_via_finder() {
    let r = Home::new();
    let app = install(&r, "Kopi.app", "com.contoh.Kopi", "Kopi");
    content(&r, &["Library/Application Support/Kopi"]);
    let hub = Hub::new(r.cfg());
    hub.load_app(true);
    wait(&hub);
    fs::rename(&app, r.home.join("dibuang")).unwrap();
    hub.load_app(true); 
    wait(&hub);
    assert_eq!(hub.view().app.as_ref().unwrap().len(), 1);
    hub.detach(vec![app]);
    wait(&hub);
    assert_eq!(hub.view().outcome.as_ref().unwrap().1.count, 1);
    assert!(!r.home.join("Library/Application Support/Kopi").exists() && hub.view().app.as_ref().unwrap().is_empty());
}

#[test]
fn leftover_found_again_by_recorded_identity() {
    let r = Home::new();
    let app = install(&r, "Kopi.app", "com.contoh.Kopi", "Kopi");
    install(&r, "Susu.app", "com.contoh.Susu", "Susu");
    content(&r, &["Library/Application Support/Kopi", "Library/Caches/com.contoh.Kopi", "Library/Containers/com.contoh.Kopi/Data/Documents"]);
    let hub = Hub::new(r.cfg());
    hub.load_app(true);
    wait(&hub);
    assert!(hub.detach(vec![app.clone()]));
    wait(&hub);
    assert!(!app.exists());
    let fresh = Hub::new(r.cfg());
    fresh.load_app(true);
    wait(&fresh);
    let k = fresh.view();
    let all = k.app.as_ref().unwrap();
    let kopi = all.iter().find(|a| a.leftover && a.id.eq_ignore_ascii_case("com.contoh.Kopi")).expect("sisa data Kopi tetap dikenali");
    assert!(kopi.data.iter().any(|d| d.0 == r.home.join("Library/Containers/com.contoh.Kopi")), "{:?}", kopi.data);
    assert!(all.iter().any(|a| !a.leftover && a.name == "Susu"));
}

#[test]
fn only_location_app_which_pass() {
    let r = Home::new();
    let c = r.cfg();
    let apple = install(&r, "Safari.app", "com.apple.Safari", "Safari");
    let wild = r.home.join("Library/Application Support/Liar.app");
    write(wild.join("Contents/Info.plist"), "x");
    content(&r, &["Documents/Kopi", "Library/Preferences/com.contoh.Kopi", "Library/Kopi"]);
    write(r.home.join("Library/Preferences/com.apple.finder.plist"), "x");
    let per_machine = write(r.home.join("Library/Preferences/ByHost/com.contoh.kopi.x.plist"), "x");
    assert_eq!(reason_reject(&item(per_machine, App), &c), None);
    write(r.home.join("Library/Preferences/Lain/com.contoh.kopi.x.plist"), "x");
    write(r.home.join(".zshrc"), "x");
    for p in [apple, r.home.join("Applications"), r.home.join("Documents/Kopi"), r.home.join("Library/Preferences"),
        r.home.join("Library/Preferences/com.contoh.Kopi"), r.home.join("Library/Preferences/com.apple.finder.plist"),
        r.home.join("Library/Preferences/Lain/com.contoh.kopi.x.plist"), r.home.join("Library/Preferences/ByHost"), r.home.join("Library/Kopi"),
        r.home.join("Library/Application Support"), Path::new("/Applications").into(), Path::new("/usr/bin").into(), r.home.join(".zshrc"), r.project("lama")] {
        assert!(reason_reject(&item(&p, App), &c).is_some(), "{}", p.display());
    }
}

#[test]
fn uninstall_carry_log_crash_and_leftover_updater() {
    let r = Home::new();
    let app = install(&r, "Kopi.app", "com.contoh.Kopi", "Kopi");
    install(&r, "Kopiah.app", "com.lain.Kopiah", "Kopiah");
    let l = r.home.join("Library");
    let join = ["Caches/Kopi/a", "Caches/kopi-updater/a", "Caches/com.contoh.Kopi/a", "Logs/Kopi.log", "Logs/Kopi/a", "HTTPStorages/com.contoh.Kopi/a",
        "HTTPStorages/com.contoh.Kopi.binarycookies", "WebKit/com.contoh.Kopi/a", "Application Scripts/com.contoh.Kopi/a",
        "Preferences/com.contoh.Kopi.plist", "Preferences/ByHost/com.contoh.Kopi.1A2B.plist", "Logs/DiagnosticReports/Kopi-2026-12-01-101010.ips",
        "Logs/DiagnosticReports/Kopi Helper (GPU)-2026-12-01-101010.ips", "Logs/DiagnosticReports/Kopi_2026-12-01-101010_Mac.crash",
        "Application Support/CrashReporter/Kopi_9A1B2C3D-0000.plist"];
    let stays = ["Logs/Kopiah.log", "Logs/DiagnosticReports/Kopiah-2026-12-01-101010.ips", "Logs/DiagnosticReports/kernel.panic", "Caches/Kopi Pahit/a"];
    join.iter().chain(&stays).for_each(|f| _ = write(l.join(f), "x"));
    let hub = Hub::new(r.cfg());
    hub.load_app(true);
    wait(&hub);
    hub.detach(vec![app]);
    wait(&hub);
    let h = hub.view().outcome.clone().unwrap().1;
    assert!(h.failed.is_none() && h.via.is_empty(), "{h:?}");
    assert_eq!(h.count, 1 + join.len());
    for f in join {
        assert!(!l.join(f).exists(), "{f} tertinggal");
    }
    assert!(stays.iter().all(|f| l.join(f).exists()));
    assert_eq!(hub.view().app.as_ref().unwrap().iter().map(|a| a.name.clone()).collect::<Vec<_>>(), ["Kopiah"]);
}

#[test]
fn shared_group_containers_and_documents_wait_for_review() {
    let r = Home::new();
    install(&r, "Kopi.app", "com.contoh.seduh", "Kopi"); 
    install(&r, "Susu.app", "com.contoh.Susu", "Susu"); 
    install(&r, "Lain.app", "me.lain.Lain", "Lain");
    content(&r, &["Library/Group Containers/group.com.contoh.kopi", "Library/Containers/com.contoh.Kopi/Data/Documents",
        "Library/Application Support/Kopi", "Library/Application Support/Lain"]);
    let c = r.cfg();
    let a = find(&c, "Kopi");
    
    assert_eq!(a.review.iter().map(|d| (c.short(&d.0).to_string(), d.2.to_string())).collect::<Vec<_>>(),
        [("~/Library/Containers/com.contoh.Kopi".into(), "may hold your documents".into()),
            ("~/Library/Group Containers/group.com.contoh.kopi".into(), "same vendor, named after the app".into())]);
    
    assert_eq!(short(&c, a.data.iter().map(|d| &d.0)), ["~/Library/Application Support/Kopi"]);
    
    assert_eq!(short(&c, find(&c, "Lain").data.iter().map(|d| &d.0)), ["~/Library/Application Support/Lain"]);
    
    let mut leftover = a.clone();
    leftover.leftover = true;
    assert_eq!(leftover.items().iter().filter(|i| i.category == App).count(), 4);
    assert_eq!(leftover.moving_total(), leftover.data.iter().map(|d| d.1).sum::<u64>() + leftover.review.iter().map(|d| d.1).sum::<u64>());
}

#[test]
fn related_files_show_kind_reason_and_total() {
    let r = Home::new();
    let _app = install(&r, "Kopi.app", "com.contoh.Kopi", "Kopi");
    content(&r, &["Library/Caches/com.contoh.Kopi", "Library/Logs/Kopi",
        "Library/Application Support/Kopi", "Library/Containers/com.contoh.Kopi", "Library/Group Containers/ABCDE12345.com.contoh.Kopi",
        "Library/Saved Application State/com.contoh.Kopi.savedState"]);
    write(r.home.join("Library/Preferences/com.contoh.Kopi.plist"), "x");
    write(r.home.join("Library/LaunchAgents/com.contoh.Kopi.plist"), "x");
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
    let reason = |p: &str| find(&c, "Kopi").reasons.get(&r.home.join(p)).map(|s| s.to_string());
    assert_eq!(reason("Library/Caches/com.contoh.Kopi").as_deref(), Some("named after the bundle ID"));
    assert_eq!(reason("Library/Application Support/Kopi").as_deref(), Some("named after the app"));
    assert_eq!(reason("Library/Logs/Kopi").as_deref(), Some("named after the app"));
    assert_eq!(reason("Library/Preferences/com.contoh.Kopi.plist").as_deref(), Some("named after the bundle ID"));
    assert_eq!(reason("Library/LaunchAgents/com.contoh.Kopi.plist").as_deref(), Some("named after the bundle ID"));
    let a = find(&c, "Kopi");
    assert_eq!(a.moving_total(), a.size + a.data.iter().map(|d| d.1).sum::<u64>());
}

#[test]
fn which_missed_called_with_reason() {
    let r = Home::new();
    let app = install(&r, "Kopi.app", "com.contoh.Kopi", "Kopi");
    content(&r, &["Library/Application Support/Kopi", "Library/Caches/com.contoh.Kopi"]);
    let c = r.cfg();
    c.except.add(&r.home.join("Library/Application Support/Kopi")).unwrap();
    let hub = Hub::new(c);
    hub.load_app(true);
    wait(&hub);
    hub.detach(vec![app.clone()]);
    wait(&hub);
    let h = hub.view().outcome.clone().unwrap().1;
    assert_eq!(h.count, 2);
    let via: Vec<String> = h.via.iter().map(|(p, s)| format!("{p}: {s}")).collect();
    assert_eq!(via, ["~/Library/Application Support/Kopi: ignored, on your Exclude list"]);
    assert!(!app.exists() && r.home.join("Library/Application Support/Kopi/a").exists());
}

#[test]
fn app_which_excluded_not_can_detached() {
    let r = Home::new();
    let app = install(&r, "Kopi.app", "com.contoh.Kopi", "Kopi");
    content(&r, &["Library/Application Support/Kopi"]);
    let hub = Hub::new(r.cfg());
    hub.load_app(true);
    wait(&hub);
    assert!(hub.exclude(&[app.clone()]).is_empty());
    wait(&hub);
    assert!(hub.view().app.as_ref().unwrap()[0].key.is_some());
    hub.detach(vec![app.clone()]);
    wait(&hub);
    assert!(hub.view().outcome.as_ref().unwrap().1.failed.as_ref().unwrap().to_string().contains("Exclude list"));
    assert!(app.exists() && r.home.join("Library/Application Support/Kopi/a").exists());
    
    hub.cancel_except(&[app.clone()]).unwrap();
    wait(&hub);
    assert!(hub.view().app.as_ref().unwrap()[0].key.is_none());
}

#[test]
fn data_app_deleted_can_excluded_then_returned() {
    let r = Home::new();
    content(&r, &["Library/Containers/com.toko.kasir"]);
    let data = r.home.join("Library/Containers/com.toko.kasir");
    let hub = Hub::new(r.cfg());
    hub.load_app(true);
    wait(&hub);
    let app = || hub.view().app.as_ref().unwrap().iter().find(|a| a.leftover).cloned().unwrap();
    assert_eq!((app().data.len(), app().withheld.len()), (1, 0));
    assert!(hub.exclude(&[data.clone()]).is_empty());
    wait(&hub);
    
    assert_eq!((app().data.len(), &app().withheld[0].0), (0, &data));
    hub.detach(vec![app().path]);
    wait(&hub);
    assert!(data.exists());
    hub.cancel_except(&[data.clone()]).unwrap();
    wait(&hub);
    assert_eq!((app().data[0].0.clone(), app().withheld.len()), (data, 0));
}

#[cfg(windows)]
#[test]
fn icon_taken_from_windows_exe() {
    let r = Home::new();
    let folder = r.home.join("Applications/Notepad");
    fs::create_dir_all(&folder).unwrap();
    let root = PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()));
    let source = [root.join("explorer.exe"), root.join("System32/notepad.exe")].into_iter().find(|p| p.is_file()).expect("exe Windows dengan ikon");
    fs::copy(&source, folder.join("Notepad.exe")).unwrap();
    let icon = app(&r.cfg()).into_iter().find(|a| a.name == "Notepad").unwrap().icon.expect("ikon Windows");
    assert!(icon.starts_with(b"\x89PNG\r\n\x1a\n"), "ikon harus PNG");
    assert!(icon.len() > 64);
    let width = u32::from_be_bytes(icon[16..20].try_into().unwrap());
    let height = u32::from_be_bytes(icon[20..24].try_into().unwrap());
    assert!(width >= 16 && height >= 16, "{width}x{height}");
}

#[test]
fn icon_taken_from_icns() {
    let r = Home::new();
    let icns = |part: &[(&[u8; 4], &[u8])]| {
        let mut b = b"icns\0\0\0\0".to_vec();
        for (kind, content) in part {
            b.extend_from_slice(*kind);
            b.extend((content.len() as u32 + 8).to_be_bytes());
            b.extend_from_slice(content);
        }
        b
    };
    let png = |n: u8| [b"\x89PNG\r\n\x1a\n".as_slice(), &[n]].concat();
    let mut disconnect = icns(&[(b"ic12", &png(1))]);
    disconnect.truncate(20);
    let list: [(&str, Vec<u8>, Option<Vec<u8>>); 5] = [
        ("Besar", icns(&[(b"ic10", &png(9)), (b"TOC ", &[0; 16]), (b"ic12", &png(3))]), Some(png(3))),
        ("Lama", icns(&[(b"ic07", b"\0\0\0\x0cjP  \r\n")]), None),
        ("Putus", disconnect, None),
        ("Nol", b"icns\0\0\0\x18ic12\0\0\0\0\x89PNG1234".to_vec(), None),
        ("Kosong", vec![], None),
    ];
    for (n, content, _) in &list {
        let p = install(&r, &format!("{n}.app"), &format!("com.contoh.{n}"), n);
        let info = fs::read_to_string(p.join("Contents/Info.plist")).unwrap().replace("<dict>", "<dict><key>CFBundleIconFile</key><string>gambar</string>");
        write(p.join("Contents/Info.plist"), info);
        write(p.join("Contents/Resources/gambar.icns"), content);
    }
    let all = app(&r.cfg());
    for (n, _, hope) in &list {
        assert_eq!(all.iter().find(|a| a.name == *n).unwrap().icon.as_deref(), hope.as_ref(), "{n}");
    }
}

#[cfg(windows)]
fn install_win(r: &Home, name: &str) -> PathBuf {
    let p = r.home.join("Applications").join(name);
    write(p.join(format!("{name}.exe")), "x");
    p
}

#[cfg(windows)]
fn shortcut(link: &Path, target: &Path) {
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    togok::sys::write_shortcut(link, target).unwrap();
}

#[cfg(windows)]
#[test]
fn shortcut_roundtrip_reads_the_target() {
    let r = Home::new();
    let app = install_win(&r, "Gitok");
    let link = r.home.join("Desktop/Gitok.lnk");
    shortcut(&link, &app.join("Gitok.exe"));
    let target = togok::sys::shortcut_target(&link).expect("target");
    assert_eq!(togok::util::real(&target), togok::util::real(&app.join("Gitok.exe")));
}

#[cfg(windows)]
#[test]
fn uninstall_nested_registered_windows_app() {
    let r = Home::new();
    let name = format!("TogokNest{}", std::process::id());
    let app = r.home.join("Applications/Vendor/Product").join(&name);
    write(app.join(format!("{name}.exe")), "x");
    let key = ProbeKey::create(&app, &name);
    let c = r.cfg();
    assert!(togok::apps::bundle_valid(&app, &c));
    let listed = find(&c, &name);
    assert_eq!(listed.path, app);
    assert!(listed.key.is_none(), "{:?}", listed.key);
    for i in listed.items() {
        assert_eq!(reason_reject(&i, &c), None, "{}", i.path.display());
    }
    let hub = Hub::new(c);
    hub.load_app(true);
    wait(&hub);
    assert!(hub.detach(vec![app.clone()]));
    wait(&hub);
    assert!(!app.exists());
    assert!(!ProbeKey::exists(&key.uninstall));
    let all = hub.view().quarantine.iter().map(|c| c.content.quarantine.clone()).collect();
    hub.restore(all);
    wait(&hub);
    assert!(app.join(format!("{name}.exe")).exists());
    assert!(ProbeKey::exists(&key.uninstall));
}

#[cfg(windows)]
#[test]
fn uninstall_takes_appdata_and_shortcuts() {
    let r = Home::new();
    let app = install_win(&r, "Gitok");
    let exe = app.join("Gitok.exe");
    content(&r, &["AppData/Roaming/Gitok", "AppData/Local/Gitok", "AppData/Local/Programs/Other"]);
    let desk = r.home.join("Desktop/Gitok.lnk");
    let start = r.home.join("AppData/Roaming/Microsoft/Windows/Start Menu/Programs/Gitok.lnk");
    let pin = r.home.join("AppData/Roaming/Microsoft/Internet Explorer/Quick Launch/User Pinned/TaskBar/Gitok.lnk");
    let other = r.home.join("Desktop/Notes.lnk");
    let elsewhere = write(r.home.join("Applications/Notes/Notes.exe"), "x");
    shortcut(&desk, &exe);
    shortcut(&start, &exe);
    shortcut(&pin, &exe);
    shortcut(&other, &elsewhere);
    let advertised = r.home.join("Desktop/Gitok Advertised.lnk");
    let icon = write(r.home.join("AppData/Roaming/Microsoft/Installer/icon.ico"), "x");
    togok::sys::write_shortcut_workdir(&advertised, &icon, Some(&app)).unwrap();
    let c = r.cfg();
    let a = find(&c, "Gitok");
    let taken: Vec<_> = a.data.iter().map(|d| d.0.clone()).collect();
    assert!(taken.contains(&r.home.join("AppData/Roaming/Gitok")), "{taken:?}");
    assert!(taken.contains(&r.home.join("AppData/Local/Gitok")), "{taken:?}");
    assert!(taken.contains(&desk) && taken.contains(&start) && taken.contains(&pin) && taken.contains(&advertised), "{taken:?}");
    assert!(!taken.contains(&other) && !taken.contains(&r.home.join("AppData/Local/Programs")), "{taken:?}");
    for i in a.items() {
        assert_eq!(reason_reject(&i, &c), None, "{}", i.path.display());
    }
    let hub = Hub::new(c);
    hub.load_app(true);
    wait(&hub);
    assert!(hub.detach(vec![app.clone()]));
    wait(&hub);
    assert!(!app.exists() && !desk.exists() && !start.exists() && !pin.exists() && !advertised.exists());
    assert!(!r.home.join("AppData/Roaming/Gitok").exists() && !r.home.join("AppData/Local/Gitok").exists());
    assert!(other.exists() && elsewhere.exists());
    let all = hub.view().quarantine.iter().map(|c| c.content.quarantine.clone()).collect();
    hub.restore(all);
    wait(&hub);
    assert!(exe.exists() && desk.exists() && start.exists() && pin.exists() && advertised.exists());
    assert!(r.home.join("AppData/Roaming/Gitok/a").exists() && other.exists());
}

#[cfg(windows)]
#[test]
fn clean_data_leaves_windows_shortcuts_in_place() {
    let r = Home::new();
    let app = install_win(&r, "Gitok");
    let desk = r.home.join("Desktop/Gitok.lnk");
    shortcut(&desk, &app.join("Gitok.exe"));
    content(&r, &["AppData/Roaming/Gitok"]);
    let hub = Hub::new(r.cfg());
    hub.load_app(true);
    wait(&hub);
    assert!(hub.clean_data(app.clone()));
    wait(&hub);
    assert!(app.exists() && desk.exists() && r.home.join("AppData/Roaming/Gitok").exists());
}

#[cfg(windows)]
#[test]
fn locked_stash_needs_administrator_until_access_is_reset() {
    if togok::sys::privileged() {
        return;
    }
    let r = Home::new();
    let folder = r.home.join("locked");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("a"), "x").unwrap();
    assert!(!togok::sys::stash_needs_privilege(&folder));
    let user = std::env::var("USERNAME").unwrap();
    assert!(togok::sys::command("icacls").arg(&folder).arg("/deny").arg(format!("{user}:(OI)(CI)(D)")).status().unwrap().success());
    assert!(togok::sys::stash_needs_privilege(&folder));
    togok::sys::adopt_stash(&folder);
    assert!(!togok::sys::stash_needs_privilege(&folder));
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn uninstall_needs_privilege_only_for_protected_apps() {
    let r = Home::new();
    let local = r.home.join("Applications/Gitok");
    fs::create_dir_all(&local).unwrap();
    assert!(!togok::sys::uninstall_needs_privilege(&local));
    #[cfg(windows)]
    if !togok::sys::privileged() {
        let protected = PathBuf::from(std::env::var_os("ProgramFiles").expect("ProgramFiles")).join("CPUID");
        assert!(togok::sys::uninstall_needs_privilege(&protected));
    }
}

#[test]
fn app_move_blocked_matches_the_os() {
    let blocked = togok::sys::app_move_blocked().to_string();
    let protected = togok::sys::protected_app_data().to_string();
    let locked = togok::sys::locked_app_data().to_string();
    if cfg!(windows) {
        assert!(blocked.starts_with("blocked by Windows"), "{blocked}");
        assert!(protected.starts_with("protected by Windows"), "{protected}");
        assert_eq!(locked, "protected by Windows; remove it in Explorer");
        assert!(!blocked.contains("macOS") && !blocked.contains("App Management"), "{blocked}");
    } else if cfg!(target_os = "macos") {
        assert!(blocked.contains("App Management"), "{blocked}");
        assert_eq!(protected, "protected by macOS; delete it yourself in Finder");
        assert_eq!(locked, "protected by macOS; remove it in Finder");
    } else {
        assert!(blocked.starts_with("blocked by Linux"), "{blocked}");
        assert!(protected.starts_with("protected by Linux"), "{protected}");
        assert!(locked.starts_with("protected by Linux"), "{locked}");
    }
}

#[test]
fn second_version_togok_not_offered_for_deleted() {
    let r = Home::new();
    let c = r.cfg();
    for (name, id) in [("Togok", "local.togok"), ("Togok Dev", "local.togok.dev")] {
        let app = install(&r, &format!("{name}.app"), id, name);
        assert!(!togok::apps::bundle_valid(&app, &c));
    }
    assert!(app(&c).is_empty());
}

#[cfg(windows)]
struct ProbeKey {
    uninstall: String,
    paths: String,
}

#[cfg(windows)]
impl ProbeKey {
    fn create(app: &Path, name: &str) -> Self {
        let uninstall = format!(r"HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{name}");
        let paths = format!(r"HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{name}.exe");
        let reg = |args: &[&str]| {
            let ok = togok::sys::command(r"C:\Windows\System32\reg.exe").args(args).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().unwrap().success();
            assert!(ok, "{args:?}");
        };
        let location = app.to_string_lossy().into_owned();
        let exe = app.join(format!("{name}.exe")).to_string_lossy().into_owned();
        reg(&["add", &uninstall, "/v", "DisplayName", "/d", name, "/f"]);
        reg(&["add", &uninstall, "/v", "InstallLocation", "/d", &location, "/f"]);
        reg(&["add", &uninstall, "/v", "UninstallString", "/d", &exe, "/f"]);
        reg(&["add", &paths, "/ve", "/d", &exe, "/f"]);
        Self { uninstall, paths }
    }

    fn exists(key: &str) -> bool {
        togok::sys::command(r"C:\Windows\System32\reg.exe").args(["query", key]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().unwrap().success()
    }
}

#[cfg(windows)]
impl Drop for ProbeKey {
    fn drop(&mut self) {
        let _ = togok::sys::command(r"C:\Windows\System32\reg.exe").args(["delete", &self.uninstall, "/f"]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
        let _ = togok::sys::command(r"C:\Windows\System32\reg.exe").args(["delete", &self.paths, "/f"]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
    }
}

#[cfg(windows)]
#[test]
fn uninstall_rechecks_folder_ownership_after_discovery() {
    let r = Home::new();
    let name = format!("TogokShared{}", std::process::id());
    let dir = install_win(&r, &name);
    let first = ProbeKey::create(&dir, &name);
    let hub = Hub::new(r.cfg());
    hub.load_app(true);
    wait(&hub);
    assert!(hub.view().app.iter().flatten().any(|a| a.path == dir && a.measured));
    let second = ProbeKey::create(&dir, &format!("{name}Other"));
    assert!(hub.detach(vec![dir.clone()]));
    wait(&hub);
    assert!(dir.exists() && ProbeKey::exists(&first.uninstall) && ProbeKey::exists(&second.uninstall));
    let state = hub.view();
    assert!(state.outcome.as_ref().unwrap().1.failed.is_some());
    let rows = state.app.as_ref().unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|a| a.unverified && a.items().is_empty() && a.total() == 0));
}

#[cfg(windows)]
#[test]
fn uninstall_takes_registry_and_restore_brings_it_back() {
    let r = Home::new();
    let name = format!("TogokProbe{}", std::process::id());
    let app = install_win(&r, &name);
    let key = ProbeKey::create(&app, &name);
    let real_gitok = r"HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Gitok_is1";
    let gitok_before = ProbeKey::exists(real_gitok);
    let c = r.cfg();
    let listed = find(&c, &name);
    assert!(listed.registry.iter().any(|k| k.contains(&name)), "{:?}", listed.registry);
    let hub = Hub::new(c);
    hub.load_app(true);
    wait(&hub);
    assert!(hub.detach(vec![app.clone()]));
    wait(&hub);
    assert!(!app.exists());
    assert!(!ProbeKey::exists(&key.uninstall) && !ProbeKey::exists(&key.paths));
    assert_eq!(ProbeKey::exists(real_gitok), gitok_before);
    let all = hub.view().quarantine.iter().map(|c| c.content.quarantine.clone()).collect();
    hub.restore(all);
    wait(&hub);
    assert!(app.join(format!("{name}.exe")).exists());
    assert!(ProbeKey::exists(&key.uninstall) && ProbeKey::exists(&key.paths));
}

#[cfg(windows)]
#[test]
fn removed_windows_app_lists_leftover_files_and_registry() {
    let r = Home::new();
    let name = format!("TogokLeft{}", std::process::id());
    let app = install_win(&r, &name);
    let key = ProbeKey::create(&app, &name);
    content(&r, &[&format!("AppData/Roaming/{name}")]);
    let desk = r.home.join("Desktop").join(format!("{name}.lnk"));
    shortcut(&desk, &app.join(format!("{name}.exe")));
    fs::remove_dir_all(&app).unwrap();
    let gone = togok::removed_apps::gone(&r.cfg(), &[]);
    let left = gone.iter().find(|a| a.name == name || a.path == app).unwrap_or_else(|| panic!("leftover {name} missing: {:?}", gone.iter().map(|a| &a.name).collect::<Vec<_>>()));
    assert!(left.data.iter().any(|(p, _)| p == &desk), "{:?}", left.data);
    assert!(left.data.iter().any(|(p, _)| p.ends_with(&name)), "{:?}", left.data);
    assert!(left.registry.iter().any(|k| k.contains(&name)), "{:?}", left.registry);
    let hub = Hub::new(r.cfg());
    hub.load_app(true);
    wait(&hub);
    assert!(hub.detach(vec![left.path.clone()]));
    wait(&hub);
    assert!(!desk.exists() && !r.home.join("AppData/Roaming").join(&name).exists());
    assert!(!ProbeKey::exists(&key.uninstall));
}
