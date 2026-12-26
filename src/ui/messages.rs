//! Kotak pesan di atas halaman: pemberitahuan, kemajuan, dan hasil pekerjaan terakhir.
use super::*;

/// Kotak pesan di atas halaman, dengan Undo jika baru saja mengecualikan sesuatu.
pub(super) struct Kabar {
    pub(super) teks: Teks,
    pub(super) urung: Option<Urung>,
}

impl From<Teks> for Kabar {
    fn from(teks: Teks) -> Self {
        Self { teks, urung: None }
    }
}

impl Jendela {
    /// Kotaknya membuka diri, supaya isi halaman turun dengan halus.
    pub(super) fn pesan(&self, p: &Palet, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.isi_pesan(p, cx).map(|d| motion::lipatan("pesan", true, true, None, d).into_any_element())
    }

    fn isi_pesan(&self, p: &Palet, cx: &mut Context<Self>) -> Option<Div> {
        let kotak = || div().flex_none().mx_6().mb_2().px_3().py_2().rounded_lg().bg(p.sorot).text_sm();
        if let Some(Kabar { teks, urung }) = &self.pemberitahuan {
            return Some(kotak().flex().items_center().gap_3().child(div().flex_1().min_w_0().child(teks.to_string())).when_some(urung.clone(), |d, u| {
                d.child(components::tautan(p, "urung", t!("Undo")).on_click(cx.listener(move |s, _, _, cx| s.urungkan(&u, cx))))
            }));
        }
        if self.layar == Layar::Utama {
            let ket = t!("Build output stays unselected until you review your projects in Settings → Manage Projects.").to_string();
            return (!self.pusat.cfg.proyek.kini().diketahui).then(|| kotak().text_color(p.redup).child(ket));
        }
        let k = self.pusat.lihat();
        match (&k.kerja, &k.hasil) {
            (Some((kerja, s)), _) if *kerja != Kerja::Pindai || (self.tampil_item() && self.layar != Layar::Besar) => Some(kotak().child(self.sedang(p, "kemajuan", format!("{s}...")))),
            (None, Some((kerja, h))) if self.tempat_hasil(*kerja) => Some(kotak().child(judul_hasil(*kerja, h)?).children(dilewati(p, h))),
            _ => None,
        }
    }

    /// True jika hasil pekerjaan ini ditampilkan di halaman yang sedang terbuka.
    fn tempat_hasil(&self, kerja: Kerja) -> bool {
        match kerja {
            Kerja::Pindai | Kerja::Commit => false,
            Kerja::Bersihkan => self.tampil_item(),
            Kerja::Pulihkan | Kerja::Hapus => self.layar == Layar::Karantina,
            Kerja::Copot => self.layar == Layar::Aplikasi,
            Kerja::KosongkanTrash => self.layar == Layar::Sampah,
            Kerja::HapusRiwayat => self.layar == Layar::Riwayat,
        }
    }
}

pub(super) fn dilewati(p: &Palet, h: &Hasil) -> Option<Div> {
    if h.lewat.is_empty() {
        return None;
    }
    let sisa = h.lewat.len().saturating_sub(4);
    Some(
        div().flex().flex_col().gap_1().keterangan().text_color(p.redup)
            .child(div().text_color(p.galat).child(t!("{0} skipped:", h.lewat.len()).to_string()))
            .children(h.lewat.iter().take(4).map(|(a, s)| div().child(format!("{a}: {s}"))))
            .when(sisa > 0, |d| d.child(t!("and {0} more", sisa).to_string())),
    )
}

/// Sebutan singkat pekerjaan yang sedang berjalan.
pub(super) fn sebutan(kerja: Kerja) -> Teks {
    match kerja {
        Kerja::Pindai => t!("Scanning..."),
        Kerja::Commit => t!("Working with Git…"),
        Kerja::Bersihkan | Kerja::Copot => t!("Stashing..."),
        Kerja::Pulihkan => t!("Restoring..."),
        Kerja::Hapus => t!("Deleting..."),
        Kerja::KosongkanTrash => t!("Emptying..."),
        Kerja::HapusRiwayat => t!("Clearing..."),
    }
}

/// Yang berhasil dulu, lalu yang gagal. None untuk pekerjaan yang hasilnya sudah terlihat sendiri.
pub(super) fn judul_hasil(kerja: Kerja, h: &Hasil) -> Option<String> {
    let (n, u) = (item(h.jumlah), ukuran_ui(h.ukuran));
    let berhasil = match kerja {
        Kerja::Pindai | Kerja::Commit => return None,
        Kerja::Bersihkan | Kerja::Copot => t!("{0} stashed, {1}.", n, u),
        Kerja::Pulihkan => t!("{0} restored, {1}.", n, u),
        Kerja::Hapus | Kerja::KosongkanTrash => t!("{0} deleted, {1}.", n, u),
        Kerja::HapusRiwayat => t!("History cleared."),
    };
    let gagal = h.gagal.as_ref().map(|g| t!("Failed: {0}", g.clone()));
    let bagian: Vec<String> = (h.jumlah > 0).then_some(berhasil).into_iter().chain(gagal).map(|t| t.to_string()).collect();
    Some(if bagian.is_empty() { t!("Nothing was changed.").to_string() } else { bagian.join(" ") })
}
