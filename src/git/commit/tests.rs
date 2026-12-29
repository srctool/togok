use super::*;

fn run(p: &Path, args: &[&str]) -> String {
    let out = git(p, args).unwrap();
    assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

fn prepare(p: &Path) {
    fs::create_dir_all(p).unwrap();
    run(p, ["init", "-q", "-b", "main"].as_slice());
    for (k, v) in
        [("user.name", "Tester"), ("user.email", "tester@example.org"), ("commit.gpgSign", "false"), ("core.hooksPath", crate::sys::null_device())]
    {
        run(p, &["config", k, v]);
    }
}

fn repo() -> (tempfile::TempDir, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let p = crate::util::real(t.path()).join("Tim Saya");
    prepare(&p);
    fs::write(p.join("a"), "awal").unwrap();
    run(&p, &["add", "a"]);
    run(&p, &["commit", "-m", "awal"]);
    (t, p)
}

fn install(p: &Path) -> PathBuf {
    let remote = p.parent().unwrap().join("remote.git");
    fs::create_dir(&remote).unwrap();
    run(&remote, &["init", "--bare", "-b", "main"]);
    run(p, &["remote", "add", "origin", &crate::sys::for_git(&remote)]);
    remote
}

fn task_create(_r: &Review, select: &[bool]) -> Task {
    Task::Create(select.to_vec(), "Pesan 'lokal' $(contoh)".into())
}

fn spawn_all(p: &Path, method: Method) -> Result<Outcome, Text> {
    let r = review(p, method)?;
    spawn(&r, task_create(&r, &vec![true; r.files.len()]))
}

#[test]
fn commit_staged_partial_and_file_new_stays_whole() {
    let (_t, p) = repo();
    fs::write(p.join("a"), "staged").unwrap();
    run(&p, &["add", "a"]);
    fs::write(p.join("a"), "belum").unwrap();
    fs::write(p.join("baru"), "baru").unwrap();
    let r = review(&p, Method::Commit).unwrap();
    assert!(r.staged && r.files.len() == 1 && r.files[0].path == "a");
    assert!(spawn(&r, Task::Create(vec![true], "  ".into())).is_err());
    spawn(&r, Task::Create(vec![true], "Jaga sebagian".into())).unwrap();
    assert_eq!(run(&p, &["show", "HEAD:a"]), "staged");
    assert_eq!(fs::read_to_string(p.join("a")).unwrap(), "belum");
    assert_eq!(run(&p, &["status", "--porcelain"]), "M a\n?? baru");
}

#[test]
fn change_after_reviewed_rejected_and_path_literal() {
    let (_t, p) = repo();
    fs::write(p.join("a"), "edit").unwrap();
    let literal = if cfg!(windows) { "pilih[" } else { "pilih*" };
    fs::write(p.join(literal), "satu").unwrap();
    fs::write(p.join("pilih dua"), "dua").unwrap();
    let r = review(&p, Method::Commit).unwrap();
    fs::write(p.join("a"), "berubah lagi").unwrap();
    assert!(spawn(&r, Task::Create(vec![true, true, true], "gagal".into())).is_err());
    assert_eq!(run(&p, &["log", "-1", "--format=%s"]), "awal");
    let r = review(&p, Method::Commit).unwrap();
    let select: Vec<_> = r.files.iter().map(|f| f.path == literal).collect();
    spawn(&r, task_create(&r, &select)).unwrap();
    assert_eq!(run(&p, &["diff", "HEAD^", "HEAD", "--name-only"]), literal);
    assert_eq!(run(&p, &["status", "--porcelain"]), "M a\n?? \"pilih dua\"");
}

#[test]
fn without_remote_commit_stays_exists() {
    for method in [Method::Push, Method::Sync] {
        let (_t, p) = repo();
        fs::write(p.join("a"), "lokal").unwrap();
        let e = spawn_all(&p, method).unwrap_err().to_string();
        assert!(e.contains("Local commit") && e.contains("origin"), "{e}");
        assert_eq!(run(&p, &["show", "HEAD:a"]), "lokal");
    }
}

#[test]
fn push_and_sync_to_branch_new() {
    for method in [Method::Push, Method::Sync] {
        let (_t, p) = repo();
        let remote = install(&p);
        fs::write(p.join("a"), "lokal").unwrap();
        spawn_all(&p, method).unwrap();
        assert_eq!(head(&p), head(&remote));
        assert_eq!(run(&remote, &["log", "-1", "--format=%s"]), "Pesan 'lokal' $(contoh)");
    }
}

#[test]
fn remote_more_new_push_rejected_or_sync_merge_previously() {
    for method in [Method::Push, Method::Sync] {
        let (_t, p) = repo();
        let remote = install(&p);
        run(&p, &["push", "-u", "origin", "main"]);
        let other = p.parent().unwrap().join("lain");
        prepare(&other);
        run(&other, &["remote", "add", "origin", &crate::sys::for_git(&remote)]);
        run(&other, &["pull", "origin", "main"]);
        fs::write(other.join("b"), "remote").unwrap();
        spawn_all(&other, Method::Push).unwrap();
        let old = head(&remote);
        fs::write(p.join("a"), "lokal").unwrap();
        if method == Method::Sync {
            spawn_all(&p, method).unwrap();
            assert_eq!(head(&p), head(&remote));
            assert_eq!(fs::read_to_string(p.join("b")).unwrap(), "remote");
            assert_eq!(run(&p, &["show", "HEAD:a"]), "lokal");
        } else {
            let e = spawn_all(&p, method).unwrap_err().to_string();
            assert!(e.contains("Local commit"), "{e}");
            assert_eq!(head(&remote), old);
            assert_eq!(run(&p, &["show", "HEAD:a"]), "lokal");
        }
    }
}

#[test]
fn change_target_and_index_cancelling_commit() {
    let (_t, p) = repo();
    let remote = install(&p);
    fs::write(p.join("a"), "isi baru").unwrap();
    run(&p, &["add", "a"]);
    let preview = review(&p, Method::Push).unwrap();
    run(&p, &["remote", "set-url", "origin", "/tidak/dipakai"]);
    assert!(spawn(&preview, Task::Create(vec![true], "tujuan berubah".into())).is_err());
    run(&p, &["remote", "set-url", "origin", &crate::sys::for_git(&remote)]);
    fs::write(p.join("a"), "isi lain").unwrap();
    run(&p, &["add", "a"]);
    assert!(spawn(&preview, Task::Create(vec![true], "indeks berubah".into())).is_err());
    assert_eq!(run(&p, &["show", ":a"]), "isi lain");
    assert_eq!(run(&p, &["show", "HEAD:a"]), "awal");
    assert!(head(&remote).is_none());
}

#[test]
fn commit_first_and_branch_target_different() {
    let t = tempfile::tempdir().unwrap();
    let p = crate::util::real(t.path()).join("baru");
    prepare(&p);
    let remote = install(&p);
    run(&p, &["config", "branch.main.remote", "origin"]);
    run(&p, &["config", "branch.main.merge", "refs/heads/tim/api"]);
    fs::write(p.join("pertama.txt"), "pertama").unwrap();
    spawn_all(&p, Method::Sync).unwrap();
    assert_eq!(run(&remote, &["rev-parse", "refs/heads/tim/api"]), head(&p).unwrap());
    assert!(head(&remote).is_none());
}

#[test]
fn sync_not_replacing_work_which_pending_at_commit() {
    let (_t, p) = repo();
    let remote = install(&p);
    run(&p, &["push", "-u", "origin", "main"]);
    let old = head(&remote);
    fs::write(p.join("a"), "staged").unwrap();
    run(&p, &["add", "a"]);
    fs::write(p.join("a"), "tetap lokal").unwrap();
    let outcome = spawn_all(&p, Method::Sync).unwrap_err().to_string();
    assert!(outcome.contains("Tracked changes"), "{outcome}");
    assert_eq!(head(&remote), old);
    assert_eq!(run(&p, &["show", "HEAD:a"]), "staged");
    assert_eq!(fs::read_to_string(p.join("a")).unwrap(), "tetap lokal");
}

#[test]
fn conflict_keep_mine_then_continue_and_push() {
    let (_t, p, other) = repo_with_remote();
    let remote = p.parent().unwrap().join("remote.git");
    let (r, k, local) = conflict(&p, &other, "lokal", "remote");
    assert_eq!([k.files[0].path.as_str()], ["a"]);
    assert!(!k.ready());
    
    assert_eq!(head(&p).as_deref(), Some(local.as_str()));
    assert_eq!(head(&remote), Some(run(&other, &["rev-parse", "HEAD"])));
    
    let Outcome::Conflict(k) = spawn(&r, Task::Resolve(k, Decision::Continue)).unwrap() else { panic!("harus tetap konflik") };
    let e = k.error.as_ref().unwrap().to_string();
    assert!(e.contains("Resolve every conflict"), "{e}");
    assert!(!k.ready());
    
    let Outcome::Conflict(k) = spawn(&r, Task::Resolve(k, Decision::Select(0, Choice::Local))).unwrap() else { panic!("harus tetap konflik") };
    assert_eq!(fs::read_to_string(p.join("a")).unwrap(), "lokal");
    assert!(k.ready() && k.error.is_none());
    
    fs::write(p.join("a"), "diubah lagi").unwrap();
    let Outcome::Conflict(k) = spawn(&r, Task::Resolve(k, Decision::Continue)).unwrap() else { panic!("harus tetap konflik") };
    let e = k.error.as_ref().unwrap().to_string();
    assert!(e.contains("A resolved file changed"), "{e}");
    assert!(!k.ready());
    
    fs::write(p.join("a"), "lokal disunting").unwrap();
    let Outcome::Conflict(k) = spawn(&r, Task::Resolve(k, Decision::Select(0, Choice::Edit))).unwrap() else { panic!("harus tetap konflik") };
    assert!(k.ready());
    let Outcome::Done(x) = spawn(&r, Task::Resolve(k, Decision::Continue)).unwrap() else { panic!("harus selesai") };
    assert!(x.to_string().contains("pushed to origin/main"), "{}", x);
    
    assert_eq!(head(&p), head(&remote));
    let parent_s = run(&p, &["log", "-1", "--format=%P"]);
    let parent: Vec<&str> = parent_s.split(' ').collect();
    assert_eq!(parent, [local.as_str(), run(&other, &["rev-parse", "HEAD"]).as_str()]);
    assert_eq!(fs::read_to_string(p.join("a")).unwrap(), "lokal disunting");
    assert!(run(&p, &["status", "--porcelain"]).is_empty());
}

#[test]
fn conflict_use_remote_and_which_deleted_remote() {
    let (_t, p, other) = repo_with_remote();
    let (r, k, _) = conflict(&p, &other, "lokal", "remote");
    
    let Outcome::Conflict(k) = spawn(&r, Task::Resolve(k, Decision::Select(0, Choice::Remote))).unwrap() else { panic!("harus tetap konflik") };
    assert_eq!(fs::read_to_string(p.join("a")).unwrap(), "remote");
    let Outcome::Done(_) = spawn(&r, Task::Resolve(k, Decision::Continue)).unwrap() else { panic!("harus selesai") };
    assert_eq!(fs::read_to_string(p.join("a")).unwrap(), "remote");

    
    let (_t2, p2, others) = repo_with_remote();
    let (r, k) = conflict_delete_remote(&p2, &others);
    let Outcome::Conflict(k) = spawn(&r, Task::Resolve(k, Decision::Select(0, Choice::Remote))).unwrap() else { panic!("harus tetap konflik") };
    assert!(!p2.join("a").exists());
    assert!(k.ready());
    let Outcome::Done(_) = spawn(&r, Task::Resolve(k, Decision::Continue)).unwrap() else { panic!("harus selesai") };
    assert!(!git(&p2, &["cat-file", "-e", "HEAD:a"]).unwrap().status.success());
}

#[test]
fn conflict_deleted_local_keep_mine_stays_deleting() {
    let (_t, p, other) = repo_with_remote();
    fs::remove_file(p.join("a")).unwrap();
    fs::write(p.join("x"), "tambahan").unwrap();
    fs::write(other.join("a"), "remote").unwrap();
    run(&other, &["commit", "-am", "remote"]);
    run(&other, &["push", "origin", "main"]);
    let r = review(&p, Method::Sync).unwrap();
    assert_eq!(r.files.iter().map(|f| (f.path.as_str(), f.status)).collect::<Vec<_>>(), [("a", 'D'), ("x", '?')]);
    let Outcome::Conflict(k) = spawn(&r, task_create(&r, &[true, true])).unwrap() else { panic!("harus konflik") };
    assert_eq!(k.files.len(), 1);
    assert!(!k.files[0].local && k.files[0].remote);
    let Outcome::Conflict(k) = spawn(&r, Task::Resolve(k, Decision::Select(0, Choice::Local))).unwrap() else { panic!("harus tetap konflik") };
    assert!(!p.join("a").exists() && k.ready());
    let Outcome::Done(_) = spawn(&r, Task::Resolve(k, Decision::Continue)).unwrap() else { panic!("harus selesai") };
    assert!(!git(&p, &["cat-file", "-e", "HEAD:a"]).unwrap().status.success());
    assert_eq!(run(&p, &["show", "HEAD:x"]), "tambahan");
}

#[test]
fn conflict_marker_holding_continue_until_cleaned() {
    let (_t, p, other) = repo_with_remote();
    let (r, k, _) = conflict(&p, &other, "lokal", "remote");
    
    let Outcome::Conflict(k) = spawn(&r, Task::Resolve(k, Decision::Select(0, Choice::Edit))).unwrap() else { panic!("harus tetap konflik") };
    let e = k.error.as_ref().unwrap().to_string();
    assert!(e.contains("Conflict markers remain"), "{e}");
    assert!(!k.ready());
    let remote = p.parent().unwrap().join("remote.git");
    let old = head(&remote);
    let Outcome::Conflict(k) = spawn(&r, Task::Resolve(k, Decision::Continue)).unwrap() else { panic!("harus tetap konflik") };
    assert!(k.error.is_some() && !k.ready());
    assert_eq!(head(&remote), old); 
    
    fs::write(p.join("a"), "hasil suntingan").unwrap();
    let Outcome::Conflict(k) = spawn(&r, Task::Resolve(k, Decision::Select(0, Choice::Edit))).unwrap() else { panic!("harus tetap konflik") };
    assert!(k.ready());
    let Outcome::Done(_) = spawn(&r, Task::Resolve(k, Decision::Continue)).unwrap() else { panic!("harus selesai") };
    assert_eq!(fs::read_to_string(p.join("a")).unwrap(), "hasil suntingan");
    assert_eq!(head(&p), head(&p.parent().unwrap().join("remote.git")));
}

#[test]
fn conflict_file_binary_stays_whole() {
    let (_t, p, other) = repo_with_remote();
    fs::write(p.join("b"), b"\x00biner awal\x00").unwrap();
    run(&p, &["add", "b"]);
    run(&p, &["commit", "-m", "biner"]);
    run(&p, &["push", "origin", "main"]);
    run(&other, &["pull", "origin", "main"]);
    fs::write(other.join("b"), b"\x00biner remote\x00").unwrap();
    run(&other, &["commit", "-am", "biner lain"]);
    run(&other, &["push", "origin", "main"]);
    fs::write(p.join("b"), b"\x00biner lokal\x00").unwrap();
    let r = review(&p, Method::Sync).unwrap();
    let Outcome::Conflict(k) = spawn(&r, task_create(&r, &[true])).unwrap() else { panic!("harus konflik") };
    assert_eq!([k.files[0].path.as_str()], ["b"]);
    let Outcome::Conflict(k) = spawn(&r, Task::Resolve(k, Decision::Select(0, Choice::Local))).unwrap() else { panic!("harus tetap konflik") };
    assert_eq!(fs::read(p.join("b")).unwrap(), b"\x00biner lokal\x00");
    let Outcome::Done(_) = spawn(&r, Task::Resolve(k, Decision::Continue)).unwrap() else { panic!("harus selesai") };
    assert_eq!(fs::read(p.join("b")).unwrap(), b"\x00biner lokal\x00");
    assert_eq!(head(&p), head(&p.parent().unwrap().join("remote.git")));
}

#[test]
fn conflict_change_outside_rejected() {
    let (_t, p, other) = repo_with_remote();
    let (r, k, _) = conflict(&p, &other, "lokal", "remote");
    
    fs::write(p.join("c"), "di luar").unwrap();
    run(&p, &["add", "c"]);
    let e = spawn(&r, Task::Resolve(k, Decision::Select(0, Choice::Local))).unwrap_err().to_string();
    assert!(e.contains("Staged files changed outside"), "{e}");
}

#[test]
fn cancel_back_to_state_before_sync() {
    let (_t, p, other) = repo_with_remote();
    let (r, k, local) = conflict(&p, &other, "lokal", "remote");
    let origin = run(&p, &["rev-parse", "origin/main"]);
    
    fs::write(p.join("z"), "bebas").unwrap();
    let Outcome::Conflict(k) = spawn(&r, Task::Resolve(k, Decision::Select(0, Choice::Local))).unwrap() else { panic!("harus konflik") };
    let Outcome::Done(x) = spawn(&r, Task::Resolve(k, Decision::Cancel)).unwrap() else { panic!("harus selesai") };
    assert!(x.to_string().contains("aborted"), "{x}");
    assert_eq!(run(&p, &["rev-parse", "HEAD"]), local);
    assert!(!p.join(".git/MERGE_HEAD").exists());
    assert!(!p.join(".git/togok-sync").exists());
    assert_eq!(run(&p, &["status", "--porcelain", "--untracked-files=no"]), "");
    assert_eq!(fs::read_to_string(p.join("a")).unwrap(), "lokal");
    assert!(p.join("z").exists());
    
    assert_eq!(run(&p, &["rev-parse", "origin/main"]), origin);
}

#[test]
fn sync_pending_recognized_and_continued_after_opened_again() {
    let (_t, p, other) = repo_with_remote();
    let (_r, _k, _) = conflict(&p, &other, "lokal", "remote");
    
    let k = sync_pending(&p).unwrap().expect("sync tertunda harus dikenali");
    assert_eq!(k.files.len(), 1);
    assert_eq!(k.files[0].path, "a");
    let r = review_sync(&p).unwrap();
    let k = Box::new(k);
    let Outcome::Conflict(k) = spawn(&r, Task::Resolve(k, Decision::Select(0, Choice::Local))).unwrap() else { panic!("harus konflik") };
    let Outcome::Done(_) = spawn(&r, Task::Resolve(k, Decision::Continue)).unwrap() else { panic!("harus selesai") };
    assert_eq!(run(&p, &["rev-parse", "HEAD"]), run(&p, &["rev-parse", "origin/main"]));
    
    assert!(sync_pending(&p).unwrap().is_none());
}

#[test]
fn marker_stale_deleted_when_checked() {
    let (_t, p, _other) = repo_with_remote();
    fs::write(p.join(".git/togok-sync"), "basi").unwrap();
    assert!(sync_pending(&p).unwrap().is_none());
    assert!(!p.join(".git/togok-sync").exists());
}

fn repo_with_remote() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let (t, p) = repo();
    let remote = install(&p);
    run(&p, &["push", "-u", "origin", "main"]);
    let other = p.parent().unwrap().join("lain");
    prepare(&other);
    run(&other, &["remote", "add", "origin", &crate::sys::for_git(&remote)]);
    run(&other, &["pull", "origin", "main"]);
    (t, p, other)
}


fn conflict(p: &Path, other: &Path, local: &str, remote: &str) -> (Review, Box<Conflict>, String) {
    fs::write(other.join("a"), remote).unwrap();
    run(other, &["commit", "-am", "remote"]);
    run(other, &["push", "origin", "main"]);
    fs::write(p.join("a"), local).unwrap();
    let r = review(p, Method::Sync).unwrap();
    let Outcome::Conflict(k) = spawn(&r, task_create(&r, &[true])).unwrap() else {
        panic!("sync harus berhenti pada konflik");
    };
    let local_id = head(p).unwrap();
    (r, k, local_id)
}


fn conflict_delete_remote(p: &Path, other: &Path) -> (Review, Box<Conflict>) {
    run(other, &["rm", "a"]);
    run(other, &["commit", "-m", "hapus a"]);
    run(other, &["push", "origin", "main"]);
    fs::write(p.join("a"), "lokal").unwrap();
    let r = review(p, Method::Sync).unwrap();
    let Outcome::Conflict(k) = spawn(&r, task_create(&r, &[true])).unwrap() else {
        panic!("sync harus berhenti pada konflik");
    };
    (r, k)
}
