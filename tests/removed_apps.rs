
mod common;
use common::*;
use togok::apps::AppEntry;
use togok::history::Kind;
use togok::leftovers::{self, Method, ContentRoot, LeftoverRoot};
use togok::removed_apps;
use togok::rules::Config;
use togok::safety::reason_reject;
use togok::state::Hub;
use togok::t;
use std::path::PathBuf;

fn install(r: &Home, name: &str, id: &str) -> PathBuf {
    let p = r.home.join("Applications").join(format!("{name}.app"));
    write(p.join("Contents/Info.plist"), format!("<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>{id}</string></dict></plist>"));
    p
}


fn data(r: &Home, list: &[&str]) {
    for d in list {
        age(&write(r.home.join("Library").join(d), "x"), 30);
    }
}

fn past(r: &Home, list: &[(&str, &str)]) {
    let content: String = list.iter().map(|(n, id)| format!("<dict><key>displayName</key><string>{n}</string><key>packageIdentifiers</key><array><string>{id}</string></array></dict>")).collect();
    write(r.home.join("InstallHistory.plist"), format!("<?xml version=\"1.0\"?><plist version=\"1.0\"><array>{content}</array></plist>"));
}

fn gone(c: &Config) -> Vec<AppEntry> {
    let mut v = removed_apps::gone(c, &[]);
    v.iter_mut().for_each(|a| {
        a.measure();
        a.data.sort();
    });
    v
}

fn content(c: &Config, a: &AppEntry) -> Vec<String> {
    a.data.iter().map(|d| c.short(&d.0).replace("~/Library/", "")).collect()
}

#[test]
fn data_grouped_per_app_which_gone() {
    let r = Home::new();
    install(&r, "Kopi", "com.contoh.Kopi");
    data(&r, &["Preferences/com.parallels.Parallels Desktop.plist", "Preferences/com.parallels.desktop.console.plist", "Logs/parallels.log",
        "Caches/com.parallels.desktop.console/a", "Group Containers/ABCDE12345.com.parallels.x/a", "Application Support/Parallels/a",
        "Containers/com.spotify.client/a", "Application Scripts/com.spotify.client/a", "HTTPStorages/com.spotify.client.binarycookies",
        
        "Containers/com.contoh.Kopi.Widget/a", "Containers/com.contoh.Teh/a",
        
        "Preferences/com.apple.finder.plist", "Group Containers/group.com.apple.notes/a", "Preferences/org.python.python.plist",
        "Caches/org.swift.swiftpm/a", "Application Support/tanpa-id/a", "Preferences/dua.bagian.plist"]);
    write(r.home.join("Library/Preferences/Parallels/a"), "x");
    let c = r.cfg();
    let v = gone(&c);
    assert_eq!(v.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Parallels Desktop", "Spotify"]);
    assert_eq!(content(&c, &v[0]), ["Application Support/Parallels", "Caches/com.parallels.desktop.console", "Group Containers/ABCDE12345.com.parallels.x",
        "Logs/parallels.log", "Preferences/com.parallels.Parallels Desktop.plist", "Preferences/com.parallels.desktop.console.plist"]);
    
    assert_eq!(v[0].withheld.iter().map(|d| c.short(&d.0)).collect::<Vec<_>>(), ["~/Library/Preferences/Parallels"]);
    assert_eq!(content(&c, &v[1]), ["Application Scripts/com.spotify.client", "Containers/com.spotify.client", "HTTPStorages/com.spotify.client.binarycookies"]);
    for i in v.iter().flat_map(|a| a.items()) {
        assert_eq!(reason_reject(&i, &c), None, "{}", i.path.display());
    }
}

#[test]
fn cache_at_inside_not_hiding_folder_leftover() {
    let r = Home::new();
    data(&r, &["Application Support/Lama/Cache/a", "Application Support/Lama/logs/a", "Application Support/Lama/data", "Developer/Xcode/DerivedData/a/b"]);
    write(r.home.join(".gradle/caches/a"), "x");
    
    install(&r, "Suara", "com.toko.suara");
    data(&r, &["Application Support/Rekaman/a"]);
    write(r.home.join(togok::channel::DATA_DIR).join("rules/x.toml"), "[[aplikasi]]\nid = \"com.toko.Suara\"\ndata = [\"~/Library/Application Support/Rekaman\"]\n");
    let c = r.cfg();
    let candidate: Vec<_> = leftovers::candidate(&leftovers::AppInstalled::new(&c.folder_app), &c).into_iter().map(|x| c.short(&x.0)).collect();
    
    assert_eq!(candidate, ["~/Library/Application Support/Lama"]);
}

#[test]
fn note_installation_determining_for_vendor_which_still_exists() {
    let r = Home::new();
    install(&r, "Word", "com.pembuat.Word");
    install(&r, "Ganti Nama", "com.pembuat.excel");
    data(&r, &["Caches/com.pembuat.edgemac/a", "Preferences/com.pembuat.edgemac.plist", "Caches/com.pembuat.lain/a", "Caches/com.pembuat.excel/a", "Caches/com.toko.kasir/a"]);
    past(&r, &[("Edge", "com.pembuat.edgemac"), ("Excel", "com.pembuat.excel"), ("Kasir Pintar", "com.toko.kasir.pkg")]);
    let c = r.cfg();
    let v = gone(&c);
    assert_eq!(v.iter().map(|a| (a.name.as_str(), content(&c, a))).collect::<Vec<_>>(), [
        ("Edge", vec!["Caches/com.pembuat.edgemac".to_string(), "Preferences/com.pembuat.edgemac.plist".into()]),
        ("Kasir Pintar", vec!["Caches/com.toko.kasir".to_string()])]);
}

#[test]
fn owned_command_project_active_and_exclude_left() {
    let r = Home::new();
    let p = write(r.home.join("bin/vercel"), "x");
    chmod(p, 0o755);
    data(&r, &["Application Support/com.vercel.cli/a", "Containers/com.aku.kerja.staging/a", "Containers/com.toko.kasir/a", "Caches/com.toko.kasir/a"]);
    let c = r.cfg();
    c.except.add(&r.home.join("Library/Containers/com.toko.kasir")).unwrap();
    let v = gone(&c);
    assert_eq!(v.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Kasir"]);
    assert_eq!(content(&c, &v[0]), ["Caches/com.toko.kasir"]);
    assert_eq!(v[0].withheld[0].1.to_string(), "ignored, on your Exclude list");
}

#[test]
fn which_doubtful_not_join() {
    let r = Home::new();
    install(&r, "Pembersih", "unik.bersih.x5");
    install(&r, "Obrolan", "unik.obrolan");
    install(&r, "Word", "com.pembuat.Word");
    data(&r, &["Containers/com.lama.Pembersih-mas/a", "Application Scripts/group.net.obrolan.family/a", "Preferences/ByHost/com.obrolan.x.ShipIt.1A2B.plist",
        "Application Support/com.alat.cli/a", "Preferences/com.google.Keystone.Agent.plist", "Caches/com.pembuat.pandu/a", "Caches/pandu/a",
        "Caches/com.toko.kasir/a", "Application Support/kasir/a", "Containers/com.example.coba/a"]);
    age(&write(r.home.join(".pandu/a"), "x"), 30);
    write(r.home.join(".toko/a"), "x"); 
    past(&r, &[("Pandu", "com.pembuat.pandu"), ("Drive", "com.google.Keystone")]);
    let c = r.cfg();
    let v = gone(&c);
    assert_eq!(v.iter().map(|a| (a.name.as_str(), content(&c, a))).collect::<Vec<_>>(), [
        ("Coba", vec!["Containers/com.example.coba".to_string()]),
        ("Kasir", vec!["Application Support/kasir".to_string(), "Caches/com.toko.kasir".into()]),
        ("Pandu", vec!["Caches/com.pembuat.pandu".to_string()])]);
    assert!(v[0].note.is_some() && v[1].note.is_none());
    assert_eq!(v[1].withheld.iter().map(|(p, s)| format!("{} {s}", c.short(p))).collect::<Vec<_>>(), ["~/.toko changed 0 days ago, may belong to something else"]);
}

#[test]
fn stash_some_at_once_then_restore() {
    let r = Home::new();
    let app = install(&r, "Kopi", "com.contoh.Kopi");
    data(&r, &["Containers/com.satu.aplikasi/a", "Preferences/com.satu.aplikasi.plist", "Caches/com.dua.program/a", "Caches/com.tiga.barang/a", "Caches/com.contoh.Kopi/a"]);
    write(r.home.join("Library/Caches/com.tiga.barang/b"), "baru");
    let hub = Hub::new(r.cfg());
    hub.load_app(true);
    wait(&hub);
    let find = |n: &str| hub.view().app.iter().flatten().find(|a| a.name == n).cloned();
    let (one, two, three) = (find("Aplikasi").unwrap(), find("Program").unwrap(), find("Barang").unwrap());
    assert!(one.note.is_none() && three.note.unwrap().to_string().contains("Changed 0 days ago"));
    
    install(&r, "Program", "com.dua.program");
    hub.detach(vec![one.path, two.path, find("Barang").unwrap().path]);
    wait(&hub);
    {
        let k = hub.view(); 
        assert_eq!((k.history.len(), k.history[0].action), (1, Kind::Stash));
        assert!(k.quarantine.iter().all(|c| c.session == k.quarantine[0].session));
        assert_eq!(k.quarantine.iter().filter(|c| c.kind.to_string() == "Aplikasi (app data)").count(), 2);
    }
    let h = hub.view().outcome.clone().unwrap().1;
    assert_eq!((h.count, h.failed.unwrap().to_string()), (3, "Program is installed again; refresh the list first".to_string()));
    let l = r.home.join("Library");
    assert!(!l.join("Containers/com.satu.aplikasi").exists() && !l.join("Preferences/com.satu.aplikasi.plist").exists());
    assert!(l.join("Caches/com.dua.program/a").exists() && l.join("Caches/com.contoh.Kopi/a").exists() && app.exists());
    assert!(find("Aplikasi").is_none() && !find("Program").unwrap().leftover);
    let all = hub.view().quarantine.iter().map(|c| c.content.quarantine.clone()).collect();
    hub.restore(all);
    wait(&hub);
    assert!(l.join("Containers/com.satu.aplikasi/a").exists() && l.join("Preferences/com.satu.aplikasi.plist").exists());
}

#[test]
fn folder_system_mac_this_not_join_with_home_fake() {
    let r = Home::new();
    assert!(removed_apps::root(&r.cfg()).is_empty());
}

#[test]
fn folder_which_named_by_app_join_found() {
    let r = Home::new();
    install(&r, "Kopi Susu", "com.contoh.KopiSusu");
    install(&r, "Lain", "com.github.lain");
    chmod(write(r.home.join("bin/alatku"), "x"), 0o755);
    let electron = |n: &str| ["Local Storage/a", "Preferences", "Cookies", "Cache/a", "Code Cache/a"].map(|x| format!("Application Support/{n}/{x}"));
    for n in ["balenaEtcher", "GitHub Desktop", "Kopi Susu", "alatku", "Electron"] {
        data(&r, &electron(n).each_ref().map(|x| x.as_str()));
    }
    data(&r, &["Application Support/LibreOffice/4/user/a", "Preferences/org.libreoffice.script.plist", "Saved Application State/org.libreoffice.script.savedState/a",
        "Application Support/OpenOffice/4/user/a", "Caches/OpenOffice/a", "Preferences/io.balena.etcher.plist", "Logs/balenaEtcher/a",
        
        "Application Support/SyncServices/a", "Application Support/Local Storage/a"]);
    for x in electron("Baru Dipakai") {
        write(r.home.join("Library").join(x), "x");
    }
    let c = r.cfg();
    let v = gone(&c);
    let brief: Vec<_> = v.iter().map(|a| (a.name.as_str(), content(&c, a))).collect();
    let text = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(brief, [
        ("Etcher", text(&["Application Support/balenaEtcher", "Logs/balenaEtcher", "Preferences/io.balena.etcher.plist"])),
        ("GitHub Desktop", text(&["Application Support/GitHub Desktop"])),
        ("LibreOffice", text(&["Application Support/LibreOffice", "Preferences/org.libreoffice.script.plist", "Saved Application State/org.libreoffice.script.savedState"])),
        ("OpenOffice", text(&["Application Support/OpenOffice", "Caches/OpenOffice"]))]);
    for i in v.iter().flat_map(|a| a.items()) {
        assert_eq!(reason_reject(&i, &c), None, "{}", i.path.display());
    }
}

fn root(name: &str, content: &[(&str, Method)]) -> LeftoverRoot {
    let content = content.iter().map(|(p, method)| ContentRoot { path: p.to_string(), kind: t!("system-wide app data"), size: 10, method: *method }).collect();
    LeftoverRoot { name: name.into(), content, note: None }
}

#[test]
fn leftover_which_needs_root_enter_list_app() {
    let r = Home::new();
    data(&r, &["Preferences/com.kopisusu.app.plist", "Preferences/com.uno.app.plist"]);
    past(&r, &[("Teh Botol", "com.tehbotol.app")]);
    let root = [
        root("Kopisusu", &[("/Library/LaunchDaemons/com.kopisusu.d.plist", Method::StopThenMove)]),
        root("Tehbotol", &[("/Library/Tehbotol", Method::Move)]),
        root("Uno", &[("/Library/Application Support/Uno", Method::Move)]), 
        root("Unotuk", &[("/Library/Application Support/Unotuk", Method::Move)]),
        root("Kunci", &[("/Library/Security/SecurityAgentPlugins/Kunci.bundle", Method::Not)]),
        root("/usr/local/bin", &[("/usr/local/bin/putus", Method::Delete)]),
    ];
    let mut v = removed_apps::gone(&r.cfg(), &root);
    v.iter_mut().for_each(|a| a.measure());
    let brief: Vec<_> = v.iter().map(|a| (a.name.as_str(), a.data.len(), a.content_root().count(), a.can_settled())).collect();
    assert_eq!(brief, [("Kopisusu", 1, 1, true), ("Kunci", 0, 1, false), ("Teh Botol", 0, 1, true), ("Uno", 1, 1, true), ("Unotuk", 0, 1, true)]);
    assert!(v.iter().all(|a| a.total() >= 10));
    
    let move_: Vec<_> = v.iter().flat_map(|a| a.items()).map(|i| i.path).collect();
    assert!(move_.len() == 2 && move_.iter().all(|p| p.starts_with(&r.home)), "{move_:?}");
}

#[test]
fn one_command_for_all_leftover_which_chosen() {
    let two = [
        root("A", &[("/Library/LaunchDaemons/com.a.d.plist", Method::StopThenMove), ("/Library/Caches/Sama", Method::Move), ("/Library/Security/x.bundle", Method::Not)]),
        root("B", &[("/Library/Application Support/Sama", Method::Move), ("/Library/Caches/It's", Method::Move), ("/usr/local/bin/putus", Method::Delete)]),
    ];
    let x = leftovers::command(two.iter().flat_map(|r| &r.content)).unwrap();
    let w = format!("{}/Library", togok::channel::ROOT_DIR);
    let caches = if cfg!(windows) { format!("'{w}/Caches'") } else { format!("{w}/Caches") };
    let agents = if cfg!(windows) { format!("'{w}/LaunchDaemons'") } else { format!("{w}/LaunchDaemons") };
    assert_eq!(x, format!("sudo launchctl bootout system /Library/LaunchDaemons/com.a.d.plist; \
        sudo mkdir -p '{w}/Application Support' {caches} {agents} && \
        sudo mv -n '/Library/Application Support/Sama' '{w}/Application Support' && \
        sudo mv -n /Library/Caches/Sama '/Library/Caches/It'\"'\"'s' {caches} && \
        sudo mv -n /Library/LaunchDaemons/com.a.d.plist {agents} && \
        sudo rm /usr/local/bin/putus"));
    assert_eq!(leftovers::command(&root("C", &[("/Library/Security/x.bundle", Method::Not)]).content), None);
}
