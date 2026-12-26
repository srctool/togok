//! Pengaman inti. Semua yang ada di sini tertanam di kode dan tidak bisa dimatikan lewat aturan.
use crate::apps;
use crate::big_files;
use crate::git::{self, Status};
use crate::language::Teks;
use crate::rules::{Cek, Config, Kategori, Level};
use crate::running::{self, cocokkan_proses, proses_berjalan, proses_di};
use crate::scan::{Item, nilai_artefak};
use crate::t;
use crate::util::*;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// Kunci, data pribadi, dan data aplikasi inti: ditolak beserta seluruh isinya.
const RAHASIA: &[&str] = &[
    ".ssh", ".gnupg", ".aws", ".azure", ".kube", ".docker", ".password-store", ".Trash", ".togok", ".togok-dev", ".claude",
    ".codex", ".zsh_sessions", ".oh-my-zsh", ".cups", ".git", "Desktop", "Documents", "Downloads", "Movies", "Music",
    "Pictures", "Public", "Applications", "Library/Keychains", "Library/Mail", "Library/Messages",
    "Library/Mobile Documents", "Library/CloudStorage", "Library/Calendars", "Library/Contacts", "Library/Accounts",
    "Library/Cookies", "Library/Safari", "Library/Photos", "Library/Preferences", "Library/Group Containers/group.com.apple.notes",
    "Library/Application Support/AddressBook", "Library/Application Support/MobileSync",
    "Library/Application Support/com.apple.TCC", "Library/Application Support/CallHistoryDB",
];

/// Cache yang berada di dalam folder pribadi. Hanya folder ini yang dibuka, tetangganya tetap ditolak.
const CACHE_DI_RAHASIA: &[&str] = &["Movies/CapCut/User Data/Cache"];

/// Proyek yang disimpan aplikasi sebagai folder: tidak boleh diambil, juga tidak satu file di dalamnya.
const PROYEK_APLIKASI: &[&str] = &["Movies/CapCut/User Data/Projects"];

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
    if CACHE_DI_RAHASIA.iter().any(|c| di_dalam(&tetap, &home.join(c))) {
        return None;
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

/// Bagian dari proyek yang disimpan sebuah aplikasi, misalnya draf CapCut.
pub fn proyek_aplikasi(home: &Path, p: &Path) -> bool {
    PROYEK_APLIKASI.iter().any(|x| di_dalam(p, &home.join(x)))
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
    let proyek = cfg.proyek.kini();
    let di_dev = di_dalam(&asli, &proyek.dev_root);
    if di_dalam(&proyek.dev_root, &asli) {
        return tolak("a shared parent folder, not its contents");
    }
    // dev_root boleh berada di ~/Documents, jadi daftar terlarang hanya berlaku di luarnya
    // bundel di ~/Applications, satu file pengaturan, dan satu file besar punya syarat sendiri yang lebih sempit
    let bundel = item.kategori == Kategori::App && apps::bundel_sah(&asli, cfg);
    let berkas = item.kategori == Kategori::Besar && big_files::lokasi_sah(&asli, cfg);
    let khusus = bundel || berkas || (item.kategori == Kategori::App && apps::pengaturan_sah(p, cfg));
    if !di_dev && !khusus && let Some(s) = terlarang(&cfg.home, &asli) {
        return tolak(s);
    }
    let lokasi_sah = match item.kategori {
        Kategori::Dev | Kategori::Active | Kategori::Project => di_dev,
        Kategori::Leftover => crate::leftovers::lokasi_sah(p, cfg),
        Kategori::App => khusus || (di_dalam(&asli, &cfg.home) && apps::data_sah(p, cfg)),
        Kategori::Besar => berkas,
        // pola umum untuk aplikasi cocok dengan semua cache, jadi pemiliknya harus masih terpasang
        k => !di_dev && di_dalam(&asli, &cfg.home) && cfg.lokasi_untuk(p, k).is_some_and(|l| l.cek != Some(Cek::AplikasiTerpasang) || apps::cache_sah(p, cfg)),
    };
    if !lokasi_sah {
        return tolak("outside the allowed locations");
    }
    if let Some(l) = cfg.lokasi_untuk(p, item.kategori) {
        let hari = umur_hari(p);
        if hari < l.hari {
            return Some(t!("changed {0} days ago, may still be needed", hari));
        }
    }
    // SAFETY: getuid tidak pernah gagal.
    if meta.uid() != unsafe { libc::getuid() } {
        return tolak("not owned by you (needs root)");
    }
    for l in &proyek.dilindungi {
        if di_dalam(l, &asli) {
            return tolak("contains a protected folder");
        }
        if di_dalam(&asli, l) {
            let boleh = item.kategori == Kategori::Active
                && proyek.boleh_build(&asli)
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
    pemakai(item, cfg, &proses_berjalan).unwrap_or_else(Some)
}

/// Program yang sedang memakai item ini, atau Err jika tidak bisa diperiksa.
fn pemakai(item: &Item, cfg: &Config, berjalan: &dyn Fn(&[String]) -> Option<String>) -> Result<Option<Teks>, Teks> {
    let p = &item.path;
    if !item.proses.is_empty()
        && let Some(j) = berjalan(&item.proses)
    {
        return Ok(Some(t!("in use by {0}", j)));
    }
    for x in &item.proses {
        if let Some(j) = running::dari_bundel(x)? {
            return Ok(Some(t!("in use by {0}", j)));
        }
    }
    let folder = match item.kategori {
        Kategori::Dev | Kategori::Active => p.parent().unwrap_or(p).to_path_buf(),
        // aplikasi yang terbuka tidak selalu sedang membuka cache-nya, jadi seluruh folder datanya dilihat
        Kategori::Junk => folder_data(p, cfg).unwrap_or(p.clone()),
        _ => p.clone(),
    };
    let file_dibuka = match item.kategori {
        Kategori::Cache | Kategori::Leftover | Kategori::Junk | Kategori::Besar => true,
        Kategori::App => !apps::bundel_sah(&nyata(p), cfg),
        _ => false,
    };
    Ok(proses_di(&folder, file_dibuka)?.map(|s| t!("a process is working in this folder: {0}", s)))
}

/// Isi `dipakai` di setiap item. Yang tidak bisa diperiksa dibiarkan: semuanya dinilai lagi tepat
/// sebelum dipindah.
pub fn tandai_terpakai<'a>(items: impl IntoIterator<Item = &'a mut Item>, cfg: &Config) {
    running::potret_baru();
    let berjalan = std::cell::LazyCell::new(running::daftar);
    for i in items {
        let bisa = i.level != Level::Catatan;
        i.dipakai = bisa.then(|| pemakai(i, cfg, &|pola| cocokkan_proses(&berjalan, pola)).ok().flatten()).flatten();
    }
}

/// `~/Library/Application Support/<aplikasi>` yang memuat path ini.
pub fn folder_data(p: &Path, cfg: &Config) -> Option<PathBuf> {
    let induk = cfg.home.join("Library/Application Support");
    Some(induk.join(p.strip_prefix(&induk).ok()?.components().next()?))
}

fn dari_tambahan(p: &Path, cfg: &Config) -> bool {
    cfg.dev_tambahan.iter().any(|t| t.path == p)
}

/// Worktree git milik proyek yang dilindungi di dalam folder, sampai 6 tingkat.
pub fn worktree_dilindungi(folder: &Path, cfg: &Config) -> Option<PathBuf> {
    let (dasar, proyek) = (folder.components().count(), cfg.proyek.kini());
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
                    proyek.dilindungi.iter().any(|l| di_dalam(&tujuan, l))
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
