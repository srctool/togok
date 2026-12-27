
mod common;
use common::*;
use std::cell::RefCell;
use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::time::Duration;
use togok::history::{self, Kind};
use togok::quarantine::relocate;
use togok::rules::Category;
use togok::state::Hub;
use togok::trash::{TrashItem, Error, Direct, ViaFinder, Trash};

fn entry(name: &str) -> TrashItem {
    TrashItem { name: name.into(), size: Some(1) }
}

fn empty(s: &dyn Trash, content: &[TrashItem]) -> (Vec<String>, Vec<String>) {
    let mut gone = Vec::new();
    let leftover = s.empty(content, &mut |b| gone.push(b.name.clone())).unwrap();
    (gone, leftover.into_iter().map(|(n, s)| format!("{n}: {s}")).collect())
}

#[test]
fn only_which_already_seen_which_deleted() {
    let r = Home::new();
    let t = r.home.join(".Trash");
    let important = write(r.home.join("penting/a"), "x");
    write(t.join(".DS_Store"), "x");
    write(t.join("kecil.txt"), "x");
    write(t.join("folder/besar"), vec![1; 2 * MB]);
    fs::set_permissions(t.join("folder"), Permissions::from_mode(0o500)).unwrap();
    symlink(important.parent().unwrap(), t.join("tautan")).unwrap();
    let s = Direct { folder: t.clone() };
    let content = s.content().unwrap();
    assert_eq!((content.len(), content[0].name.as_str()), (3, "folder"));
    assert!(content[0].size.unwrap() >= 2 * MB as u64);
    write(t.join("datang belakangan"), "x");
    let (gone, leftover) = empty(&s, &content);
    assert_eq!((gone.len(), leftover.len()), (3, 0));
    assert!(t.join("datang belakangan").exists() && important.exists());
}

#[test]
fn name_which_exit_from_trash_rejected() {
    let r = Home::new();
    let t = r.home.join(".Trash");
    let outside = write(r.home.join("luar"), "x");
    write(t.join("a/b"), "x");
    let s = Direct { folder: t.clone() };
    let name = ["../luar", "a/b", "..", ".", "", "/", outside.to_str().unwrap()];
    let (gone, leftover) = empty(&s, &name.map(entry));
    assert_eq!((gone.len(), leftover.len()), (0, name.len()));
    assert!(outside.exists() && t.join("a/b").exists());
    
    symlink(r.home.join(".Trash/a"), r.home.join("palsu")).unwrap();
    assert_eq!(empty(&Direct { folder: r.home.join("palsu") }, &[entry("b")]).0.len(), 0);
    assert!(t.join("a/b").exists());
}

#[test]
fn trash_which_pending_exists_or_forbidden() {
    let r = Home::new();
    let s = Direct { folder: r.home.join(".Trash") };
    assert_eq!(s.content().unwrap(), []);
    write(r.home.join(".Trash/a"), "x");
    fs::set_permissions(r.home.join(".Trash"), Permissions::from_mode(0o000)).unwrap();
    assert!(matches!(s.content(), Err(Error::Forbidden)));
    fs::set_permissions(r.home.join(".Trash"), Permissions::from_mode(0o700)).unwrap();
}


fn finder<'a, const N: usize>(list: [&'a str; N], emptied: &'a RefCell<usize>) -> ViaFinder<impl Fn(&str) -> String + 'a> {
    let n = RefCell::new(0);
    let mut f = ViaFinder::new(move |script: &str| {
        if script.contains("empty trash") {
            *emptied.borrow_mut() += 1;
            return "\u{1f}\n".into();
        }
        let i = *n.borrow();
        *n.borrow_mut() += 1;
        format!("{}\n", list[i.min(N - 1)])
    });
    f.delay = Duration::ZERO;
    f
}

#[test]
fn response_finder_parsed() {
    let times = RefCell::new(0);
    let content = finder(["a, b\u{1e}folder\u{1e}besar\u{1f}4096\u{1e}missing value\u{1e}1,5E+10"], &times).content().unwrap();
    let brief: Vec<_> = content.iter().map(|b| (b.name.as_str(), b.size)).collect();
    assert_eq!(brief, [("besar", Some(15_000_000_000)), ("a, b", Some(4096)), ("folder", None)]);
    assert_eq!(finder(["\u{1f}"], &times).content().unwrap(), []);
    assert!(matches!(finder(["-1743"], &times).content(), Err(Error::Forbidden)));
    for (answer, reason) in [("-128", "cancelled in Finder"), ("", "did not answer"), ("-1728", "error -1728")] {
        let Err(Error::Other(s)) = finder([answer], &times).content() else { panic!("{answer}") };
        assert!(s.to_string().contains(reason), "{s}");
    }
}

#[test]
fn finder_only_emptying_content_which_same() {
    let times = RefCell::new(0);
    
    let f = finder(["a\u{1e}b\u{1f}1\u{1e}1"], &times);
    let Err(Error::Other(s)) = f.empty(&[entry("a")], &mut |_| panic!("tidak boleh ada yang terhapus")) else { panic!() };
    assert!(s.to_string().contains("has changed") && *times.borrow() == 0);
    
    let two = "a\u{1e}a\u{1f}1\u{1e}1";
    let f = finder([two, two, "a\u{1f}1", "\u{1f}"], &times);
    assert_eq!(empty(&f, &[entry("a"), entry("a")]), (vec!["a".to_string(), "a".into()], vec![]));
    
    let f = finder(["a\u{1e}b\u{1f}1\u{1e}1", "b\u{1f}1"], &times);
    assert_eq!(empty(&f, &[entry("a"), entry("b")]), (vec!["a".to_string()], vec!["b: Finder left it in the Trash".into()]));
    assert_eq!(*times.borrow(), 2);
}

#[test]
fn emptying_trash_recorded_at_history() {
    let r = Home::new();
    write(r.home.join(".Trash/a"), "x");
    write(r.home.join(".Trash/b/c"), "x");
    let p = Hub::new(r.cfg());
    p.load_trash();
    wait(&p);
    let content = p.view().trash.clone().unwrap().unwrap();
    p.empty_trash(content);
    wait(&p);
    let k = p.view();
    assert_eq!((k.outcome.as_ref().unwrap().1.count, k.trash.as_ref().unwrap().as_ref().unwrap().len()), (2, 0));
    assert_eq!((k.history[0].action, k.history[0].action.mark(), k.history[0].title()), (Kind::Empty, "-", "Empty Trash: 2 items".to_string()));
}

#[test]
fn emptying_history_not_touching_stash() {
    let r = Home::new();
    let nm = r.project("lama").join("node_modules");
    let c = r.cfg();
    relocate(&[item(&nm, Category::Dev)], &c).unwrap();
    let p = Hub::new(r.cfg());
    let count = || {
        let k = p.view();
        (k.history.len(), k.quarantine.len())
    };
    assert_eq!(count(), (1, 1));
    p.delete_history();
    wait(&p);
    assert_eq!(count(), (0, 1));
    assert_eq!(p.view().outcome.as_ref().unwrap().1.count, 1);
    history::empty(&c).unwrap(); 
    let stored = p.view().quarantine[0].content.quarantine.clone();
    p.restore(vec![stored]);
    wait(&p);
    assert!(nm.exists());
    assert_eq!(count(), (1, 0));
}
