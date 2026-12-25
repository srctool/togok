//! Pengaman inti. Semua yang ada di sini tertanam di kode dan tidak bisa dimatikan lewat aturan.
use crate::aplikasi;
use crate::aturan::{Config, Kategori, Level};
use crate::besar;
use crate::bahasa::Teks;
use crate::git::{self, Status};
use crate::pindai::{Item, nilai_artefak};
use crate::t;
use crate::util::*;
use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Kunci, data pribadi, dan data aplikasi inti: ditolak beserta seluruh isinya.
const RAHASIA: &[&str] = &[
    ".ssh", ".gnupg", ".aws", ".azure", ".kube", ".docker", ".password-store", ".Trash", ".togok", ".claude",
    ".codex", ".zsh_sessions", ".oh-my-zsh", ".cups", ".git", "Desktop", "Documents", "Downloads", "Movies", "Music",
    "Pictures", "Public", "Applications", "Library/Keychains", "Library/Mail", "Library/Messages",
    "Library/Mobile Documents", "Library/CloudStorage", "Library/Calendars", "Library/Contacts", "Library/Accounts",
    "Library/Cookies", "Library/Safari", "Library/Photos", "Library/Preferences", "Library/Group Containers/group.com.apple.notes",
    "Library/Application Support/AddressBook", "Library/Application Support/MobileSync",
    "Library/Application Support/com.apple.TCC", "Library/Application Support/CallHistoryDB",
];

/// Folder induk bersama: isinya boleh dinilai satu per satu, foldernya sendiri tidak boleh dipindah.
const WADAH: &[&str] = &[
    "Library", "Library/Caches", "Library/Application Support", "Library/Containers", "Library/Group Containers",
    "Library/HTTPStorages", "Library/WebKit", "Library/Logs", "Library/LaunchAgents", "Library/Developer",
    "Library/Developer/Xcode", "Library/Developer/Xcode/DerivedData", "Library/Developer/Xcode/Archives",
    "Library/Developer/CoreSimulator", "Library/Android", "Library/Android/sdk", "Library/Android/sdk/system-images",
    "Library/Android/sdk/ndk", ".config", ".local", ".local/share", ".cache", ".android", ".gradle", ".cocoapods",
    ".m2", ".cargo", ".rustup", ".nvm", ".pyenv", ".vscode", ".cursor",
];

/// Folder titik yang boleh dipindah utuh lewat aturan lokasi, tetapi tidak pernah dianggap sisa aplikasi.
const BUKAN_SISA: &[&str] = &[".pub-cache", ".dartServer"];

/// Alasan sebuah lokasi tidak pernah boleh dipindah, dinilai dari path-nya saja.
/// Untuk pola dengan `*`, yang dinilai di sini hanya bagian sebelum bintang; hasil polanya
/// dinilai lagi satu per satu sebelum dipindah.
pub fn terlarang(home: &Path, p: &Path) -> Option<&'static str> {
    let bintang = |s: &str| s.contains(['*', '?', '[']);
    let tetap: PathBuf = p.components().take_while(|c| !bintang(&c.as_os_str().to_string_lossy())).collect();
    let berpola = tetap.components().count() < p.components().count();
    if di_dalam(home, &tetap) {
        return Some("the home folder or its parent");
    }
    let rahasia = |r: &&str| {
        let r = home.join(r);
        di_dalam(&tetap, &r) || (!berpola && di_dalam(&r, &tetap))
    };
    if RAHASIA.iter().any(rahasia) {
        return Some("keys, settings, or personal data");
    }
    if !berpola && WADAH.iter().any(|w| di_dalam(&home.join(w), &tetap)) {
        return Some("a shared parent folder, not its contents");
    }
    None
}

/// Nama folder titik di home yang tidak pernah dianggap sisa aplikasi.
pub fn titik_dilarang(n: &str) -> bool {
    RAHASIA.iter().chain(WADAH).chain(BUKAN_SISA).any(|x| x.eq_ignore_ascii_case(n))
}

/// Teks alasan jika item TIDAK boleh dipindah; None jika lolos. Dicek ulang tepat sebelum aksi.
pub fn alasan_tolak(item: &Item, cfg: &Config) -> Option<Teks> {
    let p = &item.path;
    let tolak = |s: &'static str| Some(Teks::kunci(s, vec![]));
    if item.level == Level::Catatan {
        return tolak("info only");
    }
    if !p.is_absolute() || ada_titik_dua(p) {
        return tolak("path is not absolute");
    }
    let Ok(meta) = fs::symlink_metadata(p) else { return tolak("no longer exists") };
    if meta.file_type().is_symlink() {
        return tolak("symlink");
    }
    let asli = nyata(p);
    if !p.parent().is_some_and(|i| di_dalam(&asli, &nyata(i))) {
        return tolak("the path leads somewhere else");
    }
    if di_dalam(&cfg.home, &asli) {
        return tolak("the home folder or its parent");
    }
    if let Some(s) = cfg.kecuali.alasan(p) {
        return Some(s);
    }
    let di_dev = di_dalam(&asli, &cfg.dev_root);
    if di_dalam(&cfg.dev_root, &asli) {
        return tolak("a shared parent folder, not its contents");
    }
    // dev_root boleh berada di ~/Documents, jadi daftar terlarang hanya berlaku di luarnya
    // bundel di ~/Applications, satu file pengaturan, dan satu file besar punya syarat sendiri yang lebih sempit
    let bundel = item.kategori == Kategori::App && aplikasi::bundel_sah(&asli, cfg);
    let berkas = item.kategori == Kategori::Besar && besar::lokasi_sah(&asli, cfg);
    let khusus = bundel || berkas || (item.kategori == Kategori::App && aplikasi::pengaturan_sah(p, cfg));
    if !di_dev && !khusus && let Some(s) = terlarang(&cfg.home, &asli) {
        return tolak(s);
    }
    let lokasi_sah = match item.kategori {
        Kategori::Dev | Kategori::Active | Kategori::Project => di_dev,
        Kategori::Leftover => crate::sisa::lokasi_sah(p, cfg),
        Kategori::App => khusus || (di_dalam(&asli, &cfg.home) && aplikasi::data_sah(p, cfg)),
        Kategori::Besar => berkas,
        k => !di_dev && cfg.sesuai_lokasi(p, k) && di_dalam(&asli, &cfg.home),
    };
    if !lokasi_sah {
        return tolak("outside the allowed locations");
    }
    if let Some(l) = cfg.lokasi_untuk(p, item.kategori).filter(|l| l.hari > 0) {
        let hari = umur_hari(p);
        if hari < l.hari {
            return Some(t!("changed {0} days ago, may still be needed", hari));
        }
    }
    // SAFETY: getuid tidak pernah gagal.
    if meta.uid() != unsafe { libc::getuid() } {
        return tolak("not owned by you (needs root)");
    }
    for l in &cfg.dilindungi {
        if di_dalam(l, &asli) {
            return tolak("contains a protected folder");
        }
        if di_dalam(&asli, l) {
            let boleh = item.kategori == Kategori::Active
                && cfg.aktif.iter().any(|a| di_dalam(&asli, a))
                && cfg.aturan.artefak.iter().any(|a| a.aktif && a.cocok(p))
                && git::status(p) == Status::Diabaikan;
            if !boleh {
                return tolak("protected folder");
            }
        }
    }
    match item.kategori {
        Kategori::Dev if cfg.aturan.nama_artefak(&nama(p)) && !dari_tambahan(p, cfg) => {
            if nilai_artefak(p, cfg).is_none() {
                return tolak("changed since the scan (now tracked by git, or no longer build output)");
            }
        }
        Kategori::Dev if !dari_tambahan(p, cfg) => return tolak("not a known build folder"),
        Kategori::Dev if git::status(p) == Status::Terlacak => return tolak("tracked by git"),
        _ => {}
    }
    if (matches!(item.kategori, Kategori::Leftover | Kategori::Project) || (item.kategori == Kategori::App && !khusus))
        && let Some(w) = worktree_dilindungi(p, cfg)
    {
        return Some(t!("contains a worktree of a protected project: {0}", cfg.singkat(&w)));
    }
    // yang sudah ditandai berisiko dipilih dengan sadar; selain itu keadaannya berubah sejak dipindai
    if item.kategori == Kategori::Project
        && !item.berisiko
        && let Some(m) = git::masalah(p, cfg).into_iter().next()
    {
        return Some(m);
    }
    if !item.proses.is_empty()
        && let Some(j) = proses_berjalan(&item.proses)
    {
        return Some(t!("in use by {0}", j));
    }
    let folder = match item.kategori {
        Kategori::Dev | Kategori::Active => p.parent().unwrap_or(p).to_path_buf(),
        // aplikasi yang terbuka tidak selalu sedang membuka cache-nya, jadi seluruh folder datanya dilihat
        Kategori::Junk => folder_data(p, cfg).unwrap_or(p.clone()),
        _ => p.clone(),
    };
    match proses_di(&folder, matches!(item.kategori, Kategori::Leftover | Kategori::Junk | Kategori::Besar) || (item.kategori == Kategori::App && !bundel)) {
        Err(e) => Some(e),
        Ok(Some(s)) => Some(t!("a process is working in this folder: {0}", s)),
        Ok(None) => None,
    }
}

/// `~/Library/Application Support/<aplikasi>` yang memuat path ini.
pub fn folder_data(p: &Path, cfg: &Config) -> Option<PathBuf> {
    let induk = cfg.home.join("Library/Application Support");
    Some(induk.join(p.strip_prefix(&induk).ok()?.components().next()?))
}

fn dari_tambahan(p: &Path, cfg: &Config) -> bool {
    cfg.dev_tambahan.iter().any(|t| cfg.dev_root.join(&t.path) == p)
}

/// Worktree git milik proyek yang dilindungi di dalam folder, sampai 6 tingkat.
pub fn worktree_dilindungi(folder: &Path, cfg: &Config) -> Option<PathBuf> {
    let dasar = folder.components().count();
    let mut temu = None;
    jelajah(folder, |akar, dirs, files| {
        if temu.is_some() {
            return vec![];
        }
        if files.iter().any(|f| f == ".git") {
            let dilindungi = match fs::read(akar.join(".git")) {
                Err(_) => true, // tidak bisa dipastikan: anggap dilindungi
                Ok(b) => String::from_utf8_lossy(&b).trim().strip_prefix("gitdir:").is_some_and(|t| {
                    let tujuan = nyata(&akar.join(t.trim()));
                    cfg.dilindungi.iter().any(|l| di_dalam(&tujuan, l))
                }),
            };
            if dilindungi {
                temu = Some(akar.to_path_buf());
                return vec![];
            }
        }
        if akar.components().count() - dasar >= 6 {
            return vec![];
        }
        dirs.into_iter().filter(|d| d != ".git" && d != "node_modules").collect()
    });
    temu
}

/// Cari program lain yang berjalan. Pola "=nama" cocok dengan nama program, selain itu potongan perintah.
pub fn proses_berjalan(pola: &[String]) -> Option<String> {
    cocokkan_proses(&run("/bin/ps", ["-axo", "pid=,command="], 30).1, pola)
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
                let n = x.split(".app/").next().unwrap_or(x).trim_start_matches('=').rsplit('/').next().unwrap_or(x);
                return Some(format!("{n} (PID {pid})"));
            }
        }
    }
    None
}

type Terbuka = Arc<Vec<(PathBuf, String)>>;
/// Satu potret lsof dipakai bersama untuk semua item dalam satu kali aksi.
static POTRET: Mutex<Option<HashMap<bool, (Instant, Terbuka)>>> = Mutex::new(None);

pub fn urai_lsof(k: &str) -> Vec<(PathBuf, String)> {
    let aku = std::process::id().to_string();
    let (mut daftar, mut pid, mut program) = (Vec::new(), "", "");
    for b in k.lines() {
        if let Some(x) = b.strip_prefix('p') {
            pid = x;
        } else if let Some(x) = b.strip_prefix('c') {
            program = x;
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
    let d = Arc::new(urai_lsof(&k));
    simpanan.insert(semua, (Instant::now(), d.clone()));
    Some(d)
}

/// Buang potret lama; dipanggil di awal setiap aksi supaya keadaannya selalu baru.
pub fn potret_baru() {
    *POTRET.lock().unwrap() = None;
}

/// Proses lain yang bekerja di dalam folder; `semua` juga memeriksa file yang sedang dibuka.
fn proses_di(folder: &Path, semua: bool) -> Result<Option<String>, Teks> {
    cocokkan_terbuka(file_terbuka(semua).as_deref().map(Vec::as_slice), &nyata(folder))
}

/// Daftar None berarti lsof gagal: dianggap tidak aman, bukan dianggap kosong.
pub fn cocokkan_terbuka(daftar: Option<&[(PathBuf, String)]>, folder: &Path) -> Result<Option<String>, Teks> {
    let d = daftar.ok_or(t!("could not check running processes"))?;
    Ok(d.iter().find(|(p, _)| di_dalam(p, folder)).map(|(_, s)| s.clone()))
}
