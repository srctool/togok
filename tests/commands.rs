
mod common;
use common::*;
use togok::quarantine::relocate;
#[cfg(unix)]
use togok::quarantine::list;
use togok::rules::Category::*;
use std::fs;
#[cfg(unix)]
use std::io::{Read, Write};
#[cfg(unix)]
use std::os::fd::FromRawFd;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_togok");

fn snapshot(root: &Path) -> Vec<(PathBuf, i64)> {
    let mut v = Vec::new();
    togok::util::walk(root, |a, d, f| {
        for x in d.iter().chain(f) {
            let p = a.join(x);
            v.push((p.clone(), togok::sys::mtime_nsec(&fs::symlink_metadata(&p).unwrap())));
        }
        d
    });
    v.sort();
    v
}

fn command(r: &Home, args: &[&str]) -> Command {
    let mut c = Command::new(BIN);
    c.args(args).env("HOME", &r.home).env_remove("NO_COLOR").env("TERM", "xterm-256color");
    c
}

fn plain(r: &Home, args: &[&str]) -> Output {
    command(r, args).stdin(Stdio::null()).output().unwrap()
}


#[cfg(unix)]
fn terminal(mut c: Command, response: &[(&str, &str)]) -> String {
    let (mut parent, mut child) = (0, 0);
    let zero: *mut u8 = std::ptr::null_mut();
    
    let (mut parent, child) = unsafe {
        assert_eq!(libc::openpty(&mut parent, &mut child, zero.cast(), zero.cast(), zero.cast()), 0);
        libc::fcntl(parent, libc::F_SETFD, libc::FD_CLOEXEC);
        (fs::File::from_raw_fd(parent), fs::File::from_raw_fd(child))
    };
    let mut process = c.stdin(child.try_clone().unwrap()).stdout(child.try_clone().unwrap()).stderr(child).spawn().unwrap();
    drop(c);
    let (mut exit, mut leftover, mut buf) = (String::new(), response.iter(), [0; 65536]);
    let mut current = leftover.next();
    while let Ok(n) = parent.read(&mut buf) {
        if n == 0 {
            break;
        }
        exit += &String::from_utf8_lossy(&buf[..n]);
        if let Some((ask, answer)) = current.filter(|(t, _)| exit.trim_end_matches(' ').ends_with(t)) {
            let _ = ask;
            writeln!(parent, "{answer}").unwrap();
            current = leftover.next();
        }
    }
    process.wait().unwrap();
    assert!(current.is_none(), "{exit}");
    exit
}

#[test]
#[cfg(unix)]
fn flow_full_at_terminal() {
    let r = Home::new();
    let (nm, active) = (r.project("lama").join("node_modules"), r.project("github/kerja/api").join("node_modules"));
    write(nm.join("besar"), vec![1; 2 * MB]);
    let clean = || command(&r, &["--clean", "--category", "dev", "--min-size", "1"]);
    assert!(terminal(clean(), &[("cancel:", "safe"), ("continue:", "no")]).contains("Cancelled"));
    assert!(terminal(clean(), &[("cancel:", "safe"), ("continue:", "no")]).contains("Impact: may need internet"));
    assert!(nm.exists());
    terminal(clean(), &[("cancel:", "safe"), ("continue:", "yes")]);
    assert!(!nm.exists());
    assert!(terminal(command(&r, &["--delete"]), &[("cancel:", "1"), ("continue:", "yes")]).contains("Cancelled"));
    assert_eq!(list(&r.cfg()).len(), 1);
    assert!(terminal(command(&r, &["--restore"]), &[("cancel:", "1")]).contains("1 item restored"));
    assert!(nm.exists());
    terminal(clean(), &[("cancel:", "1"), ("continue:", "yes")]);
    assert!(terminal(command(&r, &["--delete"]), &[("cancel:", "all"), ("continue:", "DELETE")]).contains("Done"));
    assert!(list(&r.cfg()).is_empty() && !nm.exists() && active.exists());
    let log = String::from_utf8(plain(&r, &["--log"]).stdout).unwrap();
    let title: Vec<&str> = log.lines().filter(|l| l.contains("node_modules (project)")).map(|l| l.split(' ').nth(1).unwrap()).collect();
    assert_eq!(title, ["Delete", "Stash", "Restore", "Stash"], "{log}");
    assert_eq!(log.matches("~/Development/lama/node_modules").count(), 4);
}

#[test]
fn preview_showing_without_changing() {
    let r = Home::new();
    let (a, b) = (r.project("lama").join("node_modules"), r.project("lain").join("node_modules"));
    write(b.join("besar"), vec![1; 21 * MB]);
    relocate(&[item(&a, Dev)], &r.cfg()).unwrap();
    let cursor = snapshot(&r.home);
    let h = plain(&r, &["--preview"]);
    let k = String::from_utf8(h.stdout).unwrap();
    assert!(h.status.success(), "{}", String::from_utf8_lossy(&h.stderr));
    let pattern = regex::Regex::new(r"(?s)will be permanently deleted \(stash\).*node_modules \(project\) +1 .*TOTAL +1 ").unwrap();
    assert!(pattern.is_match(&k), "{k}");
    assert!(!k.contains('\x1b')); 
    let at = |s: &str| k.find(s).unwrap_or_else(|| panic!("tidak ada {s}: {k}"));
    assert!(at("lama/node_modules") < at("NEXT CANDIDATES") && at("NEXT CANDIDATES") < at("lain/node_modules"));
    assert!(at("lain/node_modules") < at("SUMMARY: next") && at("SUMMARY: next") < at("SUMMARY: will be"));
    
    for wrong in [&["--preview", "--delete"][..], &["--del"], &["--preview", "--category", "dev"], &["--delete"], &["--restore"],
        &["--clean"], &["--clean", "--json"], &["kosongkan"], &["--scan", "--category", "x"], &["--scan", "--min-size"], &["--ui=1"], &[]] {
        assert!(!plain(&r, wrong).status.success(), "{wrong:?}");
    }
    assert!(String::from_utf8_lossy(&plain(&r, &["--clean"]).stderr).contains("terminal"));
    assert_eq!(snapshot(&r.home), cursor);
}

#[test]
#[cfg(unix)]
fn summary_colored_at_terminal() {
    let r = Home::new();
    relocate(&[item(r.project("lama").join("node_modules"), Dev)], &r.cfg()).unwrap();
    let k = terminal(command(&r, &["--preview"]), &[]);
    assert!(k.contains("\x1b[1;97;41m SUMMARY: will be permanently") && k.contains("\x1b[1;97;41m  TOTAL"), "{k}");
    let mut c = command(&r, &["--preview"]);
    c.env("NO_COLOR", "1");
    assert!(!terminal(c, &[]).contains("\x1b[1;97;41m"));
}

#[test]
fn json_rules_and_config_broken() {
    let r = Home::new();
    r.project("lama");
    let h = plain(&r, &["--scan", "--json", "--category=dev", "--min-size=0"]);
    let d: serde_json::Value = serde_json::from_slice(&h.stdout).unwrap();
    assert_eq!((d[0]["category"].as_str(), d[0]["level"].as_str()), (Some("dev"), Some("safe")));
    assert_eq!(d[0]["impact"], serde_json::json!(["download"])); 
    let k = String::from_utf8(plain(&r, &["--rules"]).stdout).unwrap();
    assert!(k.contains("node_modules") && k.contains("~/Development/github/kerja"));
    assert!(!plain(&r, &["--init"]).status.success()); 
    write(r.home.join(togok::channel::DATA_DIR).join("config.toml"), "aktiv = []");
    let h = plain(&r, &["--scan"]);
    assert!(!h.status.success() && String::from_utf8_lossy(&h.stderr).contains("aktiv"));
}

#[test]
fn history_printing_all_kind_operation() {
    use togok::history::{Kind, Recorder};
    let r = Home::new();
    let c = r.cfg();
    for a in [Kind::Stash, Kind::Restore, Kind::Delete, Kind::Uninstall, Kind::Cleanup, Kind::Empty] {
        Recorder::start(&c, a).unwrap().record_path(&r.home.join("a"), 1, String::new(), String::new()).unwrap();
    }
    let k = plain(&r, &["--log"]);
    assert!(k.status.success(), "{}", String::from_utf8_lossy(&k.stderr));
}

#[test]
#[cfg(all(unix, not(feature = "production")))]
#[ignore = "requires the packaged universal release"]
fn packaged_scan_stash_and_restore_beside_dev() {
    let r = Home::new();
    let version = env!("CARGO_PKG_VERSION");
    let zip = format!("dist/Togok-{version}-macos-universal.zip");
    let apps = r.home.join("Applications");
    assert!(Command::new("ditto").args(["-x", "-k", &zip]).arg(&apps).status().unwrap().success());
    let executable = apps.join("Togok.app/Contents/MacOS/togok");
    let dev_bundle = apps.join("Togok Dev.app");
    let dev = dev_bundle.join("Contents/MacOS/togok-dev");
    fs::create_dir_all(dev.parent().unwrap()).unwrap();
    fs::copy(BIN, &dev).unwrap();
    write(dev_bundle.join("Contents/Info.plist"), format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>local.togok.dev</string>
<key>CFBundleExecutable</key><string>togok-dev</string>
<key>CFBundleShortVersionString</key><string>{version}</string>
<key>CFBundlePackageType</key><string>APPL</string></dict></plist>"#
    ));
    assert!(Command::new("codesign").args(["--force", "--sign", "-"]).arg(&dev_bundle).status().unwrap().success());
    let prod = r.home.join(".togok");
    let dev_data = r.home.join(".togok-dev");
    write(prod.join("config.toml"), CONFIG);
    write(dev_data.join("config.toml"), CONFIG);
    let nm = r.project("archive").join("node_modules");
    let marker = write(nm.join("sample"), vec![9; 2 * MB]);
    let run = |args: &[&str]| {
        let mut c = if let Ok(arch) = std::env::var("TOGOK_TEST_ARCH") {
            assert!(matches!(arch.as_str(), "arm64" | "x86_64"));
            let mut c = Command::new("/usr/bin/arch");
            c.arg(format!("-{arch}")).arg(&executable);
            c
        } else {
            Command::new(&executable)
        };
        c.args(args).env("HOME", &r.home);
        c
    };
    let scan = run(&["--scan", "--category", "dev", "--min-size", "1"]).output().unwrap();
    assert!(scan.status.success() && String::from_utf8_lossy(&scan.stdout).contains("node_modules"));
    let saved = terminal(run(&["--clean", "--category", "dev", "--min-size", "1"]), &[("cancel:", "1"), ("continue:", "yes")]);
    assert!(!marker.exists(), "{saved}");
    let profile = Command::new(&dev).env("HOME", &r.home).arg("--version").output().unwrap();
    assert!(String::from_utf8_lossy(&profile.stdout).contains("local.togok.dev"));
    let mut check = Command::new(&dev);
    check.env("HOME", &r.home).arg("--restore");
    assert!(terminal(check, &[]).contains("stash is empty"));
    assert!(terminal(run(&["--restore"]), &[("cancel:", "all")]).contains("1 item restored"));
    assert_eq!(fs::read(marker).unwrap(), vec![9; 2 * MB]);
    assert!(prod.join("history.jsonl").exists());
    assert!(!dev_data.join("history.jsonl").exists());
}
