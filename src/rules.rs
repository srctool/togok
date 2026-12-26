//! Aturan pindai umum (folder rules) dan config per komputer (profil Togok: config.toml).
//!
//! Nama kolom di file TOML berbahasa Inggris; nama lama berbahasa Indonesia tetap terbaca (`alias`).
//!
//! Aturan hanya menentukan apa yang DITAWARKAN. Daftar yang tidak boleh disentuh ada di
//! `safety.rs`, supaya salah edit aturan tidak bisa membuka folder penting.
use crate::exclude::Kecuali;
use crate::impact::Dampak;
use crate::language::Teks;
use crate::projects::{Dasar, Proyek, periksa_dev_root};
use crate::safety;
use crate::settings::Setelan;
use crate::update::{self, Sumber};
use crate::t;
use crate::util::*;
use serde::Deserialize;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    #[serde(rename = "safe", alias = "aman")]
    Aman,
    #[serde(rename = "review", alias = "tinjau")]
    Tinjau,
    #[serde(rename = "info", alias = "catatan")]
    Catatan,
}

impl Level {
    pub fn teks(self) -> &'static str {
        ["safe", "review", "info"][self as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Kategori {
    Dev,
    Active,
    Xcode,
    Android,
    Cache,
    /// Log dan cache web di folder data aplikasi.
    Junk,
    Leftover,
    Project,
    Note,
    /// Aplikasi dan datanya, hanya dari halaman Apps; tidak pernah ikut dipindai.
    App,
    /// File besar, hanya dari halaman Big files; tidak pernah ikut dipindai.
    #[serde(rename = "big")]
    Besar,
}

impl Kategori {
    pub const SEMUA: [Kategori; 9] = [
        Kategori::Dev,
        Kategori::Active,
        Kategori::Xcode,
        Kategori::Android,
        Kategori::Cache,
        Kategori::Junk,
        Kategori::Leftover,
        Kategori::Project,
        Kategori::Note,
    ];
    /// Nama untuk --category dan keluaran JSON.
    pub fn kode(self) -> &'static str {
        ["dev", "active", "xcode", "android", "cache", "junk", "leftover", "project", "note", "app", "big"][self as usize]
    }
    pub fn judul(self) -> Teks {
        let j = [
            "Build output of inactive projects",
            "Build folders of active projects",
            "Xcode (DerivedData and Archives)",
            "Android (Gradle, system images, NDK)",
            "Tool and app caches",
            "App logs and web caches",
            "Possible leftovers of old apps",
            "Inactive projects (whole folder)",
            "Large, but never removed by togok",
            "Apps",
            "Big files",
        ][self as usize];
        Teks::kunci(j, vec![])
    }
    pub fn dari(s: &str) -> Option<Self> {
        Self::SEMUA.into_iter().find(|k| k.kode() == s)
    }
}

/// Folder hasil build, dikenali dari nama DAN bukti di sekitarnya.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Artefak {
    /// Klasifikasi tampilan, terpisah dari aturan keamanan proyek aktif.
    #[serde(rename = "dependency", default)]
    pub dependensi: bool,
    #[serde(rename = "name", alias = "nama")]
    pub nama: String,
    /// Kelompok di halaman Developer; kosong berarti ikut `jenis` milik file aturannya.
    #[serde(rename = "group", alias = "jenis", default)]
    pub jenis: String,
    #[serde(rename = "markers", alias = "penanda", default)]
    pub penanda: Vec<String>,
    #[serde(rename = "contains", alias = "isi_wajib", default)]
    pub isi_wajib: String,
    #[serde(rename = "needs", alias = "butuh", default)]
    pub butuh: Vec<String>,
    #[serde(rename = "needs_in_parents", alias = "butuh_sampai_akar", default)]
    pub butuh_sampai_akar: bool,
    #[serde(rename = "if_missing", alias = "jika_tanpa", default)]
    pub jika_tanpa: String,
    #[serde(rename = "review_without_git", alias = "ragu_tanpa_git", default)]
    pub ragu_tanpa_git: bool,
    #[serde(rename = "search_inside", alias = "telusuri", default)]
    pub telusuri: bool,
    #[serde(rename = "active", alias = "aktif", default)]
    pub aktif: bool,
    #[serde(rename = "active_reason", alias = "alasan_aktif", default)]
    pub alasan_aktif: String,
    #[serde(rename = "processes", alias = "proses", default)]
    pub proses: Vec<String>,
    /// Jika tidak disebut: dependensi diunduh lagi, hasil build dibuat ulang.
    #[serde(rename = "impact")]
    pub dampak: Option<Dampak>,
}

impl Artefak {
    /// True jika folder ini benar hasil build menurut penandanya.
    pub fn cocok(&self, folder: &Path) -> bool {
        nama(folder) == self.nama
            && (self.penanda.is_empty() || folder.parent().is_some_and(|i| ada(i, &self.penanda)))
            && (self.isi_wajib.is_empty() || folder.join(&self.isi_wajib).is_file())
    }
}

pub fn ada(induk: &Path, nama: &[String]) -> bool {
    nama.iter().any(|n| induk.join(n).exists())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Cek {
    DerivedData,
    Avd,
    Ndk,
    Chromium,
    /// Versi Flutter yang tidak dipakai proyek mana pun.
    Fvm,
    /// Folder cache milik aplikasi yang masih terpasang.
    #[serde(rename = "installed-app")]
    AplikasiTerpasang,
}

fn kategori_cache() -> Kategori {
    Kategori::Cache
}

/// Lokasi tetap di home, boleh memakai `*`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lokasi {
    pub path: String,
    /// Kelompok di halaman Developer; kosong berarti ikut `jenis` milik file aturannya.
    #[serde(rename = "group", alias = "jenis", default)]
    pub jenis: String,
    #[serde(rename = "category", alias = "kategori", default = "kategori_cache")]
    pub kategori: Kategori,
    pub level: Level,
    #[serde(rename = "reason", alias = "alasan")]
    pub alasan: String,
    #[serde(rename = "processes", alias = "proses", default)]
    pub proses: Vec<String>,
    #[serde(rename = "check", alias = "cek")]
    pub cek: Option<Cek>,
    /// Hanya ditawarkan jika isinya tidak berubah selama sekian hari.
    #[serde(rename = "unchanged_days", alias = "hari", default)]
    pub hari: i64,
    #[serde(rename = "impact", default)]
    pub dampak: Dampak,
}

/// Folder besar yang hanya disebut, tidak pernah dihapus.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catatan {
    pub path: String,
    /// Kelompok di halaman Developer; kosong berarti ikut `jenis` milik file aturannya.
    #[serde(rename = "group", alias = "jenis", default)]
    pub jenis: String,
    #[serde(rename = "reason", alias = "alasan")]
    pub alasan: String,
}

/// Data tambahan milik aplikasi tertentu, dipakai halaman Apps.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DataAplikasi {
    pub id: String,
    pub data: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Sisa {
    #[serde(rename = "apps", alias = "aplikasi")]
    pub aplikasi: Vec<String>,
    #[serde(rename = "commands", alias = "perintah")]
    pub perintah: Vec<String>,
    #[serde(rename = "app_names", alias = "nama_aplikasi")]
    pub nama_aplikasi: Vec<String>,
    #[serde(rename = "not_apps", alias = "bukan_sisa")]
    pub bukan_sisa: Vec<String>,
}

/// Nama yang mudah dipahami untuk sekelompok akhiran file.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JenisBerkas {
    #[serde(rename = "name", alias = "nama")]
    pub nama: String,
    #[serde(rename = "extensions", alias = "akhiran")]
    pub akhiran: Vec<String>,
}

/// Aturan halaman Big files.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Berkas {
    /// Akhiran folder yang isinya tidak boleh diambil satu per satu.
    #[serde(rename = "packages", alias = "paket")]
    pub paket: Vec<String>,
    /// Seperti `paket`, tetapi boleh dipindah sebagai satu kesatuan.
    #[serde(rename = "whole", alias = "utuh")]
    pub utuh: Vec<String>,
    #[serde(rename = "type", alias = "jenis")]
    pub jenis: Vec<JenisBerkas>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Aturan {
    #[serde(rename = "group", alias = "jenis")]
    pub jenis: String,
    #[serde(rename = "artifact", alias = "artefak")]
    pub artefak: Vec<Artefak>,
    #[serde(rename = "location", alias = "lokasi")]
    pub lokasi: Vec<Lokasi>,
    #[serde(rename = "note", alias = "catatan")]
    pub catatan: Vec<Catatan>,
    #[serde(rename = "app", alias = "aplikasi")]
    pub aplikasi: Vec<DataAplikasi>,
    #[serde(rename = "leftover", alias = "sisa")]
    pub sisa: Sisa,
    #[serde(rename = "files", alias = "berkas")]
    pub berkas: Berkas,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DevTambahan {
    pub path: PathBuf,
    #[serde(rename = "reason", alias = "alasan")]
    pub alasan: String,
    #[serde(rename = "group", alias = "jenis", default)]
    pub jenis: String,
    #[serde(rename = "impact", default)]
    pub dampak: Dampak,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct ConfigMentah {
    dev_root: String,
    #[serde(rename = "active", alias = "aktif")]
    aktif: Vec<String>,
    #[serde(rename = "protected", alias = "dilindungi")]
    dilindungi: Vec<String>,
    #[serde(rename = "skip", alias = "lewati")]
    lewati: Vec<String>,
    min_mb: u64,
    #[serde(rename = "leftover_age_days", alias = "umur_sisa_app_hari")]
    umur_sisa_app_hari: i64,
    #[serde(rename = "still_used_days", alias = "umur_masih_dipakai_hari")]
    umur_masih_dipakai_hari: i64,
    #[serde(rename = "project_age_days", alias = "umur_proyek_hari")]
    umur_proyek_hari: i64,
    #[serde(rename = "leftover_note_mb", alias = "sisa_catatan_mb")]
    sisa_catatan_mb: u64,
    #[serde(rename = "disable", alias = "matikan")]
    matikan: Vec<String>,
    #[serde(rename = "dev_extra", alias = "dev_tambahan")]
    dev_tambahan: Vec<DevTambahan>,
    #[serde(rename = "artifact", alias = "artefak")]
    artefak: Vec<Artefak>,
    #[serde(rename = "location", alias = "lokasi")]
    lokasi: Vec<Lokasi>,
    #[serde(rename = "note", alias = "catatan")]
    catatan: Vec<Catatan>,
    #[serde(rename = "app", alias = "aplikasi")]
    aplikasi: Vec<DataAplikasi>,
    #[serde(rename = "leftover", alias = "sisa")]
    sisa: Sisa,
}

impl Default for ConfigMentah {
    fn default() -> Self {
        Self {
            dev_root: String::new(),
            aktif: vec![],
            dilindungi: vec![],
            lewati: vec![],
            min_mb: 20,
            umur_sisa_app_hari: 90,
            umur_masih_dipakai_hari: 14,
            umur_proyek_hari: 180,
            sisa_catatan_mb: 100,
            matikan: vec![],
            dev_tambahan: vec![],
            artefak: vec![],
            lokasi: vec![],
            catatan: vec![],
            aplikasi: vec![],
            sisa: Sisa::default(),
        }
    }
}

pub struct Config {
    pub home: PathBuf,
    /// Folder pengembangan, proyek aktif, dan yang dilindungi. Bisa berubah selagi aplikasi terbuka.
    pub proyek: Proyek,
    pub lewati: Vec<String>,
    pub min_mb: u64,
    pub umur_sisa_app_hari: i64,
    pub umur_masih_dipakai_hari: i64,
    pub umur_proyek_hari: i64,
    pub sisa_catatan_mb: u64,
    pub dev_tambahan: Vec<DevTambahan>,
    pub aturan: Aturan,
    pub kecuali: Kecuali,
    pub setelan: Setelan,
    /// Asal pembaruan Togok sendiri.
    pub sumber: Sumber,
    /// Folder berisi perintah terminal, untuk menilai apakah sebuah alat masih terpasang.
    pub path_perintah: Vec<PathBuf>,
    pub folder_aplikasi: Vec<PathBuf>,
    /// Catatan macOS tentang semua yang pernah dipasang lewat Installer atau App Store.
    pub catatan_instalasi: PathBuf,
    /// False jika dijalankan dengan HOME tiruan: folder sistem milik Mac ini tidak ikut dinilai.
    pub mac_asli: bool,
    pub file_config: PathBuf,
}

const BAWAAN: [(&str, &str); 11] = [
    ("node.toml", include_str!("../rules/node.toml")),
    ("flutter.toml", include_str!("../rules/flutter.toml")),
    ("android.toml", include_str!("../rules/android.toml")),
    ("apple.toml", include_str!("../rules/apple.toml")),
    ("python.toml", include_str!("../rules/python.toml")),
    ("other-languages.toml", include_str!("../rules/other-languages.toml")),
    ("tools.toml", include_str!("../rules/tools.toml")),
    ("junk.toml", include_str!("../rules/junk.toml")),
    ("app-caches.toml", include_str!("../rules/app-caches.toml")),
    ("apps.toml", include_str!("../rules/apps.toml")),
    ("files.toml", include_str!("../rules/files.toml")),
];
const CONTOH: &str = include_str!("config-example.toml");

/// Jenis untuk hasil build yang aturannya tidak menyebut jenis.
pub const JENIS_LAIN: &str = "Other";

impl Aturan {
    /// Isi jenis yang tidak disebut. Lokasi tanpa jenis bukan milik satu bahasa, misalnya cache editor.
    fn lengkapi(mut self) -> Self {
        let file = std::mem::take(&mut self.jenis);
        let isi = |j: &mut String, bawaan: &str| {
            if j.is_empty() {
                *j = if file.is_empty() { bawaan.to_string() } else { file.clone() };
            }
        };
        for a in &mut self.artefak {
            isi(&mut a.jenis, JENIS_LAIN);
            a.dampak.get_or_insert(Dampak { bangun: !a.dependensi, unduh: a.dependensi, data: false });
        }
        self.catatan.iter_mut().for_each(|c| isi(&mut c.jenis, ""));
        for l in &mut self.lokasi {
            isi(&mut l.jenis, match l.kategori {
                Kategori::Xcode => "Xcode and Swift",
                Kategori::Android => "Android",
                _ => "",
            });
        }
        self
    }

    fn tambah(&mut self, x: Aturan) {
        let x = x.lengkapi();
        self.artefak.extend(x.artefak);
        self.lokasi.extend(x.lokasi);
        self.catatan.extend(x.catatan);
        self.aplikasi.extend(x.aplikasi);
        self.sisa.aplikasi.extend(x.sisa.aplikasi);
        self.sisa.perintah.extend(x.sisa.perintah);
        self.sisa.nama_aplikasi.extend(x.sisa.nama_aplikasi);
        self.sisa.bukan_sisa.extend(x.sisa.bukan_sisa);
        self.berkas.paket.extend(x.berkas.paket);
        self.berkas.utuh.extend(x.berkas.utuh);
        self.berkas.jenis.extend(x.berkas.jenis);
    }

    fn periksa(&self, home: &Path, sumber: &str) -> Result<(), String> {
        for a in &self.artefak {
            let polos = |s: &str| !s.contains('/') && s != "." && s != "..";
            if a.nama.is_empty() || !polos(&a.nama) || !a.penanda.iter().all(|p| !p.is_empty() && polos(p)) {
                return Err(t!("{0}: invalid artifact name or marker: '{1}'", sumber, &a.nama).to_string());
            }
            if a.penanda.is_empty() && a.isi_wajib.is_empty() {
                return Err(t!("{0}: artifact '{1}' needs 'markers' or 'contains' as proof", sumber, &a.nama).to_string());
            }
            if a.nama == ".git" {
                return Err(t!("{0}: '.git' cannot be an artifact", sumber).to_string());
            }
        }
        for l in &self.lokasi {
            if !matches!(l.kategori, Kategori::Cache | Kategori::Junk | Kategori::Xcode | Kategori::Android) {
                return Err(t!("{0}: 'category' of a location must be cache, junk, xcode, or android: {1}", sumber, &l.path).to_string());
            }
        }
        for path in self.lokasi.iter().map(|l| &l.path).chain(self.aplikasi.iter().flat_map(|a| &a.data)) {
            let pola = buka(home, path).ok_or(t!("{0}: the path must start with ~/ : {1}", sumber, path).to_string())?;
            glob::Pattern::new(path).map_err(|e| t!("{0}: invalid pattern in {1}: {2}", sumber, path, e.to_string()).to_string())?;
            if let Some(sebab) = safety::terlarang(home, &pola) {
                return Err(t!("{0}: {1} cannot be used as a cleaning location ({2})", sumber, path, Teks::kunci(sebab, vec![])).to_string());
            }
        }
        for p in self.catatan.iter().map(|c| &c.path).chain(&self.sisa.aplikasi).chain(&self.sisa.perintah) {
            buka(home, p).ok_or(t!("{0}: the path must start with ~/ : {1}", sumber, p).to_string())?;
        }
        Ok(())
    }

    pub fn artefak_untuk(&self, folder: &Path) -> Option<&Artefak> {
        self.artefak.iter().find(|a| a.cocok(folder))
    }

    pub fn nama_artefak(&self, nama: &str) -> bool {
        self.artefak.iter().any(|a| a.nama == nama)
    }
}

/// "~/x" menjadi path lengkap; None jika bukan di home atau memakai "..".
pub fn buka(home: &Path, s: &str) -> Option<PathBuf> {
    let p = home.join(s.strip_prefix("~/").filter(|x| !x.is_empty() && !x.starts_with('/'))?);
    (!ada_titik_dua(&p)).then_some(p)
}

fn baca<T: for<'a> Deserialize<'a>>(teks: &str, sumber: &str) -> Result<T, String> {
    toml::from_str(teks).map_err(|e| format!("{sumber}: {e}"))
}

/// Dengan HOME tiruan, misalnya untuk mencoba, aplikasi asli di komputer ini tidak ikut dilihat.
fn home_asli(home: &Path) -> bool {
    // SAFETY: hasil getpwuid langsung disalin dan hanya dipanggil saat program mulai.
    let asli = unsafe {
        let p = libc::getpwuid(libc::getuid());
        (!p.is_null()).then(|| PathBuf::from(std::ffi::OsStr::from_bytes(std::ffi::CStr::from_ptr((*p).pw_dir).to_bytes())))
    };
    asli.is_none_or(|a| nyata(&a) == home)
}

fn tebak_dev_root(home: &Path) -> PathBuf {
    ["Development", "Developer", "Projects", "projects", "dev", "code", "src", "Documents/GitHub"]
        .iter()
        .map(|n| home.join(n))
        .find(|p| p.is_dir())
        .unwrap_or_else(|| home.join("Development"))
}

impl Config {
    pub fn muat() -> Result<Self, String> {
        let home = std::env::var_os("HOME").map(PathBuf::from).filter(|h| h.is_absolute()).ok_or("HOME is not set")?;
        Self::muat_dari(&home)
    }

    pub fn muat_dari(home: &Path) -> Result<Self, String> {
        let home = nyata(home);
        let prod = nyata(&home.join(".togok"));
        let dev = nyata(&home.join(".togok-dev"));
        if di_dalam(&dev, &prod) || di_dalam(&prod, &dev) {
            return Err("Togok and Togok Dev must have separate data folders".into());
        }
        let file_config = home.join(crate::channel::DATA_DIR).join("config.toml");
        let (mut c, ada) = match fs::read_to_string(&file_config) {
            Ok(t) => (baca::<ConfigMentah>(&t, &file_config.to_string_lossy())?, true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (ConfigMentah::default(), false),
            Err(e) => return Err(format!("{}: {e}", file_config.display())),
        };

        let mut aturan = Aturan::default();
        for (n, isi) in BAWAAN {
            let a: Aturan = baca(isi, n)?;
            a.periksa(&home, n)?;
            aturan.tambah(a);
        }
        let mut tambahan: Vec<_> = fs::read_dir(home.join(crate::channel::DATA_DIR).join("rules"))
            .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml")).collect())
            .unwrap_or_default();
        tambahan.sort();
        for p in tambahan {
            let n = p.to_string_lossy().into_owned();
            let a: Aturan = baca(&fs::read_to_string(&p).map_err(|e| format!("{n}: {e}"))?, &n)?;
            a.periksa(&home, &n)?;
            aturan.tambah(a);
        }
        let lokal = Aturan { jenis: String::new(), artefak: c.artefak, lokasi: c.lokasi, catatan: c.catatan, aplikasi: c.aplikasi, sisa: c.sisa, berkas: Berkas::default() };
        lokal.periksa(&home, "config.toml")?;
        aturan.tambah(lokal);
        aturan.artefak.retain(|a| !c.matikan.contains(&a.nama));
        aturan.lokasi.retain(|l| !c.matikan.contains(&l.path));
        aturan.catatan.retain(|l| !c.matikan.contains(&l.path));

        let dev_root = match c.dev_root.as_str() {
            "" => tebak_dev_root(&home),
            s if s.starts_with('/') => PathBuf::from(s),
            s => buka(&home, s).ok_or(t!("dev_root must start with ~/ or /: {0}", s).to_string())?,
        };
        let dev_root = nyata(&dev_root);
        periksa_dev_root(&home, &dev_root).map_err(|e| e.to_string())?;
        let mac_asli = home_asli(&home);
        let (folder_aplikasi, catatan_instalasi) = if mac_asli {
            (vec!["/Applications".into(), home.join("Applications"), "/System/Applications".into()], "/Library/Receipts/InstallHistory.plist".into())
        } else {
            (vec![home.join("Applications")], home.join("InstallHistory.plist"))
        };
        // aturan sendiri tetap menunjuk ke folder yang sama walau dev_root diganti dari aplikasi
        c.dev_tambahan.iter_mut().for_each(|t| t.path = dev_root.join(&t.path));

        Ok(Self {
            kecuali: Kecuali::muat(&home)?,
            setelan: Setelan::muat(&home)?,
            sumber: Sumber::baru(&home, mac_asli.then(update::aplikasi_ini).flatten()),
            path_perintah: path_perintah(&home),
            folder_aplikasi,
            catatan_instalasi,
            mac_asli,
            lewati: c.lewati,
            min_mb: c.min_mb,
            umur_sisa_app_hari: c.umur_sisa_app_hari,
            umur_masih_dipakai_hari: c.umur_masih_dipakai_hari,
            umur_proyek_hari: c.umur_proyek_hari,
            sisa_catatan_mb: c.sisa_catatan_mb,
            dev_tambahan: c.dev_tambahan,
            proyek: Proyek::muat(&home, Dasar { ada, dev_root, aktif: c.aktif, dilindungi: c.dilindungi })?,
            home,
            aturan,
            file_config,
        })
    }

    /// Semua jenis proyek yang dikenal aturan, urut kemunculannya.
    pub fn jenis(&self) -> Vec<String> {
        let a = &self.aturan;
        let semua = a.artefak.iter().map(|x| &x.jenis).chain(a.lokasi.iter().map(|x| &x.jenis)).chain(a.catatan.iter().map(|x| &x.jenis));
        let lain = JENIS_LAIN.to_string();
        let mut hasil: Vec<String> = Vec::new();
        for j in semua.chain(self.dev_tambahan.iter().map(|x| &x.jenis)).chain([&lain]) {
            if !j.is_empty() && !hasil.contains(j) {
                hasil.push(j.clone());
            }
        }
        hasil
    }

    pub fn karantina(&self) -> PathBuf {
        self.home.join(crate::channel::DATA_DIR).join("stash")
    }

    pub fn singkat(&self, p: &Path) -> String {
        match p.strip_prefix(&self.home) {
            Ok(x) if !x.as_os_str().is_empty() => format!("~/{}", x.display()),
            _ => p.display().to_string(),
        }
    }

    pub fn di(&self, s: &str) -> PathBuf {
        buka(&self.home, s).unwrap_or_else(|| self.home.join(s))
    }

    /// Path yang ada saat ini dan cocok dengan pola sebuah lokasi.
    pub fn cari(&self, pola: &str) -> Vec<PathBuf> {
        self.cari_rinci(pola).0
    }

    /// Seperti `cari`, disertai folder yang isinya tidak boleh dibaca sehingga tidak diketahui.
    pub fn cari_rinci(&self, pola: &str) -> (Vec<PathBuf>, Vec<PathBuf>) {
        let Some(ekor) = pola.strip_prefix("~/") else { return Default::default() };
        let penuh = format!("{}/{ekor}", glob::Pattern::escape(&self.home.to_string_lossy()));
        let (mut cocok, mut tertutup) = (vec![], vec![]);
        for x in glob::glob(&penuh).into_iter().flatten() {
            match x {
                Ok(p) => cocok.push(p),
                Err(e) if e.error().kind() == std::io::ErrorKind::PermissionDenied => tertutup.push(e.path().to_path_buf()),
                Err(_) => {}
            }
        }
        (cocok, tertutup)
    }

    pub fn sesuai_lokasi(&self, p: &Path, kategori: Kategori) -> bool {
        self.lokasi_untuk(p, kategori).is_some()
    }

    /// Aturan lokasi di kategori itu yang persis cocok dengan path ini; pola umum untuk semua aplikasi terakhir.
    pub fn lokasi_untuk(&self, p: &Path, kategori: Kategori) -> Option<&Lokasi> {
        let rel = p.strip_prefix(&self.home).ok()?;
        let opsi = glob::MatchOptions { require_literal_separator: true, ..Default::default() };
        let cocok = self.aturan.lokasi.iter().filter(|l| l.kategori == kategori).filter(|l| {
            let ekor = l.path.strip_prefix("~/").unwrap_or(&l.path);
            glob::Pattern::new(ekor).is_ok_and(|g| g.matches_path_with(rel, opsi))
        });
        cocok.min_by_key(|l| l.cek == Some(Cek::AplikasiTerpasang))
    }

    /// Tulis config awal. Tidak pernah menimpa yang sudah ada.
    pub fn buat_awal(&self) -> Result<PathBuf, String> {
        if self.file_config.exists() {
            return Err(t!("config already exists: {0}", self.singkat(&self.file_config)).to_string());
        }
        let gagal = |e: std::io::Error| e.to_string();
        fs::create_dir_all(self.home.join(crate::channel::DATA_DIR).join("rules")).map_err(gagal)?;
        let isi = CONTOH.replace("{{data_dir}}", crate::channel::DATA_DIR).replace("{{dev_root}}", &self.singkat(&self.proyek.kini().dev_roots[0]));
        fs::write(&self.file_config, isi).map_err(gagal)?;
        Ok(self.file_config.clone())
    }
}

/// Aplikasi yang dibuka dari Finder hanya mendapat PATH minimal, jadi PATH shell login ikut dibaca.
/// Tanpa ini alat yang masih terpasang bisa dikira sudah hilang.
fn path_perintah(home: &Path) -> Vec<PathBuf> {
    let mut semua = std::env::var("PATH").unwrap_or_default();
    if di_bundel() {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
        let (_, k) = run(&shell, ["-ilc", "printf '\\n@@%s@@' \"$PATH\""], 8);
        if let Some(p) = k.rsplit("@@").nth(1) {
            semua = format!("{semua}:{p}");
        }
    }
    let mut hasil: Vec<PathBuf> = semua.split(':').filter(|x| x.starts_with('/')).map(PathBuf::from).collect();
    hasil.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"].map(PathBuf::from));
    hasil.extend([".local/bin", "bin", ".cargo/bin", "go/bin"].map(|x| home.join(x)));
    let mut unik = Vec::new();
    hasil.retain(|p| !unik.contains(p) && { unik.push(p.clone()); true });
    hasil
}

/// True jika dijalankan sebagai Togok.app.
pub fn di_bundel() -> bool {
    std::env::current_exe().is_ok_and(|p| p.to_string_lossy().contains(".app/Contents/MacOS/"))
}
