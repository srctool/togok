//! Trash: isi Trash macOS dan tombol untuk mengosongkannya.
use super::*;

const IZIN_AUTOMATION: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_Automation";

/// "12 items, 3 GB". Ukuran yang tidak diketahui Finder tidak dihitung, dan itu disebut.
fn ringkas(benda: &[Benda]) -> Teks {
    let total: u64 = benda.iter().filter_map(|b| b.ukuran).sum();
    let lengkap = benda.iter().all(|b| b.ukuran.is_some());
    match (lengkap, total) {
        (true, _) => t!("{0}, {1}", item(benda.len()), ukuran_ui(total)),
        (false, 0) => item(benda.len()),
        (false, _) => t!("{0}, more than {1}", item(benda.len()), ukuran_ui(total)),
    }
}

impl Jendela {
    pub(in crate::ui) fn sampah(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let melihat = self.pusat.melihat_sampah();
        let k = self.pusat.lihat();
        let isi = match &k.sampah {
            Some(Ok(isi)) if !isi.is_empty() => isi,
            None => return self.memuat(p, t!("Looking in the Trash...")),
            Some(_) if melihat => return self.memuat(p, t!("Checking Finder Trash...")),
            Some(hasil) => {
                let pesan = match hasil {
                    Err(Galat::Dilarang) => Self::sampah_tertutup(p),
                    Err(Galat::Lain(s)) => components::keadaan(p, "trash", t!("Couldn’t open Finder Trash"), s.clone()),
                    Ok(_) => components::keadaan(p, "trash", t!("Finder Trash is empty"), t!("Items moved to the Trash in Finder will appear here.")),
                };
                return pesan.child(components::tombol(p, "ulang-trash", t!("Refresh"), true)
                    .on_click(cx.listener(|s, _, _, _| s.pusat.muat_sampah())));
            }
        };
        div().flex().flex_col().text_sm()
            .child(
                div().flex().items_center().gap_3().px_3().pb_1().keterangan().text_color(p.redup)
                    .child(div().flex_1().child(t!("Everything you moved to the Trash in Finder.").to_string()))
                    .child(if melihat {
                        self.pemutar(p, "melihat-trash")
                    } else {
                        components::tautan(p, "segarkan-trash", t!("Refresh")).on_click(cx.listener(|s, _, _, _| s.pusat.muat_sampah())).into_any_element()
                    }),
            )
            .children(isi.iter().map(|b| {
                div().flex_none().flex().items_center().gap_3().h(px(26.)).px_3()
                    .child(div().flex_1().min_w_0().truncate().child(b.nama.clone()))
                    .child(match b.ukuran {
                        Some(u) => components::ukuran(u),
                        None => div().flex_none().keterangan().text_color(p.redup).child(t!("size unknown").to_string()),
                    })
            }))
    }

    /// macOS belum mengizinkan; hanya pengguna yang bisa mengubahnya.
    fn sampah_tertutup(p: &Palet) -> Div {
        components::keadaan(p, "trash", t!("Finder access required"),
            t!("Turn on Finder under {0} in System Settings > Privacy & Security > Automation, then refresh.", crate::channel::NAME))
            .child(components::tombol(p, "izin-trash", t!("Open Settings"), true).on_click(|_, _, cx| cx.open_url(IZIN_AUTOMATION)))
    }

    pub(in crate::ui) fn bilah_sampah(&self, p: &Palet, cx: &mut Context<Self>) -> Option<Div> {
        let isi = self.pusat.lihat().sampah.clone()?.ok().filter(|b| !b.is_empty())?;
        let kerja = self.kerja();
        let (bilah, bisa) = (components::bilah(p, ringkas(&isi)), kerja.is_none());
        if kerja == Some(Kerja::KosongkanTrash) {
            return Some(bilah.child(self.tombol_berjalan(p, "mengosongkan", sebutan(Kerja::KosongkanTrash))));
        }
        let tombol = components::tombol_isi(p, "kosongkan", t!("Empty Trash…"), p.merah, bisa);
        Some(bilah.child(components::berangka(tombol, isi.len(), rgba(components::DI_ATAS_WARNA)).when(bisa, |d| {
            d.on_click(cx.listener(move |s, _, _, cx| s.buka_dialog(Dialog::KosongkanTrash(isi.clone()), cx)))
        })))
    }

    pub(in crate::ui) fn dialog_sampah(&self, isi: &[Benda]) -> IsiDialog {
        IsiDialog {
            judul: t!("Empty the Trash? {0}", ringkas(isi)),
            ket: t!("This removes the files from disk. They cannot be restored."),
            badan: vec![],
            tombol: t!("Empty Trash…"),
            batal: Some(t!("Cancel")),
            bahaya: true,
        }
    }
}
