//! Pembaruan Togok: tanda di sidebar, versi di kanan bawah, dan bagiannya di Settings.
use super::*;
use crate::update::Rilis;

impl Jendela {
    /// Tanda kecil di sidebar selama ada versi baru yang belum terpasang.
    pub(super) fn tanda_pembaruan(&self, p: &Palet, cx: &mut Context<Self>) -> Option<AnyElement> {
        let x = self.pusat.lihat().pembaruan.clone();
        let r = x.rilis?;
        let teks = match x.tahap {
            Tahap::Mengunduh(n) if n < r.ukuran => t!("Downloading {0}%", persen(n, &r)),
            Tahap::Mengunduh(_) => t!("Verifying..."),
            Tahap::Siap => t!("Ready to install"),
            Tahap::Memasang | Tahap::Terpasang => t!("Installing..."),
            _ => t!("Update available"),
        };
        let (sorot, terang) = (p.jalur, p.teks);
        let d = div().pb_2().child(
            div().id("pembaruan").flex().items_center().gap_2().h(px(TINGGI_TANDA)).px_2().rounded_md().text_size(px(11.)).text_color(p.teks).cursor_pointer().tab_index(0)
                .hover(move |s| s.bg(sorot)).active(|s| s.opacity(0.65)).fokus(p, move |s| s.bg(sorot).text_color(terang))
                .on_click(cx.listener(|s, _, _, cx| s.buka(Layar::Setelan, cx)))
                .child(div().flex_none().size(px(6.)).rounded_full().bg(p.biru))
                .child(div().flex_1().min_w_0().truncate().child(teks.to_string())),
        );
        Some(motion::lipatan("tanda-pembaruan", true, true, None, d).into_any_element())
    }

    /// Baris paling bawah di semua halaman: versi yang terpasang, atau versi baru jika ada.
    pub(super) fn kaki(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let x = self.pusat.lihat().pembaruan.clone();
        let kini = &self.pusat.cfg.sumber.versi;
        let teks = match (&x.rilis, x.tahap) {
            (Some(r), Tahap::Mengunduh(n)) if n < r.ukuran => t!("Downloading {0}, {1}%", &r.versi, persen(n, r)),
            (Some(r), Tahap::Mengunduh(_)) => t!("Verifying {0}...", &r.versi),
            (Some(r), Tahap::Siap) => t!("Version {0} is ready to install", &r.versi),
            (Some(r), Tahap::Memasang | Tahap::Terpasang) => t!("Installing {0}...", &r.versi),
            (Some(r), _) => t!("Version {0} is available", &r.versi),
            (None, Tahap::Terbaru) => t!("Version {0}, the latest", kini),
            (None, _) => t!("Version {0}", kini),
        };
        let (ada, terang) = (x.rilis.is_some(), p.teks);
        div().flex_none().flex().justify_end().px_6().pt_1().pb_2().child(
            div().id("versi").flex().items_center().gap(px(6.)).text_size(px(11.)).text_color(if ada { p.teks } else { p.redup }).cursor_pointer().tab_index(0)
                .hover(move |s| s.text_color(terang)).active(|s| s.opacity(0.65)).fokus(p, move |s| s.text_color(terang))
                .on_click(cx.listener(|s, _, _, cx| s.buka(Layar::Setelan, cx)))
                .when(ada, |d| d.child(div().flex_none().size(px(6.)).rounded_full().bg(p.biru)))
                .child(teks.to_string()),
        )
    }

    pub(super) fn setelan_pembaruan(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let x = self.pusat.lihat().pembaruan.clone();
        let sumber = &self.pusat.cfg.sumber;
        let halangan = sumber.tujuan().err().filter(|_| x.rilis.is_some());
        let versi = x.rilis.as_ref().map(|r| r.versi.clone()).unwrap_or_default();
        let ket = match (&x.tahap, &x.rilis) {
            (Tahap::Memeriksa, _) => t!("Checking..."),
            (Tahap::Mengunduh(n), Some(r)) if *n < r.ukuran => t!("Downloading {0}, {1} of {2}", versi, ukuran_ui(*n), ukuran_ui(r.ukuran)),
            (Tahap::Mengunduh(_), _) => t!("Verifying {0}...", versi),
            (Tahap::Siap, _) => t!("Version {0} is ready. Togok restarts when you install it.", versi),
            (Tahap::Memasang | Tahap::Terpasang, _) => t!("Installing {0}...", versi),
            (Tahap::Ada, Some(r)) => t!("Version {0} is available, {1}.", versi, ukuran_ui(r.ukuran)),
            (Tahap::Terbaru, _) => t!("You have the latest version."),
            _ => t!("See if there is a newer version."),
        };
        let kecil = |warna: Rgba, teks: Teks| div().text_size(px(11.)).text_color(warna).child(teks.to_string());
        let utama = |id: &'static str, teks: Teks| components::tombol(p, id, teks, true).bg(p.biru).border_color(p.biru).text_color(white());
        let tindakan = match x.tahap {
            Tahap::Memeriksa | Tahap::Mengunduh(_) | Tahap::Memasang | Tahap::Terpasang => None,
            Tahap::Siap => Some(utama("pasang", t!("Install")).on_click(cx.listener(|s, _, _, cx| s.mulai(|x| x.pasang_pembaruan(), cx)))),
            // tidak bisa diganti dari sini: ambil sendiri dari halamannya
            Tahap::Ada if halangan.is_some() => x.rilis.clone().map(|r| utama("buka-rilis", t!("Open page")).on_click(move |_, _, cx| cx.open_url(&r.halaman))),
            Tahap::Ada => Some(utama("unduh", t!("Download")).on_click(cx.listener(|s, _, _, cx| s.mulai(|x| x.unduh_pembaruan(), cx)))),
            _ => Some(components::tombol(p, "periksa", t!("Check now"), true).on_click(cx.listener(|s, _, _, cx| s.mulai(|x| x.periksa_pembaruan(), cx)))),
        };
        let kemajuan = match (&x.tahap, &x.rilis) {
            (Tahap::Mengunduh(n), Some(r)) => Some(persen(*n, r) as f32 / 100.),
            _ => None,
        };
        let halaman = x.rilis.map(|r| components::tautan(p, "isi-rilis", t!("What's new")).on_click(move |_, _, cx| cx.open_url(&r.halaman)));
        let otomatis = self.pusat.cfg.setelan.periksa_otomatis();
        div().flex().flex_col().gap_3().px_3().text_sm()
            .child(
                div().flex().items_center().gap_3()
                    .child(
                        div().flex_1().min_w_0()
                            .child(div().font_weight(FontWeight::MEDIUM).child(t!("Version {0}", &sumber.versi).to_string()))
                            .child(kecil(p.redup, ket))
                            .children(kemajuan.map(|n| div().pt_2().max_w(px(260.)).child(components::batang(p, n, p.biru))))
                            .children(halangan.map(|s| kecil(p.redup, t!("It cannot be installed from here: {0}.", s))))
                            .children(x.galat.map(|s| kecil(p.galat, t!("Failed: {0}.", s)))),
                    )
                    .children(halaman)
                    .children(tindakan),
            )
            .child(
                div().flex().items_center().gap_3()
                    .child(
                        div().flex_1().min_w_0()
                            .child(div().font_weight(FontWeight::MEDIUM).child(t!("Check for updates automatically").to_string()))
                            .child(kecil(p.redup, t!("When Togok opens, and once a day. You decide when to install."))),
                    )
                    .child(div().flex_none().flex().gap_1().children([(true, t!("On")), (false, t!("Off"))].map(|(nyala, teks)| {
                        components::tombol(p, ("otomatis", nyala as usize), teks, true).when(nyala == otomatis, |d| d.bg(p.biru).border_color(p.biru).text_color(white()))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.pemberitahuan = s.pusat.cfg.setelan.atur_periksa_otomatis(nyala).err().map(Kabar::from);
                                cx.notify();
                            }))
                    }))),
            )
    }
}

const TINGGI_TANDA: f32 = 24.;

fn persen(n: u64, r: &Rilis) -> usize {
    (n * 100 / r.ukuran.max(1)).min(100) as usize
}
