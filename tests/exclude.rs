
mod common;
use common::*;
use togok::quarantine::relocate;
use togok::rules::{Config, Category, Level};
use togok::safety::reason_reject;
use togok::scan::{Item, scan_all};
use togok::state::Hub;
use std::fs;
use std::path::PathBuf;

fn scan(c: &Config, k: Category) -> Vec<Item> {
    scan_all(c, &[k], 0, &|_| {})
}

fn find(items: &[Item], p: &PathBuf) -> Option<(Level, bool)> {
    items.iter().find(|i| i.path == *p).map(|i| (i.level, i.ignored))
}

#[test]
fn list_saved_and_note_at_file_left() {
    let r = Home::new();
    let file = write(r.home.join(togok::channel::DATA_DIR).join("exclude"), "# punyaku\n~/satu");
    let c = r.cfg();
    c.except.add(&r.home.join("dua tiga")).unwrap();
    let outside = if cfg!(windows) { r"C:\Volumes\luar" } else { "/Volumes/luar" };
    c.except.add(&PathBuf::from(outside)).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), format!("# punyaku\n~/satu\n~/dua tiga\n{outside}\n"));
    assert_eq!(r.cfg().except.list(), [r.home.join("satu"), r.home.join("dua tiga"), outside.into()]);
    c.except.delete(&r.home.join("satu")).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), format!("# punyaku\n~/dua tiga\n{outside}\n"));
    let root = if cfg!(windows) { PathBuf::from(r"C:\") } else { PathBuf::from("/") };
    for (p, reason) in [(r.home.join("dua tiga"), "already on the list"), (r.home.clone(), "nothing would be left"), (root, "nothing would be left"),
        ("relatif".into(), "not supported"), (r.home.join("a\nb"), "not supported"), (r.home.join("a/../b"), "not supported")] {
        let s = c.except.add(&p).unwrap_err().to_string();
        assert!(s.contains(reason), "{s}");
    }
    assert_eq!(c.except.list().len(), 2);
}

#[test]
fn file_broken_stopping_togok_not_considered_empty() {
    let r = Home::new();
    let c = r.cfg();
    let nm = r.project("lama").join("node_modules");
    write(r.home.join(togok::channel::DATA_DIR).join("exclude"), "tanpa/garis/miring\n");
    assert!(Config::load_from(&r.home).is_err());
    assert!(relocate(&[item(&nm, Category::Dev)], &c).is_err() && nm.exists());
    write(r.home.join(togok::channel::DATA_DIR).join("exclude"), [0xff, 0xfe]);
    assert!(Config::load_from(&r.home).is_err());
}

#[test]
fn folder_which_excluded_not_scanned() {
    let r = Home::new();
    let (a, b, c2) = (r.project("lama"), r.project("lama2"), r.project("lain"));
    let active = r.project("github/kerja/api").join("node_modules");
    let cache = write(r.home.join(".cache/uv/x"), "x").parent().unwrap().to_path_buf();
    write(r.home.join(".cache/pnpm/x"), "x");
    let c = r.cfg();
    for p in [&a, &c2.join("node_modules"), &active, &cache] {
        c.except.add(p).unwrap();
    }
    let dev = scan(&c, Category::Dev);
    assert_eq!(find(&dev, &a.join("node_modules")), None);
    assert_eq!(find(&dev, &b.join("node_modules")), Some((Level::Safe, false))); 
    assert_eq!(find(&dev, &c2.join("node_modules")), Some((Level::Note, true)));
    assert_eq!(find(&scan(&c, Category::Active), &active), Some((Level::Note, true)));
    let i = scan(&c, Category::Cache).into_iter().find(|i| i.path == cache).unwrap();
    assert_eq!((i.level, i.size, i.reason.to_string()), (Level::Note, 0, "ignored, on your Exclude list".into()));
}

#[test]
fn parent_content_and_run_other_to_folder_that_rejected() {
    let r = Home::new();
    let (p, other) = (r.project("lama"), r.project("lain"));
    let nm = p.join("node_modules");
    let c = r.cfg();
    assert_eq!(reason_reject(&item(&nm, Category::Dev), &c), None);
    
    symlink(&p, r.home.join("tautan"));
    for x in [r.home.join("tautan"), r.home.join("tautan/node_modules/a"), r.dev.join("LAMA/node_modules")] {
        c.except.add(&x).unwrap();
        let s = reason_reject(&item(&nm, Category::Dev), &c).unwrap_or_else(|| panic!("{} lolos", x.display())).to_string();
        assert!(s.contains("ignored"), "{s}");
        c.except.delete(&x).unwrap();
    }
    c.except.add(&nm).unwrap();
    let s = reason_reject(&item_level(&p, Category::Project, Level::Review), &c).unwrap().to_string();
    assert_eq!(s, "contains an ignored folder: ~/Development/lama/node_modules");
    
    let old = r.cfg();
    c.except.add(&other).unwrap();
    let h = relocate(&[item(other.join("node_modules"), Category::Dev)], &old).unwrap();
    assert!(h.move_.is_empty() && h.skipped[0].1.to_string().contains("ignored") && other.join("node_modules").exists());
}

#[test]
fn outcome_scan_direct_marked() {
    let r = Home::new();
    let nm = r.project("lama").join("node_modules");
    let other = r.project("lain").join("node_modules");
    write(nm.join("besar"), vec![1; 21 * MB]);
    write(other.join("besar"), vec![1; 21 * MB]);
    let p = Hub::new(r.cfg());
    p.scan();
    wait(&p);
    let level = |x: &PathBuf| p.view().items.values().find(|i| i.path == *x).map(|i| (i.level, i.ignored));
    assert_eq!((level(&nm), level(&other)), (Some((Level::Safe, false)), Some((Level::Safe, false))));
    assert!(p.exclude(&[r.dev.join("lama")]).is_empty());
    assert_eq!((level(&nm), level(&other)), (Some((Level::Note, true)), Some((Level::Safe, false))));
    let ids = p.view().items.keys().copied().collect();
    p.clean(ids);
    wait(&p);
    assert!(nm.exists() && !other.exists());
    assert!(!p.view().needs_scan);
    
    p.cancel_except(&[r.dev.join("lama")]).unwrap();
    assert_eq!((level(&nm), p.view().needs_scan), (Some((Level::Safe, false)), false));
    assert!(p.view().items.values().any(|i| i.path == nm && i.size >= 21 * MB as u64));
    
    assert!(p.exclude(&[nm.clone()]).is_empty());
    p.scan();
    wait(&p);
    assert_eq!(level(&nm), Some((Level::Note, true)));
    p.cancel_except(&[nm.clone()]).unwrap();
    assert!(p.view().needs_scan && level(&nm).is_none());
    p.scan();
    wait(&p);
    assert_eq!((level(&nm), p.view().needs_scan), (Some((Level::Safe, false)), false));
}

#[test]
fn excluded_overlapping_new_back_after_all_revoked() {
    let r = Home::new();
    let nm = r.project("lama").join("node_modules");
    write(nm.join("besar"), vec![1; 21 * MB]);
    let p = Hub::new(r.cfg());
    p.scan();
    wait(&p);
    let level = || p.view().items.values().find(|i| i.path == nm).map(|i| (i.level, i.ignored));
    let parent = r.dev.join("lama");
    
    let failed = p.exclude(&[nm.clone(), r.home.clone(), parent.clone()]);
    assert!(failed.len() == 1 && failed[0].to_string().contains("nothing would be left"));
    p.cancel_except(&[nm.clone()]).unwrap();
    assert_eq!((level(), p.view().needs_scan), (Some((Level::Note, true)), false));
    p.cancel_except(&[parent]).unwrap();
    assert_eq!((level(), p.view().needs_scan), (Some((Level::Safe, false)), false));
}
