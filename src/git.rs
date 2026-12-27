
pub(crate) mod commit;
use crate::language::Text;
use crate::rules::Config;
use crate::t;
use crate::util::*;
use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Ignored,
    Tracked,
    PendingIgnored,
    WithoutGit,
}

fn git(folder: &Path, args: &[&str]) -> (i32, String) {
    let f = folder.to_string_lossy();
    run("git", ["-C", &f].into_iter().chain(args.iter().copied()), 60)
}

pub fn status(folder: &Path) -> Status {
    let (Some(parent), n) = (folder.parent(), name(folder)) else { return Status::Tracked };
    let (code, k) = git(parent, &["rev-parse", "--is-inside-work-tree"]);
    if code == 127 {
        return Status::Tracked; 
    }
    if code != 0 || k.trim() != "true" {
        return Status::WithoutGit;
    }
    let (code, k) = git(parent, &["ls-files", "-z", "--", &n]);
    if code != 0 || !k.is_empty() {
        return Status::Tracked;
    }
    if git(parent, &["check-ignore", "-q", "--", &n]).0 == 0 { Status::Ignored } else { Status::PendingIgnored }
}


pub fn commit_last(repo: &Path) -> i64 {
    git(repo, &["log", "-1", "--all", "--format=%ct"]).1.trim().parse().unwrap_or(0)
}


static IGNORE_NORMAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(^|/)(\.DS_Store|\.idea/?|\.vscode/?|[^/]+\.(iml|log|tsbuildinfo|pyc)|__pycache__/?|local\.properties|\.flutter-plugins(-dependencies)?|flutter_export_environment\.sh|Generated\.xcconfig|ephemeral/?|GeneratedPluginRegistrant\.[a-z]+|next-env\.d\.ts|gradlew(\.bat)?|gradle-wrapper\.jar|\.packages)$",
    )
    .expect("regex tetap")
});


pub fn problem(repo: &Path, cfg: &Config) -> Vec<Text> {
    let mut m = Vec::new();
    let mut failed = false;
    let mut g = |args: &[&str]| {
        let (code, k) = git(repo, args);
        failed |= code != 0;
        k
    };
    let (code_remote, remote) = git(repo, &["remote"]);
    let change = g(&["status", "--porcelain"]).lines().count();
    
    let commit = g(&["rev-list", "--count", "--exclude=refs/[!h]*", "--all", "--not", "--remotes"]).trim().parse::<usize>().unwrap_or(0);
    let stash = g(&["stash", "list", "--format=%H"]).lines().count();
    let ignore = g(&["ls-files", "-o", "-i", "--exclude-standard", "--directory", "-z"]);
    if failed || code_remote != 0 {
        m.push(t!("git could not check this repository"));
    }
    if code_remote == 0 && remote.trim().is_empty() {
        m.push(t!("no remote"));
    }
    if change > 0 {
        m.push(t!("uncommitted changes: {0}", change));
    }
    if commit > 0 {
        m.push(t!("unpushed commits: {0}", commit));
    }
    if stash > 0 {
        m.push(t!("Git stashes: {0}", stash));
    }
    let mut local: Vec<&str> = ignore
        .split('\0')
        .filter(|x| !x.is_empty() && !IGNORE_NORMAL.is_match(x))
        .filter(|x| cfg.rule.artifact_for(&repo.join(x.trim_end_matches('/'))).is_none())
        .collect();
    if !local.is_empty() {
        local.sort_by_key(|x| !x.contains(".env")); 
        let example = local.iter().take(3).map(|p| p.escape_debug().to_string()).collect::<Vec<_>>().join(", ");
        m.push(t!("Git-ignored local files or folders ({0}): {1}", local.len(), example));
    }
    m
}
