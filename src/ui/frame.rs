//! Yang tetap ada di semua halaman: sidebar, judul, footer.
use super::*;

const TINGGI_MENU: f32 = 26.;
const CELAH_MENU: f32 = 2.;
/// Tinggi pemisah antara halaman pemindaian dan pengelolaan hasil.
const PEMISAH: f32 = 13.;

/// Cukup untuk tombol yang paling tinggi.
const TINGGI_KAKI: f32 = 46.;

/// Settings berada di luar daftar yang memakai penanda bergerak.
fn letak_menu(layar: Layar) -> Option<f32> {
    let mut y = 0.;
    for (tujuan, _, _) in MENU {
        if tujuan == Layar::Setelan { continue; }
        if tujuan == Layar::Karantina { y += PEMISAH + CELAH_MENU; }
        if tujuan == layar.induk() { return Some(y); }
        y += TINGGI_MENU + CELAH_MENU;
    }
    None
}

impl Jendela {
    pub(super) fn sidebar(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let k = self.pusat.lihat();
        let (total, kosong) = k.disk;
        let kerja = k.kerja.as_ref().map(|k| k.0);
        let (di_stash, di_trash) = (k.karantina.len(), k.sampah.as_ref().and_then(|s| s.as_ref().ok()).map_or(0, Vec::len));
        let jumlah = |l: Layar| match l {
            Layar::Karantina => di_stash,
            Layar::Sampah => di_trash,
            _ => 0,
        };
        drop(k);
        let kini = self.layar.induk();
        let mut menu = div().flex_none().relative().flex().flex_col().gap(px(CELAH_MENU));
        if let Some(letak) = letak_menu(kini) {
            let sorot = p.jalur;
            menu = menu.child(motion::bergerak("penanda", None, [letak], motion::CEPAT, move |[y]| {
                div().absolute().left_0().right_0().top(px(y)).h(px(TINGGI_MENU)).rounded_md().bg(sorot)
            }));
        }
        let mut setelan = None;
        for (i, (tujuan, ikon, judul)) in MENU.iter().enumerate() {
            if *tujuan == Layar::Karantina {
                menu = menu.child(div().h(px(PEMISAH)).flex_none().flex().items_center().px_2()
                    .child(div().w_full().h(px(1.)).bg(p.garis)));
            }
            let aktif = *tujuan == kini;
            let (sorot, terang, tulisan) = (p.jalur, p.teks, if aktif { p.teks } else { p.redup });
            let baris = div().id(("menu", i)).flex_none().flex().items_center().gap_2().h(px(TINGGI_MENU)).px_2().rounded_md().text_size(px(13.)).text_color(tulisan)
                .cursor_pointer().tab_index(0).when(aktif, |d| d.font_weight(FontWeight::MEDIUM))
                .when(aktif && *tujuan == Layar::Setelan, |d| d.bg(sorot))
                .hover(move |s| s.bg(sorot)).fokus(p, move |s| s.text_color(terang).bg(sorot))
                .on_click(cx.listener(move |s, _, _, cx| s.buka(*tujuan, cx)))
                .child(svg().path(*ikon).flex_none().size(px(IKON)).text_color(if aktif { p.aksen } else { p.redup }))
                .child(div().flex_1().child(Teks::kunci(*judul, vec![]).to_string()))
                .when(jumlah(*tujuan) > 0, |d| d.child(div().flex_none().text_size(px(11.)).text_color(p.redup).child(jumlah(*tujuan).to_string())));
            if *tujuan == Layar::Setelan {
                setelan = Some(baris);
            } else {
                menu = menu.child(baris);
            }
        }
        let terpakai = if total > 0 { 1. - kosong as f32 / total as f32 } else { 0. };
        let garis = |lebar: f32, warna: u32| div().w(px(lebar)).h(px(2.5)).rounded_full().bg(rgb(warna));
        let logo = div().flex_none().size(px(24.)).rounded(px(6.)).bg(if crate::channel::PRODUCTION { rgb(0x3f6fe0) } else { rgb(0x7653cc) }).flex().flex_col().justify_center().gap(px(2.5)).pl(px(4.5))
            .child(garis(15., 0xffffff)).child(garis(10., 0xd9e2fa)).child(garis(5.5, 0xaec1f3));
        let merek = div().flex_none().flex().items_center().gap_2().px_2().pb_3().child(logo).child(
            div().child(div().text_size(px(14.)).line_height(px(16.)).font_weight(FontWeight::BOLD).child(crate::channel::NAME))
                .child(div().text_size(px(10.)).line_height(px(13.)).text_color(p.redup).child(if crate::channel::PRODUCTION { t!("Keep your Mac light") } else { t!("Local build") }.to_string())),
        );
        div().flex_none().w(px(158.)).h_full().flex().flex_col().gap(px(2.)).pt(px(38.)).pb_4().px_2().bg(p.sisi).border_r_1().border_color(p.garis)
            .child(merek)
            .child(menu)
            .child(div().flex_1())
            .children(self.tanda_pembaruan(p, cx))
            .children(setelan)
            .child(
                div().flex_none().mt_1().pt_2().border_t_1().border_color(p.garis).px_2().flex().flex_col().gap_1().text_size(px(11.)).line_height(px(14.)).text_color(p.redup)
                    .children(kerja.map(|j| self.sedang(p, "berjalan", sebutan(j)).pb_1()))
                    .child(t!("{0} free", ukuran_ui(kosong)).to_string())
                    .child(components::batang(p, terpakai, if terpakai > 0.9 { p.kuning } else { p.biru }))
                    .child(div().flex().items_center().justify_between()
                        .child(t!("{0}% used", (terpakai * 100.).round() as usize).to_string())
                        .child(div().text_size(px(10.)).child(concat!("v", env!("CARGO_PKG_VERSION"))))),
            )
    }

    pub(super) fn judul_halaman(&self) -> Teks {
        match self.layar {
            Layar::Rincian(g) => GRUP[g].judul(),
            Layar::Jenis(j) => self.jenis[j].clone().into(),
            Layar::Info => t!("For your information"),
            Layar::Tindakan(n) => self.pusat.lihat().riwayat.get(n).map_or(t!("History"), |t| t.id.clone().into()),
            l => MENU.iter().find(|m| m.0 == l).map_or(t!("Overview"), |m| Teks::kunci(m.2, vec![])),
        }
    }

    pub(super) fn kepala(&self, p: &Palet, judul: Teks, cx: &mut Context<Self>) -> Div {
        let (induk, terang) = (self.layar.induk(), p.teks);
        div().flex_none().flex().items_center().gap_3().pt(px(26.)).pb_2().px_6()
            .when(induk != self.layar, |d| {
                d.child(
                    div().id("kembali").text_size(px(12.)).text_color(p.redup).cursor_pointer().tab_index(0)
                        .hover(move |s| s.text_color(terang)).fokus(p, move |s| s.text_color(terang))
                        .on_click(cx.listener(move |s, _, _, cx| s.buka(induk, cx)))
                        .child(format!("‹  {}", t!("Back"))),
                )
            })
            .child(motion::masuk(("judul", self.layar.nomor()), self.arah, div().judul_halaman().child(judul.to_string())))
            .when(self.layar == Layar::Utama, |d| {
                d.child(div().flex_1()).child(Self::tombol_pindai(p, &self.pusat.lihat(), cx))
            })
    }
}

impl Jendela {
    /// Footer di semua halaman. Tingginya tetap, apa pun isinya.
    pub(super) fn kaki(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        div().flex_none().h(px(TINGGI_KAKI)).overflow_hidden().flex().items_center().gap_3().px_6().border_t_1().border_color(p.garis)
            .child(self.bilah(p, cx).unwrap_or_else(|| div().flex_1()))
    }

    /// Yang bisa dilakukan di halaman yang sedang terbuka, jika ada.
    fn bilah(&self, p: &Palet, cx: &mut Context<Self>) -> Option<Div> {
        match self.layar {
            Layar::Utama => Some(self.bilah_utama(p, cx)),
            Layar::Developer | Layar::Jenis(_) | Layar::Rincian(_) | Layar::Besar => self.bilah_item(p, cx),
            Layar::Aplikasi => self.bilah_aplikasi(p, cx),
            Layar::Karantina => self.bilah_karantina(p, cx),
            Layar::Sampah => self.bilah_sampah(p, cx),
            Layar::Riwayat => self.bilah_riwayat(p, cx),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CELAH_MENU, Layar, PEMISAH, TINGGI_MENU, letak_menu};

    #[test]
    fn penanda_mengikuti_kelompok_dan_halaman_induk() {
        let langkah = TINGGI_MENU + CELAH_MENU;
        assert_eq!(letak_menu(Layar::Utama), Some(0.));
        assert_eq!(letak_menu(Layar::Jenis(0)), Some(langkah));
        assert_eq!(letak_menu(Layar::Besar), Some(3. * langkah));
        assert_eq!(letak_menu(Layar::Karantina), Some(4. * langkah + PEMISAH + CELAH_MENU));
        assert_eq!(letak_menu(Layar::Tindakan(0)), letak_menu(Layar::Riwayat));
        assert_eq!(letak_menu(Layar::Setelan), None);
    }
}
