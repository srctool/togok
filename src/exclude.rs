//! Daftar Exclude: folder dan file pilihan pengguna yang tidak dipindai dan tidak pernah dipindah.
//!
//! Disimpan di file `exclude` dalam profil aktif, satu path per baris. Baris kosong dan baris `#` dibiarkan.
//! File yang tidak bisa dibaca dianggap kesalahan, bukan daftar kosong.
use crate::language::Teks;
use crate::t;
use crate::util::*;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{PoisonError, RwLock};

struct Isi {
    /// Seperti yang dipilih pengguna.
    path: PathBuf,
    /// Tanpa symlink.
    asli: PathBuf,
}

pub struct Kecuali {
    home: PathBuf,
    file: PathBuf,
    isi: RwLock<Vec<Isi>>,
}

impl Kecuali {
    pub fn muat(home: &Path) -> Result<Self, String> {
        let k = Self { home: home.to_path_buf(), file: home.join(crate::channel::DATA_DIR).join("exclude"), isi: RwLock::default() };
        k.baca_ulang()?;
        Ok(k)
    }

    fn teks(&self) -> Result<String, String> {
        match fs::read_to_string(&self.file) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
            r => r.map_err(|e| format!("{}: {e}", self.file.display())),
        }
    }

    /// None untuk baris kosong atau catatan.
    fn urai(&self, baris: &str) -> Option<Result<PathBuf, String>> {
        if baris.trim().is_empty() || baris.starts_with('#') {
            return None;
        }
        let p = baris.strip_prefix("~/").map_or_else(|| PathBuf::from(baris), |x| self.home.join(x));
        let sah = p.is_absolute() && !ada_titik_dua(&p);
        Some(if sah { Ok(p) } else { Err(t!("{0}: the path must start with ~/ or /: {1}", self.file.display().to_string(), baris).to_string()) })
    }

    /// Isi file bisa saja diubah dari jendela lain atau dengan editor.
    pub fn baca_ulang(&self) -> Result<(), String> {
        let baru = self.teks()?.lines().filter_map(|b| self.urai(b)).collect::<Result<Vec<_>, _>>()?;
        *self.isi.write().unwrap_or_else(PoisonError::into_inner) = baru.into_iter().map(|path| Isi { asli: nyata(&path), path }).collect();
        Ok(())
    }

    fn tulis(&self, teks: &str) -> Result<(), Teks> {
        let simpan = || {
            fs::create_dir_all(self.file.parent().unwrap_or(&self.home))?;
            let tmp = self.file.with_extension("tmp");
            fs::write(&tmp, teks)?;
            fs::rename(tmp, &self.file)
        };
        simpan().map_err(|e: io::Error| t!("could not save the list: {0}", e.to_string()))?;
        self.baca_ulang().map_err(Teks::from)
    }

    pub fn daftar(&self) -> Vec<PathBuf> {
        self.isi.read().unwrap_or_else(PoisonError::into_inner).iter().map(|i| i.path.clone()).collect()
    }

    pub fn tambah(&self, p: &Path) -> Result<(), Teks> {
        let tulisan = match p.strip_prefix(&self.home) {
            Ok(x) => Path::new("~").join(x),
            Err(_) => p.to_path_buf(),
        };
        let Some(tulisan) = tulisan.to_str().filter(|s| !s.contains(['\n', '\r']) && p.is_absolute() && !ada_titik_dua(p)) else {
            return Err(t!("{0} cannot be excluded: its name is not supported", p.display().to_string()));
        };
        if di_dalam(&self.home, &nyata(p)) {
            return Err(t!("{0} cannot be excluded: nothing would be left to scan", p.display().to_string()));
        }
        let mut teks = self.teks()?;
        if teks.lines().filter_map(|b| self.urai(b)).flatten().any(|x| nyata(&x) == nyata(p)) {
            return Err(t!("{0} is already on the list", tulisan));
        }
        if !teks.is_empty() && !teks.ends_with('\n') {
            teks.push('\n');
        }
        self.tulis(&format!("{teks}{tulisan}\n"))
    }

    pub fn hapus(&self, p: &Path) -> Result<(), Teks> {
        let sisa: String = self.teks()?.lines().filter(|b| !matches!(self.urai(b), Some(Ok(x)) if x == p)).flat_map(|b| [b, "\n"]).collect();
        self.tulis(&sisa)
    }

    /// True jika folder ini tidak perlu dimasuki. Murah, untuk dipakai saat menjelajah.
    pub fn memuat(&self, p: &Path) -> bool {
        self.isi.read().unwrap_or_else(PoisonError::into_inner).iter().any(|i| di_dalam(p, &i.path) || di_dalam(p, &i.asli))
    }

    /// Alasan path ini harus dibiarkan: ada di daftar, di dalam salah satunya, atau memuat salah satunya.
    pub fn alasan(&self, p: &Path) -> Option<Teks> {
        let asli = nyata(p);
        if self.memuat(p) || self.memuat(&asli) {
            return Some(t!("ignored, on your Exclude list"));
        }
        let isi = self.isi.read().unwrap_or_else(PoisonError::into_inner);
        let di_sini = isi.iter().find(|i| (di_dalam(&i.path, p) || di_dalam(&i.asli, &asli)) && fs::symlink_metadata(&i.path).is_ok())?;
        let n = di_sini.path.strip_prefix(&self.home).map_or_else(|_| di_sini.path.display().to_string(), |x| format!("~/{}", x.display()));
        Some(t!("contains an ignored folder: {0}", n))
    }
}
