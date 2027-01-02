mod common;
use common::*;
use togok::rules::{Category, Level};
use togok::scan::scan_all;
use std::fs::OpenOptions;
use std::time::{Duration, SystemTime};

fn age(path: &std::path::Path, days: u64) {
    let file = OpenOptions::new().write(true).open(path).unwrap();
    file.set_modified(SystemTime::now() - Duration::from_secs(days * 86400 + 60)).unwrap();
}

#[test]
fn old_temp_and_download_are_found_without_touching_secrets() {
    let home = Home::new();
    let temp = if cfg!(windows) { home.home.join("AppData/Local/Temp") } else { home.home.join(".cache/tmp") };
    let old = write(temp.join("old.bin"), vec![1; 4096]);
    let fresh = write(temp.join("fresh.bin"), vec![2; 4096]);
    age(&old, 2);
    let cookie = write(home.home.join("AppData/Local/Google/Chrome/User Data/Default/Cookies"), "secret");
    let installer = write(home.home.join("Downloads/setup.exe"), vec![3; 4096]);
    age(&installer, 40);
    write(home.home.join("Downloads/notes.txt"), "keep");
    home.project("bersih");

    let cfg = home.cfg();
    let system: Vec<_> = scan_all(&cfg, &[Category::System], 0, &|_| {}).into_iter().map(|i| cfg.short(&i.path)).collect();
    assert!(system.iter().any(|p| p.ends_with("old.bin")), "{system:?}");
    assert!(!system.iter().any(|p| p.ends_with("fresh.bin")), "{system:?}");
    assert!(system.iter().any(|p| p.ends_with("setup.exe")), "{system:?}");
    assert!(!system.iter().any(|p| p.contains("Cookies") || p.ends_with("notes.txt")), "{system:?}");
    assert!(cookie.exists() && fresh.exists());

    let dev = scan_all(&cfg, &[Category::Dev], 0, &|_| {});
    assert!(dev.iter().any(|i| i.path.ends_with("node_modules")));
}

#[test]
fn browser_cookies_are_not_a_system_location() {
    let home = Home::new();
    let cookies = write(home.home.join("AppData/Local/Google/Chrome/User Data/Default/Cookies"), "secret");
    let cfg = home.cfg();
    let item = togok::scan::Item::new(Category::System, cookies, Level::Safe, "no");
    assert!(togok::safety::reason_reject(&item, &cfg).is_some());
}
