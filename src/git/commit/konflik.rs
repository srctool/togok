//! Hanya menangani merge yang dimulai oleh tindakan Sync ini.
use super::*;
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pilihan {
    Lokal,
    Remote,
    Edit,
}

#[derive(Clone, Copy)]
pub(crate) enum Aksi {
    Pilih(usize, Pilihan),
    Editor(usize),
    Lanjut,
    Batal,
}

#[derive(Clone)]
#[derive(Debug)]
pub(crate) struct Bentrok {
    pub path: String,
    pub lokal: bool,
    pub remote: bool,
    pub pilihan: Option<Pilihan>,
    versi: Option<Versi>,
}

impl Bentrok {
    pub fn hapus(&self, pilihan: Pilihan) -> bool {
        matches!(pilihan, Pilihan::Lokal) && !self.lokal || matches!(pilihan, Pilihan::Remote) && !self.remote
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Konflik {
    lokal: String,
    asal: String,
    indeks: Arc<str>,
    pub files: Vec<Bentrok>,
    pub galat: Option<Teks>,
}

fn indeks(repo: &Path) -> Result<String, Teks> {
    baca(repo, &["ls-files", "--stage", "-z"])
}

fn periksa_merge(repo: &Path, asal: &str) -> Result<(), Teks> {
    if baca(repo, &["rev-parse", "--verify", "MERGE_HEAD"])?.trim() != asal {
        return Err(t!("The merge changed. Check git status in Terminal."));
    }
    Ok(())
}

// Jangan mengikuti symlink atau membuka folder sebagai dokumen.
fn dokumen(repo: &Path, path: &str) -> Result<PathBuf, Teks> {
    let p = repo.join(path);
    if p.starts_with(repo) && p.canonicalize().ok().as_ref() == Some(&p) && p.is_file() {
        Ok(p)
    } else {
        Err(t!("Expected a regular file in this repository. Review it in Terminal."))
    }
}

fn penanda(isi: &[u8], ukuran: usize) -> bool {
    if isi.contains(&0) {
        return false;
    }
    isi.split(|&b| b == b'\n').any(|baris| {
        let Some(&awal @ (b'<' | b'|' | b'=' | b'>')) = baris.first() else { return false };
        let n = baris.iter().take_while(|&&b| b == awal).count();
        (n >= 7 || n == ukuran) && baris.get(n).is_none_or(u8::is_ascii_whitespace)
    })
}

fn periksa_isi(repo: &Path, path: &str, isi: &[u8]) -> Result<(), Teks> {
    let attr = baca(repo, &["check-attr", "-z", "conflict-marker-size", "--", path])?;
    let ukuran = attr.split_terminator('\0').last().and_then(|s| s.parse().ok()).unwrap_or(7);
    if penanda(isi, ukuran) {
        return Err(t!("Conflict markers remain. Remove them, save the file and choose Use Edited File."));
    }
    Ok(())
}

impl Konflik {
    pub(super) fn baca(repo: &Path, lokal: &str, asal: &str) -> Result<Option<Self>, Teks> {
        let indeks = indeks(repo)?;
        let mut daftar = BTreeMap::new();
        for baris in indeks.split_terminator('\0') {
            let Some((meta, path)) = baris.split_once('\t') else { return Err(t!("Cannot read the Git index.")) };
            if meta.ends_with(" 0") { continue; }
            if !meta.starts_with("100") {
                return Err(t!("Resolve links or submodules in Terminal before pushing."));
            }
            let f = daftar.entry(path.to_owned()).or_insert_with(|| Bentrok {
                path: path.to_owned(), lokal: false, remote: false, pilihan: None, versi: versi(&repo.join(path)),
            });
            f.lokal |= meta.ends_with(" 2");
            f.remote |= meta.ends_with(" 3");
        }
        if daftar.is_empty() { return Ok(None); }
        periksa_merge(repo, asal)?;
        Ok(Some(Self { lokal: lokal.to_owned(), asal: asal.to_owned(), indeks: indeks.into(), files: daftar.into_values().collect(), galat: None }))
    }

    pub fn siap(&self) -> bool {
        !self.files.is_empty() && self.files.iter().all(|f| f.pilihan.is_some())
    }

    fn periksa(&self, r: &Tinjauan) -> Result<(), Teks> {
        periksa(r, &self.lokal)?;
        periksa_merge(&r.repo, &self.asal)?;
        if indeks(&r.repo)? != *self.indeks {
            return Err(t!("Staged files changed outside Togok. Check git status and finish the merge in Terminal."));
        }
        Ok(())
    }

    pub(super) fn jalankan(mut self: Box<Self>, r: &Tinjauan, aksi: Aksi) -> Result<Hasil, Teks> {
        // Batal boleh setelah resolusi dikerjakan: resolusi itu bagian dari sync yang dibatalkan.
        if matches!(aksi, Aksi::Batal) {
            return self.batal(r);
        }
        self.galat = None;
        self.periksa(r)?;
        let repo = &r.repo;
        let hasil = match aksi {
            Aksi::Pilih(i, pilihan) => self.pilih(repo, i, pilihan),
            Aksi::Editor(i) => {
                let f = self.files.get(i).ok_or_else(|| t!("Unknown conflict."))?;
                let p = dokumen(repo, &f.path)?;
                if Command::new("/usr/bin/open").arg("-t").arg(p).status().is_ok_and(|s| s.success()) {
                    Ok(())
                } else {
                    Err(t!("Could not open the text editor. Edit the file manually, then choose Use Edited File."))
                }
            }
            Aksi::Lanjut => match self.verifikasi(repo) {
                Ok(()) => {
                    return self.lanjut(r).map_err(|e| t!("Local commit {0} kept. {1}", &self.lokal[..8], e))
                }
                Err(e) => Err(e),
            },
            // Batal sudah ditangani di awal jalankan.
            Aksi::Batal => Ok(()),
        };
        self.galat = hasil.err();
        Ok(Hasil::Konflik(self))
    }

    /// Kembali ke keadaan sebelum sync: commit lokal dan perubahan lain tetap utuh.
    /// merge --abort adalah mekanisme Git sendiri untuk mengembalikan worktree dan
    /// indeks ke keadaan sebelum merge ini dimulai.
    fn batal(self, r: &Tinjauan) -> Result<Hasil, Teks> {
        let repo = &r.repo;
        periksa_merge(repo, &self.asal)?;
        if !git(repo, &["merge", "--abort"])?.status.success() {
            return Err(t!("The merge could not be aborted. Check git status in Terminal."));
        }
        if head(repo).as_deref() != Some(self.lokal.as_str()) || !baca(repo, &["ls-files", "-u", "-z"])?.is_empty() {
            return Err(t!("The abort could not be verified. Check git status in Terminal."));
        }
        hapus_penanda(repo);
        Ok(Hasil::Selesai(t!("Sync aborted. Your commit is kept. Nothing was pushed.")))
    }

    fn pilih(&mut self, repo: &Path, i: usize, pilihan: Pilihan) -> Result<(), Teks> {
        let f = self.files.get_mut(i).ok_or_else(|| t!("Unknown conflict."))?;
        let path = f.path.as_str();
        let p = dokumen(repo, path)?;
        if pilihan != Pilihan::Edit && (f.pilihan.is_some() || f.versi.is_none() || versi(&p) != f.versi) {
            return Err(t!("The file changed. Review your edits before choosing Use Edited File."));
        }
        if f.hapus(pilihan) {
            if !git(repo, &["rm", "--", path])?.status.success() {
                return Err(t!("Git could not remove this file. Check git status in Terminal."));
            }
        } else {
            if pilihan != Pilihan::Edit {
                let sisi = if pilihan == Pilihan::Lokal { "--ours" } else { "--theirs" };
                if !git(repo, &["checkout", sisi, "--", path])?.status.success() {
                    return Err(t!("Git could not restore this version. Check git status in Terminal."));
                }
                f.versi = versi(&p);
            }
            let isi = fs::read(&p).map_err(|_| t!("Could not read the file. Check its permissions."))?;
            periksa_isi(repo, path, &isi)?;
            if !git(repo, &["add", "--", path])?.status.success() {
                return Err(t!("Could not stage this resolution. Check git status in Terminal."));
            }
        }
        // Hanya entri yang dipilih boleh berubah, termasuk saat filter Git aktif.
        let baru = indeks(repo)?;
        let lain = |s: &&str| s.split_once('\t').is_none_or(|(_, nama)| nama != path);
        if !self.indeks.split_terminator('\0').filter(lain).eq(baru.split_terminator('\0').filter(lain)) {
            return Err(t!("Other staged files changed. Finish the merge in Terminal."));
        }
        self.indeks = baru.into();
        f.versi = versi(&p);
        f.pilihan = Some(pilihan);
        Self::cek_file(repo, f).inspect_err(|_| f.pilihan = None)
    }

    fn cek_file(repo: &Path, f: &Bentrok) -> Result<(), Teks> {
        let p = repo.join(&f.path);
        if f.pilihan.is_some_and(|a| f.hapus(a)) {
            if !p.try_exists().unwrap_or(true) { return Ok(()); }
        } else if versi(&p) == f.versi && f.versi.is_some() {
            let blob = git(repo, &["cat-file", "blob", &format!(":0:{}", f.path)])?;
            if blob.status.success() { return periksa_isi(repo, &f.path, &blob.stdout); }
        }
        Err(t!("A resolved file changed. Review the file and choose Use Edited File again."))
    }

    fn verifikasi(&mut self, repo: &Path) -> Result<(), Teks> {
        if !self.siap() || !baca(repo, &["ls-files", "-u", "-z"])?.is_empty() {
            return Err(t!("Resolve every conflict before continuing."));
        }
        for f in &mut self.files {
            if let Err(e) = Self::cek_file(repo, f) {
                f.pilihan = None;
                return Err(e);
            }
        }
        if !git(repo, &["diff", "--quiet", "--"])?.status.success() {
            return Err(t!("Unstaged changes remain. Review them in Terminal before continuing."));
        }
        Ok(())
    }

    fn lanjut(&self, r: &Tinjauan) -> Result<Hasil, Teks> {
        let repo = &r.repo;
        self.periksa(r)?;
        let tree = baca(repo, &["write-tree"])?;
        if !git(repo, &["commit", "--no-edit"])?.status.success() {
            return Err(t!("Merge commit failed. Check git status, signing and hooks, then finish in Terminal."));
        }
        let id = head(repo).ok_or_else(|| t!("Check the merge commit in Terminal before pushing."))?;
        let detail = baca(repo, &["show", "-s", "--format=%T %P", &id])?;
        if detail.trim() != format!("{} {} {}", tree.trim(), self.lokal, self.asal) {
            return Err(t!("The merge differs from your reviewed changes. Check git show before pushing."));
        }
        push(r, &self.lokal, &id).map_err(GalatPush::teks)
    }
}
