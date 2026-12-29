

mod conflict;
pub(crate) use conflict::{Decision, Conflict, Choice};
use crate::{language::Text, t};
use std::fs;
use crate::sys;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Method {
    Commit,
    Push,
    Sync,
}

impl Method {
    pub fn title(self) -> Text {
        match self {
            Self::Commit => t!("Commit"),
            Self::Push => t!("Commit & Push"),
            Self::Sync => t!("Commit, Sync & Push"),
        }
    }
}

#[derive(Debug)]
pub(crate) enum Outcome {
    Done(Text),
    Conflict(Box<Conflict>),
}

pub(crate) enum Task {
    Create(Vec<bool>, String),
    Resolve(Box<Conflict>, Decision),
}

type Version = (u64, u64, i64, i64, i64, i64);

fn version(path: &Path) -> Option<Version> {
    fs::symlink_metadata(path).ok().map(|m| (sys::inode(path, &m), m.len(), sys::mtime(&m), sys::mtime_nsec(&m), sys::ctime(&m), sys::ctime_nsec(&m)))
}

#[derive(PartialEq, Eq)]
pub(crate) struct File {
    pub path: String,
    pub status: char,
    
    version: Option<Version>,
}

#[derive(PartialEq, Eq)]
pub(crate) struct Target {
    pub remote: String,
    pub branch: String,
    
    url: String,
}

#[derive(PartialEq, Eq)]
pub(crate) struct Review {
    pub repo: PathBuf,
    pub branch: String,
    pub method: Method,
    pub target: Option<Target>,
    pub files: Vec<File>,
    pub staged: bool,
    cursor: Option<String>,
    index: Vec<u8>,
}

fn git(repo: &Path, args: &[&str]) -> Result<Output, Text> {
    let mut cmd = Command::new("git");
    for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR", "GIT_OBJECT_DIRECTORY"] {
        cmd.env_remove(name);
    }
    cmd.current_dir(repo)
        .args(["--literal-pathspecs", "-c", "color.ui=false"])
        .args(args)
        .stdin(Stdio::null())
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_EDITOR", if cfg!(windows) { "true.exe" } else { "true" })
        .env("GIT_MERGE_AUTOEDIT", "no")
        .env("LC_ALL", "C")
        .output()
        .map_err(|_| t!("Could not start Git. Check the repository and your Git installation."))
}

fn read(repo: &Path, args: &[&str]) -> Result<String, Text> {
    let outcome = git(repo, args)?;
    if !outcome.status.success() {
        return Err(t!("Git could not read the repository. Check its status in Terminal."));
    }
    String::from_utf8(outcome.stdout).map(|s| s.replace('\r', "")).map_err(|_| t!("Some Git paths cannot be displayed reliably. Review them in Terminal."))
}

fn branch(repo: &Path) -> Result<String, Text> {
    read(repo, &["symbolic-ref", "--quiet", "HEAD"])
        .ok()
        .and_then(|x| x.trim_end().strip_prefix("refs/heads/").map(str::to_owned))
        .ok_or_else(|| t!("Check out a branch before committing. HEAD is detached."))
}

fn head(repo: &Path) -> Option<String> {
    read(repo, &["rev-parse", "--verify", "HEAD"]).ok().map(|x| x.trim_end().to_owned())
}

fn git_dir(repo: &Path) -> Result<PathBuf, Text> {
    Ok(PathBuf::from(read(repo, &["rev-parse", "--absolute-git-dir"])?.trim_end()))
}


fn marker(repo: &Path) -> Result<PathBuf, Text> {
    Ok(git_dir(repo)?.join("togok-sync"))
}

fn write_marker(repo: &Path, origin: &str) -> Result<(), Text> {
    fs::write(marker(repo)?, origin).map_err(|_| t!("Could not record the sync. Check git status in Terminal."))
}

fn delete_marker(repo: &Path) {
    if let Ok(p) = marker(repo) {
        let _ = fs::remove_file(p);
    }
}



pub(crate) fn sync_pending(repo: &Path) -> Result<Option<Conflict>, Text> {
    let Ok(marker) = marker(repo) else { return Ok(None) };
    if !marker.try_exists().unwrap_or(false) {
        return Ok(None);
    }
    let Ok(content) = fs::read_to_string(&marker) else { return Ok(None) };
    let origin = content.trim().to_owned();
    let running = read(repo, &["rev-parse", "--verify", "MERGE_HEAD"]).ok().map(|s| s.trim().to_owned());
    if running.as_deref() != Some(origin.as_str()) {
        delete_marker(repo);
        return Ok(None);
    }
    let Some(local) = head(repo) else { return Ok(None) };
    Conflict::read(repo, &local, &origin)
}



pub(crate) fn review_sync(repo: &Path) -> Result<Review, Text> {
    let branch = branch(repo)?;
    let target = target(repo, &branch);
    Ok(Review { repo: repo.to_owned(), branch, method: Method::Sync, target, files: vec![], staged: false, cursor: head(repo), index: vec![] })
}

fn target(repo: &Path, branch: &str) -> Option<Target> {
    let config = |key: &str| read(repo, &["config", "--get", &format!("branch.{branch}.{key}")]).ok().map(|s| s.trim_end().to_owned());
    let upstream = config("remote").unwrap_or_else(|| "origin".to_owned());
    let remote = config("pushRemote")
        .or_else(|| read(repo, &["config", "--get", "remote.pushDefault"]).ok().map(|s| s.trim_end().to_owned()))
        .unwrap_or_else(|| upstream.clone());
    let branch = match config("merge") {
        _ if remote != upstream => branch.to_owned(),
        Some(refname) => refname.strip_prefix("refs/heads/")?.to_owned(),
        None => branch.to_owned(),
    };
    if remote == "."
        || remote.starts_with('-')
        || remote.chars().any(char::is_control)
        || !read(repo, &["remote"]).ok()?.lines().any(|n| n == remote)
        || !git(repo, &["check-ref-format", &format!("refs/heads/{branch}")]).ok()?.status.success()
    {
        return None;
    }
    let url = read(repo, &["remote", "get-url", "--push", "--all", &remote]).ok()?;
    let mirror = git(repo, &["config", "--bool", "--get", &format!("remote.{remote}.mirror")]).ok()?;
    if !(mirror.status.code() == Some(1) || mirror.stdout == b"false\n")
        || url.lines().count() != 1
        || url != read(repo, &["remote", "get-url", &remote]).ok()?
    {
        return None;
    }
    Some(Target { remote, branch, url })
}



pub(crate) fn review(repo: &Path, method: Method) -> Result<Review, Text> {
    let root = read(repo, &["rev-parse", "--show-toplevel"])?;
    let root = Path::new(root.trim_end_matches(['\n', '\r']));
    let canonical = fs::canonicalize(repo).ok();
    if crate::util::real(root) != crate::util::real(repo) || canonical.as_deref().map(crate::util::real).as_deref() != Some(crate::util::real(repo).as_path()) {
        return Err(t!("The repository location changed. Scan again."));
    }
    let dir = read(repo, &["rev-parse", "--absolute-git-dir"])?;
    let dir = Path::new(dir.strip_suffix('\n').unwrap_or(&dir));
    for name in ["MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD", "rebase-apply", "rebase-merge", "sequencer", "index.lock"] {
        if dir.join(name).try_exists().unwrap_or(true) {
            return Err(t!("Another Git operation is in progress. Finish it before committing."));
        }
    }
    let branch = branch(repo)?;
    let cursor = head(repo);
    let target = if method == Method::Commit { None } else { target(repo, &branch) };
    let status = read(repo, &["status", "--porcelain=v1", "--no-renames", "--untracked-files=all", "-z"])?;
    let mut files = Vec::new();
    let mut staged = false;
    for row in status.split_terminator('\0') {
        let Some(path) = row.get(3..) else {
            return Err(t!("Unexpected Git status. Check the repository in Terminal."));
        };
        let (x, y) = (row.as_bytes()[0] as char, row.as_bytes()[1] as char);
        if matches!((x, y), ('U', _) | (_, 'U') | ('A', 'A') | ('D', 'D')) {
            return Err(t!("Resolve existing conflicts before creating a commit."));
        }
        let at_index = !matches!(x, ' ' | '?');
        if at_index && !staged {
            files.clear();
            staged = true;
        }
        if staged != at_index {
            continue;
        }
        let version = if staged {
            None
        } else {
            version(&repo.join(path))
        };
        files.push(File { path: path.to_owned(), status: if staged { x } else { y }, version });
    }
    if files.is_empty() {
        return Err(t!("Nothing to commit. The working tree is clean."));
    }
    let index = git(repo, &["diff", "--cached", "--raw", "--no-abbrev", "--no-renames", "-z"])?;
    if !index.status.success() {
        return Err(t!("Could not verify the Git index."));
    }
    Ok(Review { repo: repo.to_owned(), method, branch, target, files, staged, cursor, index: index.stdout })
}

pub(crate) fn spawn(r: &Review, task: Task) -> Result<Outcome, Text> {
    match task {
        Task::Create(select, message) => create(r, &select, &message),
        Task::Resolve(k, action) => k.spawn(r, action),
    }
}

fn create(r: &Review, select: &[bool], message: &str) -> Result<Outcome, Text> {
    let message = message.trim();
    if message.is_empty() || message.contains('\0') {
        return Err(t!("Enter a commit message."));
    }
    if select.len() != r.files.len() || !select.contains(&true) || (r.staged && select.contains(&false)) {
        return Err(t!("Review the files to include before committing."));
    }
    let repo = &r.repo;
    if review(repo, r.method)? != *r {
        return Err(t!("The branch, destination or files changed. Review the new list before committing."));
    }
    let mut paths: Vec<_> = r.files.iter().zip(select).filter(|(_, yes)| **yes).map(|(f, _)| f.path.as_str()).collect();
    paths.sort();
    let matching = |s: &str| {
        let mut actual: Vec<_> = s.split_terminator('\0').collect();
        actual.sort();
        actual == paths
    };
    if !r.staged {
        let mut args = vec!["add", "-A", "--"];
        args.extend_from_slice(&paths);
        if !git(repo, &args)?.status.success() {
            return Err(t!("Git could not stage the chosen files. Check git status before retrying."));
        }
        let list = read(repo, &["diff", "--cached", "--name-only", "--no-renames", "-z"])?;
        if !matching(&list) || head(repo) != r.cursor || branch(repo)? != r.branch {
            return Err(t!("The staged files or branch changed. No commit was requested. Review git status."));
        }
    }
    let outcome = git(repo, &["commit", "-m", message])?;
    if !outcome.status.success() {
        return Err(t!("Commit failed. Check your Git identity, signing and hooks. Review the staged files before retrying."));
    }
    let Some(id) = head(repo).filter(|id| Some(id) != r.cursor.as_ref()) else {
        return Err(t!("Git reported success but the commit could not be verified. Check git log before retrying. Nothing was pushed."));
    };
    let short = &id[..8];
    if r.method == Method::Commit {
        return Ok(Outcome::Done(t!("Committed {0} on {1}.", short, &r.branch)));
    }
    
    let content = read(repo, &["diff-tree", "--root", "--no-commit-id", "--name-only", "-r", "--no-renames", "-z", &id]);
    if !content.is_ok_and(|s| matching(&s)) {
        return Err(t!("Local commit {0} kept. Its files could not be matched to the preview. Review git show before pushing.", short));
    }
    send(r, &id).map_err(|e| t!("Local commit {0} kept. {1}", short, e))
}

fn check<'a>(r: &'a Review, oid: &str) -> Result<&'a Target, Text> {
    let repo = &r.repo;
    let Some(destination) = &r.target else {
        return Err(t!("No single push destination. Configure an upstream or origin, then push the branch in Terminal."));
    };
    if branch(repo)? != r.branch || head(repo).as_deref() != Some(oid) || target(repo, &r.branch).as_ref() != Some(destination) {
        return Err(t!("Branch or remote changed. Check git status and push manually."));
    }
    Ok(destination)
}

fn send(r: &Review, id: &str) -> Result<Outcome, Text> {
    if r.method != Method::Sync {
        return push(r, id, id).map_err(ErrorPush::text);
    }
    
    for _ in 0..5 {
        if let Step::Done(outcome) = one_sync(r, id)? {
            
            if !matches!(outcome, Outcome::Conflict(_)) {
                delete_marker(&r.repo);
            }
            return Ok(outcome);
        }
    }
    Err(t!("The remote kept changing. Sync again in Terminal."))
}

enum Step {
    Done(Outcome),
    Retry,
}


fn one_sync(r: &Review, id: &str) -> Result<Step, Text> {
    let repo = &r.repo;
    let destination = check(r, id)?;
    let remote = &destination.remote;
    let ref_ = format!("refs/heads/{}", destination.branch);
    let refs = git(repo, &["ls-remote", "--exit-code", "--heads", "--", remote, &ref_])?;
    match refs.status.code() {
        Some(2) => push(r, id, id).map_err(ErrorPush::text).map(Step::Done), 
        Some(0) => {
            if !git(repo, &["fetch", "--no-tags", "--no-recurse-submodules", "--", remote, &ref_])?.status.success() {
                return Err(t!("Fetch failed. Check remote access, then sync and push in Terminal."));
            }
            let origin = read(repo, &["rev-parse", "--verify", "FETCH_HEAD^{commit}"])?;
            if !refs.stdout.starts_with(format!("{}\t", origin.trim()).as_bytes()) {
                return Ok(Step::Retry);
            }
            check(r, id)?;
            if !read(repo, &["status", "--porcelain=v1", "--untracked-files=no"])?.is_empty() {
                return Err(t!("Tracked changes remain. Save them before syncing and pushing in Terminal."));
            }
            write_marker(repo, origin.trim())?;
            let merge = git(repo, &["merge", "--no-edit", "--no-autostash", "--no-overwrite-ignore", "--ff", origin.trim()])?;
            if !merge.status.success() {
                if let Some(k) = Conflict::read(repo, id, origin.trim())? {
                    return Ok(Step::Done(Outcome::Conflict(Box::new(k))));
                }
                return Err(t!("Merge stopped before push. Check git status and finish the sync in Terminal."));
            }
            let commit = head(repo).ok_or_else(|| t!("Could not verify the merge. Check git log before pushing."))?;
            for parent in [id, origin.trim()] {
                if !git(repo, &["merge-base", "--is-ancestor", parent, &commit])?.status.success() {
                    return Err(t!("The merge could not be verified. Check git log before pushing."));
                }
            }
            push(r, id, &commit).map_err(ErrorPush::text).map(Step::Done)
        }
        _ => Err(t!("Cannot read the remote. Check access, then sync and push in Terminal.")),
    }
}

enum ErrorPush {
    
    Behind,
    Other(Text),
}

impl ErrorPush {
    fn text(self) -> Text {
        match self {
            Self::Behind => t!("Remote has newer commits. Fetch and merge them, then retry the push in Terminal."),
            Self::Other(e) => e,
        }
    }
}

fn push(r: &Review, id: &str, commit: &str) -> Result<Outcome, ErrorPush> {
    let repo = &r.repo;
    let destination = check(r, commit).map_err(ErrorPush::Other)?;
    let remote = &destination.remote;
    let ref_ = format!("refs/heads/{}", destination.branch);
    let refspec = format!("{commit}:{ref_}");
    let push = git(repo, &["push", "--no-follow-tags", "--recurse-submodules=no", "--", remote, &refspec]).map_err(ErrorPush::Other)?;
    if !push.status.success() {
        let error = String::from_utf8_lossy(&push.stderr);
        if error.contains("non-fast-forward") || error.contains("fetch first") {
            return Err(ErrorPush::Behind);
        }
        return Err(ErrorPush::Other(t!("Push was not confirmed. Check remote access and branch protections, then verify the remote before retrying.")));
    }
    Ok(Outcome::Done(t!("Committed {0} and pushed to {1}/{2}.", &id[..8], remote, &destination.branch)))
}

#[cfg(test)]
mod tests;
