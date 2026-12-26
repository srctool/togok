//! Pemeriksaan Git hanya membaca. Aksi yang dikonfirmasi pengguna ada di modul commit.
pub(crate) mod commit;
use crate::language::Teks;
use crate::rules::Config;
use crate::t;
use crate::util::*;
use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Diabaikan,
    Terlacak,
    BelumDiabaikan,
    TanpaGit,
}

fn git(folder: &Path, args: &[&str]) -> (i32, String) {
    let f = folder.to_string_lossy();
    run("git", ["-C", &f].into_iter().chain(args.iter().copied()), 60)
}

pub fn status(folder: &Path) -> Status {
    let (Some(induk), n) = (folder.parent(), nama(folder)) else { return Status::Terlacak };
    let (kode, k) = git(induk, &["rev-parse", "--is-inside-work-tree"]);
    if kode == 127 {
        return Status::Terlacak; // git tidak bisa ditanya: anggap tidak boleh disentuh
    }
    if kode != 0 || k.trim() != "true" {
        return Status::TanpaGit;
    }
    let (kode, k) = git(induk, &["ls-files", "-z", "--", &n]);
    if kode != 0 || !k.is_empty() {
        return Status::Terlacak;
    }
    if git(induk, &["check-ignore", "-q", "--", &n]).0 == 0 { Status::Diabaikan } else { Status::BelumDiabaikan }
}

/// Waktu commit terbaru di semua branch, 0 jika belum ada.
pub fn commit_terakhir(repo: &Path) -> i64 {
    git(repo, &["log", "-1", "--all", "--format=%ct"]).1.trim().parse().unwrap_or(0)
}

/// Isi yang di-ignore git tetapi pasti bisa dibuat ulang; selain ini dianggap data lokal.
static ABAI_WAJAR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(^|/)(\.DS_Store|\.idea/?|\.vscode/?|[^/]+\.(iml|log|tsbuildinfo|pyc)|__pycache__/?|local\.properties|\.flutter-plugins(-dependencies)?|flutter_export_environment\.sh|Generated\.xcconfig|ephemeral/?|GeneratedPluginRegistrant\.[a-z]+|next-env\.d\.ts|gradlew(\.bat)?|gradle-wrapper\.jar|\.packages)$",
    )
    .expect("regex tetap")
});

/// Alasan sebuah repo belum punya salinan lengkap di remote. Kosong berarti bersih.
pub fn masalah(repo: &Path, cfg: &Config) -> Vec<Teks> {
    let mut m = Vec::new();
    let mut gagal = false;
    let mut g = |args: &[&str]| {
        let (kode, k) = git(repo, args);
        gagal |= kode != 0;
        k
    };
    let (kode_remote, remote) = git(repo, &["remote"]);
    let ubah = g(&["status", "--porcelain"]).lines().count();
    // --all juga memuat HEAD yang terlepas dari branch, di repo ini dan worktree-nya; dari refs/ cukup heads
    let commit = g(&["rev-list", "--count", "--exclude=refs/[!h]*", "--all", "--not", "--remotes"]).trim().parse::<usize>().unwrap_or(0);
    let stash = g(&["stash", "list", "--format=%H"]).lines().count();
    let abai = g(&["ls-files", "-o", "-i", "--exclude-standard", "--directory", "-z"]);
    if gagal || kode_remote != 0 {
        m.push(t!("git could not check this repository"));
    }
    if kode_remote == 0 && remote.trim().is_empty() {
        m.push(t!("no remote"));
    }
    if ubah > 0 {
        m.push(t!("uncommitted changes: {0}", ubah));
    }
    if commit > 0 {
        m.push(t!("unpushed commits: {0}", commit));
    }
    if stash > 0 {
        m.push(t!("Git stashes: {0}", stash));
    }
    let mut lokal: Vec<&str> = abai
        .split('\0')
        .filter(|x| !x.is_empty() && !ABAI_WAJAR.is_match(x))
        .filter(|x| cfg.aturan.artefak_untuk(&repo.join(x.trim_end_matches('/'))).is_none())
        .collect();
    if !lokal.is_empty() {
        lokal.sort_by_key(|x| !x.contains(".env")); // yang paling sensitif disebut dulu
        let contoh = lokal.iter().take(3).map(|p| p.escape_debug().to_string()).collect::<Vec<_>>().join(", ");
        m.push(t!("Git-ignored local files or folders ({0}): {1}", lokal.len(), contoh));
    }
    m
}
