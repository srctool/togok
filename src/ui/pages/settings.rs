//! Settings: pembaruan, batas Big files, dan daftar Exclude.
use super::*;
use crate::settings::PILIHAN_MB;

impl Jendela {
    pub(in crate::ui) fn setelan(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        div().flex().flex_col().gap_5().child(self.setelan_pembaruan(p, cx)).child(self.setelan_besar(p, cx)).child(self.setelan_kecuali(p, cx))
    }

    fn setelan_besar(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let kini = self.pusat.cfg.setelan.min_besar_mb();
        // batas lain bisa ditulis sendiri di settings.json
        let mut pilihan = PILIHAN_MB.to_vec();
        if !pilihan.contains(&kini) {
            pilihan.push(kini);
            pilihan.sort();
        }
        div().flex().items_center().gap_3().px_3().text_sm()
            .child(
                div().flex_1().min_w_0()
                    .child(div().font_weight(FontWeight::MEDIUM).child(t!("Big files").to_string()))
                    .child(div().text_size(px(11.)).text_color(p.redup).child(t!("Smallest file to list, in MB.").to_string())),
            )
            .child(div().flex_none().flex().gap_1().children(pilihan.into_iter().map(|mb| {
                components::tombol(p, ("batas", mb as usize), mb.to_string(), true).when(mb == kini, |d| d.bg(p.biru).border_color(p.biru).text_color(white()))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.pemberitahuan = s.pusat.atur_min_besar(mb).err().map(Kabar::from);
                        cx.notify();
                    }))
            })))
    }

    fn setelan_kecuali(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let daftar = self.pusat.cfg.kecuali.daftar();
        let perlu = self.pusat.lihat().perlu_pindai && !self.sibuk();
        let mut d = div().flex().flex_col().text_sm().child(
            div().flex().items_center().gap_3().px_3().pb_2()
                .child(
                    div().flex_1().min_w_0()
                        .child(div().font_weight(FontWeight::MEDIUM).child(t!("Exclude").to_string()))
                        .child(div().text_size(px(11.)).text_color(p.redup).child(t!("Never scanned, stashed, or uninstalled. In the dialog, press Cmd+Shift+. to see hidden items.").to_string())),
                )
                .child(components::tombol(p, "tambah-kecuali", t!("Add..."), true).on_click(cx.listener(|s, _, _, cx| s.pilih_kecuali(cx)))),
        );
        if daftar.is_empty() {
            d = d.child(div().px_3().py_2().border_t_1().border_color(p.garis).text_color(p.redup).child(t!("Nothing is excluded. Add a folder or file here, or point at an item in any list and choose Exclude.").to_string()));
        }
        for (n, x) in daftar.into_iter().enumerate() {
            let (ada, lihat) = (x.exists(), x.clone());
            d = d.child(
                div().flex().items_center().gap_3().px_3().py(px(5.)).border_t_1().border_color(p.garis)
                    .child(div().flex_1().min_w_0().truncate().text_color(p.redup).child(components::path(p, self.pusat.cfg.singkat(&x))))
                    .child(if ada {
                        components::petunjuk(components::tombol(p, ("lihat-kecuali", n), t!("Show"), true), t!("Show in Finder")).on_click(move |_, _, cx| cx.reveal_path(&lihat)).into_any_element()
                    } else {
                        div().flex_none().text_size(px(11.)).text_color(p.kuning).child(t!("not found").to_string()).into_any_element()
                    })
                    .child(components::tombol(p, ("hapus-kecuali", n), t!("Remove"), true).on_click(cx.listener(move |s, _, _, cx| {
                        s.root_diminta = false;
                        s.pemberitahuan = s.pusat.batal_kecuali(std::slice::from_ref(&x)).err().map(Kabar::from);
                        cx.notify();
                    }))),
            );
        }
        d.when(perlu, |d| {
            d.child(
                div().flex().items_center().gap_3().px_3().pt_3().text_size(px(11.)).text_color(p.redup)
                    .child(div().flex_1().child(t!("Scan again to include what you removed from this list.").to_string()))
                    .child(components::tombol(p, "pindai-lagi", t!("Scan again"), true).on_click(cx.listener(|s, _, _, cx| {
                        s.selesai = false;
                        s.mulai(|x| x.pindai(), cx);
                    }))),
            )
        })
    }
}
