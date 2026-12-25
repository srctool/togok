//! Daftar item satu grup atau satu jenis proyek.
use super::*;

impl Jendela {
    pub(in crate::ui) fn rincian(&self, p: &Palet, warna: Rgba, cx: &mut Context<Self>) -> Div {
        let k = self.pusat.lihat();
        let mut isi: Vec<(&Id, &Item)> = k.items.iter().filter(|(id, i)| self.tampil(**id, i)).collect();
        if isi.is_empty() {
            return if k.memindai() { self.daftar_bayangan(p) } else { components::kosong(p, t!("Nothing here.")) };
        }
        let bagian = |i: &Item| (i.level, i.diabaikan, i.berisiko, i.kategori == Kategori::Active);
        isi.sort_by_key(|(_, i)| (bagian(i), std::cmp::Reverse(i.ukuran)));
        let kecuali = self.pusat.cfg.kecuali.daftar();
        let mut d = div().flex().flex_col();
        let mut level = None;
        for (id, i) in isi {
            if level != Some(bagian(i)) {
                level = Some(bagian(i));
                let (judul, tulisan) = match i.level {
                    _ if i.diabaikan => (t!("Ignored, not scanned"), p.redup),
                    _ if i.berisiko => (t!("Has work that exists only on this Mac"), p.galat),
                    Level::Aman => (t!("Safe, rebuilt automatically"), p.redup),
                    Level::Tinjau if i.kategori == Kategori::Active => (t!("In active projects, the next build takes longer"), p.kuning),
                    Level::Tinjau => (t!("Needs your review"), p.kuning),
                    Level::Catatan if i.kategori == Kategori::Active => (t!("In active projects, protected"), p.redup),
                    Level::Catatan => (t!("Information only, cannot be selected"), p.redup),
                };
                d = d.child(div().px_3().pt_3().pb_1().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(tulisan).child(judul.to_string()));
            }
            let (id, bisa, lokasi, sorot) = (*id, i.level != Level::Catatan, i.path.clone(), p.sorot);
            let dicentang = if self.dipilih.contains(&id) { "✓" } else { "" };
            let ket = if i.terakhir.is_empty() || i.diabaikan { i.alasan.to_string() } else { format!("{} ({})", i.alasan, i.terakhir) };
            d = d.child(
                div().id(("item", id as usize)).group(BARIS).flex().items_center().gap_3().px_3().py(px(5.)).rounded_lg()
                    .when(bisa, |d| {
                        d.cursor_pointer().tab_index(0).hover(move |s| s.bg(sorot)).fokus(p, move |s| s.bg(sorot)).on_click(cx.listener(move |s, _, _, cx| {
                            if !s.dipilih.remove(&id) {
                                s.dipilih.insert(id);
                            }
                            s.pilihan_berubah(cx);
                        }))
                    })
                    .child(div().flex_none().size(px(15.)).when(bisa, |d| d.child(components::kotak(p, warna, dicentang))))
                    .child(
                        div().flex_1().min_w_0().text_sm().text_color(p.redup)
                            .child(components::path(p, self.pusat.cfg.singkat(&i.path)))
                            .child(div().text_size(px(11.)).when(i.berisiko, |d| d.text_color(p.galat)).child(ket))
                            .when_some(k.tertahan.get(&id), |d, s| d.child(div().text_size(px(11.)).text_color(p.galat).child(t!("Not moved: {0}", s.clone()).to_string()))),
                    )
                    .when(bisa || kecuali.contains(&i.path), |d| {
                        d.child(Self::kecualikan_ini(p, ("kecuali", id as usize), self.pusat.cfg.singkat(&i.path), vec![i.path.clone()], &kecuali, cx))
                    })
                    .when(!i.diabaikan, |d| d.child(components::ukuran(i.ukuran)))
                    .child(components::petunjuk(components::tombol(p, ("finder", id as usize), t!("Show"), true), t!("Show in Finder")).on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        cx.reveal_path(&lokasi);
                    })),
            );
        }
        d
    }

    pub(in crate::ui) fn bilah_item(&self, p: &Palet, cx: &mut Context<Self>) -> Option<Div> {
        let k = self.pusat.lihat();
        if !k.items.iter().any(|(id, i)| self.tampil(*id, i) && i.level != Level::Catatan) {
            return None;
        }
        let (ids, ukuran): (Vec<Id>, Vec<u64>) = k.items.iter().filter(|(id, i)| self.tampil(**id, i) && self.dipilih.contains(id)).map(|(id, i)| (*id, i.ukuran)).unzip();
        drop(k);
        let kerja = self.kerja();
        let bisa = !ids.is_empty() && kerja.is_none();
        let teks = if ids.is_empty() { t!("Nothing selected on this page") } else { t!("{0} selected on this page, {1}", item(ids.len()), ukuran_ui(ukuran.iter().sum())) };
        // hanya yang terlihat di halaman ini, bukan pilihan di halaman lain
        let bilah = components::bilah(p, teks);
        if kerja == Some(Kerja::Bersihkan) {
            return Some(bilah.child(self.tombol_berjalan(p, "menyimpan", sebutan(Kerja::Bersihkan))));
        }
        let tombol = components::tombol_isi(p, "simpan", t!("Stash"), p.biru, bisa);
        Some(bilah.child(components::berangka(tombol, ids.len(), rgba(components::DI_ATAS_WARNA)).when(bisa, |d| {
            d.on_click(cx.listener(move |s, _, _, cx| {
                s.selesai = false;
                let ids = ids.clone();
                s.mulai(|x| x.bersihkan(ids), cx);
            }))
        })))
    }
}
