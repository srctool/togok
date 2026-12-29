
mod common;
use common::*;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use togok::channel::DATA_DIR;
use togok::projects::Mark::*;
use togok::rules::{Config, Category, Category::*, Level};
use togok::safety::reason_reject;
use togok::scan::scan_all;

fn scan(c: &Config, k: Category) -> BTreeMap<String, Level> {
    scan_all(c, &[k], 0, &|_| {}).into_iter().map(|i| (c.short(&i.path), i.level)).collect()
}

fn reject(p: impl Into<PathBuf>, k: Category, c: &Config) -> String {
    reason_reject(&item(p, k), c).map_or("boleh".into(), |t| t.to_string())
}


fn has_build(r: &Home, name: &str) -> PathBuf {
    let p = r.project(name);
    write(p.join("pubspec.yaml"), "");
    write(p.join("build/app-debug.apk"), "x");
    p
}

fn data(r: &Home, f: &str) -> PathBuf {
    r.home.join(DATA_DIR).join(f)
}

#[test]
fn config_old_and_rule_special_stays_whole() {
    let r = Home::new();
    
    let content = "# catatan saya\ndev_root = \"~/Development\"\naktif = [\"kerja\"]   # kantor\ndilindungi = [\"arsip\"]\n\n[[artifact]]\nname = \"hasil\"\nmarkers = [\"bangun.toml\"]\n";
    let config = write(data(&r, "config.toml"), content);
    let p = r.project_with("lama", "hasil\n");
    write(p.join("hasil/x"), "x");
    write(p.join("bangun.toml"), "x");
    let c = r.cfg();
    c.project.mark(&[(r.dev.join("app"), InUse), (r.dev.join("rahasia"), Protected)]).unwrap();
    assert_eq!(fs::read_to_string(&config).unwrap(), content);
    for c in [&c, &r.cfg()] { 
        let k = c.project.current();
        assert_eq!(k.active, ["kerja", "app"].map(|n| r.dev.join(n)));
        assert_eq!(k.protected, ["arsip", "rahasia", "kerja", "app"].map(|n| r.dev.join(n)));
        assert_eq!(scan(c, Dev)["~/Development/lama/hasil"], Level::Safe);
    }
    let rule = Command::new(env!("CARGO_BIN_EXE_togok")).env("HOME", &r.home).arg("--rules").output().unwrap();
    let rule = String::from_utf8(rule.stdout).unwrap();
    assert!(rule.contains(&format!("from the app  ~/{DATA_DIR}/projects.json")) && rule.contains("~/Development/kerja, ~/Development/app\n"), "{rule}");
}

#[test]
fn protection_direct_applies_at_outcome_scan() {
    let r = Home::new();
    let p = r.project("lama");
    let c = r.cfg();
    let nm = p.join("node_modules");
    assert_eq!(reject(&nm, Dev, &c), "boleh");
    for t in [InUse, Protected] {
        c.project.mark(&[(p.clone(), t)]).unwrap();
        assert_eq!(reject(&nm, Dev, &c), "protected folder");
        assert!(!scan(&c, Dev).contains_key("~/Development/lama/node_modules"));
    }
    assert_eq!(c.project.current().active.len(), 2); 
    c.project.mark(&[(r.home.join("development/LAMA"), Normal)]).unwrap();
    assert_eq!(reject(&nm, Dev, &c), "boleh");
}

#[test]
fn which_most_strict_applies() {
    let r = Home::new(); 
    let [api, web, x] = ["github/kerja/api", "github/kerja/web", "worktrees/x"].map(|n| has_build(&r, n));
    let c = r.cfg();
    assert_eq!([&api, &web].map(|p| reject(p.join("build"), Active, &c)), ["boleh"; 2]);

    
    c.project.mark(&[(api.clone(), Protected)]).unwrap();
    assert_eq!([&api, &web].map(|p| reject(p.join("build"), Active, &c)), ["protected folder", "boleh"]);
    let h = scan(&c, Active);
    assert!(h.contains_key("~/Development/github/kerja/web/build") && !h.keys().any(|k| k.contains("/api/")), "{h:?}");

    
    c.project.mark(&[(web.clone(), InUse)]).unwrap();
    let exists = scan_all(&c, &[Active], 0, &|_| {}).iter().filter(|i| i.path == web.join("build")).count();
    assert_eq!(exists, 1);

    
    for t in [InUse, Normal] {
        c.project.mark(&[(x.clone(), t), (r.dev.join("worktrees"), t)]).unwrap();
        assert_eq!([Active, Dev].map(|k| reject(x.join("build"), k, &c)), ["protected folder"; 2], "{t:?}");
        assert!(!scan(&c, Active).keys().any(|k| k.contains("worktrees")));
    }
    
    c.project.mark(&[(r.dev.join("github/kerja"), Protected)]).unwrap();
    assert_eq!(reject(web.join("build"), Active, &c), "boleh"); 
    c.project.mark(&[(web.clone(), Normal)]).unwrap();
    assert_eq!(reject(web.join("build"), Active, &c), "protected folder");
    
    assert!(c.project.current().active.contains(&r.dev.join("github/kerja")));
}

#[test]
fn folder_old_stays_protected_after_replaced() {
    let r = Home::new();
    write(data(&r, "config.toml"), format!("{CONFIG}\n[[dev_extra]]\npath = \"alat/keluaran\"\nreason = \"x\"\n"));
    write(r.dev.join("alat/keluaran/x"), "x");
    let code = r.home.join("Kode");
    for n in ["Development/github/kerja/a.txt", "Kode/github/kerja/a.txt", "Kode/alat/keluaran/x"] {
        write(r.home.join(n), "x");
    }
    let c = r.cfg();
    assert!(scan(&c, Dev).contains_key("~/Development/alat/keluaran"));
    c.project.set_folder(&[&code]).unwrap();
    for c in [&c, &r.cfg()] {
        let k = c.project.current();
        assert_eq!(k.dev_roots, [code.clone()]);
        for p in [r.dev.join("github/kerja"), r.dev.join("gitlab.tim"), r.dev.join("worktrees"), code.join("github/kerja")] {
            assert!(k.protected.contains(&p), "{}", p.display());
        }
        assert!(!k.protected.contains(&code.join("worktrees"))); 
        assert!(scan(c, Dev).is_empty()); 
        assert!(!k.allowed_build(&r.dev.join("github/kerja")) && k.allowed_build(&code.join("github/kerja")));
    }
    c.project.set_folder(&[]).unwrap();
    assert_eq!(c.project.current().dev_roots, [r.dev.clone()]);
}

#[test]
fn folder_which_not_safe_rejected() {
    let r = Home::new();
    let c = r.cfg();
    c.project.set_folder(&[&r.home.join("Documents/GitHub")]).unwrap();
    let before = fs::read(data(&r, "projects.json")).unwrap();
    fs::create_dir_all(r.home.join("Library/x")).unwrap();
    symlink(r.home.join("Library"), r.home.join("pintas"));
    for p in ["", "Library", "library/x", "pintas/x", ".config/x", "Applications", "Pictures", ".togok/stash", ".togok-dev", "Kode/../Library"] {
        assert!(c.project.set_folder(&[&r.home.join(p)]).is_err(), "{p}");
    }
    let blocked = if cfg!(windows) {
        [r"C:\", r"C:\Windows", r"C:\Volumes", r"C:\Users\Shared\togok-root", r"C:\Program Files", "kode"]
    } else {
        ["/", "/Applications", "/Volumes", "/Users/Shared/togok-root", "/usr/local", "kode"]
    };
    for p in blocked {
        assert!(c.project.set_folder(&[Path::new(p)]).is_err(), "{p}");
    }
    assert_eq!(c.project.current().dev_roots, [r.home.join("Documents/GitHub")]);
    assert_eq!(fs::read(data(&r, "projects.json")).unwrap(), before);
    let unmounted = if cfg!(windows) { r"D:\Tidak Terpasang\kode" } else { "/Volumes/Tidak Terpasang/kode" };
    c.project.set_folder(&[Path::new(unmounted)]).unwrap();
    assert_eq!(r.cfg().project.current().dev_roots, [Path::new(unmounted)]);
}

#[test]
fn choosing_folder_only_pending_answering_project_active() {
    let r = Home::new();
    r.project("lama");
    fs::remove_file(data(&r, "config.toml")).unwrap();
    let c = r.cfg();
    let level = |c: &Config| scan(c, Dev)["~/Development/lama/node_modules"];
    c.project.set_folder(&[&r.dev]).unwrap();
    assert!(!c.project.current().known && level(&c) == Level::Review);
    c.project.mark(&[]).unwrap(); 
    for c in [&c, &r.cfg()] {
        assert!(c.project.current().known && level(c) == Level::Safe);
    }
    c.create_cursor().unwrap(); 
    assert_eq!(r.cfg().project.current().dev_roots, [r.dev.clone()]);
}

#[test]
fn file_which_broken_not_ignored_or_overwritten() {
    let r = Home::new();
    let c = r.cfg();
    let file = data(&r, "projects.json");
    c.project.mark(&[(r.dev.join("a"), Protected)]).unwrap();
    
    write(&file, r#"{"protected": ["~/Development/a", "~/Development/b"]}"#);
    c.project.mark(&[(r.dev.join("c"), Protected)]).unwrap();
    let protect = |c: &Config| ["a", "b", "c"].map(|n| c.project.current().protected.contains(&r.dev.join(n)));
    assert_eq!((protect(&c), protect(&r.cfg())), ([true; 3], [true; 3]));

    for broken in ["{", r#"{"protectd": ["~/Development/a"]}"#, r#"{"protected": ["Development/a"]}"#, r#"{"protected": ["~/../x"]}"#, r#"{"dev_root": "~/Library"}"#] {
        write(&file, broken);
        let e = Config::load_from(&r.home).err().unwrap_or_else(|| panic!("seharusnya ditolak: {broken}"));
        assert!(e.contains("projects.json"), "{e}");
        assert!(c.project.mark(&[(r.dev.join("a"), Normal)]).is_err(), "{broken}");
        assert_eq!(fs::read_to_string(&file).unwrap(), broken);
        assert_eq!(protect(&c), [true; 3]);
    }

    fs::remove_file(&file).unwrap();
    fs::create_dir(file.with_extension("tmp")).unwrap();
    assert!(c.project.mark(&[(r.dev.join("a"), Normal)]).unwrap_err().to_string().starts_with("could not save the projects"));
    assert!(!file.exists() && protect(&c) == [true; 3]);
}

#[test]
fn location_overlapping_and_alias_not_duplicating_project() {
    let r = Home::new();
    let mono = r.project("tim/app");
    let child = mono.join("packages");
    write(child.join("web/package.json"), "{}");
    write(child.join("web/node_modules/x"), "x");
    let code = r.home.join("Kode Saya");
    let second = r.project("kedua");
    fs::create_dir(&code).unwrap();
    fs::rename(second, code.join("app")).unwrap();
    let alias = r.home.join("pintas");
    symlink(&code, &alias);
    let mut c = r.cfg();
    (c.min_mb, c.age_project_days) = (0, -1);
    for list in [[&child, &code, &r.dev, &alias, &r.dev], [&r.dev, &child, &code, &r.dev, &alias]] {
        c.project.set_folder(&list.map(PathBuf::as_path)).unwrap();
        assert_eq!(c.project.current().dev_roots.len(), 3);
        assert_eq!(r.cfg().project.current().dev_roots, c.project.current().dev_roots);
        let items = scan_all(&c, &[Dev, Project], 0, &|_| {});
        let dev: Vec<_> = items.iter().filter(|i| i.category == Dev).collect();
        assert_eq!(dev.len(), 3, "{dev:?}");
        for (p, owner) in [
            (mono.join("node_modules"), mono.clone()),
            (child.join("web/node_modules"), mono.clone()),
            (code.join("app/node_modules"), code.join("app")),
        ] {
            let i = dev.iter().find(|i| i.path == p).unwrap();
            assert_eq!(i.project.as_ref(), Some(&owner));
            assert_eq!(i.level, Level::Safe, "{}", i.reason);
            assert_eq!(reject(&p, Dev, &c), "boleh");
        }
        assert_eq!(items.iter().filter(|i| i.category == Project).count(), 2);
        for p in [&r.dev, &code, &child, &mono] {
            assert!(reject(p, Project, &c).contains("shared parent"));
        }
    }
    let outcome = Command::new(env!("CARGO_BIN_EXE_togok")).env("HOME", &r.home).arg("--rules").output().unwrap();
    let text = String::from_utf8(outcome.stdout).unwrap();
    assert!(outcome.status.success() && text.contains("~/Kode Saya") && text.contains("~/Development/tim/app/packages"));
    c.project.set_folder(&[&child]).unwrap();
    assert_eq!(scan(&c, Dev).len(), 1);
    assert_eq!(reject(code.join("app/node_modules"), Dev, &c), "outside the allowed locations");
}

#[test]
fn selection_old_migration_and_protection_at_location_second() {
    let r = Home::new();
    let file = data(&r, "projects.json");
    write(&file, r#"{"dev_root":"~/Kode","protected":["~/Kode/arsip"]}"#);
    let code = r.home.join("Kode");
    let p = has_build(&r, "mobile");
    fs::create_dir_all(code.join("github/kerja")).unwrap();
    let mobile = code.join("github/kerja/mobile");
    fs::rename(p, &mobile).unwrap();
    let c = r.cfg();
    assert_eq!(c.project.current().dev_roots, [code.clone()]);
    c.project.set_folder(&[&r.dev, &code]).unwrap();
    let content = fs::read_to_string(&file).unwrap();
    assert!(content.contains("\"dev_roots\"") && !content.contains("\"dev_root\""));
    assert!(c.project.set_folder(&[&r.dev, &r.home.join("Library")]).is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), content);
    for cfg in [&c, &r.cfg()] {
        let k = cfg.project.current();
        assert!(k.protected.contains(&code.join("arsip")));
        assert!(k.allowed_build(&mobile));
        assert!(scan(cfg, Dev).is_empty());
        assert_eq!(scan(cfg, Active)["~/Kode/github/kerja/mobile/build"], Level::Review);
        assert_eq!(reject(mobile.join("build"), Active, cfg), "boleh");
        assert_eq!(reject(mobile.join("node_modules"), Dev, cfg), "protected folder");
    }
    write(&file, r#"{"dev_roots":[]}"#);
    assert_eq!(r.cfg().project.current().dev_roots, [r.dev]);
}

#[test]
fn location_named_like_artifact_stays_traced() {
    let r = Home::new();
    let app = r.project("mono");
    write(app.join("pubspec.yaml"), "");
    let build = app.join("build");
    let web = r.project("mono/build/web");
    let mut c = r.cfg();
    (c.min_mb, c.age_project_days) = (0, -1);
    c.project.set_folder(&[&r.dev, &build]).unwrap();
    let outcome = scan_all(&c, &[Dev, Project], 0, &|_| {});
    assert!(!outcome.iter().any(|i| i.path == build));
    assert!(outcome.iter().any(|i| i.path == web.join("node_modules") && i.project.as_ref() == Some(&web)));
    assert!(outcome.iter().any(|i| i.path == app && !i.can()));
}
