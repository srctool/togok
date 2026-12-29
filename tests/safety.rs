mod common;
use common::*;
use togok::rules::{Config, Category, Category::*, Level};
use togok::running::{matches_open, snapshot_new, parse_lsof};
use togok::safety::*;
use std::fs;
use std::path::{Path, PathBuf};

fn reject(p: impl Into<PathBuf>, k: Category, c: &Config) -> Option<String> {
    reason_reject(&item(p, k), c).map(|t| t.to_string())
}

fn rejected(p: impl Into<PathBuf>, k: Category, c: &Config, content: &str) {
    let p = p.into();
    let s = reject(&p, k, c).unwrap_or_else(|| panic!("seharusnya ditolak: {}", p.display()));
    assert!(s.contains(content), "{}: {s}", p.display());
}

#[test]
fn artifact_ignored_pass() {
    let r = Home::new();
    assert_eq!(reject(r.project("lama").join("node_modules"), Dev, &r.cfg()), None);
}

#[test]
fn project_active_and_worktree_protected() {
    let r = Home::new();
    for n in ["github/kerja/api", "gitlab.tim/mobile", "worktrees/x"] {
        let p = r.project(n);
        rejected(p.join("node_modules"), Dev, &r.cfg(), "protected folder");
    }
}

#[test]
fn protected_not_case_sensitive_letter() {
    let r = Home::new();
    r.project("github/kerja/api");
    let p = r.dev.join("GitHub/Kerja/api/node_modules");
    if p.exists() {
        rejected(p, Dev, &r.cfg(), "protected folder");
    }
}

#[test]
fn parent_folder_protected_rejected() {
    let r = Home::new();
    r.project("github/kerja/api");
    rejected(r.dev.join("github"), Project, &r.cfg(), "contains a protected folder");
}

#[test]
fn folder_important_rejected_at_all_category() {
    let r = Home::new();
    let c = r.cfg();
    let mut all: Vec<PathBuf> = ["", "Development", "Library", "Library/Caches", "Library/Application Support", ".gradle",
        "Library/Developer/Xcode/DerivedData", "Documents", "Desktop", "Library/Keychains", ".ssh", ".ssh/kunci", ".gnupg",
        ".aws", ".claude", ".togok", ".togok/stash", ".togok-dev", ".togok-dev/stash", "Library/Mobile Documents/x",
        "Library/Application Support/MobileSync/Backup", ".cargo", ".config", ".local/share"]
        .iter().map(|x| r.home.join(x)).collect();
    for p in &all {
        fs::create_dir_all(p).unwrap();
    }
    all.extend(["/", "/usr/bin", "/Applications", "/Library"].map(PathBuf::from));
    for p in all {
        for k in Category::ALL {
            assert!(reject(&p, k, &c).is_some(), "{} {k:?}", p.display());
        }
    }
}

#[test]
fn symlink_rejected() {
    let r = Home::new();
    let pristine = r.project("github/kerja/api").join("node_modules");
    fs::create_dir(r.dev.join("lama")).unwrap();
    symlink(pristine, r.dev.join("lama/node_modules"));
    rejected(r.dev.join("lama/node_modules"), Dev, &r.cfg(), "symlink");
}

#[test]
fn via_parent_symlink_to_folder_protected_rejected() {
    let r = Home::new();
    r.project("github/kerja/api");
    symlink(r.dev.join("github/kerja"), r.dev.join("alias"));
    rejected(r.dev.join("alias/api/node_modules"), Dev, &r.cfg(), "protected folder");
}

#[test]
fn file_ter_track_rejected() {
    let r = Home::new();
    rejected(r.project_with("lama", "").join("node_modules"), Dev, &r.cfg(), "tracked by git");
}

#[test]
fn build_active_only_via_category_active() {
    let r = Home::new();
    let p = r.project("github/kerja/mobile");
    write(p.join("pubspec.yaml"), "");
    write(p.join("build/app-debug.apk"), "x");
    let c = r.cfg();
    rejected(p.join("build"), Dev, &c, "protected folder");
    assert_eq!(reject(p.join("build"), Active, &c), None);
    rejected(p.join("node_modules"), Active, &c, "protected folder");
}

#[test]
fn process_running_blocking() {
    let r = Home::new();
    let p = r.home.join("Library/Caches/pip");
    write(p.join("x"), "x");
    let c = r.cfg();
    let mut i = item(&p, Cache);
    assert_eq!(reason_reject(&i, &c), None);
    let _s = Proc::new(&mut sleeper("31.4"));
    let patterns = if cfg!(windows) {
        [("sleep_until_killed 31.4", true), ("=sleep", true), ("=slee", false)]
    } else {
        [("sleep 31.4", true), ("=sleep", true), ("=slee", false)]
    };
    snapshot_new();
    for (pattern, hit) in patterns {
        i.process = vec![pattern.into()];
        assert_eq!(reason_reject(&i, &c).is_some_and(|s| s.to_string().contains("in use by")), hit, "{pattern}");
    }
}

#[test]
fn lsof_failed_means_rejected() {
    assert!(matches_open(None, Path::new("/a")).unwrap_err().to_string().contains("could not check"));
    let d = parse_lsof("p1\ncx\nn/a/b\nn->x\n", &Default::default());
    assert!(matches_open(Some(&d), Path::new("/a")).unwrap().unwrap().contains("PID 1"));
    assert_eq!(matches_open(Some(&d), Path::new("/c")), Ok(None));
}

#[test]
fn worktree_project_protected_at_leftover_rejected() {
    let r = Home::new();
    let (api, other) = (r.project("github/kerja/api"), r.project("lama"));
    fs::create_dir_all(r.home.join(".alat/wt")).unwrap();
    fs::create_dir(r.home.join(".bebas")).unwrap();
    git(&api, &["worktree", "add", r.home.join(".alat/wt/a/uji").to_str().unwrap(), "-b", "uji"]);
    git(&other, &["worktree", "add", r.home.join(".bebas/uji").to_str().unwrap(), "-b", "uji"]);
    let c = r.cfg();
    rejected(r.home.join(".alat"), Leftover, &c, "worktree");
    assert_eq!(reject(r.home.join(".bebas"), Leftover, &c), None);
}

#[test]
fn folder_point_only_for_leftover() {
    let r = Home::new();
    for n in [".hilang", ".ssh", ".config/x", ".local/share/x", ".pub-cache", "Documents"] {
        write(r.home.join(n).join("data"), "x");
    }
    let c = r.cfg();
    assert_eq!(reject(r.home.join(".hilang"), Leftover, &c), None);
    assert_eq!(reject(r.home.join(".config/x"), Leftover, &c), None);
    rejected(r.home.join(".hilang"), Cache, &c, "outside the allowed");
    assert_eq!(reject(r.home.join(".pub-cache"), Cache, &c), None);
    for n in [".ssh", ".config", ".local", ".local/share", "Documents", ".hilang/..", ".hilang/data", ".pub-cache"] {
        assert!(reject(r.home.join(n), Leftover, &c).is_some(), "{n}");
    }
}

#[test]
fn file_open_blocking_leftover() {
    let r = Home::new();
    let f = write(r.home.join(".hilang/data"), "x");
    let mut hold = hold_file(&f);
    hold.current_dir(if cfg!(windows) { r"C:\" } else { "/" });
    let _s = Proc::new(&mut hold);
    snapshot_new();
    rejected(r.home.join(".hilang"), Leftover, &r.cfg(), "a process is working");
}

#[test]
fn process_at_folder_blocking() {
    let r = Home::new();
    let p = r.project("lama");
    let mut sleep = sleeper("30");
    sleep.current_dir(&p);
    let _s = Proc::new(&mut sleep);
    snapshot_new();
    rejected(p.join("node_modules"), Dev, &r.cfg(), "a process is working");
}

#[test]
fn note_and_location_without_rule_rejected() {
    let r = Home::new();
    let c = r.cfg();
    let p = write(r.home.join("Library/Caches/pip/x"), "x").parent().unwrap().to_path_buf();
    assert_eq!(reason_reject(&item_level(&p, Cache, Level::Note), &c).unwrap().to_string(), "info only");
    let other = write(r.home.join("Library/Caches/lain/x"), "x").parent().unwrap().to_path_buf();
    rejected(&other, Cache, &c, "outside the allowed");
    rejected(&other, Dev, &c, "outside the allowed");
    rejected(r.home.join("not-found"), Cache, &c, "no longer exists");
}

#[test]
fn rule_not_can_opening_folder_important() {
    let r = Home::new();
    let f = r.home.join(togok::channel::DATA_DIR).join("rules/x.toml");
    let location = |p: &str| format!("[[location]]\npath = \"{p}\"\nlevel = \"safe\"\nreason = \"x\"\n");
    for p in ["~/.ssh", "~/.ssh/*", "~/*", "~/Documents", "~/Documents/x", "~/Library", "~/.config", "~/.togok/stash",
        "/etc", "~/../x", "~/x/../.ssh", "~/", "Documents"] {
        write(&f, location(p));
        assert!(Config::load_from(&r.home).is_err(), "{p}");
    }
    
    write(&f, location("~/Library/*"));
    let c = r.cfg();
    for p in ["Caches", "Keychains", "Application Support", "Preferences"] {
        fs::create_dir_all(r.home.join("Library").join(p)).unwrap();
        assert!(reject(r.home.join("Library").join(p), Cache, &c).is_some(), "{p}");
    }
    for content in ["[[artifact]]\nname = \"src\"", "[[artifact]]\nname = \"../x\"\nmarkers = [\"a\"]", "[[artifact]]\nname = \".git\"\nmarkers = [\"a\"]",
        "salah_ketik = 1", "[[location]]\npath = \"~/x\"\ncategory = \"dev\"\nlevel = \"safe\"\nreason = \"x\""] {
        write(&f, content);
        assert!(Config::load_from(&r.home).is_err(), "{content}");
    }
}
