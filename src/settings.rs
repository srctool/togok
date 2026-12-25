//! Pengaturan yang diubah dari halaman Settings, disimpan di `~/.togok/settings.json`.
//! Terpisah dari `config.toml`, yang ditulis tangan dan tidak pernah diubah oleh togok.
use crate::language::Teks;
use crate::t;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Batas Big files yang ditawarkan di halaman Settings.
pub const PILIHAN_MB: [u64; 6] = [100, 250, 500, 1024, 2048, 5120];
/// Di bawah ini daftarnya terlalu panjang untuk berguna.
const TERKECIL_MB: u64 = 50;

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Isi {
    big_file_mb: u64,
}

impl Default for Isi {
    fn default() -> Self {
        Self { big_file_mb: 1024 }
    }
}

pub struct Setelan {
    file: PathBuf,
    min_besar_mb: AtomicU64,
}

impl Setelan {
    pub fn muat(home: &Path) -> Result<Self, String> {
        let file = home.join(".togok/settings.json");
        let salah = |e: &dyn std::fmt::Display| format!("{}: {e}", file.display());
        let isi = match fs::read(&file) {
            Ok(b) => serde_json::from_slice(&b).map_err(|e| salah(&e))?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Isi::default(),
            Err(e) => return Err(salah(&e)),
        };
        Ok(Self { min_besar_mb: AtomicU64::new(isi.big_file_mb.max(TERKECIL_MB)), file })
    }

    /// Ukuran terkecil di halaman Big files.
    pub fn min_besar_mb(&self) -> u64 {
        self.min_besar_mb.load(Ordering::Relaxed)
    }

    pub fn atur_min_besar(&self, mb: u64) -> Result<(), Teks> {
        let mb = mb.max(TERKECIL_MB);
        self.simpan(&Isi { big_file_mb: mb }).map_err(|e| t!("could not save the setting: {0}", e.to_string()))?;
        self.min_besar_mb.store(mb, Ordering::Relaxed);
        Ok(())
    }

    fn simpan(&self, isi: &Isi) -> io::Result<()> {
        if let Some(folder) = self.file.parent() {
            fs::create_dir_all(folder)?;
        }
        let tmp = self.file.with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(isi)?)?;
        fs::rename(tmp, &self.file)
    }
}
