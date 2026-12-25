//! Trash macOS: melihat isinya dan mengosongkannya.
//!
//! macOS menolak pembacaan `~/.Trash` kecuali aplikasinya punya Full Disk Access. Jika ditolak,
//! Finder yang ditanya dan Finder pula yang mengosongkannya; pengguna cukup mengizinkannya sekali.
//!
//! Yang dihapus hanya yang sudah dilihat pengguna: isi yang datang belakangan tidak ikut.
use crate::language::Teks;
use crate::rules::Config;
use crate::t;
use crate::util::*;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Benda {
    pub nama: String,
    /// None jika Finder tidak tahu, biasanya untuk folder.
    pub ukuran: Option<u64>,
}

#[derive(Clone, Debug)]
pub enum Galat {
    /// macOS atau pengguna tidak mengizinkan.
    Dilarang,
    Lain(Teks),
}

impl From<Galat> for Teks {
    fn from(g: Galat) -> Self {
        match g {
            Galat::Dilarang => t!("macOS does not allow it"),
            Galat::Lain(s) => s,
        }
    }
}

/// Satu cara menjangkau Trash.
pub trait Sampah {
    /// Isinya, yang terbesar dulu.
    fn isi(&self) -> Result<Vec<Benda>, Galat>;

    /// Hapus permanen `benda` saja. `terhapus` dipanggil untuk setiap yang sudah hilang.
    /// Hasilnya yang masih tertinggal beserta sebabnya.
    fn kosongkan(&self, benda: &[Benda], terhapus: &mut dyn FnMut(&Benda)) -> Result<Vec<(String, Teks)>, Galat>;
}

pub fn folder(cfg: &Config) -> PathBuf {
    cfg.home.join(".Trash")
}

/// Cara yang diizinkan di Mac ini. Finder hanya dipakai untuk HOME yang sebenarnya.
pub fn buka(cfg: &Config) -> Box<dyn Sampah> {
    let langsung = Langsung { folder: folder(cfg) };
    if cfg.mac_asli && langsung.ditolak() { Box::new(LewatFinder::baru(tanya_finder)) } else { Box::new(langsung) }
}

fn urutkan(mut isi: Vec<Benda>) -> Vec<Benda> {
    isi.sort_by(|a, b| b.ukuran.cmp(&a.ukuran).then_with(|| a.nama.cmp(&b.nama)));
    isi
}

// ---------- langsung ----------

/// Membaca dan menghapus sendiri.
pub struct Langsung {
    pub folder: PathBuf,
}

impl Langsung {
    fn ditolak(&self) -> bool {
        fs::read_dir(&self.folder).is_err_and(|e| e.kind() == io::ErrorKind::PermissionDenied)
    }

    /// Hanya isi langsung dari folder Trash; nama seperti "../x" atau "a/b" tidak pernah sah.
    fn lokasi(&self, nama: &str) -> Option<PathBuf> {
        let mut bagian = Path::new(nama).components();
        let tunggal = matches!((bagian.next(), bagian.next()), (Some(Component::Normal(x)), None) if x == nama);
        (tunggal && !self.folder.is_symlink()).then(|| self.folder.join(nama))
    }
}

impl Sampah for Langsung {
    fn isi(&self) -> Result<Vec<Benda>, Galat> {
        let daftar = match fs::read_dir(&self.folder) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied => return Err(Galat::Dilarang),
            r => r.map_err(|e| Galat::Lain(e.to_string().into()))?,
        };
        let nama = daftar.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n != ".DS_Store").collect();
        Ok(urutkan(paralel(nama, |nama: String| Benda { ukuran: Some(ukur(&self.folder.join(&nama)).0), nama })))
    }

    fn kosongkan(&self, benda: &[Benda], terhapus: &mut dyn FnMut(&Benda)) -> Result<Vec<(String, Teks)>, Galat> {
        let mut sisa = Vec::new();
        for b in benda {
            let hasil = self.lokasi(&b.nama).ok_or(t!("not in the Trash")).and_then(|p| hapus_permanen(&p).map_err(|e| e.to_string().into()));
            match hasil {
                Ok(()) => terhapus(b),
                Err(s) => sisa.push((b.nama.clone(), s)),
            }
        }
        Ok(sisa)
    }
}

// ---------- lewat Finder ----------

const DAFTAR: &str = include_str!("../assets/finder/list.applescript");
const KOSONGKAN: &str = include_str!("../assets/finder/empty.applescript");
/// Pemisah antarnama dan pemisah nama dari ukuran, sama dengan di kedua skrip.
const ANTAR_BENDA: char = '\u{1e}';
const ANTAR_BAGIAN: char = '\u{1f}';
/// Kode kesalahan Apple Events.
const TIDAK_DIIZINKAN: &str = "-1743";
const DIBATALKAN: &str = "-128";
/// Finder bisa menjawab sebelum semuanya hilang.
const PERIKSA_ULANG: usize = 20;

fn tanya_finder(skrip: &str) -> String {
    run("/usr/bin/osascript", ["-e", skrip], 3660).1
}

/// Finder yang mengerjakan. `tanya` menjalankan satu skrip dan mengembalikan jawabannya.
pub struct LewatFinder<F> {
    tanya: F,
    pub jeda: Duration,
}

impl<F: Fn(&str) -> String> LewatFinder<F> {
    pub fn baru(tanya: F) -> Self {
        Self { tanya, jeda: Duration::from_millis(500) }
    }

    fn jawaban(&self, skrip: &str) -> Result<(String, String), Galat> {
        let teks = (self.tanya)(skrip);
        let teks = teks.trim_end_matches('\n');
        match teks.split_once(ANTAR_BAGIAN) {
            Some((a, b)) => Ok((a.to_string(), b.to_string())),
            None if teks == TIDAK_DIIZINKAN => Err(Galat::Dilarang),
            None if teks == DIBATALKAN => Err(Galat::Lain(t!("cancelled in Finder"))),
            None if teks.is_empty() => Err(Galat::Lain(t!("Finder did not answer"))),
            None => Err(Galat::Lain(t!("Finder reported error {0}", teks))),
        }
    }

    /// Yang dari `benda` masih ada. Nama yang sama bisa muncul lebih dari sekali.
    fn pilah(&self, benda: &[Benda]) -> Result<(Vec<Benda>, Vec<Benda>), Galat> {
        let mut kini = self.isi()?;
        Ok(benda.iter().cloned().partition(|b| kini.iter().position(|x| x.nama == b.nama).map(|n| kini.swap_remove(n)).is_some()))
    }
}

/// AppleScript menulis bilangan besar sebagai "1.5E+10", atau "1,5E+10" menurut bahasa sistem.
fn angka(s: &str) -> Option<u64> {
    s.replace(',', ".").parse::<f64>().ok().filter(|x| *x >= 0.).map(|x| x as u64)
}

impl<F: Fn(&str) -> String> Sampah for LewatFinder<F> {
    fn isi(&self) -> Result<Vec<Benda>, Galat> {
        let (nama, ukuran) = self.jawaban(DAFTAR)?;
        if nama.is_empty() {
            return Ok(vec![]);
        }
        let ukuran = ukuran.split(ANTAR_BENDA).map(angka).chain(std::iter::repeat(None));
        Ok(urutkan(nama.split(ANTAR_BENDA).zip(ukuran).map(|(n, ukuran)| Benda { nama: n.to_string(), ukuran }).collect()))
    }

    /// Finder hanya bisa mengosongkan semuanya, jadi isinya harus persis yang sudah dilihat pengguna.
    fn kosongkan(&self, benda: &[Benda], terhapus: &mut dyn FnMut(&Benda)) -> Result<Vec<(String, Teks)>, Galat> {
        let nama = |isi: &[Benda]| {
            let mut n: Vec<String> = isi.iter().map(|b| b.nama.clone()).collect();
            n.sort();
            n
        };
        if nama(&self.isi()?) != nama(benda) {
            return Err(Galat::Lain(t!("the Trash has changed. Check it, then try again")));
        }
        self.jawaban(KOSONGKAN)?;
        let (mut sisa, mut hilang) = self.pilah(benda)?;
        for _ in 0..PERIKSA_ULANG {
            if sisa.is_empty() {
                break;
            }
            std::thread::sleep(self.jeda);
            (sisa, hilang) = self.pilah(benda)?;
        }
        hilang.iter().for_each(terhapus);
        Ok(sisa.into_iter().map(|b| (b.nama, t!("Finder left it in the Trash"))).collect())
    }
}
