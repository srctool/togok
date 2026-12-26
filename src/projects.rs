//! Folder pengembangan dan proyek yang dilindungi: gabungan `config.toml`, yang ditulis tangan dan tidak
//! pernah diubah oleh togok, dengan pilihan dari aplikasi di `projects.json` dalam profil yang sama.
//!
//! Jika keduanya berbeda, yang paling ketat berlaku: aplikasi bisa menambah perlindungan, tetapi tidak
//! bisa melepas yang tertulis di `config.toml`. Di dalam satu file, tanda yang lebih khusus yang berlaku.
pub(crate) mod activity;
pub(crate) mod rebuild;
use crate::language::Teks;
use crate::rules::buka;
use crate::t;
use crate::util::*;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, RwLock};

/// Isi `projects.json`. Path ditulis utuh atau diawali `~/`, jadi tidak bergeser saat foldernya diganti.
/// Kolom yang salah tulis ditolak, supaya perlindungan tidak hilang tanpa terlihat.
#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Isi {
    /// Folder induk proyek pilihan aplikasi. Kosong atau tidak ada berarti kembali ke `config.toml`.
    #[serde(skip_serializing_if = "Option::is_none")]
    dev_roots: Option<Vec<String>>,
    /// Cara tulis lama dengan satu folder, tetap dibaca supaya pilihan lama tidak hilang.
    #[serde(skip_serializing_if = "Option::is_none")]
    dev_root: Option<String>,
    /// None sampai pengguna menentukan proyek mana yang masih aktif.
    #[serde(skip_serializing_if = "Option::is_none")]
    active: Option<Vec<String>>,
    protected: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tanda {
    Biasa,
    /// Masih dikerjakan: hanya hasil build-nya yang ditawarkan, dan harus dipilih sendiri.
    Aktif,
    /// Tidak pernah disentuh.
    Dilindungi,
}

/// Yang tertulis di `config.toml`.
pub(crate) struct Dasar {
    pub(crate) ada: bool,
    pub(crate) dev_root: PathBuf,
    pub(crate) aktif: Vec<String>,
    pub(crate) dilindungi: Vec<String>,
}

/// Hasil gabungan yang berlaku sekarang.
#[derive(Debug)]
pub struct Daftar {
    /// Pilihan unik, termasuk subfolder agar tetap dipilih jika induknya dilepas.
    pub dev_roots: Vec<PathBuf>,
    pub(crate) folder_dipilih: bool,
    pub aktif: Vec<PathBuf>,
    /// Termasuk semua proyek aktif.
    pub dilindungi: Vec<PathBuf>,
    /// Proyek aktif yang hasil build-nya boleh ditawarkan.
    pub berbuild: Vec<PathBuf>,
    /// False jika proyek aktif belum pernah ditentukan, di `config.toml` maupun di aplikasi.
    pub diketahui: bool,
    // Pisahkan sumber tanda agar editor hanya mengubah pilihan dari aplikasi.
    pub(crate) pilihan: Vec<(PathBuf, Tanda)>,
    aturan: Vec<(PathBuf, Tanda)>,
}

impl Daftar {
    /// Telusuri dari luar agar repo dan lockfile induk tetap dikenali, apa pun urutan pilihan.
    pub(crate) fn akar_pindai(&self) -> impl Iterator<Item = &PathBuf> {
        self.dev_roots.iter().filter(|p| !self.dev_roots.iter().any(|q| q != *p && p.starts_with(q)))
    }

    pub fn akar_dari(&self, p: &Path) -> Option<&Path> {
        self.dev_roots.iter().filter(|r| p.starts_with(r)).min_by_key(|r| r.components().count()).map(PathBuf::as_path)
    }

    /// True jika path ada di salah satu folder induk.
    pub fn di_dalam_akar(&self, p: &Path) -> bool {
        self.dev_roots.iter().any(|r| p.starts_with(r))
    }

    /// Folder induk yang dipilih tidak boleh ikut dipindahkan ke Stash.
    pub(crate) fn memuat_akar(&self, p: &Path) -> bool {
        self.dev_roots.iter().any(|r| di_dalam(r, p))
    }

    /// Batas dari config.toml yang berlaku bagi proyek ini, termasuk dari induknya.
    pub(crate) fn batas(&self, path: &Path) -> Tanda {
        self.aturan.iter().filter(|(p, _)| di_dalam(path, p))
            .max_by_key(|(p, _)| p.components().count()).map_or(Tanda::Biasa, |(_, t)| *t)
    }

    /// True jika path berada di proyek aktif dan tidak ada perlindungan yang lebih khusus untuknya.
    pub fn boleh_build(&self, p: &Path) -> bool {
        let aktif: Vec<_> = self.berbuild.iter().filter(|a| di_dalam(p, a)).collect();
        !aktif.is_empty() && self.dilindungi.iter().filter(|l| di_dalam(p, l)).all(|l| aktif.iter().any(|a| di_dalam(a, l)))
    }
}

pub struct Proyek {
    home: PathBuf,
    file: PathBuf,
    dasar: Dasar,
    kini: RwLock<Arc<Daftar>>,
    menulis: Mutex<()>,
}

impl Proyek {
    pub(crate) fn muat(home: &Path, dasar: Dasar) -> Result<Self, String> {
        let file = home.join(crate::channel::DATA_DIR).join("projects.json");
        let kini = baca(&file).and_then(|i| gabung(home, &dasar, &i).map_err(|e| format!("{}: {e}", file.display())))?;
        Ok(Self { home: home.to_path_buf(), file, dasar, kini: RwLock::new(Arc::new(kini)), menulis: Mutex::default() })
    }

    /// Salinan yang berlaku saat ini. Ambil lagi setiap kali menilai, karena bisa berubah selagi aplikasi terbuka.
    pub fn kini(&self) -> Arc<Daftar> {
        self.kini.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Folder dari config.toml atau hasil deteksi sebelum pilihan pengguna.
    pub fn folder_dasar(&self) -> &Path {
        &self.dasar.dev_root
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    /// Ganti daftar folder induk proyek. Daftar kosong kembali ke `config.toml`, atau ke folder yang terdeteksi.
    pub fn atur_folder(&self, folder: &[&Path]) -> Result<(), Teks> {
        let mut tulisan = Vec::new();
        for p in folder {
            let s = self.tulisan(p)?;
            if !tulisan.contains(&s) { tulisan.push(s); }
        }
        self.ubah(|i| {
            i.dev_root = None; // cara tulis lama tidak dipakai lagi
            i.dev_roots = (!tulisan.is_empty()).then_some(tulisan);
        })
    }

    /// Tandai beberapa proyek sekaligus. Daftar kosong berarti pengguna sudah menjawab: tidak ada yang aktif.
    pub fn tandai(&self, daftar: &[(PathBuf, Tanda)]) -> Result<(), Teks> {
        let baru = daftar.iter().map(|(p, t)| Ok((nyata(p), self.tulisan(p)?, *t))).collect::<Result<Vec<_>, Teks>>()?;
        self.ubah(|i| {
            let aktif = i.active.get_or_insert_default();
            for (asli, tulisan, tanda) in baru {
                for d in [&mut *aktif, &mut i.protected] {
                    d.retain(|s| !urai(&self.home, s).is_ok_and(|x| sama(&nyata(&x), &asli)));
                }
                match tanda {
                    Tanda::Biasa => {}
                    Tanda::Aktif => aktif.push(tulisan),
                    Tanda::Dilindungi => i.protected.push(tulisan),
                }
            }
        })
    }

    fn tulisan(&self, p: &Path) -> Result<String, Teks> {
        let s = match p.strip_prefix(&self.home) {
            Ok(x) if !x.as_os_str().is_empty() => Path::new("~").join(x),
            _ => p.to_path_buf(),
        };
        let s = s.to_str().ok_or_else(|| t!("the folder name cannot be saved: {0}", p.display().to_string()))?;
        urai(&self.home, s).map(|_| s.to_string())
    }

    /// Filenya dibaca ulang dulu, karena bisa diubah dengan editor atau dari jendela lain. Yang tidak sah
    /// atau gagal disimpan tidak berlaku, dan file yang tidak terbaca tidak ditimpa.
    fn ubah(&self, f: impl FnOnce(&mut Isi)) -> Result<(), Teks> {
        let _tunggu = self.menulis.lock().unwrap_or_else(PoisonError::into_inner);
        let mut isi = baca(&self.file)?;
        f(&mut isi);
        let baru = gabung(&self.home, &self.dasar, &isi)?;
        self.simpan(&isi).map_err(|e| t!("could not save the projects: {0}", e.to_string()))?;
        *self.kini.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(baru);
        Ok(())
    }

    fn simpan(&self, isi: &Isi) -> io::Result<()> {
        fs::create_dir_all(self.file.parent().unwrap_or(&self.home))?;
        let tmp = self.file.with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(isi)?)?;
        fs::rename(tmp, &self.file)
    }
}

fn baca(file: &Path) -> Result<Isi, String> {
    match fs::read(file) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("{}: {e}", file.display())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Isi::default()),
        Err(e) => Err(format!("{}: {e}", file.display())),
    }
}

fn urai(home: &Path, s: &str) -> Result<PathBuf, Teks> {
    let p = if s.starts_with('/') { Some(PathBuf::from(s)).filter(|p| !ada_titik_dua(p)) } else { buka(home, s) };
    p.ok_or_else(|| t!("the path must start with ~/ or /: {0}", s))
}

fn sama(a: &Path, b: &Path) -> bool {
    di_dalam(a, b) && di_dalam(b, a)
}

/// Syarat yang berlaku untuk semua `dev_root`, termasuk yang ditulis di `config.toml`.
pub(crate) fn periksa_dev_root(home: &Path, asli: &Path) -> Result<(), Teks> {
    if [".togok", ".togok-dev"].iter().any(|d| di_dalam(asli, &nyata(&home.join(d)))) {
        return Err(t!("dev_root cannot be inside Togok data"));
    }
    if di_dalam(home, asli) {
        return Err(t!("dev_root cannot be the home folder or its parent"));
    }
    Ok(())
}

/// Di dalam `dev_root` daftar folder terlarang tidak berlaku, jadi pilihan dari aplikasi dibatasi lebih ketat.
/// Tempat lain masih bisa ditulis sendiri di `config.toml`.
fn periksa_pilihan(home: &Path, asli: &Path) -> Result<(), Teks> {
    periksa_dev_root(home, asli)?;
    let sah = match asli.strip_prefix(home) {
        Ok(x) => x.components().next().is_some_and(|c| {
            let c = c.as_os_str().to_string_lossy();
            !c.starts_with('.') && !["Library", "Applications", "Movies", "Music", "Pictures"].iter().any(|x| c.eq_ignore_ascii_case(x))
        }),
        Err(_) => asli.strip_prefix("/Volumes").is_ok_and(|x| matches!(x.components().next(), Some(Component::Normal(_)))),
    };
    if sah { Ok(()) } else { Err(t!("choose a projects folder in your home folder or on another disk, outside app data and media folders")) }
}

/// True jika proyek aktif ini dilindungi sepenuhnya oleh file yang satunya.
fn terkunci(a: &Path, lindung: &[PathBuf], aktif: &[PathBuf]) -> bool {
    lindung.iter().any(|l| di_dalam(a, l) && !aktif.iter().any(|x| di_dalam(a, x) && di_dalam(x, l)))
}

fn gabung(home: &Path, dasar: &Dasar, isi: &Isi) -> Result<Daftar, Teks> {
    let lokasi = isi.dev_roots.as_deref().unwrap_or(isi.dev_root.as_slice());
    let mut dev_roots = Vec::new();
    for s in lokasi {
        let p = nyata(&urai(home, s)?);
        // Lokasi khusus dari config.toml boleh dipertahankan saat menambah folder lain.
        if p != dasar.dev_root { periksa_pilihan(home, &p)?; }
        if !dev_roots.contains(&p) { dev_roots.push(p); }
    }
    if dev_roots.is_empty() { dev_roots.push(dasar.dev_root.clone()); }
    // Proyek di config.toml relatif terhadap dev_root miliknya sendiri, jadi tetap dilindungi setelah foldernya
    // diganti. Yang bernama sama di folder baru ikut dilindungi.
    let dari_config = |d: &[String]| -> Vec<PathBuf> {
        let baru = dev_roots.iter().flat_map(|r| d.iter().map(|s| r.join(s))).filter(|p| p.exists());
        unik(d.iter().map(|s| dasar.dev_root.join(s)).chain(baru).map(|p| nyata(&p)))
    };
    let dari_aplikasi = |d: &[String]| d.iter().map(|s| urai(home, s).map(|p| nyata(&p))).collect::<Result<Vec<_>, _>>();
    let (c_aktif, c_lindung) = (dari_config(&dasar.aktif), dari_config(&dasar.dilindungi));
    let (a_aktif, a_lindung) = (dari_aplikasi(isi.active.as_deref().unwrap_or_default())?, dari_aplikasi(&isi.protected)?);

    let berbuild = c_aktif.iter().filter(|a| !terkunci(a, &a_lindung, &a_aktif))
        .chain(a_aktif.iter().filter(|a| !terkunci(a, &c_lindung, &c_aktif)))
        .filter(|a| dev_roots.iter().any(|r| a.starts_with(r))).cloned();
    let berbuild = unik(berbuild);
    let tanda = |aktif: &[PathBuf], lindung: &[PathBuf]| -> Vec<_> {
        lindung.iter().cloned().map(|p| (p, Tanda::Dilindungi))
            .chain(aktif.iter().cloned().map(|p| (p, Tanda::Aktif))).collect()
    };
    let pilihan = tanda(&a_aktif, &a_lindung);
    let aturan = tanda(&c_aktif, &c_lindung);
    let aktif = unik(c_aktif.into_iter().chain(a_aktif));
    Ok(Daftar {
        pilihan, aturan,
        // proyek aktif selalu dilindungi, walau lupa ditulis di 'protected'
        dilindungi: unik(c_lindung.into_iter().chain(a_lindung).chain(aktif.iter().cloned())),
        diketahui: dasar.ada || isi.active.is_some(),
        dev_roots,
        folder_dipilih: !lokasi.is_empty(),
        aktif,
        berbuild,
    })
}

fn unik(d: impl Iterator<Item = PathBuf>) -> Vec<PathBuf> {
    let mut hasil: Vec<PathBuf> = Vec::new();
    for p in d {
        if !hasil.contains(&p) {
            hasil.push(p);
        }
    }
    hasil
}
