//! Filter per halaman. Tampilan dan tindakan massal memakai predikat yang sama.
use super::*;
use std::cmp::Reverse;
use std::path::Path;

#[derive(Clone, Copy, Default, PartialEq)]
enum Status {
    #[default]
    Semua,
    Tinjau,
    Terbatas,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Kolom {
    #[default]
    Ukuran,
    Nama,
    Tanggal,
}

#[derive(Default)]
pub(super) struct Filter {
    pub(super) input: super::search::Input,
    status: Status,
    kolom: Kolom,
    naik: bool,
}

impl Filter {
    fn cocok(&self, tinjau: bool, terbatas: bool) -> bool {
        match self.status {
            Status::Semua => true,
            Status::Tinjau => tinjau,
            Status::Terbatas => terbatas,
        }
    }

    pub(super) fn aktif(&self) -> bool {
        self.status != Status::Semua || !self.input.query.is_empty()
    }

    fn path(&self, path: &Path) -> bool {
        path.to_string_lossy().to_lowercase().contains(&self.input.query)
    }

    pub(super) fn file(&self, i: &Item) -> bool {
        self.cocok(i.level == Level::Tinjau && i.bisa(), !i.bisa())
            && (self.input.query.is_empty() || self.path(&i.path))
    }

    pub(super) fn app(&self, a: &Aplikasi) -> bool {
        let q = &self.input.query;
        self.cocok(a.peringatan().next().is_some(), a.butuh_root())
            && (q.is_empty() || a.nama.to_lowercase().contains(q) || self.path(&a.path)
                || a.data.iter().any(|(p, _)| self.path(p))
                || a.review.iter().any(|(p, _, _)| self.path(p))
                || a.ditahan.iter().any(|(p, _)| self.path(p))
                || a.isi_root().any(|i| self.path(Path::new(&i.path))))
    }

    fn urut<T>(&self, baris: &mut [T], data: impl Fn(&T) -> (&Path, &str, &str, Option<u64>)) {
        // Hitung nama kecil dan ukuran total sekali per baris, bukan per perbandingan.
        let kunci = |x: &T| {
            let (path, nama, tanggal, ukuran) = data(x);
            let nilai = match self.kolom {
                Kolom::Ukuran => ukuran.map(Nilai::Angka),
                Kolom::Nama => Some(Nilai::Teks(nama.to_lowercase())),
                Kolom::Tanggal => (!tanggal.is_empty()).then(|| Nilai::Teks(tanggal.to_owned())),
            };
            (nilai, path.to_owned())
        };
        // Nilai yang belum diketahui selalu di bawah. Path memecah nilai seri.
        if self.naik {
            baris.sort_by_cached_key(|x| {
                let (nilai, path) = kunci(x);
                (nilai.is_none(), nilai, path)
            });
        } else {
            baris.sort_by_cached_key(|x| {
                let (nilai, path) = kunci(x);
                (Reverse(nilai), path)
            });
        }
    }

    pub(super) fn urut_file(&self, baris: &mut [(&Id, &Item)]) {
        self.urut(baris, |(_, i)| (&i.path, i.path.file_name().and_then(|s| s.to_str()).unwrap_or_default(), &i.terakhir,
            (!i.terkunci && !i.diabaikan).then_some(i.ukuran)));
    }

    pub(super) fn urut_app(&self, baris: &mut [&Aplikasi]) {
        self.urut(baris, |a| (&a.path, &a.nama, &a.dibuka, a.terukur.then(|| a.total())));
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Nilai { Angka(u64), Teks(String) }

impl Jendela {
    pub(super) fn punya_filter(&self) -> bool {
        matches!(self.layar, Layar::Besar | Layar::Aplikasi)
    }

    pub(super) fn filter(&self) -> &Filter {
        if self.layar == Layar::Besar { &self.filter_file } else { &self.filter_app }
    }

    pub(super) fn filter_mut(&mut self) -> &mut Filter {
        if self.layar == Layar::Besar { &mut self.filter_file } else { &mut self.filter_app }
    }

    pub(super) fn hasil_berubah(&mut self, cx: &mut Context<Self>) {
        self.gulir.ke_atas();
        cx.notify();
    }

    pub(super) fn kosong_filter(&self, p: &Palet) -> Div {
        components::keadaan(p, if self.layar == Layar::Besar { "bigfiles" } else { "apps" },
            t!("No matches"), t!("Try another name or path, or reset the filters."))
    }

    pub(super) fn cakupan(&self) -> Teks {
        let k = self.pusat.lihat();
        let tersembunyi = if self.layar == Layar::Besar {
            self.dipilih.intersection(&self.di_besar).filter(|id| {
                k.items.get(id).is_some_and(|i| i.bisa() && !self.filter_file.file(i))
            }).count()
        } else {
            k.aplikasi.iter().flatten().filter(|a| {
                a.bekas && a.bisa_dibereskan() && self.pilih_bekas.contains(&a.path) && !self.filter_app.app(a)
            }).count()
        };
        match tersembunyi {
            0 => t!("Only matching results are affected. Hidden selections are kept."),
            1 => t!("1 selected item is hidden and won’t be processed."),
            n => t!("{0} selected items are hidden and won’t be processed.", n),
        }
    }

    pub(super) fn alat_filter(&self, p: &Palet, cx: &mut Context<Self>) -> Option<Div> {
        if !self.punya_filter() {
            return None;
        }
        let file = self.layar == Layar::Besar;
        let f = self.filter();
        let opsi = |id: &'static str, aktif: bool, teks: Teks| {
            let sorot = p.sorot;
            div().id(id).tab_index(0).cursor_pointer().rounded_md().px_2().py_1().whitespace_nowrap()
                .text_color(if aktif { p.aksen } else { p.redup })
                .when(aktif, |d| d.bg(sorot).font_weight(FontWeight::SEMIBOLD))
                .hover(move |s| s.bg(sorot)).fokus(p, move |s| s.bg(sorot)).child(teks.to_string())
        };
        let status = [("all", Status::Semua, t!("All")), ("review", Status::Tinjau, t!("Review")),
            ("limited", Status::Terbatas, if file { t!("Unavailable") } else { t!("Needs root") })];
        let tanggal = if file || self.lihat_bekas { t!("Modified") } else { t!("Opened") };
        let urutan = [("size", Kolom::Ukuran, t!("Size")), ("name", Kolom::Nama, t!("Name")), ("date", Kolom::Tanggal, tanggal)];
        Some(div().flex_none().flex().flex_col().gap_1().px_6().pb_2().text_size(px(12.))
            .child(div().flex().items_center().gap_2()
                .child(self.kolom_cari(p, cx))
                .when(f.aktif(), |d| d.child(components::tautan(p, "reset-filter", t!("Reset filters"))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.filter_mut().input = Default::default();
                        s.filter_mut().status = Status::Semua;
                        s.hasil_berubah(cx);
                    })))))
            .child(div().flex().items_center().gap_1()
                .children(status.into_iter().map(|(id, nilai, teks)| {
                    opsi(id, f.status == nilai, teks).on_click(cx.listener(move |s, _, _, cx| {
                        s.filter_mut().status = nilai;
                        s.hasil_berubah(cx);
                    }))
                }))
                .child(div().flex_1())
                .children(urutan.into_iter().map(|(id, kolom, teks)| {
                    let aktif = f.kolom == kolom;
                    let label = if aktif { t!("{0} {1}", teks, if f.naik { "↑" } else { "↓" }) } else { teks };
                    opsi(id, aktif, label).on_click(cx.listener(move |s, _, _, cx| {
                        let f = s.filter_mut();
                        f.naik = if f.kolom == kolom { !f.naik } else { kolom == Kolom::Nama };
                        f.kolom = kolom;
                        s.hasil_berubah(cx);
                    }))
                })))
            .when(f.aktif() && (file || self.lihat_bekas), |d| d.child(div().keterangan().text_color(p.redup).child(self.cakupan().to_string()))))
    }
}

#[cfg(test)]
mod tests {
    use super::{Aplikasi, Filter, Item, Kategori, Kolom, Level, Status, t};

    #[test]
    fn pencarian_app_mencakup_data_dan_status() {
        let mut f = Filter::default();
        let a = Aplikasi { nama: "Tést".into(), path: "/Applications/T.app".into(), data: vec![("/home/Library/Cache".into(), 3)], ..Default::default() };
        for q in ["tést", "applications/t", "library/cache"] {
            f.input.query = q.into();
            assert!(f.app(&a));
        }
        f.status = Status::Terbatas;
        assert!(!f.app(&a));
        f.status = Status::Tinjau;
        assert!(f.app(&Aplikasi { catatan: Some(t!("Review")), ..a }));
    }

    #[test]
    fn urut_total_nama_tanggal_dan_nilai_kosong() {
        let a = Aplikasi { nama: "Zulu".into(), ukuran: 3, terukur: true, dibuka: "2024-04-09".into(), ..Default::default() };
        let b = Aplikasi { nama: "alpha".into(), data: vec![("/tmp/b".into(), 6)], terukur: true, dibuka: "2025-02-01".into(), ..Default::default() };
        let c = Aplikasi { nama: "Beta".into(), ..Default::default() };
        let mut daftar = [&c, &a, &b];
        let mut f = Filter::default();
        f.urut_app(&mut daftar);
        assert_eq!(daftar.map(|a| a.total()), [6, 3, 0]);
        f.kolom = Kolom::Nama;
        f.naik = true;
        f.urut_app(&mut daftar);
        assert_eq!(daftar.map(|a| a.nama.as_str()), ["alpha", "Beta", "Zulu"]);
        f.kolom = Kolom::Tanggal;
        for (naik, awal) in [(true, "Zulu"), (false, "alpha")] {
            f.naik = naik;
            f.urut_app(&mut daftar);
            assert_eq!(daftar[0].nama, awal);
            assert!(daftar[2].dibuka.is_empty());
        }
    }

    #[test]
    fn file_diurutkan_menurut_nama_dan_dibatasi_status() {
        let a = Item::baru(Kategori::Besar, "/z/A.zip".into(), Level::Tinjau, t!("Review"));
        let b = Item::baru(Kategori::Besar, "/a/b.zip".into(), Level::Catatan, t!("Info"));
        let mut daftar = [(&1, &b), (&2, &a)];
        let mut f = Filter { kolom: Kolom::Nama, naik: true, status: Status::Tinjau, ..Default::default() };
        f.urut_file(&mut daftar);
        assert_eq!(*daftar[0].0, 2);
        assert!(f.file(&a) && !f.file(&b));
        f.status = Status::Terbatas;
        assert!(!f.file(&a) && f.file(&b));
        f.input.query = "/z/".into();
        assert!(!f.file(&b));
    }
}
