//! Needs root: sisa di folder sistem.
use super::*;

impl Jendela {
    pub(in crate::ui) fn root(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let k = self.pusat.lihat();
        let Some(daftar) = &k.root else { return komponen::kosong(p, t!("Looking for app leftovers in system folders...")) };
        if daftar.is_empty() {
            return komponen::kosong(p, t!("No app leftovers in system folders."));
        }
        let mut d = div().flex().flex_col().text_sm()
            .child(div().px_3().pb_2().text_color(p.redup).child(t!("System leftovers from apps that were not found on this Mac. Togok never runs sudo: copy a command, review it, then run it yourself in Terminal.").to_string()));
        for (n, r) in daftar.iter().enumerate() {
            let perintah = r.perintah.join(" && ");
            // ekstensi sistem tidak punya path, jadi tidak bisa dikecualikan
            let milik: Vec<PathBuf> = r.isi.iter().map(|x| PathBuf::from(&x.0)).filter(|x| x.is_absolute()).collect();
            d = d.child(
                div().group(BARIS).flex().items_start().gap_4().px_3().py(px(8.)).border_t_1().border_color(p.garis)
                    .child(
                        div().flex_1().min_w_0().flex().flex_col().gap(px(3.))
                            .child(
                                div().flex().gap_3().child(div().font_weight(FontWeight::SEMIBOLD).child(r.nama.clone()))
                                    .when(r.ukuran > 0, |d| d.child(div().text_color(p.redup).child(ukuran_ui(r.ukuran)))),
                            )
                            .children(r.isi.iter().map(|(path, jenis)| div().text_size(px(11.)).text_color(p.redup).child(format!("{jenis}: {path}"))))
                            .children(r.catatan.as_ref().map(|c| div().text_size(px(11.)).text_color(p.kuning).child(c.to_string()))),
                    )
                    .when(!milik.is_empty(), |d| d.child(Self::kecualikan_ini(p, ("kecuali-root", n), r.nama.clone(), milik, &[], cx).py(px(3.))))
                    .when(!perintah.is_empty(), |d| {
                        d.child(komponen::tombol_ikon(p, ("salin", n), "terminal", t!("Copy command")).on_click(cx.listener(move |s, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(perintah.clone()));
                            s.buka_dialog(Dialog::PerintahTersalin(perintah.clone()), cx);
                        })))
                    }),
            );
        }
        d
    }

    pub(in crate::ui) fn dialog_perintah(&self, p: &Palet, perintah: &str) -> IsiDialog {
        let isi = div().id("perintah").max_h(px(180.)).overflow_y_scroll().px_3().py_2().rounded_lg().bg(p.sorot).font_family("Menlo").text_size(px(11.)).child(perintah.to_string());
        IsiDialog {
            judul: t!("Command copied"),
            ket: t!("Togok never runs it for you. Read it, then paste it in Terminal. Files are moved to /Users/Shared/togok-root, not deleted, except broken shortcuts."),
            badan: vec![isi.into_any_element()],
            tombol: t!("OK"),
            bahaya: false,
        }
    }
}
