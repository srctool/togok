//! Big files: file besar di home. Barisnya sama dengan hasil pindai lain.
use super::*;

impl Jendela {
    pub(in crate::ui) fn besar(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let mencari = matches!(self.pusat.lihat().besar, Pencarian::Berjalan { .. });
        let ada = !self.di_besar.is_empty();
        let batas = self.pusat.cfg.setelan.min_besar_mb();
        let ket = if mencari {
            self.sedang(p, "mencari", t!("Looking for files of {0} MB or more...", batas.to_string()))
        } else {
            div().child(t!("Files of {0} MB or more in your home folder. Build output is on the Developer page.", batas.to_string()).to_string())
        };
        div().flex().flex_col()
            .child(
                div().flex().items_center().gap_3().px_3().pb_1().text_size(px(11.)).text_color(p.redup)
                    .child(ket.flex_1())
                    .child(components::tautan(p, "ubah-batas", t!("Change size")).on_click(cx.listener(|s, _, _, cx| s.buka(Layar::Setelan, cx))))
                    .when(!mencari, |d| d.child(components::tautan(p, "cari-lagi", t!("Refresh")).on_click(cx.listener(|s, _, _, _| s.pusat.cari_besar())))),
            )
            .when(ada, |d| d.child(self.rincian(p, p.biru, cx)))
            .when(!ada, |d| d.child(if mencari { self.daftar_bayangan(p) } else { components::kosong(p, t!("No files that big.")) }))
    }
}
