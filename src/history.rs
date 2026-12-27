//! Riwayat seperti commit: setiap pembersihan, pemulihan, dan penghapusan tercatat di
//! `history.jsonl` dalam profil aktif. Satu baris per item; baris dengan `id` yang sama adalah satu tindakan.
//! File hanya ditambah, atau dikosongkan seluruhnya atas permintaan pengguna.
use crate::quarantine::Isi;
use crate::rules::Config;
use crate::util::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::hash::{BuildHasher, RandomState};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Aksi {
    /// Dipindah; ruang disk belum kembali.
    #[serde(alias = "clean", alias = "quarantine")]
    Stash,
    Restore,
    Delete,
    /// Aplikasi dan datanya, dipindah bersama.
    Uninstall,
    /// Cache dan log aplikasi dipindah; aplikasi dan pengaturannya tetap.
    Cleanup,
    /// Trash dikosongkan.
    Empty,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Baris {
    pub id: String,
    pub time: i64,
    pub action: Aksi,
    pub path: PathBuf,
    pub size: u64,
    pub kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
}

#[derive(Clone, Debug)]
pub struct Tindakan {
    pub id: String,
    pub waktu: i64,
    pub aksi: Aksi,
    pub isi: Vec<Baris>,
}

impl Aksi {
    /// Seperti di diff: `~` dipindah, `+` kembali, `-` hilang dari disk.
    pub fn tanda(self) -> &'static str {
        match self {
            Aksi::Stash | Aksi::Uninstall | Aksi::Cleanup => "~",
            Aksi::Restore => "+",
            Aksi::Delete | Aksi::Empty => "-",
        }
    }

    /// Dipindah ke Stash; ruang disk belum kembali.
    pub fn disimpan(self) -> bool {
        matches!(self, Aksi::Stash | Aksi::Uninstall | Aksi::Cleanup)
    }
}

impl Tindakan {
    pub fn ukuran(&self) -> u64 {
        self.isi.iter().map(|b| b.size).sum()
    }

    /// Seperti judul commit: "Stash 12 items: Gradle, uv cache and 3 more".
    pub fn judul(&self) -> String {
        let mut per: HashMap<&str, u64> = HashMap::new();
        for b in &self.isi {
            *per.entry(&b.kind).or_default() += b.size;
        }
        let mut per: Vec<_> = per.into_iter().collect();
        per.sort_by_key(|(j, u)| (std::cmp::Reverse(*u), *j));
        let mut jenis = per.iter().take(2).map(|x| x.0).collect::<Vec<_>>().join(", ");
        if per.len() > 2 {
            jenis += &format!(" and {} more", per.len() - 2);
        }
        let kerja = match self.aksi {
            Aksi::Stash => "Stash",
            Aksi::Restore => "Restore",
            Aksi::Delete => "Delete",
            Aksi::Uninstall => {
                let app = self.isi.first().map_or("", |b| b.kind.trim_end_matches(" (app)"));
                return format!("Uninstall {app}: {}", crate::state::item(self.isi.len()));
            }
            Aksi::Cleanup => {
                let app = self.isi.first().map_or("", |b| b.kind.trim_end_matches(" (app cache)"));
                return format!("Clean {app}: {}", crate::state::item(self.isi.len()));
            }
            Aksi::Empty => return format!("Empty Trash: {}", crate::state::item(self.isi.len())),
        };
        format!("{kerja} {}: {jenis}", crate::state::item(self.isi.len()))
    }
}

pub fn file(cfg: &Config) -> PathBuf {
    cfg.home.join(crate::channel::DATA_DIR).join("history.jsonl")
}

/// Pencatat untuk satu tindakan. Dibuka sebelum ada yang disentuh: kalau riwayat tidak bisa
/// ditulis, tindakannya tidak jadi dijalankan.
pub struct Pencatat {
    id: String,
    waktu: i64,
    aksi: Aksi,
    file: File,
}

impl Pencatat {
    pub fn mulai(cfg: &Config, aksi: Aksi) -> io::Result<Self> {
        let p = file(cfg);
        if let Some(induk) = p.parent() {
            std::fs::create_dir_all(induk)?;
        }
        let file = OpenOptions::new().create(true).append(true).mode(0o600).open(&p)
            .map_err(|e| io::Error::new(e.kind(), format!("history could not be opened: {e}")))?;
        let id = format!("{:016x}", RandomState::new().hash_one(sekarang()))[..7].to_string();
        Ok(Self { id, waktu: sekarang(), aksi, file })
    }

    pub fn catat(&mut self, c: &Isi, cfg: &Config) -> io::Result<()> {
        self.catat_path(&c.asal, c.ukuran, crate::quarantine::jenis_isi(c, cfg), c.alasan.clone())
    }

    pub fn catat_path(&mut self, path: &Path, size: u64, kind: String, reason: String) -> io::Result<()> {
        let b = Baris { id: self.id.clone(), time: self.waktu, action: self.aksi, path: path.to_path_buf(), size, kind, reason };
        self.file.write_all(format!("{}\n", serde_json::to_string(&b)?).as_bytes())
    }
}

/// Lupakan semua tindakan. Isi Stash punya catatannya sendiri dan tetap bisa dipulihkan.
pub fn kosongkan(cfg: &Config) -> io::Result<()> {
    match std::fs::remove_file(file(cfg)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Semua tindakan, yang terlama dulu. Baris yang rusak dilewati.
pub fn baca(cfg: &Config) -> Vec<Tindakan> {
    let isi = std::fs::read(file(cfg)).unwrap_or_default();
    let mut hasil: Vec<Tindakan> = Vec::new();
    for b in String::from_utf8_lossy(&isi).lines().filter_map(|l| serde_json::from_str::<Baris>(l).ok()) {
        match hasil.iter_mut().rev().find(|t| t.id == b.id) {
            Some(t) => t.isi.push(b),
            None => hasil.push(Tindakan { id: b.id.clone(), waktu: b.time, aksi: b.action, isi: vec![b] }),
        }
    }
    hasil.iter_mut().for_each(|t| t.isi.sort_by_key(|b| std::cmp::Reverse(b.size)));
    hasil
}

/// Yang terjadi pada `path` setelah tindakan ke-`n`: dipulihkan, dihapus, atau belum apa-apa.
pub fn setelahnya(semua: &[Tindakan], n: usize, path: &Path) -> Option<Aksi> {
    let lanjutan = semua.iter().skip(n + 1).find(|t| t.isi.iter().any(|b| b.path == path))?;
    (!lanjutan.aksi.disimpan()).then_some(lanjutan.aksi)
}
