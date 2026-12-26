//! History: daftar tindakan seperti commit, dan isinya seperti diff.
use super::*;

impl Jendela {
    /// Seperti daftar commit: dikelompokkan per hari, yang terbaru di atas.
    pub(in crate::ui) fn riwayat(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let k = self.pusat.lihat();
        if k.riwayat.is_empty() {
            return components::keadaan(p, "history", t!("No history yet"), t!("When you stash, restore, or delete items, the details appear here."))
                .child(components::tombol(p, "lihat-stash", t!("Open Stash"), true)
                    .on_click(cx.listener(|s, _, _, cx| s.buka(Layar::Karantina, cx))));
        }
        let mut d = div().flex().flex_col().text_sm();
        let mut hari = String::new();
        for (n, t) in k.riwayat.iter().enumerate().rev() {
            let (tgl, jam) = (tanggal(t.waktu), waktu(t.waktu));
            if hari != tgl {
                d = d.child(components::judul_bagian(p.redup, tgl.clone()));
                hari = tgl;
            }
            let (teks, warna) = components::selisih(p, t.aksi, t.ukuran());
            d = d.child(
                components::baris_tipis(p, ("tindakan", n)).on_click(cx.listener(move |s, _, _, cx| s.buka(Layar::Tindakan(n), cx)))
                    .child(div().flex_1().min_w_0().truncate().child(t.judul()))
                    .child(div().flex_none().keterangan().text_color(p.redup).child(jam[jam.len().saturating_sub(5)..].to_string()))
                    .child(div().flex_none().w(px(66.)).text_right().text_color(warna).child(teks))
                    .child(components::panah(p, false)),
            );
        }
        d
    }

    /// Isi satu tindakan, seperti diff.
    pub(in crate::ui) fn tindakan(&self, p: &Palet, n: usize, cx: &Context<Self>) -> Div {
        let k = self.pusat.lihat();
        let Some(t) = k.riwayat.get(n) else { return components::kosong(p, t!("Nothing here.")) };
        let (teks, warna) = components::selisih(p, t.aksi, t.ukuran());
        let mut d = div().flex().flex_col().text_sm().child(
            div().px_3().pb_3().flex().flex_col().gap(px(2.))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(t.judul()))
                .child(div().flex().gap_3().keterangan().text_color(p.redup).child(waktu(t.waktu)).child(div().text_color(warna).child(teks))),
        );
        for b in &t.isi {
            let nasib = match crate::history::setelahnya(&k.riwayat, n, &b.path) {
                _ if !t.aksi.disimpan() => None,
                Some(Aksi::Restore) => Some(t!("restored")),
                Some(_) => Some(t!("deleted")),
                None => k.karantina.iter().any(|c| c.isi.asal == b.path).then(|| t!("in the stash")),
            };
            d = d.child(
                div().flex().items_center().gap_3().px_3().py(px(4.)).border_t_1().border_color(p.garis)
                    .menu_path(&b.path, false, cx)
                    .child(div().flex_none().w(px(8.)).font_family("Menlo").text_color(warna).child(t.aksi.tanda()))
                    .child(
                        div().flex_1().min_w_0().text_color(p.redup)
                            .child(div().truncate().child(components::path(p, self.pusat.cfg.singkat(&b.path))))
                            .child(div().keterangan().truncate().child(if b.reason.is_empty() { b.kind.clone() } else { format!("{}: {}", b.kind, b.reason) })),
                    )
                    .children(nasib.map(|x| div().flex_none().keterangan().text_color(p.redup).child(x.to_string())))
                    .child(components::ukuran(b.size)),
            );
        }
        d
    }

    pub(in crate::ui) fn bilah_riwayat(&self, p: &Palet, cx: &mut Context<Self>) -> Option<Div> {
        let n = self.pusat.lihat().riwayat.len();
        let bisa = !self.sibuk();
        (n > 0).then(|| {
            components::bilah(p, if n == 1 { t!("1 entry") } else { t!("{0} entries", n) })
                .child(components::tombol(p, "hapus-riwayat", t!("Clear"), bisa).when(bisa, |d| {
                    d.on_click(cx.listener(|s, _, _, cx| s.buka_dialog(Dialog::HapusRiwayat, cx)))
                }))
        })
    }

    pub(in crate::ui) fn dialog_riwayat(&self) -> IsiDialog {
        IsiDialog {
            judul: t!("Clear the history?"),
            ket: t!("Only the records are removed, and they cannot be brought back. Everything in the stash stays there and can still be restored."),
            badan: vec![],
            tombol: t!("Clear"),
            batal: Some(t!("Cancel")),
            bahaya: true,
        }
    }
}
