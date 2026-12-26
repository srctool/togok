//! Needs root: sisa di folder sistem.
use super::*;

impl Jendela {
    pub(in crate::ui) fn root(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let k = self.pusat.lihat();
        let Some(daftar) = &k.root else { return self.memuat(p, t!("Looking for app leftovers in system folders...")) };
        if daftar.is_empty() {
            return components::keadaan(p, "root", t!("No system leftovers found"), t!("Check Apps for leftover data in your home folder."))
                .child(components::tombol(p, "lihat-bekas", t!("Review removed apps"), true)
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.lihat_bekas = true;
                        s.buka(Layar::Aplikasi, cx);
                    })));
        }
        let mut d = div().flex().flex_col().text_sm()
            .child(div().px_3().pb_2().text_color(p.redup).child(t!("System leftovers from apps that were not found on this Mac. Togok never runs sudo: copy a command, review it, then run it yourself in Terminal.").to_string()));
        for (n, r) in daftar.iter().enumerate() {
            let perintah = leftovers::perintah(&r.isi);
            // ekstensi sistem tidak punya path, jadi tidak bisa dikecualikan
            let milik: Vec<PathBuf> = r.isi.iter().map(|x| PathBuf::from(&x.path)).filter(|x| x.is_absolute()).collect();
            d = d.child(
                div().group(BARIS).menu_grup(None, milik.clone(), r.nama.clone(), cx).flex().items_start().gap_4().px_3().py(px(8.)).border_t_1().border_color(p.garis)
                    .child(
                        div().flex_1().min_w_0().flex().flex_col().gap(px(3.))
                            .child(
                                div().flex().gap_3().child(div().font_weight(FontWeight::SEMIBOLD).child(r.nama.clone()))
                                    .when(r.ukuran() > 0, |d| d.child(div().text_color(p.redup).child(ukuran_ui(r.ukuran())))),
                            )
                            .children(r.isi.iter().map(|i| div().menu_path(std::path::Path::new(&i.path), true, cx).keterangan().text_color(p.redup).child(format!("{}: {}", i.jenis, i.path))))
                            .children(r.catatan.as_ref().map(|c| div().keterangan().text_color(p.kuning).child(c.to_string()))),
                    )
                    .when(!milik.is_empty(), |d| d.child(Self::kecualikan_ini(p, ("kecuali-root", n), r.nama.clone(), milik, &[], cx).py(px(3.))))
                    .when_some(perintah, |d, x| {
                        d.child(components::tombol_ikon(p, ("salin", n), "terminal", t!("Copy command")).on_click(cx.listener(move |s, _, _, cx| s.salin_perintah(x.clone(), cx))))
                    }),
            );
        }
        d
    }

    pub(in crate::ui) fn salin_perintah(&mut self, perintah: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(perintah.clone()));
        self.menunggu_root = true;
        self.buka_dialog(Dialog::PerintahTersalin(perintah), cx);
    }

    fn kotak_perintah(&self, p: &Palet, perintah: &str) -> AnyElement {
        let isi = div().id("perintah").px_3().py_2().rounded_lg().bg(p.sorot).font_family("Menlo").keterangan().child(perintah.to_string());
        self.gulir_dialog.bungkus(p, isi).max_h(px(180.)).into_any_element()
    }

    /// Setelah memilih sisa aplikasi yang sebagian isinya ada di folder sistem.
    pub(in crate::ui) fn dialog_butuh_root(&self, p: &Palet, jumlah: usize, perintah: &str) -> IsiDialog {
        IsiDialog {
            judul: t!("Needs root: {0} in system folders", item(jumlah)),
            ket: t!("macOS only lets an administrator move these. Copy the command, read it, then run it in Terminal. Later defers only this system step. Work on user files continues separately."),
            badan: vec![self.kotak_perintah(p, perintah)],
            tombol: t!("Copy command"),
            batal: Some(t!("Later")),
            bahaya: false,
        }
    }

    pub(in crate::ui) fn dialog_perintah(&self, p: &Palet, perintah: &str) -> IsiDialog {
        IsiDialog {
            judul: t!("Command copied"),
            ket: t!("Togok never runs it for you. Read it, then paste it in Terminal. Files are moved to {0}, not deleted, except broken shortcuts.", crate::channel::ROOT_DIR),
            badan: vec![self.kotak_perintah(p, perintah)],
            tombol: t!("OK"),
            batal: None,
            bahaya: false,
        }
    }
}
