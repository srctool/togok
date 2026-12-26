//! Pengaturan yang diubah dari halaman Settings, disimpan di `settings.json` dalam profil aktif.
//! Terpisah dari `config.toml`, yang ditulis tangan dan tidak pernah diubah oleh togok.
use crate::language::Teks;
use crate::t;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

/// Batas Big files yang ditawarkan di halaman Settings.
pub const PILIHAN_MB: [u64; 6] = [100, 250, 500, 1024, 2048, 5120];
/// Yang hanya ada setelah togok dipakai. `config.toml` tidak termasuk: --init membuatnya sebelum aplikasi dibuka.
const JEJAK: [&str; 4] = ["history.jsonl", "stash", "karantina", "exclude"];
/// Di bawah ini daftarnya terlalu panjang untuk berguna.
const TERKECIL_MB: u64 = 50;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Isi {
    big_file_mb: u64,
    check_updates: bool,
    welcome_done: bool,
    first_scan_pending: bool,
}

impl Default for Isi {
    fn default() -> Self {
        // settings.json yang belum mencatat sambutan berasal dari versi lama, jadi profilnya sudah dipakai
        Self { big_file_mb: 1024, check_updates: true, welcome_done: true, first_scan_pending: false }
    }
}

pub struct Setelan {
    file: PathBuf,
    isi: Mutex<Isi>,
}

impl Setelan {
    pub fn muat(home: &Path) -> Result<Self, String> {
        let folder = home.join(crate::channel::DATA_DIR);
        let file = folder.join("settings.json");
        let salah = |e: &dyn std::fmt::Display| format!("{}: {e}", file.display());
        let isi = match fs::read(&file) {
            Ok(b) => serde_json::from_slice(&b).map_err(|e| salah(&e))?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let lama = JEJAK.iter().any(|x| folder.join(x).exists());
                Isi { welcome_done: lama, first_scan_pending: !lama, ..Isi::default() }
            }
            Err(e) => return Err(salah(&e)),
        };
        Ok(Self { isi: Mutex::new(isi), file })
    }

    fn lihat(&self) -> MutexGuard<'_, Isi> {
        self.isi.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Ukuran terkecil di halaman Big files.
    pub fn min_besar_mb(&self) -> u64 {
        self.lihat().big_file_mb.max(TERKECIL_MB)
    }

    pub fn atur_min_besar(&self, mb: u64) -> Result<(), Teks> {
        self.ubah(|i| i.big_file_mb = mb.max(TERKECIL_MB))
    }

    /// Cari versi baru Togok tanpa diminta.
    pub fn periksa_otomatis(&self) -> bool {
        self.lihat().check_updates
    }

    pub fn atur_periksa_otomatis(&self, nyala: bool) -> Result<(), Teks> {
        self.ubah(|i| i.check_updates = nyala)
    }

    /// True di profil baru sampai layar sambutannya dijawab.
    pub fn perlu_sambutan(&self) -> bool {
        !self.lihat().welcome_done
    }

    pub fn sambutan_selesai(&self) -> Result<(), Teks> {
        self.ubah(|i| i.welcome_done = true)
    }

    pub fn perlu_ringkasan(&self) -> bool {
        self.lihat().first_scan_pending
    }

    pub fn ringkasan_selesai(&self) -> Result<(), Teks> {
        self.ubah(|i| i.first_scan_pending = false)
    }

    /// Yang gagal disimpan tidak berlaku.
    fn ubah(&self, f: impl FnOnce(&mut Isi)) -> Result<(), Teks> {
        let mut kini = self.lihat();
        let mut baru = kini.clone();
        f(&mut baru);
        self.simpan(&baru).map_err(|e| t!("could not save the setting: {0}", e.to_string()))?;
        *kini = baru;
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
