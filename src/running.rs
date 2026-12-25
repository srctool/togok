//! Program lain yang sedang berjalan, dan file yang sedang mereka buka. Hanya membaca.
use crate::language::Teks;
use crate::t;
use crate::util::*;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Satu baris per program: PID, lalu perintah lengkapnya.
pub fn daftar() -> String {
    run("/bin/ps", ["-axo", "pid=,command="], 30).1
}

/// `/Applications/Kopi.app/Contents/Frameworks/Kopi Helper.app/...` menjadi `/Applications/Kopi`.
fn bundel(perintah: &str) -> Option<&str> {
    perintah.split_once(".app/Contents/").map(|x| x.0).filter(|p| p.starts_with('/'))
}

fn nama_aplikasi(bundel: &str) -> &str {
    bundel.rsplit('/').find(|x| !x.is_empty()).unwrap_or(bundel)
}

/// Aplikasi yang sedang terbuka. Jauh lebih murah daripada memeriksa file yang mereka buka.
pub fn aplikasi_terbuka() -> BTreeSet<String> {
    daftar().lines().filter_map(|b| b.trim().split_once(' ')).filter_map(|x| bundel(x.1)).map(String::from).collect()
}

/// Cari program lain yang berjalan. Pola "=nama" cocok dengan nama program, selain itu potongan perintah.
pub fn proses_berjalan(pola: &[String]) -> Option<String> {
    cocokkan_proses(&daftar(), pola)
}

pub fn cocokkan_proses(daftar: &str, pola: &[String]) -> Option<String> {
    let aku = std::process::id().to_string();
    for baris in daftar.lines() {
        let Some((pid, cmd)) = baris.trim().split_once(' ') else { continue };
        if pid == aku {
            continue;
        }
        let program = cmd.split(' ').next().unwrap_or("").rsplit('/').next().unwrap_or("");
        for x in pola {
            let kena = match x.strip_prefix('=') {
                Some(n) => program == n,
                None => cmd.contains(x.as_str()),
            };
            if kena {
                let n = nama_aplikasi(x.split(".app/").next().unwrap_or(x).trim_start_matches('='));
                return Some(format!("{n} (PID {pid})"));
            }
        }
    }
    None
}

type Terbuka = Arc<Vec<(PathBuf, String)>>;
/// Satu potret lsof dipakai bersama untuk semua item dalam satu kali aksi.
static POTRET: Mutex<Option<HashMap<bool, (Instant, Terbuka)>>> = Mutex::new(None);

/// `nama` memberi nama aplikasi untuk PID-nya, karena nama program di lsof terpotong.
pub fn urai_lsof(k: &str, nama: &HashMap<&str, &str>) -> Vec<(PathBuf, String)> {
    let aku = std::process::id().to_string();
    let (mut daftar, mut pid, mut program) = (Vec::new(), "", "");
    for b in k.lines() {
        if let Some(x) = b.strip_prefix('p') {
            pid = x;
        } else if let Some(x) = b.strip_prefix('c') {
            program = nama.get(pid).copied().unwrap_or(x);
        } else if let Some(x) = b.strip_prefix('n')
            && x.starts_with('/')
            && pid != aku
        {
            daftar.push((PathBuf::from(x), format!("{program} (PID {pid})")));
        }
    }
    daftar
}

/// File milik user ini yang sedang dibuka, atau None jika lsof gagal. Potret berlaku 30 detik.
fn file_terbuka(semua: bool) -> Option<Terbuka> {
    let mut kunci = POTRET.lock().unwrap();
    let simpanan = kunci.get_or_insert_default();
    if let Some((waktu, d)) = simpanan.get(&semua)
        && waktu.elapsed() < Duration::from_secs(30)
    {
        return Some(d.clone());
    }
    // SAFETY: getuid tidak pernah gagal.
    let uid = unsafe { libc::getuid() }.to_string();
    let mut args = vec!["-nPw", "-a", "-u", &uid];
    if !semua {
        args.extend(["-d", "cwd"]);
    }
    args.push("-Fpcn");
    let (kode, k) = run("/usr/sbin/lsof", args, 60);
    if kode == 127 || k.is_empty() {
        return None;
    }
    let berjalan = daftar();
    let nama: HashMap<&str, &str> = berjalan.lines().filter_map(|b| b.trim().split_once(' ')).filter_map(|(pid, cmd)| Some((pid, nama_aplikasi(bundel(cmd)?)))).collect();
    let d = Arc::new(urai_lsof(&k, &nama));
    simpanan.insert(semua, (Instant::now(), d.clone()));
    Some(d)
}

/// Buang potret lama; dipanggil di awal setiap aksi supaya keadaannya selalu baru.
pub fn potret_baru() {
    *POTRET.lock().unwrap() = None;
}

/// Proses lain yang bekerja di dalam folder; `semua` juga memeriksa file yang sedang dibuka.
pub fn proses_di(folder: &Path, semua: bool) -> Result<Option<String>, Teks> {
    cocokkan_terbuka(file_terbuka(semua).as_deref().map(Vec::as_slice), &nyata(folder))
}

/// Program di bundel ini yang sedang berjalan, dilihat dari filenya; `pola` dari `apps::pola_proses`.
/// Aplikasi yang mengganti namanya sendiri saat diperbarui masih tercatat di ps dengan lokasi lamanya.
pub fn dari_bundel(pola: &str) -> Result<Option<String>, Teks> {
    let Some(app) = pola.strip_suffix(".app/Contents/").filter(|x| x.starts_with('/')) else { return Ok(None) };
    let s = proses_di(&Path::new(pola).join("MacOS"), true)?;
    Ok(s.and_then(|s| Some(format!("{} {}", nama_aplikasi(app), &s[s.rfind("(PID")?..]))))
}

/// Daftar None berarti lsof gagal: dianggap tidak aman, bukan dianggap kosong.
pub fn cocokkan_terbuka(daftar: Option<&[(PathBuf, String)]>, folder: &Path) -> Result<Option<String>, Teks> {
    let d = daftar.ok_or(t!("could not check running processes"))?;
    Ok(d.iter().find(|(p, _)| di_dalam(p, folder)).map(|(_, s)| s.clone()))
}
