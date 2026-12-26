//! Akibat memindahkan sebuah item: apa yang harus dibuat atau diunduh lagi, dan apa yang bisa hilang.
//! Terpisah dari alasan, yang menjelaskan apa isinya dan kenapa ditawarkan.
use crate::language::Teks;
use crate::scan::Item;
use crate::state::item;
use crate::t;
use crate::util::{GB, ukuran_ui};
use serde::Deserialize;

/// Tulisan di aturan: `impact = ["rebuild", "download", "data-loss"]`.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Akibat {
    Rebuild,
    Download,
    DataLoss,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(from = "Vec<Akibat>")]
pub struct Dampak {
    /// Dibuat ulang di Mac ini, jadi build berikutnya lebih lama.
    pub bangun: bool,
    /// Diambil lagi dari internet jika masih diperlukan.
    pub unduh: bool,
    /// Bisa berisi data yang tidak punya salinan lain.
    pub data: bool,
}

impl From<Vec<Akibat>> for Dampak {
    fn from(daftar: Vec<Akibat>) -> Self {
        let mut d = Self::default();
        for a in daftar {
            match a {
                Akibat::Rebuild => d.bangun = true,
                Akibat::Download => d.unduh = true,
                Akibat::DataLoss => d.data = true,
            }
        }
        d
    }
}

impl Dampak {
    /// Nama yang sama dengan di file aturan, untuk keluaran JSON.
    pub fn kode(self) -> Vec<&'static str> {
        [(self.bangun, "rebuild"), (self.unduh, "download"), (self.data, "data-loss")].into_iter().filter(|x| x.0).map(|x| x.1).collect()
    }
}

/// Satu kalimat untuk semua item ini, dan true jika ada data yang mungkin tidak punya salinan lain.
/// Risiko data disebut paling depan supaya tidak pernah terpotong. None jika tidak ada yang perlu disebut.
pub fn jelaskan<'a>(items: impl IntoIterator<Item = &'a Item>) -> Option<(Teks, bool)> {
    let (mut n, mut data, mut bangun, mut unduh) = (0, 0, false, None);
    for i in items {
        n += 1;
        data += usize::from(i.dampak.data);
        bangun |= i.dampak.bangun;
        if i.dampak.unduh {
            *unduh.get_or_insert(0) += i.ukuran;
        }
    }
    let mut bagian = Vec::new();
    if data > 0 {
        bagian.push(if n == 1 { t!("may be the only copy") } else { t!("{0} may be the only copy", item(data)) });
    }
    if bangun {
        bagian.push(t!("slower next build"));
    }
    match unduh {
        // yang diketahui hanya ukurannya di disk; unduhannya biasanya terkompresi
        Some(u) if u >= GB => bagian.push(t!("large download, up to {0}", ukuran_ui(u))),
        Some(_) => bagian.push(t!("may need internet")),
        None => {}
    }
    (!bagian.is_empty()).then(|| (t!("Impact: {0}", Teks::gabung(bagian, " · ")), data > 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(ukuran: u64) -> Item {
        let mut i = Item::baru(crate::rules::Kategori::Dev, "/uji".into(), crate::rules::Level::Aman, "");
        i.ukuran = ukuran;
        i
    }

    #[test]
    fn tanpa_dampak_tak_disebut() {
        let (a, b) = (item(1), item(2));
        assert_eq!(jelaskan([&a, &b]), None);
    }

    #[test]
    fn risiko_disebut_paling_depan_dengan_banyaknya() {
        let mut a = item(1);
        a.dampak = Dampak { bangun: false, unduh: false, data: true };
        let mut b = item(2);
        b.dampak = Dampak { bangun: true, unduh: true, data: true };
        let (teks, berisiko) = jelaskan([&a, &b]).unwrap();
        assert_eq!(teks.to_string(), "Impact: 2 items may be the only copy · slower next build · may need internet");
        assert!(berisiko);
    }

    #[test]
    fn unduhan_besar_sebut_ukurannya() {
        let mut i = item(GB + 1);
        i.dampak.unduh = true;
        let (teks, berisiko) = jelaskan([&i]).unwrap();
        assert_eq!(teks.to_string(), "Impact: large download, up to 1.0 GB");
        assert!(!berisiko);
    }
}
