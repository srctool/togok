//! File besar di home, untuk halaman Big files.
//!
//! Folder yang tampak sebagai satu file di Finder, seperti .dSYM, dihitung satu.
//! Hanya file milik pengguna sendiri yang bisa dipilih. Data aplikasi, isi proyek yang dilindungi, dan
//! file yang dilacak git tetap ditampilkan supaya ketahuan, tetapi tidak bisa dipindah dari sini.
use crate::git::{self, Status};
use crate::language::Teks;
use crate::rules::{Config, Kategori, Level};
use crate::safety;
use crate::scan::Item;
use crate::t;
use crate::util::*;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// Dilewati: Trash dan Stash punya halaman sendiri.
const PUNYA_HALAMAN: [&str; 3] = [".Trash", ".togok", ".togok-dev"];
/// Jumlah folder awal yang dibagi ke beberapa thread.
const BIBIT: usize = 200;

/// Semua file yang memakai disk sedikitnya batas di Settings.
pub fn cari(cfg: &Config) -> Vec<Item> {
    let temu = telusuri(cfg, cfg.setelan.min_besar_mb() * MB);
    paralel(temu, |(path, ukuran)| {
        let (level, alasan) = match hanya_dilihat(&path, cfg) {
            Some(s) => (Level::Catatan, s),
            None => (Level::Tinjau, jenis(&path, cfg)),
        };
        let mut i = Item::baru(Kategori::Besar, path, level, alasan);
        i.ukuran = ukuran;
        i.dampak.data = true;
        i.abaikan(cfg);
        i
    })
}

/// File ini boleh dipindah dari halaman Big files. `p` tanpa symlink.
pub fn lokasi_sah(p: &Path, cfg: &Config) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_file() || (m.is_dir() && berakhiran(p, &cfg.aturan.berkas.utuh))) && !di_dalam_paket(p, cfg) && hanya_dilihat(p, cfg).is_none()
}

/// Sebab sebuah file tidak bisa dipindah dari sini, dinilai dari tempatnya.
fn hanya_dilihat(p: &Path, cfg: &Config) -> Option<Teks> {
    let Some(pertama) = p.strip_prefix(&cfg.home).ok().and_then(|x| x.components().next()) else {
        return Some(t!("outside your home folder"));
    };
    let pertama = pertama.as_os_str().to_string_lossy();
    if pertama.starts_with('.') || ["Library", "Applications"].iter().any(|x| pertama.eq_ignore_ascii_case(x)) {
        return Some(t!("app data; remove it from the app itself"));
    }
    if safety::proyek_aplikasi(&cfg.home, p) {
        return Some(t!("part of an app project; remove it in the app itself"));
    }
    if cfg.proyek.kini().dilindungi.iter().any(|l| di_dalam(p, l)) {
        return Some(t!("in an active or protected project"));
    }
    if p.components().any(|c| c.as_os_str() == ".git") || git::status(p) == Status::Terlacak {
        return Some(t!("tracked by git"));
    }
    None
}

fn berakhiran(p: &Path, daftar: &[String]) -> bool {
    p.extension().is_some_and(|x| daftar.iter().any(|a| x.eq_ignore_ascii_case(a)))
}

fn di_dalam_paket(p: &Path, cfg: &Config) -> bool {
    p.ancestors().skip(1).take_while(|a| *a != cfg.home).any(|a| berakhiran(a, &cfg.aturan.berkas.paket) || berakhiran(a, &cfg.aturan.berkas.utuh))
}

fn jenis(p: &Path, cfg: &Config) -> Teks {
    cfg.aturan.berkas.jenis.iter().find(|j| berakhiran(p, &j.akhiran)).map_or(t!("File"), |j| j.nama.clone().into())
}

/// (path, ukuran di disk) semua file di home yang mencapai `min`.
fn telusuri(cfg: &Config, min: u64) -> Vec<(PathBuf, u64)> {
    let Ok(volume) = fs::metadata(&cfg.home).map(|m| m.dev()) else { return vec![] };
    let mut temu = Vec::new();
    let mut antre = vec![cfg.home.clone()];
    while !antre.is_empty() && antre.len() < BIBIT {
        antre = antre.iter().flat_map(|f| isi_folder(f, cfg, volume, min, &mut temu)).collect();
    }
    temu.extend(paralel(antre, |akar| {
        let (mut temu, mut antre) = (Vec::new(), vec![akar]);
        while let Some(f) = antre.pop() {
            antre.extend(isi_folder(&f, cfg, volume, min, &mut temu));
        }
        temu
    }).into_iter().flatten());
    temu
}

/// Catat file besar langsung di dalam `folder` ke `temu`, dan kembalikan subfolder yang perlu dimasuki.
fn isi_folder(folder: &Path, cfg: &Config, volume: u64, min: u64, temu: &mut Vec<(PathBuf, u64)>) -> Vec<PathBuf> {
    let Ok(isi) = fs::read_dir(folder) else { return vec![] };
    let mut dalam = Vec::new();
    for e in isi.flatten() {
        let Ok(m) = e.metadata() else { continue };
        if m.dev() != volume {
            continue;
        }
        if m.is_dir() {
            let p = e.path();
            if !perlu_dimasuki(&p, cfg) {
                continue;
            }
            if !berakhiran(&p, &cfg.aturan.berkas.utuh) {
                dalam.push(p);
                continue;
            }
            let ukuran = ukur(&p).0;
            if ukuran >= min {
                temu.push((p, ukuran));
            }
        } else if m.is_file() && m.blocks() * 512 >= min {
            temu.push((e.path(), m.blocks() * 512));
        }
    }
    dalam
}

fn perlu_dimasuki(p: &Path, cfg: &Config) -> bool {
    let n = nama(p);
    let punya_halaman = p.parent() == Some(&cfg.home) && PUNYA_HALAMAN.contains(&n.as_str());
    // hasil build sudah diurus halaman Developer
    let hasil_build = cfg.aturan.nama_artefak(&n) && cfg.proyek.kini().di_dalam_akar(p);
    !punya_halaman && !hasil_build && n != ".git" && !berakhiran(p, &cfg.aturan.berkas.paket) && !cfg.kecuali.memuat(p)
}
