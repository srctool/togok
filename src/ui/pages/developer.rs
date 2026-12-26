//! Developer: satu baris per teknologi atau per proyek.
use super::*;

#[derive(Hash, PartialEq, Eq)]
enum Kelompok<'a> {
    Teknologi(&'a str),
    Proyek(Option<&'a std::path::Path>),
}

impl<'a> Kelompok<'a> {
    fn dari(i: &'a Item, proyek: bool) -> Self {
        if proyek { Self::Proyek(i.proyek.as_deref()) } else { Self::Teknologi(&i.jenis) }
    }
}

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

/// Ukuran yang terukur juga mencakup dependensi terlindung dan folder yang sedang dipakai.
/// Angka Available dan Selected tetap dihitung hanya dari sasaran yang boleh dipilih.
#[derive(Default)]
struct RingkasProyek {
    build: u64,
    dependensi: u64,
    aktivitas: i64,
    terlindung: usize,
}

impl RingkasProyek {
    fn dari(isi: &[(&Id, &Item)]) -> Self {
        let mut r = Self::default();
        let terukur = isi.iter().map(|(_, i)| *i).filter(|i| !i.diabaikan && !i.terkunci);
        for i in sasaran_utama(terukur) {
            if i.dependensi { r.dependensi += i.ukuran; } else { r.build += i.ukuran; }
            r.aktivitas = r.aktivitas.max(i.aktivitas);
            r.terlindung += usize::from(i.level == Level::Catatan);
        }
        r
    }

    fn tanggal(&self) -> Teks {
        if self.aktivitas > 0 { t!("Last change {0}", tanggal(self.aktivitas)) }
        else { t!("Last change unknown") }
    }

    fn total(&self) -> u64 { self.build + self.dependensi }
}

impl Jendela {
    pub(super) fn rekap_proyek(&self, p: &Palet, isi: &[(&Id, &Item)]) -> Stateful<Div> {
        let r = RingkasProyek::dari(isi);
        let angka = |nama: Teks, nilai| div().flex_1().min_w_0()
            .child(div().keterangan().text_color(p.redup).child(nama.to_string()))
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(ukuran_ui(nilai)));
        div().id("rekap-proyek").debug_selector(|| "rekap-proyek".into()).mx_3().mb_3().p_3().rounded_lg().bg(p.sorot)
            .child(div().flex().items_center().gap_3()
                .child(angka(t!("Scanned folders"), r.total()))
                .child(angka(t!("Build output"), r.build))
                .child(angka(t!("Dependencies"), r.dependensi)))
            .child(div().mt_2().keterangan().text_color(p.redup)
                .child(r.tanggal().to_string())
                .when(isi.iter().any(|(_, i)| !i.bisa() && !i.diabaikan && !i.terkunci), |d| {
                    d.child(t!(" · Includes folders unavailable for cleanup.").to_string())
                }))
    }

    pub(in crate::ui) fn mode_developer(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let (sorot, teks) = (p.sorot, p.teks);
        let tab = |id: &'static str, judul: Teks, proyek: bool| {
            let aktif = self.per_proyek == proyek;
            div().id(id).debug_selector(move || id.into()).px_3().py_1().rounded_md().text_size(px(12.))
                .text_color(p.redup).cursor_pointer().tab_index(0)
                .when(aktif, |d| d.bg(p.kartu).shadow_sm().text_color(teks).font_weight(FontWeight::MEDIUM))
                .hover(move |s| s.text_color(teks)).fokus(p, move |s| s.text_color(teks).bg(sorot))
                .on_click(cx.listener(move |s, _, _, cx| {
                    if s.per_proyek != proyek {
                        s.per_proyek = proyek;
                        s.patokan.jenis = None;
                        s.hasil_berubah(cx);
                    }
                }))
                .child(judul.to_string())
        };
        div().flex_none().flex().p(px(2.)).rounded_lg().bg(sorot)
            .child(tab("by-project", t!("By Project"), true))
            .child(tab("by-technology", t!("By Technology"), false))
    }

    pub(in crate::ui) fn nama_kelompok(&self, j: usize) -> String {
        if !self.per_proyek { return self.jenis[j].clone(); }
        let proyek = self.pusat.cfg.proyek.kini();
        match &self.proyek_dev[j] {
            None => t!("Shared caches & SDKs").to_string(),
            Some(p) if proyek.dev_roots.len() > 1 => self.pusat.cfg.singkat(p),
            Some(p) if p == &proyek.dev_roots[0] => nama(p),
            Some(p) => p.strip_prefix(&proyek.dev_roots[0]).unwrap_or(p).display().to_string(),
        }
    }

    fn kelompok_dev(&self, j: usize) -> Kelompok<'_> {
        if self.per_proyek { Kelompok::Proyek(self.proyek_dev[j].as_deref()) }
        else { Kelompok::Teknologi(&self.jenis[j]) }
    }

    pub(in crate::ui) fn dalam_kelompok(&self, j: usize, i: &Item) -> bool {
        grup(i) == Some(DEVELOPER) && Kelompok::dari(i, self.per_proyek) == self.kelompok_dev(j)
    }

    fn pilih_jenis(&mut self, urutan: &[usize], j: usize, tombol: Modifiers, cx: &mut Context<Self>) {
        if !tombol.shift {
            self.patokan.jenis = Some(j);
            self.centang(|s, i| s.dalam_kelompok(j, i), Layar::Jenis(j), cx);
            return;
        }
        let baris = selection::rentang(urutan, self.patokan.jenis.as_ref(), &j);
        let tujuan = baris.unwrap_or(std::slice::from_ref(&j));
        if baris.is_none() { self.patokan.jenis = Some(j); }
        let k = self.pusat.lihat();
        let kelompok: HashSet<_> = tujuan.iter().map(|&j| self.kelompok_dev(j)).collect();
        let mut aman = Vec::new();
        let mut lepas = Vec::new();
        for (id, i) in &k.items {
            if grup(i) != Some(DEVELOPER) || !i.bisa() || i.level != Level::Aman { continue; }
            if kelompok.contains(&Kelompok::dari(i, self.per_proyek)) {
                aman.push(*id);
            } else if !tombol.platform && baris.is_some() {
                lepas.push(*id);
            }
        }
        drop(k);
        for id in lepas { self.dipilih.remove(&id); }
        self.dipilih.extend(aman);
        self.pilihan_berubah(cx);
    }

    pub(in crate::ui) fn developer(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let k = self.pusat.lihat();
        let n = if self.per_proyek { self.proyek_dev.len() } else { self.jenis.len() };
        let indeks: HashMap<_, _> = (0..n).map(|j| (self.kelompok_dev(j), j)).collect();
        let mut kelompok = std::collections::BTreeMap::<usize, Vec<_>>::new();
        for (id, i) in &k.items {
            if grup(i) != Some(DEVELOPER) { continue; }
            if i.level == Level::Catatan && !(self.per_proyek && i.kategori == Kategori::Active && !i.diabaikan) { continue; }
            if let Some(&j) = indeks.get(&Kelompok::dari(i, self.per_proyek)) {
                kelompok.entry(j).or_default().push((id, i));
            }
        }
        let mut baris = Vec::new();
        for (j, mut isi) in kelompok {
            let ringkas = (self.per_proyek && j != 0).then(|| RingkasProyek::dari(&isi));
            let dipakai = isi.iter().filter(|(_, i)| i.dipakai.is_some()).count();
            isi.retain(|(_, i)| i.bisa());
            baris.push((j, isi.iter().map(|x| x.1.ukuran).sum::<u64>(), isi, dipakai, ringkas));
        }
        if baris.is_empty() {
            // yang sedang diperiksa disebut di kotak pesan
            return self.tanpa_hasil(p, &k, cx);
        }
        baris.sort_by_key(|b| (self.per_proyek && b.0 == 0, std::cmp::Reverse(b.1)));
        let (sorot, tekan) = (p.sorot, p.garis);
        let total = ukuran_ui(baris.iter().map(|b| b.1).sum());
        let baris_dasar = || div().flex_none().flex().items_center().gap_3().px_3();
        let mut d = div().flex().flex_col().gap_1()
            .child(div().px_3().pb_1().keterangan().text_color(p.redup)
                .child(t!("{0} available. Build folders of active projects are never selected for you.", total).to_string()))
            .child(baris_dasar().py_1().border_b_1().border_color(p.garis)
                .keterangan().font_weight(FontWeight::MEDIUM).text_color(p.redup)
                .child(div().flex_1().child(if self.per_proyek { t!("Project") } else { t!("Technology") }.to_string()))
                .child(kolom().child(t!("Selected").to_string()))
                .child(kolom().child(t!("Available").to_string()))
                .child(div().flex_none().w(px(12.)))); // ruang untuk panah
        let urutan: Arc<[usize]> = baris.iter().map(|b| b.0).collect();
        for (j, u, isi, dipakai, ringkas) in baris {
            let nama = self.nama_kelompok(j);
            let daftar = urutan.clone();
            let kotak = urutan.clone();
            let (n, pilih) = pilihan(&isi, &self.dipilih);
            let centang = n > 0 || isi.iter().any(|(_, i)| i.level == Level::Aman);
            let tanda = if n == 0 { "" } else if n == isi.len() { "✓" } else { "–" };
            let jumlah = |f: fn(&Item) -> bool| isi.iter().filter(|(_, i)| f(i)).count();
            let (dev, aktif) = (jumlah(|i| i.kategori == Kategori::Dev), jumlah(|i| i.kategori == Kategori::Active));
            let deps = jumlah(|i| i.kategori == Kategori::Dev && i.dependensi);
            let bagian = [
                (dev - deps, t!("1 build folder"), t!("{0} build folders", dev - deps)),
                (deps, t!("1 dependency folder"), t!("{0} dependency folders", deps)),
                (aktif, t!("1 in an active project"), t!("{0} in active projects", aktif)),
                (isi.len() - dev - aktif, t!("1 cache or SDK"), t!("{0} caches and SDKs", isi.len() - dev - aktif)),
                (dipakai, t!("1 in use"), t!("{0} in use", dipakai)),
            ];
            let ket = Teks::gabung(bagian.into_iter().filter(|b| b.0 > 0).map(|(n, satu, banyak)| if n == 1 { satu } else { banyak }).collect(), ", ");
            d = d.child(
                baris_dasar().when(self.per_proyek && j == 0, |d| d.mt_2().border_t_1().border_color(p.garis)).id(("jenis", j)).debug_selector(|| format!("jenis:{nama}")).py(px(6.)).rounded_lg()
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
                            .child(components::petunjuk(div().id(("nama-kelompok", j)).truncate().font_weight(FontWeight::MEDIUM).child(nama.clone()), nama.into()))
                            .child(div().keterangan().text_color(p.redup).map(|d| match ringkas {
                                None => d.truncate().child(ket.to_string()),
                                Some(r) => d.child(t!("{0} scanned · {1}", ukuran_ui(r.total()), r.tanggal()).to_string())
                                    .when(r.terlindung > 0, |d| d.child(t!(" · {0} protected", r.terlindung).to_string()))
                                    .when(dipakai > 0, |d| d.child(t!(" · {0} in use", dipakai).to_string())),
                            })),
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
    use super::{HashSet, Item, Kategori, Level, RingkasProyek, pilihan};

    #[test]
    fn rekap_menghitung_induk_sekali_dan_memisahkan_dependensi() {
        let mut build = Item::baru(Kategori::Dev, "/app/build".into(), Level::Aman, "");
        build.ukuran = 100;
        let mut anak = build.clone();
        anak.path = build.path.join("out");
        anak.ukuran = 40;
        let mut dep = Item::baru(Kategori::Active, "/app/node_modules".into(), Level::Catatan, "");
        dep.dependensi = true;
        dep.ukuran = 64;
        dep.aktivitas = 100;
        let mut abai = build.clone();
        abai.path = "/app/ignored".into();
        abai.diabaikan = true;
        abai.aktivitas = 200;
        let r = RingkasProyek::dari(&[(&1, &build), (&2, &anak), (&3, &dep), (&4, &abai)]);
        assert_eq!((r.build, r.dependensi, r.total()), (100, 64, 164));
        assert_eq!((r.terlindung, r.aktivitas), (1, 100));
    }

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
