//! Petunjuk pemulihan untuk proyek terbuka, termasuk paket yang berbagi lockfile.
use super::*;
use crate::projects::rebuild::{self, Saran};

#[derive(Default)]
pub(super) struct Pemulihan {
    artefak: Vec<PathBuf>,
    tugas: Option<Task<()>>,
    daftar: Vec<Saran>,
    tersalin: Option<usize>,
    semua: bool,
}

impl Jendela {
    /// Hasil scan bisa masuk bertahap saat rincian sudah terbuka. Mengganti tugas
    /// membatalkan penerimaan hasil sebelumnya, termasuk saat berpindah proyek.
    pub(super) fn periksa_perintah(&mut self, cx: &mut Context<Self>) {
        let Some(proyek) = self.proyek_terbuka() else { return };
        let mut artefak: Vec<_> = self
            .pusat
            .lihat()
            .items
            .values()
            .filter(|i| i.proyek.as_ref() == Some(proyek) && !i.diabaikan && !i.terkunci)
            .map(|i| i.path.clone())
            .collect();
        artefak.sort();
        if self.pemulihan.artefak == artefak {
            return;
        }
        self.pemulihan = Pemulihan::default();
        if artefak.is_empty() {
            return;
        }
        self.pemulihan.artefak = artefak.clone();
        let pusat = self.pusat.clone();
        let baca = cx.background_executor().spawn(async move { rebuild::cari(&pusat.cfg, &artefak) });
        self.pemulihan.tugas = Some(cx.spawn(async move |ini, cx| {
            let daftar = baca.await;
            let _ = ini.update(cx, |s, cx| {
                s.pemulihan.daftar = daftar;
                s.pemulihan.tugas = None;
                cx.notify();
            });
        }));
    }

    pub(super) fn perintah_proyek(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let pemulihan = &self.pemulihan;
        let daftar = &pemulihan.daftar;
        let dasar = div().mx_3().mb_2().flex().flex_col().gap_1().keterangan().text_color(p.redup);
        if pemulihan.tugas.is_some() {
            return dasar.child(self.sedang(p, "baca-manifest", t!("Checking manifests and lockfiles…")));
        }
        if daftar.is_empty() {
            return dasar.child(t!("No matching dependency manifest found for these folders.").to_string());
        }
        let banyak = if pemulihan.semua { daftar.len() } else { 2 };
        dasar
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.teks).child(t!("Reinstall dependencies").to_string()),
                    )
                    .when(daftar.len() > 2, |d| {
                        let label = if pemulihan.semua { t!("Show fewer") } else { t!("Show all {0}", daftar.len()) };
                        d.child(components::tautan(p, "semua-perintah", label).on_click(cx.listener(|s, _, _, cx| {
                            s.pemulihan.semua = !s.pemulihan.semua;
                            cx.notify();
                        })))
                    }),
            )
            .children(daftar.iter().take(banyak).enumerate().map(|(n, saran)| {
                let lokasi = self.pusat.cfg.singkat(&saran.folder);
                let salinan = saran.salinan();
                let label = if pemulihan.tersalin == Some(n) { t!("Copied") } else { t!("Copy command") };
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .bg(p.sorot)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .children(saran.perintah.map(|teks| div().font_family("Menlo").text_color(p.teks).child(teks)))
                            .child(components::petunjuk(
                                div().id(("direktori", n)).truncate().child(t!("Working directory · {0}", &lokasi).to_string()),
                                lokasi.into(),
                            ))
                            .child(div().when(saran.perintah.is_none(), |d| d.text_color(p.kuning)).child(saran.alasan.to_string()))
                            .when(saran.perintah.is_some() && salinan.is_none(), |d| {
                                d.child(div().text_color(p.kuning).child(t!("This path cannot be copied safely to Terminal.").to_string()))
                            }),
                    )
                    .when_some(salinan, |d, teks| {
                        d.child(
                            components::tombol(p, ("salin-perintah", n), label, true)
                                .debug_selector(move || format!("salin-perintah-{n}"))
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(teks.clone()));
                                    s.pemulihan.tersalin = Some(n);
                                    cx.notify();
                                })),
                        )
                    })
            }))
            .when(daftar.iter().any(|s| s.perintah.is_some()), |d| {
                d.child(
                    t!("Copy includes the working directory. Review before running in Terminal. Installs can run project scripts.")
                        .to_string(),
                )
            })
    }
}
