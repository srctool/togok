//! Utilitas umum: menjalankan perintah, mengukur folder, dan memformat teks.
use std::collections::{HashSet, VecDeque};
use std::fs;
use std::io::{self, Read};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, mpsc};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const MB: u64 = 1 << 20;
pub const GB: u64 = 1 << 30;

/// (kode keluar, stdout). Kode 127 berarti perintah gagal dijalankan atau melewati batas waktu.
pub fn run<I, S>(program: &str, args: I, detik: u64) -> (i32, String)
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    let anak = Command::new(program)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn();
    let Ok(mut anak) = anak else { return (127, String::new()) };
    let mut pipa = anak.stdout.take().expect("stdout dipipa");
    let (kirim, terima) = mpsc::channel();
    std::thread::spawn(move || {
        let mut isi = Vec::new();
        let _ = pipa.read_to_end(&mut isi);
        let _ = kirim.send(isi);
    });
    match terima.recv_timeout(Duration::from_secs(detik)) {
        Ok(isi) => {
            let kode = anak.wait().ok().and_then(|s| s.code()).unwrap_or(127);
            (kode, String::from_utf8_lossy(&isi).into_owned())
        }
        Err(_) => {
            let _ = anak.kill();
            let _ = anak.wait();
            (127, String::new())
        }
    }
}

/// Jalankan fungsi untuk setiap elemen dengan beberapa thread; urutan hasil dipertahankan.
pub fn paralel<T: Send, R: Send>(isi: Vec<T>, fungsi: impl Fn(T) -> R + Sync) -> Vec<R> {
    let n = isi.len();
    let antrean = Mutex::new(isi.into_iter().enumerate().collect::<VecDeque<_>>());
    let hasil = Mutex::new(Vec::with_capacity(n));
    std::thread::scope(|s| {
        for _ in 0..n.min(6) {
            s.spawn(|| loop {
                let Some((i, x)) = antrean.lock().unwrap().pop_front() else { break };
                let r = fungsi(x);
                hasil.lock().unwrap().push((i, r));
            });
        }
    });
    let mut hasil = hasil.into_inner().unwrap();
    hasil.sort_by_key(|(i, _)| *i);
    hasil.into_iter().map(|(_, r)| r).collect()
}

/// Ukuran di disk dan waktu ubah file terbaru. Seperti `du -x`: tidak mengikuti symlink,
/// tidak pindah volume, dan hard link hanya dihitung sekali.
pub fn ukur(path: &Path) -> (u64, i64) {
    let Ok(awal) = fs::symlink_metadata(path) else { return (0, 0) };
    if !awal.is_dir() {
        return (awal.blocks() * 512, awal.mtime());
    }
    let (mut total, mut baru) = (awal.blocks() * 512, 0);
    let mut sudah = HashSet::new();
    let mut antre = vec![path.to_path_buf()];
    while let Some(folder) = antre.pop() {
        let Ok(isi) = fs::read_dir(&folder) else { continue };
        for e in isi.flatten() {
            let Ok(m) = e.metadata() else { continue };
            if m.dev() != awal.dev() || (!m.is_dir() && m.nlink() > 1 && !sudah.insert(m.ino())) {
                continue;
            }
            total += m.blocks() * 512;
            if m.is_dir() {
                antre.push(e.path());
            } else if e.file_name() != ".DS_Store" {
                baru = baru.max(m.mtime());
            }
        }
    }
    (total, baru)
}

/// Jalan ke semua subfolder tanpa mengikuti symlink. `kunjungi` menerima folder, nama subfolder,
/// dan nama file, lalu mengembalikan subfolder yang boleh dimasuki.
pub fn jelajah(akar: &Path, mut kunjungi: impl FnMut(&Path, Vec<String>, &[String]) -> Vec<String>) {
    let mut antre = vec![akar.to_path_buf()];
    while let Some(folder) = antre.pop() {
        let Ok(isi) = fs::read_dir(&folder) else { continue };
        let (mut dirs, mut files) = (Vec::new(), Vec::new());
        for e in isi.flatten() {
            let nama = e.file_name().to_string_lossy().into_owned();
            match e.file_type() {
                Ok(t) if t.is_dir() => dirs.push(nama),
                Ok(_) => files.push(nama),
                Err(_) => {}
            }
        }
        for d in kunjungi(&folder, dirs, &files) {
            antre.push(folder.join(d));
        }
    }
}

/// Hapus file, tautan, atau folder beserta isinya. Symlink tidak diikuti; folder hanya-baca dibuka
/// dulu izinnya lalu dicoba lagi.
pub fn hapus_permanen(p: &Path) -> io::Result<()> {
    if !fs::symlink_metadata(p)?.is_dir() {
        return fs::remove_file(p);
    }
    if fs::remove_dir_all(p).is_ok() {
        return Ok(());
    }
    let buka = |f: &Path| {
        if let Ok(m) = fs::symlink_metadata(f)
            && m.is_dir()
        {
            let _ = fs::set_permissions(f, fs::Permissions::from_mode(m.permissions().mode() | 0o700));
        }
    };
    buka(p);
    jelajah(p, |akar, dirs, _| {
        dirs.iter().for_each(|d| buka(&akar.join(d)));
        dirs
    });
    fs::remove_dir_all(p)
}

pub fn manusia(n: u64) -> String {
    let mut x = n as f64;
    for satuan in ["B", "K", "M"] {
        if x < 1024.0 {
            return format!("{x:.0}{satuan}");
        }
        x /= 1024.0;
    }
    format!("{x:.1}G")
}

/// Umur file terbaru di dalamnya, dalam hari.
pub fn umur_hari(path: &Path) -> i64 {
    (sekarang() - ukur(path).1) / 86400
}

/// Ukuran untuk UI: "12.4 GB".
pub fn ukuran_ui(n: u64) -> String {
    if n >= GB {
        format!("{:.1} GB", n as f64 / GB as f64)
    } else if n >= MB {
        format!("{:.0} MB", n as f64 / MB as f64)
    } else {
        format!("{:.0} KB", n as f64 / 1024.0)
    }
}

pub fn sekarang() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// "2026-12-24 20:54".
pub fn waktu(ts: i64) -> String {
    use chrono::TimeZone;
    chrono::Local.timestamp_opt(ts, 0).single().map_or(String::new(), |t| t.format("%Y-%m-%d %H:%M").to_string())
}

pub fn tanggal(ts: i64) -> String {
    use chrono::TimeZone;
    match chrono::Local.timestamp_opt(ts, 0).single() {
        Some(t) if ts > 0 => t.format("%Y-%m-%d").to_string(),
        _ => String::new(),
    }
}

pub fn tanggal_ubah(p: &Path) -> String {
    tanggal(fs::metadata(p).map_or(0, |m| m.mtime()))
}

pub fn nama(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// True jika anak == induk atau di bawahnya. Tidak peka huruf besar (APFS bawaan).
pub fn di_dalam(anak: &Path, induk: &Path) -> bool {
    let kecil = |p: &Path| p.to_string_lossy().to_lowercase().trim_end_matches('/').to_string();
    let (a, b) = (kecil(anak), kecil(induk));
    a == b || (a.starts_with(&b) && a.as_bytes().get(b.len()) == Some(&b'/'))
}

/// Path asli tanpa symlink; bagian yang belum ada dipertahankan apa adanya.
pub fn nyata(p: &Path) -> PathBuf {
    if let Ok(x) = fs::canonicalize(p) {
        return x;
    }
    match (p.parent(), p.file_name()) {
        (Some(induk), Some(n)) => nyata(induk).join(n),
        _ => p.to_path_buf(),
    }
}

pub fn ada_titik_dua(p: &Path) -> bool {
    p.components().any(|c| c == Component::ParentDir)
}

/// (total, kosong) volume tempat path berada.
pub fn disk(path: &Path) -> (u64, u64) {
    let Ok(c) = std::ffi::CString::new(path.to_string_lossy().as_bytes()) else { return (0, 0) };
    let mut s: libc::statfs = unsafe { std::mem::zeroed() };
    // SAFETY: c adalah string C yang sah dan s cukup besar untuk hasilnya.
    if unsafe { libc::statfs(c.as_ptr(), &mut s) } != 0 {
        return (0, 0);
    }
    (s.f_blocks * s.f_bsize as u64, s.f_bavail * s.f_bsize as u64)
}

/// Kutip untuk shell, dipakai pada perintah yang disalin pengguna.
pub fn kutip(s: &str) -> String {
    let aman = |c: char| c.is_ascii_alphanumeric() || "@%+=:,./-_".contains(c);
    if !s.is_empty() && s.chars().all(aman) { s.to_string() } else { format!("'{}'", s.replace('\'', "'\"'\"'")) }
}
