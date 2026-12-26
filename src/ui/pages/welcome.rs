//! Layar sambutan untuk profil baru. Pemindaian pertama menunggu pilihan di sini, supaya pengguna
//! sudah tahu apa yang terjadi pada filenya sebelum macOS menanyakan izin folder.
use super::*;

impl Jendela {
    pub(in crate::ui) fn fokus_sambutan(&self, w: &mut Window, balik: bool) {
        let mut tombol = vec![&self.fokus_folder];
        if !self.folder_ada.is_empty() { tombol.push(&self.fokus_proyek); }
        if self.fokus_lepas.len() > 1 { tombol.extend(&self.fokus_lepas); }
        tombol.extend([&self.fokus_batal, &self.fokus_lanjut]);
        let n = tombol.len();
        let kini = tombol.iter().position(|t| t.is_focused(w)).unwrap_or(n - 1);
        let tujuan = tombol[(kini + if balik { n - 1 } else { 1 }) % n];
        tujuan.focus(w);
        if let Some(i) = self.fokus_lepas.iter().position(|t| t == tujuan) {
            self.gulir_folder.ke_baris(i);
        }
    }

    pub(in crate::ui) fn gambar_sambutan(&self, p: &Palet, dasar: Div, cx: &mut Context<Self>) -> Div {
        let langkah = [
            ("overview", p.aksen, t!("Scan"), t!("Reads files without changing them. Denied folders are skipped.")),
            ("stash", p.kuning, t!("Stash"), t!("Moves what you choose to ~/{0}/stash. Frees no space yet.", crate::channel::DATA_DIR)),
            ("restore", p.hijau, t!("Restore"), t!("Puts stashed items back where they came from.")),
            ("trash", p.galat, t!("Delete"), t!("Removes stashed items for good and frees space. Always asks first.")),
        ];
        let baris = langkah.into_iter().map(|(ikon, warna, nama, ket)| {
            div().flex().items_center().gap_3()
                .child(div().flex_none().size(px(32.)).rounded_lg().bg(latar_status(warna)).flex().items_center().justify_center()
                    .child(svg().path(ikon).size(px(17.)).text_color(warna)))
                .child(div().flex_1().min_w_0()
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(nama.to_string()))
                    .child(div().keterangan().text_color(p.redup).child(ket.to_string())))
        });
        dasar.items_center().justify_center()
            .on_action(cx.listener(|s, _: &Kembali, w, cx| s.selesai_sambutan(false, w, cx)))
            .child(
                div().w(px(510.)).flex().flex_col().gap_2()
                    .child(div().flex().flex_col().items_center().gap_1().text_center()
                        .child(components::logo(34.))
                        .child(div().judul_halaman().child(t!("Welcome to {0}", crate::channel::NAME).to_string()))
                        .child(div().text_sm().text_color(p.redup).child(t!("Nothing is moved or deleted until you choose it.").to_string())))
                    .child(div().flex().flex_col().gap_2().children(baris))
                    .child(self.folder_proyek(p, cx))
                    .child(div().flex().items_center().justify_center().gap_3()
                        .child(components::tombol(p, "lewati-sambutan", t!("Skip"), true).debug_selector(|| "lewati-sambutan".into())
                            .track_focus(&self.fokus_batal).on_click(cx.listener(|s, _, w, cx| s.selesai_sambutan(false, w, cx))))
                        .child(components::tombol_isi(p, "mulai-sambutan", t!("Start scan"), p.biru, true).debug_selector(|| "mulai-sambutan".into())
                            .track_focus(&self.fokus_lanjut).on_click(cx.listener(|s, _, w, cx| s.selesai_sambutan(true, w, cx))))),
            )
    }

    /// Jika statusnya gagal disimpan, pengguna tetap bisa masuk; sambutannya muncul lagi lain kali.
    fn selesai_sambutan(&mut self, pindai: bool, w: &mut Window, cx: &mut Context<Self>) {
        self.galat_folder = None;
        self.sambutan = false;
        self.fokus.focus(w);
        if pindai {
            self.pindai_lagi(cx);
        }
        if let Err(e) = self.pusat.cfg.setelan.sambutan_selesai() {
            self.pemberitahuan = Some(e.into());
        }
        cx.notify();
    }
}
