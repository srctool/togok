//! Developer: satu baris per jenis proyek.
use super::*;

fn kolom() -> Div {
    div().flex_none().w(px(88.)).text_right().whitespace_nowrap()
}

fn angka(ukuran: u64, tersedia: bool) -> Div {
    let teks = if tersedia { ukuran_ui(ukuran) } else { "—".into() };
    kolom().font_family("Menlo").text_size(px(12.)).child(teks)
}

fn pilihan(isi: &[(&Id, &Item)], dipilih: &HashSet<Id>) -> (usize, u64) {
    isi.iter().filter(|(id, _)| dipilih.contains(id))
        .fold((0, 0), |(n, total), (_, i)| (n + 1, total + i.ukuran))
}

impl Jendela {
    fn pilih_jenis(&mut self, urutan: &[usize], j: usize, tombol: Modifiers, cx: &mut Context<Self>) {
        if !tombol.shift {
            self.patokan.jenis = Some(j);
            let nama = self.jenis[j].clone();
            self.centang(|i| grup(i) == Some(DEVELOPER) && i.jenis == nama, Layar::Jenis(j), cx);
            return;
        }
        let baris = selection::rentang(urutan, self.patokan.jenis.as_ref(), &j);
        let tujuan = baris.unwrap_or(std::slice::from_ref(&j));
        if baris.is_none() { self.patokan.jenis = Some(j); }
        // Seleksi kelompok hanya mengubah item aman. Pertahankan pilihan manual.
        let nama: HashSet<_> = tujuan.iter().map(|&n| &self.jenis[n]).collect();
        let k = self.pusat.lihat();
        for (id, i) in &k.items {
            if grup(i) != Some(DEVELOPER) || !i.bisa() || i.level != Level::Aman { continue; }
            if nama.contains(&i.jenis) {
                self.dipilih.insert(*id);
            } else if !tombol.platform && baris.is_some() {
                self.dipilih.remove(id);
            }
        }
        drop(k);
        self.pilihan_berubah(cx);
    }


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
            return self.tanpa_hasil(p, &k, cx);
        }
        baris.sort_by_key(|b| std::cmp::Reverse(b.1));
        let (sorot, tekan) = (p.sorot, p.garis);
        let total = ukuran_ui(baris.iter().map(|b| b.1).sum());
        let baris_dasar = || div().flex_none().flex().items_center().gap_3().px_3();
        let mut d = div().flex().flex_col().gap_1()
            .child(div().px_3().pb_1().keterangan().text_color(p.redup)
                .child(t!("{0} available. Build folders of active projects are never selected for you.", total).to_string()))
            .child(baris_dasar().py_1().border_b_1().border_color(p.garis)
                .keterangan().font_weight(FontWeight::MEDIUM).text_color(p.redup)
                .child(div().flex_1().child(t!("Technology").to_string()))
                .child(kolom().child(t!("Selected").to_string()))
                .child(kolom().child(t!("Available").to_string()))
                .child(div().flex_none().w(px(12.)))); // ruang untuk panah
        let urutan: Arc<[usize]> = baris.iter().map(|b| b.0).collect();
        for (j, u, isi, dipakai) in baris {
            let daftar = urutan.clone();
            let kotak = urutan.clone();
            let (n, pilih) = pilihan(&isi, &self.dipilih);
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
                baris_dasar().id(("jenis", j)).debug_selector(|| format!("jenis:{}", self.jenis[j])).py(px(6.)).rounded_lg()
                    .cursor_pointer().tab_index(0).hover(move |s| s.bg(sorot)).active(move |s| s.bg(tekan)).fokus(p, move |s| s.bg(sorot))
                    .on_click(cx.listener(move |s, ev: &ClickEvent, _, cx| {
                        let tombol = ev.modifiers();
                        if centang && (tombol.shift || tombol.platform) {
                            s.pilih_jenis(&daftar, j, tombol, cx);
                        } else {
                            s.buka(Layar::Jenis(j), cx);
                        }
                    }))
                    .child(div().id(("centang-jenis", j)).p_1().when(!centang, |d| d.child(div().size(px(15.)))).when(centang, |d| d.tab_index(0).fokus(p, move |s| s.bg(sorot)).child(components::kotak(p, tanda)).on_click(cx.listener(move |s, ev: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        s.pilih_jenis(&kotak, j, ev.modifiers(), cx);
                    }))))
                    .child(
                        div().flex_1().min_w_0()
                            .child(div().truncate().font_weight(FontWeight::MEDIUM).child(self.jenis[j].clone()))
                            .child(div().truncate().keterangan().text_color(p.redup).child(ket.to_string())),
                    )
                    .child(angka(pilih, !isi.is_empty()).text_color(if n > 0 { p.teks } else { p.redup }))
                    .child(angka(u, !isi.is_empty()).text_color(p.redup))
                    .child(components::panah(p, false)),
            );
        }
        d
    }
}

#[cfg(test)]
mod tests {
    use super::{HashSet, Item, Kategori, Level, pilihan};

    #[test]
    fn ukuran_pilihan_hanya_mengikuti_baris_aktif() {
        let mut a = Item::baru(Kategori::Dev, "/demo/build".into(), Level::Aman, "");
        a.ukuran = 42;
        let mut b = a.clone();
        b.ukuran = 17;
        let isi = [(&1, &a), (&2, &b)];
        assert_eq!(pilihan(&isi, &HashSet::from([3])), (0, 0));
        assert_eq!(pilihan(&isi, &HashSet::from([2, 3])), (1, 17));
        assert_eq!(pilihan(&isi, &HashSet::from([1, 2])), (2, 59));
        assert_eq!(pilihan(&[], &HashSet::from([1])), (0, 0));
    }
}
