//! Tanda bahwa isi halaman masih dimuat. Semuanya diam jika Reduce Motion menyala di macOS.
use super::*;
use std::f32::consts::TAU;

/// Lebar batang nama di baris bayangan, supaya terlihat seperti daftar sungguhan.
const LEBAR_NAMA: [f32; 7] = [190., 140., 230., 165., 120., 205., 150.];

/// Naik turun halus antara 0.35 dan 0.95, mulai dari yang paling redup.
fn denyut(t: f32) -> f32 {
    0.35 + 0.3 * (1. - (t * TAU).cos())
}

impl Jendela {
    // Pemanggil memegang kunci Keadaan. Jangan ambil kunci lagi saat menyusun tombol.
    pub(super) fn tombol_pindai(p: &Palet, k: &Keadaan, cx: &mut Context<Self>) -> Stateful<Div> {
        let aktif = Self::bisa_pindai(k);
        let teks = if k.sudah_pindai || k.memindai() { t!("Scan again") } else { t!("Start scan") };
        components::tombol(p, "pindai", teks, aktif).when(aktif, |d| d.on_click(cx.listener(|s, _, _, cx| s.pindai_lagi(cx))))
    }

    pub(super) fn bisa_pindai(k: &Keadaan) -> bool {
        k.kerja.is_none() && !k.mengganti_aplikasi()
    }

    pub(super) fn pindai_lagi(&mut self, cx: &mut Context<Self>) {
        self.selesai = false;
        self.periksa_proyek(cx);
        self.mulai(|x| x.pindai(), cx);
    }

    pub(super) fn tanpa_hasil(&self, p: &Palet, k: &Keadaan, cx: &mut Context<Self>) -> Div {
        if k.memindai() { return self.daftar_bayangan(p); }
        let (judul, ket) = if k.sudah_pindai {
            (t!("No matching items"), t!("Nothing matched this category in the folders scanned. Scan again after making changes."))
        } else if let Some((Kerja::Pindai, hasil)) = &k.hasil {
            (t!("Scan interrupted"), hasil.gagal.clone().unwrap_or_else(|| t!("Try scanning again.")))
        } else {
            (t!("Ready to scan"), t!("Scan your Mac to find items to review. Scanning leaves your files in place."))
        };
        components::keadaan(p, "overview", judul, ket).child(Self::tombol_pindai(p, k, cx))
    }

    /// Ulangi animasi selama elemennya terlihat. `f` menerima waktu dari 0 sampai 1.
    pub(super) fn berulang(&self, id: impl Into<ElementId>, lama: Duration, d: Div, f: impl Fn(Div, f32) -> Div + 'static) -> AnyElement {
        if motion::boleh_gerak() { d.with_animation(id, Animation::new(lama).repeat(), f).into_any_element() } else { f(d, 0.25).into_any_element() }
    }

    fn batang_bayangan(&self, p: &Palet, id: impl Into<ElementId>, lebar: f32, tunda: f32) -> AnyElement {
        let batang = div().flex_none().w(px(lebar)).h(px(7.)).rounded_full().bg(Rgba { a: 0.3, ..p.redup });
        self.berulang(id, Duration::from_millis(1300), batang, move |d, t| d.opacity(denyut(t - tunda)))
    }

    /// Cincin kecil yang berputar.
    pub(super) fn pemutar(&self, p: &Palet, id: impl Into<ElementId>) -> AnyElement {
        let (biru, jalur) = (p.biru, p.jalur);
        self.berulang(id, Duration::from_millis(900), div().flex_none().size(px(12.)), move |d, t| d.child(components::anel(vec![(t, t + 0.3, biru, 1.5)], jalur, 1.5)))
    }

    /// Cincin kecil dan apa yang sedang dikerjakan.
    pub(super) fn sedang(&self, p: &Palet, id: impl Into<ElementId>, teks: impl Into<SharedString>) -> Div {
        div().flex().items_center().gap_2().text_color(p.redup).child(self.pemutar(p, id)).child(div().min_w_0().child(teks.into()))
    }

    /// Pengganti ukuran yang belum selesai dihitung, selebar `components::ukuran`.
    pub(super) fn ukuran_menyusul(&self, p: &Palet, id: impl Into<ElementId>) -> Div {
        div().flex_none().w(px(62.)).flex().justify_end().child(self.batang_bayangan(p, id, 36., 0.))
    }

    /// Baris bayangan di tempat daftar yang belum ada isinya.
    pub(super) fn daftar_bayangan(&self, p: &Palet) -> Div {
        div().flex().flex_col().children(LEBAR_NAMA.iter().enumerate().map(|(n, lebar)| {
            let tunda = n as f32 * 0.08;
            div().flex_none().flex().items_center().gap_3().h(px(30.)).px_3()
                .child(self.batang_bayangan(p, ("bayangan-nama", n), *lebar, tunda))
                .child(div().flex_1())
                .child(self.batang_bayangan(p, ("bayangan-ukuran", n), 40., tunda))
        }))
    }

    /// Pengganti tombol selama pekerjaannya berjalan.
    pub(super) fn tombol_berjalan(&self, p: &Palet, id: impl Into<ElementId>, proses: Teks) -> Div {
        self.sedang(p, id, proses).flex_none().px_3().py(px(3.)).rounded_md().border_1().border_color(p.garis).bg(p.sorot).text_sm().text_color(p.teks).whitespace_nowrap()
    }

    /// Satu halaman yang seluruh isinya masih dimuat.
    pub(super) fn memuat(&self, p: &Palet, teks: Teks) -> Div {
        div().flex().flex_col().gap_2().child(self.sedang(p, "memuat", teks).px_3().keterangan()).child(self.daftar_bayangan(p))
    }
}
