//! Memindahkan ke karantina, memulihkan, dan menghapus permanen.
//! Manifest dengan nama kolom lama, termasuk dari versi Python, tetap terbaca.
use crate::apps;
use crate::history::{Aksi, Pencatat};
use crate::language::Teks;
use crate::rules::{Config, Kategori};
use crate::running;
use crate::safety;
use crate::scan::Item;
use crate::t;
use crate::util::*;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Isi {
    #[serde(rename = "origin", alias = "asal")]
    pub asal: PathBuf,
    #[serde(rename = "stashed", alias = "karantina")]
    pub karantina: PathBuf,
    #[serde(rename = "size", alias = "ukuran")]
    pub ukuran: u64,
    /// Penghapusan sudah dimulai: isinya mungkin tidak lengkap, jadi tidak boleh dipulihkan.
    #[serde(rename = "partly_deleted", alias = "terhapus_sebagian", default, skip_serializing_if = "std::ops::Not::not")]
    pub terhapus_sebagian: bool,
    /// Kosong pada karantina yang dibuat sebelum ada riwayat.
    #[serde(rename = "kind", alias = "jenis", default, skip_serializing_if = "String::is_empty")]
    pub jenis: String,
    #[serde(rename = "reason", alias = "alasan", default, skip_serializing_if = "String::is_empty")]
    pub alasan: String,
    /// Berisi pekerjaan yang hanya ada di komputer ini.
    #[serde(rename = "at_risk", alias = "berisiko", default, skip_serializing_if = "std::ops::Not::not")]
    pub berisiko: bool,
}

/// Nama folder Stash sebelum memakai bahasa Inggris.
const FOLDER_LAMA: &str = "karantina";

pub struct Hasil {
    pub sesi: Option<PathBuf>,
    pub pindah: Vec<Isi>,
    pub dilewati: Vec<(Item, Teks)>,
}

fn tulis_manifest(sesi: &Path, data: &[Isi]) -> io::Result<()> {
    let tmp = sesi.join("manifest.json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(data)?)?;
    fs::rename(tmp, sesi.join("manifest.json"))
}

fn baca_manifest(sesi: &Path) -> io::Result<Vec<Isi>> {
    let mut data: Vec<Isi> = serde_json::from_slice(&fs::read(sesi.join("manifest.json"))?)?;
    // sesi yang ikut pindah dari folder lama masih mencatat path lamanya
    if let (Some(nama), Some(togok)) = (sesi.file_name(), sesi.parent().and_then(Path::parent)) {
        let lama = togok.join(FOLDER_LAMA).join(nama);
        for c in &mut data {
            if let Ok(ekor) = c.karantina.strip_prefix(&lama) {
                c.karantina = sesi.join(ekor);
            }
        }
    }
    Ok(data)
}

/// Pindahkan sesi dari folder yang dulu bernama `karantina` ke `stash`. Aman diulang: setiap sesi
/// dipindah utuh, dan yang namanya sudah ada dibiarkan di tempat lama.
pub fn pindahkan_folder_lama(cfg: &Config) -> io::Result<()> {
    let baru = cfg.karantina();
    let lama = baru.with_file_name(FOLDER_LAMA);
    if !fs::symlink_metadata(&lama).is_ok_and(|m| m.is_dir()) {
        return Ok(());
    }
    fs::DirBuilder::new().recursive(true).mode(0o700).create(&baru)?;
    for sesi in crate::leftovers::subfolder(&lama) {
        let tujuan = baru.join(nama(&sesi));
        if fs::symlink_metadata(&tujuan).is_err() {
            fs::rename(&sesi, &tujuan)?;
        }
    }
    let _ = fs::remove_file(lama.join(".DS_Store"));
    let _ = fs::remove_dir(&lama); // gagal jika masih ada isinya, dan itu memang harus tetap ada
    Ok(())
}

pub fn pindahkan(items: &[Item], cfg: &Config) -> io::Result<Hasil> {
    pindah(items, cfg, Aksi::Stash, &[])
}

/// Pindahkan aplikasi beserta datanya. Kalau item pertama adalah bundelnya dan itu gagal, datanya
/// tidak disentuh, supaya tidak ada aplikasi yang tertinggal tanpa datanya.
pub fn copot(nama: &str, items: &[Item], cfg: &Config) -> io::Result<Hasil> {
    pindah(items, cfg, Aksi::Uninstall, &vec![format!("{nama} (app)"); items.len()])
}

/// Cache dan log aplikasi: aplikasinya dan pengaturannya tetap.
pub fn stash_cache(nama: &str, items: &[Item], cfg: &Config) -> io::Result<Hasil> {
    pindah(items, cfg, Aksi::Cleanup, &vec![format!("{nama} (app cache)"); items.len()])
}

/// Pindahkan data beberapa aplikasi yang sudah tidak ada, semuanya dalam satu sesi.
pub fn simpan_bekas(isi: Vec<(String, Vec<Item>)>, cfg: &Config) -> io::Result<Hasil> {
    let (label, items): (Vec<String>, Vec<Item>) = isi.into_iter().flat_map(|(nama, d)| d.into_iter().map(move |i| (format!("{nama} (app data)"), i))).unzip();
    pindah(&items, cfg, Aksi::Stash, &label)
}

/// `label` sejajar dengan `items`; kosong berarti jenisnya dibaca dari path.
fn pindah(items: &[Item], cfg: &Config, aksi: Aksi, label: &[String]) -> io::Result<Hasil> {
    let bundel_dulu = aksi == Aksi::Uninstall && items.first().is_some_and(|i| apps::bundel_sah(&i.path, cfg));
    cfg.kecuali.baca_ulang().map_err(io::Error::other)?;
    let mut riwayat = Pencatat::mulai(cfg, aksi)?;
    running::potret_baru();
    let akar = cfg.karantina();
    let sesi = akar.join(chrono::Local::now().format("%Y%m%d-%H%M%S-%6f").to_string());
    fs::DirBuilder::new().recursive(true).mode(0o700).create(&akar)?;
    fs::DirBuilder::new().mode(0o700).create(&sesi)?;
    let volume = fs::metadata(&sesi)?.dev();
    let (mut pindah, mut dilewati) = (Vec::new(), Vec::new());
    for (n, i) in items.iter().enumerate() {
        if bundel_dulu && !dilewati.is_empty() && pindah.is_empty() {
            break;
        }
        let mut tolak = safety::alasan_tolak(i, cfg);
        if tolak.is_none() && !fs::symlink_metadata(&i.path).is_ok_and(|m| m.dev() == volume) {
            tolak = Some(t!("on another volume"));
        }
        if let Some(s) = tolak {
            dilewati.push((i.clone(), s));
            continue;
        }
        let wadah = sesi.join((n + 1).to_string());
        fs::create_dir(&wadah)?;
        let tujuan = wadah.join(nama(&i.path));
        pindah.push(Isi {
            asal: i.path.clone(),
            karantina: tujuan.clone(),
            ukuran: i.ukuran,
            terhapus_sebagian: false,
            jenis: match label.get(n) {
                Some(l) => l.clone(),
                None if i.kategori == Kategori::Project => t!("Whole project").to_string(),
                None if i.kategori == Kategori::Besar => t!("Big file").to_string(),
                None => jenis(&i.path, cfg).to_string(),
            },
            alasan: i.alasan.to_string(),
            berisiko: i.berisiko,
        });
        tulis_manifest(&sesi, &pindah)?; // ditulis sebelum pindah supaya selalu bisa dipulihkan
        if let Err(e) = fs::rename(&i.path, &tujuan) {
            pindah.pop();
            tulis_manifest(&sesi, &pindah)?;
            fs::remove_dir(&wadah)?;
            let di_container = di_dalam(&i.path, &cfg.home.join("Library/Containers"));
            let sebab = if e.kind() == io::ErrorKind::PermissionDenied && di_container {
                t!("protected by macOS; delete it yourself in Finder")
            } else if e.kind() == io::ErrorKind::PermissionDenied && apps::bundel_sah(&i.path, cfg) {
                t!("blocked by macOS; allow {0} in System Settings > Privacy & Security > App Management, then try again", crate::channel::NAME)
            } else {
                e.to_string().into()
            };
            dilewati.push((i.clone(), sebab));
        } else if let Some(c) = pindah.last() {
            riwayat.catat(c, cfg)?;
        }
    }
    let kosong = pindah.is_empty();
    if kosong {
        fs::remove_file(sesi.join("manifest.json")).or_else(abaikan_tidak_ada)?;
        fs::remove_dir(&sesi)?; // sengaja bukan remove_dir_all: isinya harus benar-benar kosong
    }
    Ok(Hasil { sesi: (!kosong).then_some(sesi), pindah, dilewati })
}

fn abaikan_tidak_ada(e: io::Error) -> io::Result<()> {
    if e.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(e) }
}

/// Semua sesi karantina, yang terlama dulu. Sesi yang catatannya rusak dilewati, tidak dihapus.
pub fn daftar(cfg: &Config) -> Vec<(PathBuf, Vec<Isi>)> {
    let sesi = crate::leftovers::subfolder(&cfg.karantina());
    sesi.into_iter().filter_map(|s| baca_manifest(&s).ok().map(|d| (s, d))).collect()
}

/// Path di catatan harus benar-benar <sesi>/<nomor>/<nama>, supaya catatan yang diubah tidak bisa
/// mengarahkan penghapusan ke tempat lain.
fn periksa(sesi: &Path, data: &[Isi], cfg: &Config) -> io::Result<()> {
    let salah = |s: Teks| io::Error::new(io::ErrorKind::InvalidInput, s.to_string());
    if sesi.parent() != Some(&cfg.karantina()) || sesi.is_symlink() || ada_titik_dua(sesi) {
        return Err(salah(t!("not a stash session")));
    }
    let wajar = |c: &Isi| {
        let wadah = c.karantina.parent();
        wadah.and_then(Path::parent) == Some(sesi) && !ada_titik_dua(&c.karantina) && !wadah.is_some_and(Path::is_symlink)
    };
    if data.iter().all(wajar) { Ok(()) } else { Err(salah(t!("the stash record looks tampered with"))) }
}

/// Kembalikan isi sesi; `hanya` membatasi ke path karantina tertentu.
/// Hasil: (yang pulih, yang dilewati beserta sebabnya).
pub fn pulihkan(sesi: &Path, hanya: Option<&[PathBuf]>, cfg: &Config, riwayat: &mut Pencatat) -> io::Result<(Vec<Isi>, Vec<(PathBuf, Teks)>)> {
    let data = baca_manifest(sesi)?;
    periksa(sesi, &data, cfg)?;
    let (mut sisa, mut pulih, mut lewat) = (Vec::new(), Vec::new(), Vec::new());
    let mut dicatat = Ok(()); // manifest tetap ditulis walau riwayat gagal
    for c in data {
        if hanya.is_some_and(|h| !h.contains(&c.karantina)) {
            sisa.push(c);
            continue;
        }
        if fs::symlink_metadata(&c.karantina).is_err() {
            lewat.push((c.asal, t!("no longer in the stash")));
            continue;
        }
        let sebab = if c.terhapus_sebagian {
            Some(t!("part of it was already deleted"))
        } else if fs::symlink_metadata(&c.asal).is_ok() {
            Some(t!("a newer one already exists at the original location"))
        } else {
            let induk = c.asal.parent().unwrap_or(&cfg.home);
            fs::create_dir_all(induk).and_then(|_| fs::rename(&c.karantina, &c.asal)).err().map(|e| e.to_string().into())
        };
        match sebab {
            Some(s) => {
                lewat.push((c.asal.clone(), s));
                sisa.push(c);
            }
            None => {
                let _ = fs::remove_dir(c.karantina.parent().unwrap_or(sesi));
                dicatat = dicatat.and(riwayat.catat(&c, cfg));
                pulih.push(c);
            }
        }
    }
    if sisa.is_empty() {
        buang_sesi(sesi)?;
    } else {
        tulis_manifest(sesi, &sisa)?;
    }
    dicatat.map(|_| (pulih, lewat))
}

/// Hapus catatan dan folder sesi yang sudah kosong. Gagal jika ternyata masih ada isinya.
fn buang_sesi(sesi: &Path) -> io::Result<()> {
    for wadah in crate::leftovers::subfolder(sesi) {
        fs::remove_dir(wadah)?;
    }
    fs::remove_file(sesi.join("manifest.json")).or_else(abaikan_tidak_ada)?;
    let _ = fs::remove_file(sesi.join(".DS_Store"));
    fs::remove_dir(sesi)
}

/// Hapus permanen isi karantina. Tidak bisa dibatalkan.
pub fn hapus(sesi: &Path, hanya: Option<&[PathBuf]>, cfg: &Config, riwayat: &mut Pencatat) -> io::Result<()> {
    let data = baca_manifest(sesi)?;
    periksa(sesi, &data, cfg)?;
    let mut sisa = data;
    for k in sisa.iter().map(|c| c.karantina.clone()).filter(|k| hanya.is_none_or(|h| h.contains(k))).collect::<Vec<_>>() {
        for c in sisa.iter_mut().filter(|c| c.karantina == k) {
            c.terhapus_sebagian = true;
        }
        tulis_manifest(sesi, &sisa)?;
        if let Some(wadah) = k.parent().filter(|w| w.exists()) {
            hapus_permanen(wadah)?;
        }
        let hilang: Vec<Isi> = sisa.extract_if(.., |c| c.karantina == k).collect();
        tulis_manifest(sesi, &sisa)?;
        hilang.iter().try_for_each(|c| riwayat.catat(c, cfg))?;
    }
    if sisa.is_empty() { buang_sesi(sesi) } else { Ok(()) }
}

pub fn jenis_isi(c: &Isi, cfg: &Config) -> String {
    if c.jenis.is_empty() { jenis(&c.asal, cfg).to_string() } else { c.jenis.clone() }
}

/// Jenis item karantina, dibaca dari lokasi asalnya.
pub fn jenis(asal: &Path, cfg: &Config) -> Teks {
    let (n, xcode) = (nama(asal), cfg.home.join("Library/Developer/Xcode"));
    if cfg.proyek.kini().di_dalam_akar(asal) {
        return if cfg.aturan.nama_artefak(&n) { t!("{0} (project)", n) } else { t!("Other in the projects folder") };
    }
    if let Some(x) = asal.strip_prefix(&xcode).ok().and_then(|r| r.components().next()) {
        return format!("Xcode {}", x.as_os_str().to_string_lossy()).into();
    }
    if di_dalam(asal, &cfg.home.join("Library/Android")) {
        return "Android SDK".into();
    }
    if di_dalam(asal, &cfg.home.join(".gradle")) {
        return "Gradle".into();
    }
    if cfg.sesuai_lokasi(asal, Kategori::Junk)
        && let Some(f) = safety::folder_data(asal, cfg)
    {
        return t!("{0} logs and cache", nama(&f));
    }
    if crate::rules::Kategori::SEMUA.iter().any(|k| cfg.sesuai_lokasi(asal, *k)) {
        return t!("{0} cache", n);
    }
    t!("App leftovers")
}
