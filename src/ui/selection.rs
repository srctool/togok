//! Titik awal seleksi memakai identitas baris. Posisi selalu mengikuti tampilan terbaru.
use super::*;
use std::hash::Hash;

#[derive(Default)]
pub(super) struct Patokan {
    pub(super) item: Option<Id>,
    pub(super) bekas: Option<PathBuf>,
    pub(super) stash: Option<PathBuf>,
    pub(super) jenis: Option<usize>,
}

pub(super) fn rentang<'a, T: Eq>(urutan: &'a [T], awal: Option<&T>, akhir: &T) -> Option<&'a [T]> {
    let awal = awal?;
    let a = urutan.iter().position(|x| x == awal)?;
    let b = urutan.iter().position(|x| x == akhir)?;
    Some(&urutan[a.min(b)..=a.max(b)])
}

/// Klik kotak dan ⌘-klik membalik satu centang. Shift mengganti hanya pilihan
/// yang tampak, ⌘-Shift menambah rentang. Baris tersembunyi tidak disentuh.
pub(super) fn pilih<T: Eq + Hash + Clone>(
    dipilih: &mut HashSet<T>, awal: &mut Option<T>, urutan: &[T], akhir: &T, tombol: Modifiers,
) {
    if tombol.shift {
        if let Some(isi) = rentang(urutan, awal.as_ref(), akhir) {
            if !tombol.platform {
                for x in urutan { dipilih.remove(x); }
            }
            dipilih.extend(isi.iter().cloned());
            return;
        }
        // Patokan hilang saat difilter. Jangan menebak rentang dari indeks lama.
        if !urutan.contains(akhir) { return; }
    } else if dipilih.remove(akhir) {
        *awal = None;
        return;
    }
    dipilih.insert(akhir.clone());
    *awal = Some(akhir.clone());
}

impl Jendela {
    pub(super) fn bisa_pilih_semua(&self) -> bool {
        match self.layar {
            Layar::Utama => true,
            Layar::Aplikasi => self.lihat_bekas,
            Layar::Karantina => !self.sibuk() && !self.pusat.lihat().karantina.is_empty(),
            _ => self.tampil_item(),
        }
    }

    /// ⌘A hanya menambah yang boleh dipilih sekaligus: item aman, sisa aplikasi yang disarankan, atau
    /// seluruh Stash. Pilihan yang sudah ada tetap, dan yang tersembunyi filter tidak disentuh.
    pub(super) fn pilih_semua(&mut self, cx: &mut Context<Self>) {
        self.patokan = Default::default();
        let ada = match self.layar {
            Layar::Karantina => {
                self.pilih_karantina = self.pusat.lihat().karantina.iter().map(|c| c.isi.karantina.clone()).collect();
                true
            }
            Layar::Aplikasi => {
                let aman = self.bekas_disarankan();
                let ada = !aman.is_empty();
                self.pilih_bekas.extend(aman);
                ada
            }
            _ => {
                let utama = self.layar == Layar::Utama;
                let aman: Vec<Id> = self.pusat.lihat().items.iter()
                    .filter(|(id, i)| i.bisa() && i.level == Level::Aman && if utama { grup(i).is_some() } else { self.tampil(**id, i) })
                    .map(|(id, _)| *id).collect();
                let ada = !aman.is_empty();
                self.dipilih.extend(aman);
                self.pilihan_berubah(cx);
                ada
            }
        };
        self.pemberitahuan = (!ada).then(|| t!("Nothing here is safe to select all at once. Review the items and select them yourself.").into());
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::{HashSet, Modifiers, pilih};

    #[test]
    fn shift_mengikuti_urutan_baru_dan_menjaga_pilihan_tersembunyi() {
        let mut awal = None;
        let mut isi = HashSet::from([9, 5]);
        let shift = Modifiers { shift: true, ..Default::default() };
        pilih(&mut isi, &mut awal, &[1, 2, 3, 5], &3, Modifiers::default());
        pilih(&mut isi, &mut awal, &[2, 1, 3, 5], &2, shift);
        assert_eq!(isi, HashSet::from([9, 2, 1, 3]));
        pilih(&mut isi, &mut awal, &[2, 1, 3, 5], &5, shift);
        assert_eq!(isi, HashSet::from([9, 3, 5]));
        pilih(&mut isi, &mut awal, &[2, 5], &2, shift);
        assert_eq!(isi, HashSet::from([9, 2, 3, 5]));
        assert_eq!(awal, Some(2));
    }

    #[test]
    fn command_shift_menambah_dan_command_melepas_sampai_kosong() {
        let mut awal = Some("b");
        let mut isi = HashSet::from(["a", "b"]);
        let cmd = Modifiers { platform: true, ..Default::default() };
        let urutan = ["a", "b", "c", "d"];
        pilih(&mut isi, &mut awal, &urutan, &"d", Modifiers { shift: true, ..cmd });
        assert_eq!(isi.len(), 4);
        for x in urutan { pilih(&mut isi, &mut awal, &urutan, &x, cmd); }
        assert!(isi.is_empty() && awal.is_none());
    }
}
