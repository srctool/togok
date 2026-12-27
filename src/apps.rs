//! Aplikasi terpasang beserta datanya, untuk halaman Apps.
//!
//! Kebalikan dari `leftovers.rs`: di sana ragu berarti masih terpasang, di sini ragu berarti datanya
//! TIDAK diikutkan. Data yang cocok dengan dua aplikasi, atau juga dipakai sebuah perintah
//! terminal, disebut di `ditahan` dan tidak dipindah.
use crate::language::Teks;
use crate::leftovers::{Cara, IsiRoot, SisaRoot, UMUM, bundel_di, info_bundel, norm, perintah_dengan_lokasi, subfolder, target_plist};
use crate::rules::{Config, Kategori, Level};
use crate::safety;
use crate::scan::Item;
use crate::t;
use crate::util::*;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// Sisa yang isinya berubah dalam waktu ini mungkin masih dipakai, jadi tidak ikut Select all.
pub(crate) const BARU_HARI: i64 = 14;
pub(crate) const PENGATURAN: &str = "Library/Preferences";
const PER_MESIN: &str = "Library/Preferences/ByHost";
/// Selain folder dari `[sisa]` di rules: tempat baku macOS yang isinya bernama bundle ID.
const TAMBAHAN: [&str; 2] = ["Library/Saved Application State", "Library/Application Scripts"];
/// Hanya di sini nama aplikasi, bukan cuma bundle ID, dianggap cukup.
pub(crate) const DENGAN_NAMA: [&str; 3] = ["Library/Application Support", "Library/Caches", "Library/Logs"];

#[derive(Clone, Debug, Default)]
pub struct Aplikasi {
    pub nama: String,
    pub path: PathBuf,
    pub id: String,
    /// Nama-nama aplikasinya dalam bentuk polos, untuk data yang tidak dinamai dengan ID.
    pub sebutan: Vec<String>,
    pub ukuran: u64,
    pub data: Vec<(PathBuf, u64)>,
    /// Kenapa tiap data dianggap milik aplikasinya, untuk pratinjau uninstall.
    pub reasons: BTreeMap<PathBuf, Teks>,
    /// Data yang ditemukan tetapi tidak otomatis terpilih: hanya cocok namanya, atau mungkin berisi dokumen.
    pub review: Vec<(PathBuf, u64, Teks)>,
    pub ditahan: Vec<(PathBuf, Teks)>,
    /// Sisanya di folder sistem. Ikut dipilih, tetapi dipindah lewat perintah yang disalin pengguna.
    pub root: Vec<SisaRoot>,
    /// Alasan bundelnya tidak bisa dipindah oleh togok.
    pub kunci: Option<Teks>,
    pub catatan: Option<Teks>,
    /// Tanggal terakhir dibuka menurut Spotlight; kosong jika tidak tercatat.
    pub dibuka: String,
    pub terukur: bool,
    /// Aplikasinya sudah tidak ada, hanya datanya yang tersisa.
    pub bekas: bool,
    /// Gambar PNG dari bundelnya.
    pub ikon: Option<std::sync::Arc<Vec<u8>>>,
}

impl Aplikasi {
    pub fn total(&self) -> u64 {
        self.ukuran + self.data.iter().map(|d| d.1).sum::<u64>() + self.ukuran_root()
    }

    pub fn ukuran_root(&self) -> u64 {
        self.root.iter().map(SisaRoot::ukuran).sum()
    }

    pub fn isi_root(&self) -> impl Iterator<Item = &IsiRoot> {
        self.root.iter().flat_map(|r| &r.isi)
    }

    /// Sebagian sisanya bisa dipindah, tetapi hanya lewat perintah.
    pub fn butuh_root(&self) -> bool {
        self.isi_root().any(|i| i.cara != Cara::Tidak)
    }

    /// Ada data yang bisa dibereskan, oleh togok sendiri atau lewat perintah.
    pub fn bisa_dibereskan(&self) -> bool {
        !self.data.is_empty() || !self.review.is_empty() || self.butuh_root()
    }

    /// Tidak ada apa pun lagi yang perlu ditampilkan.
    pub fn bersih(&self) -> bool {
        self.data.is_empty() && self.review.is_empty() && self.ditahan.is_empty() && self.root.is_empty()
    }

    /// Ada data yang tidak otomatis terpilih; pengguna perlu memeriksanya sendiri.
    pub fn needs_review(&self) -> bool {
        !self.review.is_empty()
    }

    /// Semua yang perlu dibaca sebelum memilihnya.
    pub fn peringatan(&self) -> impl Iterator<Item = &Teks> {
        self.kunci.iter().chain(&self.catatan).chain(self.root.iter().filter_map(|r| r.catatan.as_ref()))
    }

    /// Total yang benar-benar berpindah saat uninstall: bundel, datanya, dan sisa yang bisa diurus.
    /// Data yang perlu ditinjau ikut hanya ketika aplikasinya sudah hilang, sebab di tab Removed
    /// pengguna memilihnya satu per satu.
    pub fn moving_total(&self) -> u64 {
        (if self.bekas { 0 } else { self.ukuran })
            + self.data.iter().map(|d| d.1).sum::<u64>()
            + if self.bekas { self.review.iter().map(|d| d.1).sum::<u64>() } else { 0 }
            + self.isi_root().filter(|i| i.cara != Cara::Tidak).map(|i| i.ukuran).sum::<u64>()
    }

    pub fn ukur(&mut self) {
        self.ukuran = if self.bekas { 0 } else { ukur(&self.path).0 };
        // folder yang isinya tidak boleh dibaca juga tidak bisa dipindah, dan ukurannya bukan 0
        let (terbaca, terkunci) = std::mem::take(&mut self.data).into_iter().partition(|d| !d.0.is_dir() || fs::read_dir(&d.0).is_ok());
        self.data = terbaca;
        self.ditahan.extend(terkunci.into_iter().map(|d: (PathBuf, u64)| (d.0, t!("protected by macOS; remove it in Finder"))));
        let mut terbaru = 0;
        for d in &mut self.data {
            let (u, m) = ukur(&d.0);
            (d.1, terbaru) = (u, terbaru.max(m));
        }
        for d in &mut self.review {
            let (u, m) = ukur(&d.0);
            (d.1, terbaru) = (u, terbaru.max(m));
        }
        self.review.sort_by_key(|d| std::cmp::Reverse(d.1));
        if self.bekas && terbaru > 0 {
            self.dibuka = tanggal(terbaru);
            let hari = (sekarang() - terbaru) / 86400;
            if hari < BARU_HARI {
                self.catatan = Some(t!("Changed {0} days ago, so something may still use it.", hari));
            }
        }
        self.data.sort_by_key(|d| std::cmp::Reverse(d.1));
        self.terukur = true;
    }

    /// Yang akan dipindah, bundelnya dulu. Yang sudah tidak ada dilewati.
    pub fn items(&self) -> Vec<Item> {
        let ada = |p: &Path| fs::symlink_metadata(p).is_ok();
        let buat = |p: &Path, ukuran: u64, alasan: Teks| {
            let mut i = Item::baru(Kategori::App, p.to_path_buf(), Level::Tinjau, alasan);
            i.ukuran = ukuran;
            i.proses = vec![pola_proses(&self.path)];
            i
        };
        let mut v = Vec::new();
        if ada(&self.path) {
            v.push(buat(&self.path, self.ukuran, t!("the app itself")));
        }
        v.extend(self.data.iter().filter(|d| ada(&d.0)).map(|d| buat(&d.0, d.1, t!("app data"))));
        // di tab Removed pengguna memilih aplikasinya sendiri, jadi yang tadinya perlu ditinjau ikut
        if self.bekas {
            v.extend(self.review.iter().filter(|d| ada(&d.0)).map(|d| buat(&d.0, d.1, t!("app data"))));
        }
        v
    }

    /// Cache dan log aplikasi: bisa dibuat lagi. Pengaturan dan Application Support tidak ikut.
    pub fn cache_items(&self, cfg: &Config) -> Vec<Item> {
        let akar = [cfg.home.join("Library/Caches"), cfg.home.join("Library/Logs")];
        let ada = |p: &Path| fs::symlink_metadata(p).is_ok();
        self.data
            .iter()
            .filter(|(p, _)| akar.iter().any(|c| di_dalam(p, c)) && ada(p))
            .map(|(p, u)| {
                let mut i = Item::baru(Kategori::App, p.clone(), Level::Tinjau, t!("app cache"));
                i.ukuran = *u;
                i.proses = vec![pola_proses(&self.path)];
                i
            })
            .collect()
    }
}

/// Pola untuk semua program di dalam sebuah bundel.
pub fn pola_proses(bundel: &Path) -> String {
    format!("{}/Contents/", bundel.display())
}

/// Jenis data aplikasi ini, untuk mengelompokkan pratinjau uninstall: cache, log, pengaturan, dan seterusnya.
pub fn kind(p: &Path, cfg: &Config) -> Teks {
    let di = |d: &str| p.starts_with(cfg.home.join(d));
    if di("Library/Caches") {
        t!("Caches")
    } else if di("Library/Logs") {
        t!("Logs")
    } else if di("Library/Preferences") {
        t!("Preferences")
    } else if di("Library/Application Support") {
        t!("Application Support")
    } else if di("Library/Containers") {
        t!("Containers")
    } else if di("Library/Group Containers") {
        t!("Group Containers")
    } else if di("Library/LaunchAgents") {
        t!("Launch Agents")
    } else if di("Library/Saved Application State") {
        t!("Saved Application State")
    } else if di("Library/Application Scripts") {
        t!("Application Scripts")
    } else if di("Library/WebKit") || di("Library/HTTPStorages") {
        t!("Web data")
    } else if p.parent() == Some(&cfg.home) {
        // folder titik dan proyek khusus: namanya sendiri sudah menjelaskan
        Teks::from(nama(p).trim_start_matches('.'))
    } else {
        Teks::from(nama(p.parent().unwrap_or(p)))
    }
}

/// Bundel aplikasi yang boleh dipindah: langsung atau satu tingkat di folder aplikasi, bukan milik Apple.
pub fn bundel_sah(p: &Path, cfg: &Config) -> bool {
    let di = |x: Option<&Path>| x.is_some_and(|x| cfg.folder_aplikasi.iter().any(|f| nyata(f) == x));
    p.extension().is_some_and(|x| x == "app")
        && !p.starts_with("/System")
        && (di(p.parent()) || di(p.parent().and_then(Path::parent)))
        && info_bundel(p).is_some_and(|i| !id_dilindungi(&i.0))
}

/// Satu file pengaturan bernama bundle ID. Satu-satunya isi Library/Preferences yang boleh dipindah.
pub fn pengaturan_sah(p: &Path, cfg: &Config) -> bool {
    let n = nama(p).to_lowercase();
    [PENGATURAN, PER_MESIN].iter().any(|d| p.parent() == Some(&cfg.home.join(d)))
        && n.ends_with(".plist")
        && n.split('.').count() >= 4
        && !id_dilindungi(&n)
        && fs::symlink_metadata(p).is_ok_and(|m| m.is_file())
}

/// Alasan data ini tidak ikut dipindah bersama aplikasinya.
pub(crate) fn tertahan(p: &Path, cfg: &Config) -> Option<Teks> {
    cfg.kecuali.alasan(p).or_else(|| {
        let s = safety::terlarang(&cfg.home, p).filter(|_| !pengaturan_sah(p, cfg))?;
        Some(Teks::kunci(s, vec![]))
    })
}

/// Lokasi yang memang tempat data aplikasi. Folder terlarang tetap dinilai oleh `safety.rs`.
pub fn data_sah(p: &Path, cfg: &Config) -> bool {
    let kakek = p.parent().and_then(Path::parent);
    // file titik seperti .zshrc bukan data aplikasi
    (crate::leftovers::lokasi_sah(p, cfg) && (p.parent() != Some(&cfg.home) || p.is_dir()))
        || TAMBAHAN.iter().any(|t| p.parent() == Some(&cfg.home.join(t)))
        || DENGAN_NAMA.iter().any(|d| kakek == Some(&cfg.home.join(d)))
        || cfg.aturan.aplikasi.iter().flat_map(|a| &a.data).any(|d| cfg.cari(d).iter().any(|x| x == p))
}

pub(crate) fn id_dilindungi(id: &str) -> bool {
    let id = id.to_lowercase();
    id.starts_with("com.apple.") || id.starts_with("group.com.apple.")
        || id == crate::channel::PROD_ID || id.strip_prefix(crate::channel::PROD_ID).is_some_and(|s| s.starts_with('.'))
}

/// True jika `n` adalah ID itu sendiri atau turunannya, misalnya "com.a.b.savedState".
pub(crate) fn cocok_id(n: &str, id: &str) -> bool {
    let n = n.to_lowercase();
    let bagian = id.split('.').count();
    bagian >= 2 && (n == id || (bagian >= 3 && n.strip_prefix(id).is_some_and(|x| x.starts_with('.'))))
}

/// Pembuat yang sama, tetapi datanya dinamai menurut nama aplikasi, bukan ID-nya: ZapFast ber-ID
/// "me.paolino.fastsapp" menulis di "me.paolino.zapfast". Situs kode bersama bukan nama pembuat.
fn cocok_pembuat(n: &str, a: &Aplikasi) -> bool {
    let n = n.to_lowercase();
    let (mut data, mut id) = (n.split('.'), a.id.split('.'));
    let pembuat = (data.next(), data.next());
    pembuat == (id.next(), id.next())
        && !matches!(pembuat.1, None | Some("github" | "gitlab"))
        && id.next().is_some()
        && data.next().is_some_and(|x| a.sebutan.contains(&norm(x)))
}

/// "ABCDE12345.com.a.b" dan "group.com.a.b" menjadi "com.a.b".
pub(crate) fn tanpa_awalan_grup(n: &str) -> &str {
    let tim = |a: &str| a.len() == 10 && a.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
    match n.split_once('.') {
        Some((a, b)) if a == "group" || tim(a) => b,
        _ => n,
    }
}

pub(crate) fn isi(folder: &Path) -> Vec<PathBuf> {
    let Ok(d) = fs::read_dir(folder) else { return vec![] };
    d.flatten().filter(|e| e.file_type().is_ok_and(|t| !t.is_symlink())).map(|e| e.path()).collect()
}

/// Semua aplikasi selain milik Apple dan togok sendiri, urut nama. Ukurannya belum dihitung.
pub fn daftar(cfg: &Config) -> Vec<Aplikasi> {
    let mut hasil = cocokkan(cfg, bundel(cfg));
    hasil.sort_by_key(|a| a.nama.to_lowercase());
    hasil.iter_mut().for_each(|a| a.ikon = ikon(&a.path).map(Into::into));
    lengkapi(&mut hasil);
    hasil
}

/// Satu folder data dan aplikasi terpasang yang memilikinya.
pub struct Pemilik {
    pub data: PathBuf,
    pub nama: String,
    pub app: PathBuf,
}

/// Pemilik semua folder data. Yang diakui lebih dari satu aplikasi tidak ikut.
pub fn pemilik_data(cfg: &Config) -> Vec<Pemilik> {
    let apps = cocokkan(cfg, bundel(cfg));
    let milik = |a: &Aplikasi, data: PathBuf| Pemilik { data, nama: a.nama.clone(), app: a.path.clone() };
    let mut hasil: Vec<Pemilik> = apps.iter().flat_map(|a| a.data.iter().map(|d| milik(a, d.0.clone()))).collect();
    // cache selalu bisa dibuat lagi, jadi di sini akhir ID saja cukup: com.openai.codex menulis di Caches/Codex
    let sudah: BTreeSet<&PathBuf> = apps.iter().flat_map(|a| a.data.iter().map(|d| &d.0).chain(a.ditahan.iter().map(|d| &d.0))).collect();
    for p in subfolder(&cfg.home.join("Library/Caches")).into_iter().filter(|p| !sudah.contains(p)) {
        let n = norm(&nama(&p));
        let mut cocok = apps.iter().filter(|a| n.len() >= 4 && !UMUM.contains(&n.as_str()) && a.id.rsplit('.').next().is_some_and(|x| norm(x) == n));
        if let (Some(a), None) = (cocok.next(), cocok.next()) {
            hasil.push(milik(a, p));
        }
    }
    hasil
}

/// Folder cache ini milik satu aplikasi yang masih terpasang, dan bukan milik macOS.
pub fn cache_sah(p: &Path, cfg: &Config) -> bool {
    !p.components().any(|c| id_dilindungi(&c.as_os_str().to_string_lossy())) && pemilik_data(cfg).iter().any(|m| m.data == p)
}

/// Periksa ulang apa saja milik satu aplikasi yang masih ada, juga setelah bundelnya hilang.
pub fn tersisa(a: &Aplikasi, cfg: &Config) -> Aplikasi {
    let mut semua = bundel(cfg);
    semua.retain(|x| x.path != a.path);
    semua.push(Aplikasi { data: vec![], ditahan: vec![], review: vec![], reasons: BTreeMap::new(), ..a.clone() });
    cocokkan(cfg, semua).pop().unwrap_or_default()
}

/// Data aplikasi yang di dalamnya ada folder milik pengguna. ponytail: hanya folder baku
/// (Documents, Desktop, Downloads, dan Data/Documents di dalam container); isi campur lain
/// tetap dinilai sendiri oleh pengguna. Kalau perlu lebih dalam, naikkan ke pembacaan isinya.
pub(crate) fn holds_documents(p: &Path) -> bool {
    p.is_dir() && ["Documents", "Data/Documents", "Desktop", "Downloads"].iter().any(|d| p.join(d).is_dir())
}

fn bundel(cfg: &Config) -> Vec<Aplikasi> {
    let mut apps = Vec::new();
    // SAFETY: getuid tidak pernah gagal.
    let aku = unsafe { libc::getuid() };
    let program = std::env::current_exe().map(|p| nyata(&p)).unwrap_or_default();
    for p in cfg.folder_aplikasi.iter().filter(|f| !f.starts_with("/System")).flat_map(|f| bundel_di(f)) {
        let Ok(meta) = fs::symlink_metadata(&p) else { continue };
        let Some((id, mut nama_lain)) = info_bundel(&p) else { continue };
        // folder tersembunyi di /Applications adalah sisa updater, bukan aplikasi
        let tersembunyi = p.parent().is_some_and(|i| nama(i).starts_with('.'));
        if meta.is_symlink() || tersembunyi || id_dilindungi(&id) || di_dalam(&program, &nyata(&p)) {
            continue;
        }
        let judul = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        nama_lain.push(judul.clone());
        let kunci = if cfg.kecuali.alasan(&p).is_some() {
            Some(t!("Ignored, on your Exclude list. Remove it from the list in Settings to uninstall this app."))
        } else {
            (meta.uid() != aku).then(|| t!("Only Finder can remove this one. Move it to the Trash there, then come back here to stash its data."))
        };
        let sebutan = nama_lain.iter().map(|n| norm(n)).filter(|n| n.len() >= 3).collect();
        apps.push(Aplikasi { nama: judul, path: p, id: id.to_lowercase(), sebutan, kunci, ..Default::default() });
    }
    apps
}

/// Item di folder yang dinamai menurut nama aplikasi, beserta nama polosnya. Laporan crash dikenali
/// dari nama prosesnya.
pub(crate) fn bernama(cfg: &Config) -> Vec<(PathBuf, String)> {
    let mut hasil = Vec::new();
    for d in DENGAN_NAMA {
        for p in isi(&cfg.home.join(d)) {
            let n = nama(&p);
            // "Kopi.log", dan "kopi-updater" buatan electron-updater
            let polos = n.strip_suffix(".log").or(n.strip_suffix("-updater")).unwrap_or(&n);
            hasil.push((p.clone(), norm(polos)));
        }
    }
    for d in ["Library/Logs/DiagnosticReports", "Library/Application Support/CrashReporter"] {
        for p in isi(&cfg.home.join(d)) {
            if let Some(proses) = proses_crash(&nama(&p)) {
                hasil.push((p, proses));
            }
        }
    }
    hasil
}

/// "Kopi Helper (GPU)-2026-12-01-101010.ips" dan "Kopi_9A1B....plist" menjadi "kopi".
fn proses_crash(n: &str) -> Option<String> {
    let tanggal = |i: &usize| *i > 0 && matches!(n.as_bytes()[i - 1], b'-' | b'_') && n.as_bytes().get(i + 2..i + 5).is_some_and(|x| x[0].is_ascii_digit() && x[1].is_ascii_digit() && x[2] == b'-');
    let depan = match n.match_indices("20").map(|x| x.0).find(tanggal) {
        Some(i) => &n[..i - 1],
        None => n.strip_suffix(".plist")?.rsplit_once('_')?.0,
    };
    Some(norm(depan.split(" Helper").next().unwrap_or(depan)))
}

/// Cocokkan data di home dengan aplikasi. Urutan `apps` tidak berubah.
fn cocokkan(cfg: &Config, mut apps: Vec<Aplikasi>) -> Vec<Aplikasi> {

    // path -> aplikasi yang mengakuinya, alasannya, dan apakah nama itu nama ID atau hanya nama biasa
    let mut klaim: BTreeMap<PathBuf, Vec<(usize, Teks, bool)>> = BTreeMap::new();
    let mut akui = |p: PathBuf, n: usize, alasan: Teks, kuat: bool| {
        let v = klaim.entry(p).or_default();
        if !v.iter().any(|(x, _, _)| *x == n) {
            v.push((n, alasan, kuat));
        }
    };
    // nama di dalam Group Containers bisa dipakai aplikasi lain dari pembuat yang sama, jadi tidak cukup kuat
    for folder in folder_id(cfg) {
        let grup = folder.ends_with("Group Containers");
        for p in isi(&folder) {
            let penuh = nama(&p);
            let n = if grup { tanpa_awalan_grup(&penuh) } else { &penuh };
            for (x, a) in apps.iter().enumerate() {
                if cocok_id(n, &a.id) {
                    akui(p.clone(), x, t!("named after the bundle ID"), true);
                } else if cocok_pembuat(n, a) {
                    akui(p.clone(), x, t!("same vendor, named after the app"), !grup);
                }
            }
        }
    }
    for (p, n) in bernama(cfg) {
        apps.iter().enumerate().filter(|(_, a)| a.sebutan.contains(&n)).for_each(|(x, _)| akui(p.clone(), x, t!("named after the app"), false));
    }
    // vendor/produk: com.google.Chrome menjadi Google/Chrome
    for vendor in DENGAN_NAMA.iter().flat_map(|d| subfolder(&cfg.home.join(d))) {
        for (x, a) in apps.iter().enumerate() {
            let mut b = a.id.splitn(3, '.').skip(1);
            if let (Some(v), Some(produk)) = (b.next(), b.next())
                && nama(&vendor).to_lowercase() == v
            {
                subfolder(&vendor).into_iter().filter(|p| norm(&nama(p)) == norm(produk)).for_each(|p| akui(p, x, t!("under the vendor's folder"), false));
            }
        }
    }
    for p in cfg.cari("~/Library/LaunchAgents/*.plist") {
        let target = target_plist(&p).map(PathBuf::from);
        for (x, a) in apps.iter().enumerate() {
            if cocok_id(&nama(&p), &a.id) {
                akui(p.clone(), x, t!("named after the bundle ID"), true);
            } else if target.as_ref().is_some_and(|t| di_dalam(t, &a.path)) {
                akui(p.clone(), x, t!("starts this app"), true);
            }
        }
    }
    for (x, a) in apps.iter().enumerate() {
        for d in cfg.aturan.aplikasi.iter().filter(|d| d.id.eq_ignore_ascii_case(&a.id)).flat_map(|d| &d.data) {
            cfg.cari(d).into_iter().for_each(|p| akui(p, x, t!("listed in config.toml"), true));
        }
    }
    // folder titik dan folder alat terminal: hanya dari nama, jadi perintah bernama sama didahulukan
    let perintah = perintah_dengan_lokasi(cfg);
    let mut titik: Vec<PathBuf> = subfolder(&cfg.home).into_iter().filter(|p| nama(p).starts_with('.')).collect();
    titik.extend(cfg.aturan.sisa.perintah.iter().flat_map(|a| subfolder(&cfg.di(a))));
    let mut ditahan: Vec<(usize, PathBuf, Teks)> = Vec::new();
    for p in titik {
        let n = norm(&nama(&p));
        for (x, _) in apps.iter().enumerate().filter(|(_, a)| a.sebutan.contains(&n)) {
            // perintah yang hanya tautan ke dalam aplikasinya ikut hilang, jadi bukan pemakai lain
            let lain = perintah.iter().any(|(k, asli)| *k == n && !di_dalam(asli, &nyata(&apps[x].path)));
            if lain {
                ditahan.push((x, p.clone(), t!("also used by the {0} command", nama(&p).trim_start_matches('.'))));
            } else {
                akui(p.clone(), x, t!("named after the app"), false);
            }
        }
    }

    let judul: Vec<String> = apps.iter().map(|a| a.nama.clone()).collect();
    let larangan = |p: &Path| tertahan(p, cfg);
    let ikut: Vec<&PathBuf> = klaim.iter().filter(|(p, v)| v.len() == 1 && larangan(p).is_none()).map(|x| x.0).collect();
    for (p, pemilik) in &klaim {
        for (x, alasan, kuat) in pemilik {
            let bersama: Vec<&str> = pemilik.iter().filter(|(y, _, _)| y != x).map(|(y, _, _)| judul[*y].as_str()).collect();
            if !bersama.is_empty() {
                ditahan.push((*x, p.clone(), t!("also used by {0}", bersama.join(", "))));
            } else if let Some(s) = larangan(p) {
                ditahan.push((*x, p.clone(), s));
            } else if !ikut.iter().any(|q| *q != p && di_dalam(p, q)) {
                // dokumen pengguna di dalam data aplikasi tidak boleh dipilih otomatis
                let alasan = if holds_documents(p) { t!("may hold your documents") } else { alasan.clone() };
                // kecocokan nama saja cukup di lokasi data aplikasi yang baku, bukan di tempat lain
                let baku = DENGAN_NAMA.iter().any(|d| p.starts_with(cfg.home.join(d)));
                if !holds_documents(p) && (*kuat || baku) {
                    apps[*x].data.push((p.clone(), 0));
                    apps[*x].reasons.insert(p.clone(), alasan);
                } else {
                    apps[*x].review.push((p.clone(), 0, alasan));
                }
            }
        }
    }
    for (x, p, s) in ditahan {
        apps[x].ditahan.push((p, s));
    }
    apps
}

/// Tanggal terakhir dibuka, dan catatan untuk aplikasi yang dipasang lewat Homebrew.
fn lengkapi(apps: &mut [Aplikasi]) {
    if apps.is_empty() {
        return;
    }
    let mut args: Vec<&std::ffi::OsStr> = ["-raw", "-name", "kMDItemLastUsedDate"].map(std::ffi::OsStr::new).to_vec();
    args.extend(apps.iter().map(|a| a.path.as_os_str()));
    let (kode, k) = run("/usr/bin/mdls", args, 20);
    let tanggal: Vec<String> = k.split('\0').map(|s| s.chars().take(10).collect()).collect();
    if kode == 0 && tanggal.len() == apps.len() {
        for (a, t) in apps.iter_mut().zip(tanggal) {
            a.dibuka = if t.starts_with("20") { t } else { String::new() };
        }
    }
    for cask in ["/opt/homebrew/Caskroom/*/*/*.app", "/usr/local/Caskroom/*/*/*.app"].iter().flat_map(|p| glob::glob(p).into_iter().flatten().flatten()) {
        let token = cask.ancestors().nth(2).map(nama).unwrap_or_default();
        for a in apps.iter_mut().filter(|a| nyata(&cask) == nyata(&a.path)) {
            a.catatan = Some(t!("Installed with Homebrew. Afterwards, also run: brew uninstall --cask {0}", &token));
        }
    }
}

/// Semua folder di home yang isinya dinamai menurut bundle ID.
pub(crate) fn folder_id(cfg: &Config) -> Vec<PathBuf> {
    cfg.aturan.sisa.aplikasi.iter().map(|a| cfg.di(a)).chain(TAMBAHAN.into_iter().chain([PENGATURAN, PER_MESIN]).map(|a| cfg.home.join(a))).collect()
}

/// PNG kecil dari file .icns bundelnya. None jika tidak ada atau memakai format lain.
fn ikon(bundel: &Path) -> Option<Vec<u8>> {
    use std::io::{Read, Seek, SeekFrom};
    // dari yang paling pas untuk baris daftar
    const URUTAN: [&[u8; 4]; 10] = [b"ic12", b"icp6", b"ic07", b"ic13", b"ic08", b"ic14", b"ic09", b"ic10", b"ic11", b"icp5"];
    let info = plist::Value::from_file(bundel.join("Contents/Info.plist")).ok()?;
    let n = info.as_dictionary()?.get("CFBundleIconFile")?.as_string()?.trim_end_matches(".icns").to_string();
    let mut f = fs::File::open(bundel.join("Contents/Resources").join(format!("{n}.icns"))).ok()?;
    let panjang = f.metadata().ok()?.len();
    let (mut di, mut ada) = (8, Vec::new());
    // tiap bagian: 4 huruf jenis, 4 byte panjang termasuk kepalanya, lalu isinya
    while di + 16 <= panjang {
        let mut k = [0; 16];
        f.seek(SeekFrom::Start(di)).ok()?;
        f.read_exact(&mut k).ok()?;
        let besar = u64::from(u32::from_be_bytes([k[4], k[5], k[6], k[7]]));
        if besar < 16 || di + besar > panjang {
            break;
        }
        if k[8..].starts_with(b"\x89PNG") {
            ada.push(([k[0], k[1], k[2], k[3]], di + 8, besar - 8));
        }
        di += besar;
    }
    let (_, di, besar) = URUTAN.iter().find_map(|u| ada.iter().find(|a| a.0 == **u))?;
    let mut isi = vec![0; *besar as usize];
    f.seek(SeekFrom::Start(*di)).ok()?;
    f.read_exact(&mut isi).ok()?;
    Some(isi)
}
