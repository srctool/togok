
mod common;
use common::*;
use std::fs;
use std::path::{Path, PathBuf};
use togok::big_files::find;
use togok::quarantine::relocate;
use togok::rules::{Config, Category, Level};
use togok::safety::reason_reject;
use togok::state::Hub;


fn big(r: &Home, p: &str) -> PathBuf {
    let (origin, p) = (r.home.parent().unwrap().join("asal"), r.home.join(p));
    if !origin.exists() {
        write(&origin, vec![1; 51 * MB]);
    }
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::copy(origin, &p).unwrap();
    p
}

fn cfg_small(r: &Home) -> Config {
    let c = r.cfg();
    c.settings.set_min_big(50).unwrap();
    c
}

#[test]
fn which_shown_and_which_can_chosen() {
    let r = Home::new();
    let (old, _) = (r.project("lama"), r.project("github/kerja/api"));
    let can = [("Downloads/film.MOV", "Video"), ("Desktop/a b.zip", "Archive"), ("Development/lama/data.sql", "Database or dump"), ("without-suffix", "File")];
    let package = [("Parallels/Windows.pvm", "Virtual machine"), ("Development/lama/simbol/WebRTC.framework.dSYM", "Debug symbols")];
    let view = [("Library/Containers/x/Docker.raw", "app data"), (".ollama/blob", "app data"), ("Development/github/kerja/api/a.zip", "protected project"), ("Development/lama/terlacak.bin", "tracked by git")];
    let not = ["Development/lama/node_modules/x.bin", ".Trash/a.dmg", ".togok/stash/1/a", ".togok-dev/stash/1/b", "Pictures/Foto.photoslibrary/originals/a.mov", "Development/lama/.git/objects/pack/x.pack", "lewati/a.mov"];
    can.iter().chain(&view).map(|x| x.0).chain(not).chain(["simpan.mov"]).for_each(|p| _ = big(&r, p));
    package.iter().for_each(|p| _ = big(&r, &format!("{}/isi/disk", p.0)));
    git(&old, &["add", "-f", "terlacak.bin"]);
    let _ = togok::sys::symlink(&r.home.join("simpan.mov"), &r.home.join("tautan.mov"));
    togok::sys::sparse_file(&r.home.join("renggang.img"), 1 << 40).unwrap(); 
    write(r.home.join("kecil.mov"), vec![1; MB]);
    let c = cfg_small(&r);
    c.except.add(&r.home.join("lewati")).unwrap();
    c.except.add(&r.home.join("simpan.mov")).unwrap();
    let found = find(&c);
    let take = |p: &str| found.iter().find(|i| i.path == r.home.join(p)).unwrap_or_else(|| panic!("{p} tidak ketemu"));
    for (p, kind) in can.into_iter().chain(package) {
        assert_eq!((take(p).level, take(p).reason.to_string().as_str()), (Level::Review, kind), "{p}");
        assert!(take(p).size >= 51 * MB as u64);
    }
    for (p, reason) in view {
        assert!(take(p).level == Level::Note && take(p).reason.to_string().contains(reason), "{p}: {}", take(p).reason);
    }
    assert!(take("simpan.mov").ignored);
    assert_eq!(found.len(), can.len() + package.len() + view.len() + 1, "{:?}", found.iter().map(|i| &i.path).collect::<Vec<_>>());
}

#[test]
fn guard_assess_again_before_moved() {
    let r = Home::new();
    r.project("github/kerja/api");
    let c = r.cfg();
    let reject = |p: &Path| reason_reject(&item_level(p, Category::Big, Level::Review), &c).map(|s| s.to_string());
    for p in ["Library/Application Support/a/b", ".ssh/id", "library/x", "Applications/A.app/x", "Development/github/kerja/api/a.zip", "Pictures/Foto.photoslibrary/a/b.mov", "Development/x/.git/pack", "Parallels/Windows.pvm/a/disk.hds"] {
        let f = write(r.home.join(p), "x");
        assert!(reject(&f).is_some() && f.exists(), "{p} lolos");
    }
    
    write(r.home.join("Downloads/isi/a"), "x");
    if cfg!(windows) {
        symlink(r.home.join("Downloads/isi"), r.home.join("tautan"));
    } else {
        symlink(r.home.join("Downloads/isi/a"), r.home.join("tautan"));
    }
    for p in ["Downloads", "Downloads/isi", "tautan", ""] {
        assert!(reject(&r.home.join(p)).is_some(), "{p} lolos");
    }
    let open = write(r.home.join("Downloads/terbuka.log"), "x");
    let mut tail = hold_file(&open);
    tail.current_dir(if cfg!(windows) { r"C:\" } else { "/" });
    let _tail = Proc::new(&mut tail);
    togok::running::snapshot_new();
    assert!(reject(&open).unwrap().contains("a process is working"));
    assert_eq!(reject(&r.home.join("Downloads/isi/a")), None);
    assert_eq!(reject(&r.home.join("Parallels/Windows.pvm")), None);
}

#[test]
fn moved_then_returned() {
    let r = Home::new();
    let f = big(&r, "Downloads/film.mov");
    let c = cfg_small(&r);
    let h = relocate(&find(&c), &c).unwrap();
    assert_eq!((h.move_.len(), h.move_[0].kind.as_str(), f.exists()), (1, "Big file", false));
    restore(&h.session.unwrap(), None, &c).unwrap();
    assert!(f.exists());
}

#[test]
fn limit_saved_and_file_broken_reported() {
    let r = Home::new();
    assert_eq!(r.cfg().settings.min_big_mb(), 1024);
    r.cfg().settings.set_min_big(250).unwrap();
    assert_eq!(r.cfg().settings.min_big_mb(), 250);
    r.cfg().settings.set_min_big(0).unwrap();
    assert_eq!(r.cfg().settings.min_big_mb(), 50);
    write(r.home.join(togok::channel::DATA_DIR).join("settings.json"), "{}");
    assert_eq!(r.cfg().settings.min_big_mb(), 1024);
    write(r.home.join(togok::channel::DATA_DIR).join("settings.json"), "{rusak");
    assert!(Config::load_from(&r.home).err().unwrap().contains("settings.json"));
}

#[test]
fn outcome_following_preferences_and_list_exclude() {
    let r = Home::new();
    let f = big(&r, "Downloads/film.mov");
    let p = Hub::new(r.cfg());
    let state = || p.view().items.values().find(|i| i.path == f).map(|i| (i.level, i.ignored));
    p.set_min_big(100).unwrap(); 
    assert_eq!(p.view().big, togok::state::Searching::Pending);
    p.find_big();
    wait(&p);
    assert_eq!(state(), None);
    p.set_min_big(50).unwrap();
    p.find_big(); 
    wait(&p);
    assert_eq!((state(), p.view().items.len()), (Some((Level::Review, false)), 1));
    p.scan(); 
    wait(&p);
    assert_eq!(state(), Some((Level::Review, false)));
    
    assert!(p.exclude(&[f.clone()]).is_empty());
    assert_eq!(state(), Some((Level::Note, true)));
    p.cancel_except(&[f.clone()]).unwrap();
    assert_eq!((state(), p.view().big), (Some((Level::Review, false)), togok::state::Searching::Done));
    
    p.exclude(&[f.clone()]);
    p.find_big();
    wait(&p);
    p.cancel_except(&[f.clone()]).unwrap();
    wait(&p);
    assert_eq!(state(), Some((Level::Review, false)));
}

#[test]
fn file_at_inside_folder_which_can_chosen_represented_folder() {
    let r = Home::new();
    let photo = big(&r, "Downloads/film.mov");
    big(&r, "Library/Caches/Homebrew/downloads/a.bin"); 
    big(&r, "Library/Caches/Homebrew/downloads/b.bin");
    let release = big(&r, "Library/Application Support/Kopi/data.bin");
    let p = Hub::new(cfg_small(&r));
    p.find_big();
    wait(&p);
    assert_eq!(p.view().shown_big().len(), 4); 
    p.scan();
    wait(&p);
    let shown = || -> Vec<(PathBuf, bool)> {
        let k = p.view();
        let mut v: Vec<_> = k.shown_big().iter().map(|id| &k.items[id]).map(|i| (i.path.clone(), i.level != Level::Note)).collect();
        v.sort();
        v
    };
    let cache = r.home.join("Library/Caches/Homebrew");
    assert_eq!(shown(), [(photo.clone(), true), (release.clone(), false), (cache.clone(), true)]);
    
    let id = p.view().items.iter().find(|(_, i)| i.path == cache).map(|x| *x.0).unwrap();
    p.clean(vec![id]);
    wait(&p);
    assert!(!cache.exists());
    assert_eq!(p.view().quarantine.len(), 1);
}
