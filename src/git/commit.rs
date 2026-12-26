//! Perubahan Git hanya setelah konfirmasi di rincian proyek. Tidak memakai shell,
//! reset, auto-stash, atau force push. Kegagalan setelah commit tidak membatalkannya.
mod konflik;
pub(crate) use konflik::{Aksi, Konflik, Pilihan};
use crate::{language::Teks, t};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Cara {
    Commit,
    Push,
    Sync,
}

impl Cara {
    pub fn judul(self) -> Teks {
        match self {
            Self::Commit => t!("Commit"),
            Self::Push => t!("Commit & Push"),
            Self::Sync => t!("Commit, Sync & Push"),
        }
    }
}

#[derive(Debug)]
pub(crate) enum Hasil {
    Selesai(Teks),
    Konflik(Box<Konflik>),
}

pub(crate) enum Tugas {
    Buat(Vec<bool>, String),
    Atasi(Box<Konflik>, Aksi),
}

type Versi = (u64, u64, i64, i64, i64, i64);

fn versi(path: &Path) -> Option<Versi> {
    fs::symlink_metadata(path).ok().map(|m| (m.ino(), m.len(), m.mtime(), m.mtime_nsec(), m.ctime(), m.ctime_nsec()))
}

#[derive(PartialEq, Eq)]
pub(crate) struct File {
    pub path: String,
    pub status: char,
    // Kenali tulisan baru pada file yang sama selagi dialog terbuka.
    versi: Option<Versi>,
}

#[derive(PartialEq, Eq)]
pub(crate) struct Tujuan {
    pub remote: String,
    pub cabang: String,
    // URL mungkin mengandung kredensial. Jangan tampilkan atau catat di log.
    url: String,
}

#[derive(PartialEq, Eq)]
pub(crate) struct Tinjauan {
    pub repo: PathBuf,
    pub cabang: String,
    pub cara: Cara,
    pub tujuan: Option<Tujuan>,
    pub files: Vec<File>,
    pub staged: bool,
    awal: Option<String>,
    indeks: Vec<u8>,
}

fn git(repo: &Path, args: &[&str]) -> Result<Output, Teks> {
    let mut cmd = Command::new("git");
    for nama in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR", "GIT_OBJECT_DIRECTORY"] {
        cmd.env_remove(nama);
    }
    cmd.current_dir(repo)
        .args(["--literal-pathspecs", "-c", "color.ui=false"])
        .args(args)
        .stdin(Stdio::null())
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_EDITOR", "true")
        .env("GIT_MERGE_AUTOEDIT", "no")
        .env("LC_ALL", "C")
        .output()
        .map_err(|_| t!("Could not start Git. Check the repository and your Git installation."))
}

fn baca(repo: &Path, args: &[&str]) -> Result<String, Teks> {
    let hasil = git(repo, args)?;
    if !hasil.status.success() {
        return Err(t!("Git could not read the repository. Check its status in Terminal."));
    }
    String::from_utf8(hasil.stdout).map_err(|_| t!("Some Git paths cannot be displayed reliably. Review them in Terminal."))
}

fn cabang(repo: &Path) -> Result<String, Teks> {
    baca(repo, &["symbolic-ref", "--quiet", "HEAD"])
        .ok()
        .and_then(|x| x.trim_end().strip_prefix("refs/heads/").map(str::to_owned))
        .ok_or_else(|| t!("Check out a branch before committing. HEAD is detached."))
}

fn head(repo: &Path) -> Option<String> {
    baca(repo, &["rev-parse", "--verify", "HEAD"]).ok().map(|x| x.trim_end().to_owned())
}

fn git_dir(repo: &Path) -> Result<PathBuf, Teks> {
    Ok(PathBuf::from(baca(repo, &["rev-parse", "--absolute-git-dir"])?.trim_end()))
}

/// Penanda sync Togok di dalam folder Git. Isinya commit remote yang sedang digabung.
fn penanda(repo: &Path) -> Result<PathBuf, Teks> {
    Ok(git_dir(repo)?.join("togok-sync"))
}

fn tulis_penanda(repo: &Path, asal: &str) -> Result<(), Teks> {
    fs::write(penanda(repo)?, asal).map_err(|_| t!("Could not record the sync. Check git status in Terminal."))
}

fn hapus_penanda(repo: &Path) {
    if let Ok(p) = penanda(repo) {
        let _ = fs::remove_file(p);
    }
}

/// Sync Togok yang belum selesai: penanda masih ada dan merge masih berjalan.
/// Penanda basi (merge sudah selesai atau dibatalkan di luar Togok) dihapus.
pub(crate) fn sync_tertunda(repo: &Path) -> Result<Option<Konflik>, Teks> {
    let Ok(penanda) = penanda(repo) else { return Ok(None) };
    if !penanda.try_exists().unwrap_or(false) {
        return Ok(None);
    }
    let Ok(isi) = fs::read_to_string(&penanda) else { return Ok(None) };
    let asal = isi.trim().to_owned();
    let berjalan = baca(repo, &["rev-parse", "--verify", "MERGE_HEAD"]).ok().map(|s| s.trim().to_owned());
    if berjalan.as_deref() != Some(asal.as_str()) {
        hapus_penanda(repo);
        return Ok(None);
    }
    let Some(lokal) = head(repo) else { return Ok(None) };
    Konflik::baca(repo, &lokal, &asal)
}

/// Tinjauan minimal untuk melanjutkan sync yang terputus. Tidak membuat commit baru,
/// jadi daftar file kosong dan snapshot indeks tidak dipakai.
pub(crate) fn tinjau_sinkron(repo: &Path) -> Result<Tinjauan, Teks> {
    let cabang = cabang(repo)?;
    let tujuan = tujuan(repo, &cabang);
    Ok(Tinjauan { repo: repo.to_owned(), cabang, cara: Cara::Sync, tujuan, files: vec![], staged: false, awal: head(repo), indeks: vec![] })
}

fn tujuan(repo: &Path, branch: &str) -> Option<Tujuan> {
    let konfigurasi = |key: &str| baca(repo, &["config", "--get", &format!("branch.{branch}.{key}")]).ok().map(|s| s.trim_end().to_owned());
    let upstream = konfigurasi("remote").unwrap_or_else(|| "origin".to_owned());
    let remote = konfigurasi("pushRemote")
        .or_else(|| baca(repo, &["config", "--get", "remote.pushDefault"]).ok().map(|s| s.trim_end().to_owned()))
        .unwrap_or_else(|| upstream.clone());
    let cabang = match konfigurasi("merge") {
        _ if remote != upstream => branch.to_owned(),
        Some(refname) => refname.strip_prefix("refs/heads/")?.to_owned(),
        None => branch.to_owned(),
    };
    if remote == "."
        || remote.starts_with('-')
        || remote.chars().any(char::is_control)
        || !baca(repo, &["remote"]).ok()?.lines().any(|n| n == remote)
        || !git(repo, &["check-ref-format", &format!("refs/heads/{cabang}")]).ok()?.status.success()
    {
        return None;
    }
    let url = baca(repo, &["remote", "get-url", "--push", "--all", &remote]).ok()?;
    let mirror = git(repo, &["config", "--bool", "--get", &format!("remote.{remote}.mirror")]).ok()?;
    if !(mirror.status.code() == Some(1) || mirror.stdout == b"false\n")
        || url.lines().count() != 1
        || url != baca(repo, &["remote", "get-url", &remote]).ok()?
    {
        return None;
    }
    Some(Tujuan { remote, cabang, url })
}

/// Pratinjau memakai format NUL agar spasi, tab dan baris baru tidak memecah path.
/// Rename menjadi pasangan hapus/tambah. Jika ada staging, hanya indeks yang di-commit.
pub(crate) fn tinjau(repo: &Path, cara: Cara) -> Result<Tinjauan, Teks> {
    let root = baca(repo, &["rev-parse", "--show-toplevel"])?;
    if root.strip_suffix('\n').map(Path::new) != Some(repo) || fs::canonicalize(repo).ok().as_deref() != Some(repo) {
        return Err(t!("The repository location changed. Scan again."));
    }
    let dir = baca(repo, &["rev-parse", "--absolute-git-dir"])?;
    let dir = Path::new(dir.strip_suffix('\n').unwrap_or(&dir));
    for nama in ["MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD", "rebase-apply", "rebase-merge", "sequencer", "index.lock"] {
        if dir.join(nama).try_exists().unwrap_or(true) {
            return Err(t!("Another Git operation is in progress. Finish it before committing."));
        }
    }
    let cabang = cabang(repo)?;
    let awal = head(repo);
    let tujuan = if cara == Cara::Commit { None } else { tujuan(repo, &cabang) };
    let status = baca(repo, &["status", "--porcelain=v1", "--no-renames", "--untracked-files=all", "-z"])?;
    let mut files = Vec::new();
    let mut staged = false;
    for baris in status.split_terminator('\0') {
        let Some(path) = baris.get(3..) else {
            return Err(t!("Unexpected Git status. Check the repository in Terminal."));
        };
        let (x, y) = (baris.as_bytes()[0] as char, baris.as_bytes()[1] as char);
        if matches!((x, y), ('U', _) | (_, 'U') | ('A', 'A') | ('D', 'D')) {
            return Err(t!("Resolve existing conflicts before creating a commit."));
        }
        let di_indeks = !matches!(x, ' ' | '?');
        if di_indeks && !staged {
            files.clear();
            staged = true;
        }
        if staged != di_indeks {
            continue;
        }
        let versi = if staged {
            None
        } else {
            versi(&repo.join(path))
        };
        files.push(File { path: path.to_owned(), status: if staged { x } else { y }, versi });
    }
    if files.is_empty() {
        return Err(t!("Nothing to commit. The working tree is clean."));
    }
    let indeks = git(repo, &["diff", "--cached", "--raw", "--no-abbrev", "--no-renames", "-z"])?;
    if !indeks.status.success() {
        return Err(t!("Could not verify the Git index."));
    }
    Ok(Tinjauan { repo: repo.to_owned(), cara, cabang, tujuan, files, staged, awal, indeks: indeks.stdout })
}

pub(crate) fn jalankan(r: &Tinjauan, tugas: Tugas) -> Result<Hasil, Teks> {
    match tugas {
        Tugas::Buat(pilih, pesan) => buat(r, &pilih, &pesan),
        Tugas::Atasi(k, aksi) => k.jalankan(r, aksi),
    }
}

fn buat(r: &Tinjauan, pilih: &[bool], pesan: &str) -> Result<Hasil, Teks> {
    let pesan = pesan.trim();
    if pesan.is_empty() || pesan.contains('\0') {
        return Err(t!("Enter a commit message."));
    }
    if pilih.len() != r.files.len() || !pilih.contains(&true) || (r.staged && pilih.contains(&false)) {
        return Err(t!("Review the files to include before committing."));
    }
    let repo = &r.repo;
    if tinjau(repo, r.cara)? != *r {
        return Err(t!("The branch, destination or files changed. Review the new list before committing."));
    }
    let mut paths: Vec<_> = r.files.iter().zip(pilih).filter(|(_, ya)| **ya).map(|(f, _)| f.path.as_str()).collect();
    paths.sort();
    let sesuai = |s: &str| {
        let mut aktual: Vec<_> = s.split_terminator('\0').collect();
        aktual.sort();
        aktual == paths
    };
    if !r.staged {
        let mut args = vec!["add", "-A", "--"];
        args.extend_from_slice(&paths);
        if !git(repo, &args)?.status.success() {
            return Err(t!("Git could not stage the chosen files. Check git status before retrying."));
        }
        let daftar = baca(repo, &["diff", "--cached", "--name-only", "--no-renames", "-z"])?;
        if !sesuai(&daftar) || head(repo) != r.awal || cabang(repo)? != r.cabang {
            return Err(t!("The staged files or branch changed. No commit was requested. Review git status."));
        }
    }
    let hasil = git(repo, &["commit", "-m", pesan])?;
    if !hasil.status.success() {
        return Err(t!("Commit failed. Check your Git identity, signing and hooks. Review the staged files before retrying."));
    }
    let Some(id) = head(repo).filter(|id| Some(id) != r.awal.as_ref()) else {
        return Err(t!("Git reported success but the commit could not be verified. Check git log before retrying. Nothing was pushed."));
    };
    let pendek = &id[..8];
    if r.cara == Cara::Commit {
        return Ok(Hasil::Selesai(t!("Committed {0} on {1}.", pendek, &r.cabang)));
    }
    // Jangan ikut mengirim file tambahan dari hook atau proses Git lain.
    let isi = baca(repo, &["diff-tree", "--root", "--no-commit-id", "--name-only", "-r", "--no-renames", "-z", &id]);
    if !isi.is_ok_and(|s| sesuai(&s)) {
        return Err(t!("Local commit {0} kept. Its files could not be matched to the preview. Review git show before pushing.", pendek));
    }
    kirim(r, &id).map_err(|e| t!("Local commit {0} kept. {1}", pendek, e))
}

fn periksa<'a>(r: &'a Tinjauan, oid: &str) -> Result<&'a Tujuan, Teks> {
    let repo = &r.repo;
    let Some(tuju) = &r.tujuan else {
        return Err(t!("No single push destination. Configure an upstream or origin, then push the branch in Terminal."));
    };
    if cabang(repo)? != r.cabang || head(repo).as_deref() != Some(oid) || tujuan(repo, &r.cabang).as_ref() != Some(tuju) {
        return Err(t!("Branch or remote changed. Check git status and push manually."));
    }
    Ok(tuju)
}

fn kirim(r: &Tinjauan, id: &str) -> Result<Hasil, Teks> {
    if r.cara != Cara::Sync {
        return push(r, id, id).map_err(GalatPush::teks);
    }
    // Remote boleh berubah lagi sebelum push: ulangi sync, tanpa force push.
    for _ in 0..5 {
        if let Kembali::Selesai(hasil) = satu_sync(r, id)? {
            // Konflik masih berjalan: penanda tetap ada agar bisa dilanjutkan setelah dibuka lagi.
            if !matches!(hasil, Hasil::Konflik(_)) {
                hapus_penanda(&r.repo);
            }
            return Ok(hasil);
        }
    }
    Err(t!("The remote kept changing. Sync again in Terminal."))
}

enum Kembali {
    Selesai(Hasil),
    Ulangi,
}

/// Satu putaran sync: ambil remote, gabung, lalu push.
fn satu_sync(r: &Tinjauan, id: &str) -> Result<Kembali, Teks> {
    let repo = &r.repo;
    let tuju = periksa(r, id)?;
    let remote = &tuju.remote;
    let acuan = format!("refs/heads/{}", tuju.cabang);
    let refs = git(repo, &["ls-remote", "--exit-code", "--heads", "--", remote, &acuan])?;
    match refs.status.code() {
        Some(2) => push(r, id, id).map_err(GalatPush::teks).map(Kembali::Selesai), // cabang pertama di remote ini
        Some(0) => {
            if !git(repo, &["fetch", "--no-tags", "--no-recurse-submodules", "--", remote, &acuan])?.status.success() {
                return Err(t!("Fetch failed. Check remote access, then sync and push in Terminal."));
            }
            let asal = baca(repo, &["rev-parse", "--verify", "FETCH_HEAD^{commit}"])?;
            if !refs.stdout.starts_with(format!("{}\t", asal.trim()).as_bytes()) {
                return Ok(Kembali::Ulangi);
            }
            periksa(r, id)?;
            if !baca(repo, &["status", "--porcelain=v1", "--untracked-files=no"])?.is_empty() {
                return Err(t!("Tracked changes remain. Save them before syncing and pushing in Terminal."));
            }
            tulis_penanda(repo, asal.trim())?;
            let merge = git(repo, &["merge", "--no-edit", "--no-autostash", "--no-overwrite-ignore", "--ff", asal.trim()])?;
            if !merge.status.success() {
                if let Some(k) = Konflik::baca(repo, id, asal.trim())? {
                    return Ok(Kembali::Selesai(Hasil::Konflik(Box::new(k))));
                }
                return Err(t!("Merge stopped before push. Check git status and finish the sync in Terminal."));
            }
            let commit = head(repo).ok_or_else(|| t!("Could not verify the merge. Check git log before pushing."))?;
            for induk in [id, asal.trim()] {
                if !git(repo, &["merge-base", "--is-ancestor", induk, &commit])?.status.success() {
                    return Err(t!("The merge could not be verified. Check git log before pushing."));
                }
            }
            push(r, id, &commit).map_err(GalatPush::teks).map(Kembali::Selesai)
        }
        _ => Err(t!("Cannot read the remote. Check access, then sync and push in Terminal.")),
    }
}

enum GalatPush {
    /// Remote maju lagi sebelum push; sync diulang oleh pemanggil.
    Ketinggalan,
    Lain(Teks),
}

impl GalatPush {
    fn teks(self) -> Teks {
        match self {
            Self::Ketinggalan => t!("Remote has newer commits. Fetch and merge them, then retry the push in Terminal."),
            Self::Lain(e) => e,
        }
    }
}

fn push(r: &Tinjauan, id: &str, commit: &str) -> Result<Hasil, GalatPush> {
    let repo = &r.repo;
    let tuju = periksa(r, commit).map_err(GalatPush::Lain)?;
    let remote = &tuju.remote;
    let acuan = format!("refs/heads/{}", tuju.cabang);
    let refspec = format!("{commit}:{acuan}");
    let push = git(repo, &["push", "--no-follow-tags", "--recurse-submodules=no", "--", remote, &refspec]).map_err(GalatPush::Lain)?;
    if !push.status.success() {
        let galat = String::from_utf8_lossy(&push.stderr);
        if galat.contains("non-fast-forward") || galat.contains("fetch first") {
            return Err(GalatPush::Ketinggalan);
        }
        return Err(GalatPush::Lain(t!("Push was not confirmed. Check remote access and branch protections, then verify the remote before retrying.")));
    }
    Ok(Hasil::Selesai(t!("Committed {0} and pushed to {1}/{2}.", &id[..8], remote, &tuju.cabang)))
}

#[cfg(test)]
mod tests;
