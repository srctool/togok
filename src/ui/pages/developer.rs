//! Developer: satu baris per jenis proyek.
use super::*;

impl Jendela {
    /// Satu baris per jenis proyek, terbesar dulu. Ukuran pilihan ditampilkan bersama totalnya.
    pub(in crate::ui) fn developer(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let k = self.pusat.lihat();
        let mut baris: Vec<(usize, u64, Vec<(&Id, &Item)>, usize)> = Vec::new();
        for (j, nama) in self.jenis.iter().enumerate() {
            let (isi, dipakai): (Vec<_>, Vec<_>) = k.items.iter().filter(|(_, i)| grup(i) == Some(DEVELOPER) && i.level != Level::Catatan && i.jenis == *nama).partition(|(_, i)| i.bisa());
            if !isi.is_empty() || !dipakai.is_empty() {
                baris.push((j, isi.iter().map(|x| x.1.ukuran).sum(), isi, dipakai.len()));
            }
        }
        if baris.is_empty() {
            // yang sedang diperiksa disebut di kotak pesan
            return if k.memindai() { self.daftar_bayangan(p) } else { components::kosong(p, t!("Nothing to clean")) };
        }
        baris.sort_by_key(|b| std::cmp::Reverse(b.1));
        let (sorot, tekan) = (p.sorot, p.garis);
        let total = ukuran_ui(baris.iter().map(|b| b.1).sum());
        let mut d = div().flex().flex_col().gap_1().child(
            div().px_3().pb_1().text_size(px(11.)).text_color(p.redup).child(t!("{0} in total. Build folders of active projects are never selected for you.", total).to_string()),
        );
        for (j, u, isi, dipakai) in baris {
            let n = isi.iter().filter(|(id, _)| self.dipilih.contains(id)).count();
            let pilih: u64 = isi.iter().filter(|(id, _)| self.dipilih.contains(id)).map(|(_, i)| i.ukuran).sum();
            let centang = n > 0 || isi.iter().any(|(_, i)| i.level == Level::Aman);
            let tanda = if n == 0 { "" } else if n == isi.len() { "✓" } else { "–" };
            let jumlah = |f: fn(&Item) -> bool| isi.iter().filter(|(_, i)| f(i)).count();
            let (dev, aktif) = (jumlah(|i| i.kategori == Kategori::Dev), jumlah(|i| i.kategori == Kategori::Active));
            let bagian = [
                (dev, t!("1 build folder"), t!("{0} build folders", dev)),
                (aktif, t!("1 in an active project"), t!("{0} in active projects", aktif)),
                (isi.len() - dev - aktif, t!("1 cache or SDK"), t!("{0} caches and SDKs", isi.len() - dev - aktif)),
                (dipakai, t!("1 in use"), t!("{0} in use", dipakai)),
            ];
            let ket = Teks::gabung(bagian.into_iter().filter(|b| b.0 > 0).map(|(n, satu, banyak)| if n == 1 { satu } else { banyak }).collect(), ", ");
            d = d.child(
                div().id(("jenis", j)).flex_none().flex().items_center().gap_3().px_3().py(px(5.)).rounded_lg()
                    .cursor_pointer().tab_index(0).hover(move |s| s.bg(sorot)).active(move |s| s.bg(tekan)).fokus(p, move |s| s.bg(sorot))
                    .on_click(cx.listener(move |s, _, _, cx| s.buka(Layar::Jenis(j), cx)))
                    .child(div().id(("centang-jenis", j)).p_1().when(!centang, |d| d.child(div().size(px(15.)))).when(centang, |d| d.tab_index(0).fokus(p, move |s| s.bg(sorot)).child(components::kotak(p, tanda)).on_click(cx.listener(move |s, _, _, cx| {
                        cx.stop_propagation();
                        let nama = s.jenis[j].clone();
                        s.centang(|i| grup(i) == Some(DEVELOPER) && i.jenis == nama, Layar::Jenis(j), cx);
                    }))))
                    .child(
                        div().flex_1().min_w_0()
                            .child(div().font_weight(FontWeight::MEDIUM).child(self.jenis[j].clone()))
                            .child(div().truncate().text_size(px(11.)).text_color(p.redup).child(ket.to_string())),
                    )
                    .when(u > 0, |d| d.child(div().flex_none().flex().flex_col().items_end()
                        .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(t!("{0} selected", ukuran_ui(pilih)).to_string()))
                        .child(div().text_size(px(11.)).text_color(p.redup).child(t!("of {0}", ukuran_ui(u)).to_string()))))
                    .child(components::panah(p, false)),
            );
        }
        d
    }
}
