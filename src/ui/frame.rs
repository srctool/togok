//! Yang tetap ada di semua halaman: sidebar, judul, footer.
use super::*;

const TINGGI_MENU: f32 = 26.;
const CELAH_MENU: f32 = 2.;
/// Jarak tambahan di atas Stash, yang memulai kelompok kedua.
const JEDA_MENU: f32 = 10.;

/// Cukup untuk tombol yang paling tinggi.
const TINGGI_KAKI: f32 = 46.;

/// Letak menu ke-`i` di dalam daftarnya.
fn letak_menu(i: usize) -> f32 {
    let jeda = MENU.iter().take(i + 1).any(|m| m.0 == Layar::Karantina);
    i as f32 * (TINGGI_MENU + CELAH_MENU) + if jeda { JEDA_MENU } else { 0. }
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
        let menu = MENU.iter().enumerate().map(|(i, (tujuan, ikon, judul))| {
            let aktif = *tujuan == kini;
            let (sorot, terang, tulisan) = (p.jalur, p.teks, if aktif { p.teks } else { p.redup });
            div().id(("menu", i)).flex_none().flex().items_center().gap_2().h(px(TINGGI_MENU)).px_2().rounded_md().text_size(px(12.5)).text_color(tulisan)
                .cursor_pointer().tab_index(0).when(aktif, |d| d.font_weight(FontWeight::MEDIUM))
                .when(*tujuan == Layar::Karantina, |d| d.mt(px(JEDA_MENU)))
                .hover(move |s| s.bg(sorot)).fokus(p, move |s| s.text_color(terang).bg(sorot))
                .on_click(cx.listener(move |s, _, _, cx| s.buka(*tujuan, cx)))
                .child(svg().path(*ikon).flex_none().size(px(14.)).text_color(if aktif { p.biru } else { p.redup }))
                .child(div().flex_1().child(Teks::kunci(*judul, vec![]).to_string()))
                .when(jumlah(*tujuan) > 0, |d| d.child(div().flex_none().text_size(px(11.)).text_color(p.redup).child(jumlah(*tujuan).to_string())))
        });
        // satu penanda yang bergeser ke menu yang dibuka
        let (sorot, letak) = (p.jalur, letak_menu(MENU.iter().position(|m| m.0 == kini).unwrap_or(0)));
        let penanda = motion::bergerak("penanda", None, [letak], motion::CEPAT, move |[y]| {
            div().absolute().left_0().right_0().top(px(y)).h(px(TINGGI_MENU)).rounded_md().bg(sorot)
        });
        let terpakai = if total > 0 { 1. - kosong as f32 / total as f32 } else { 0. };
        let garis = |lebar: f32, warna: u32| div().w(px(lebar)).h(px(2.5)).rounded_full().bg(rgb(warna));
        let logo = div().flex_none().size(px(24.)).rounded(px(6.)).bg(if crate::channel::PRODUCTION { rgb(0x3f6fe0) } else { rgb(0x7653cc) }).flex().flex_col().justify_center().gap(px(2.5)).pl(px(4.5))
            .child(garis(15., 0xffffff)).child(garis(10., 0xd9e2fa)).child(garis(5.5, 0xaec1f3));
        let merek = div().flex_none().flex().items_center().gap_2().px_2().pb_3().child(logo).child(
            div().child(div().text_size(px(13.5)).line_height(px(16.)).font_weight(FontWeight::BOLD).child(crate::channel::NAME))
                .child(div().text_size(px(10.)).line_height(px(13.)).text_color(p.redup).child(if crate::channel::PRODUCTION { t!("Keep your Mac light") } else { t!("Local build") }.to_string())),
        );
        div().flex_none().w(px(158.)).h_full().flex().flex_col().gap(px(2.)).pt(px(38.)).pb_4().px_2().bg(p.sisi).border_r_1().border_color(p.garis)
            .child(merek)
            .child(div().flex_none().relative().flex().flex_col().gap(px(CELAH_MENU)).child(penanda).children(menu))
            .child(div().flex_1())
            .children(self.tanda_pembaruan(p, cx))
            .child(
                div().flex_none().px_2().flex().flex_col().gap_1().text_size(px(11.)).text_color(p.redup)
                    .children(kerja.map(|j| self.sedang(p, "berjalan", sebutan(j)).pb_1()))
                    .child(t!("{0} free", ukuran_ui(kosong)).to_string())
                    .child(t!("{0}% used", (terpakai * 100.).round() as usize).to_string())
                    .child(components::batang(p, terpakai, if terpakai > 0.9 { p.kuning } else { p.biru })),
            )
    }

    pub(super) fn kepala(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let judul = match self.layar {
            Layar::Rincian(g) => GRUP[g].judul(),
            Layar::Jenis(j) => self.jenis[j].clone().into(),
            Layar::Info => t!("For your information"),
            Layar::Tindakan(n) => self.pusat.lihat().riwayat.get(n).map_or(t!("History"), |t| t.id.clone().into()),
            l => MENU.iter().find(|m| m.0 == l).map_or(t!("Overview"), |m| Teks::kunci(m.2, vec![])),
        };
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
            .child(motion::masuk(("judul", self.layar.nomor()), self.arah, div().text_size(px(18.)).font_weight(FontWeight::SEMIBOLD).child(judul.to_string())))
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
            Layar::Utama => {
                let kerja = self.kerja();
                let sibuk = kerja.is_some();
                let teks = kerja.map(sebutan).unwrap_or_else(|| t!("Stash is reversible. Only deletion frees disk space."));
                Some(components::bilah(p, teks).when(!sibuk, |d| d.child(
                    components::tombol(p, "pindai", t!("Scan again"), true).on_click(cx.listener(|s, _, _, cx| {
                        s.selesai = false;
                        s.mulai(|x| x.pindai(), cx);
                    }))
                )))
            }
            Layar::Developer | Layar::Jenis(_) | Layar::Rincian(_) | Layar::Besar => self.bilah_item(p, cx),
            Layar::Aplikasi => self.bilah_aplikasi(p, cx),
            Layar::Karantina => self.bilah_karantina(p, cx),
            Layar::Sampah => self.bilah_sampah(p, cx),
            Layar::Riwayat => self.bilah_riwayat(p, cx),
            _ => None,
        }
    }
}
