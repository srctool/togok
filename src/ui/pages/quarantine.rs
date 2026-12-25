//! Stash: yang sudah dipindah dan masih bisa dikembalikan.
use super::*;

impl Jendela {
    /// Satu baris per jenis; diklik untuk melihat isinya. Isi yang hanya satu langsung ditampilkan.
    pub(in crate::ui) fn karantina(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let sibuk = self.sibuk();
        let k = self.pusat.lihat();
        if k.karantina.is_empty() {
            return components::kosong(p, t!("The stash is empty."));
        }
        let mut d = div().flex().flex_col().text_sm();
        let mut sesi: Vec<&PathBuf> = k.karantina.iter().map(|c| &c.sesi).collect();
        sesi.dedup();
        let (mut nomor, mut kelompok) = (0usize, 0usize);
        for s in sesi.into_iter().rev() {
            d = d.child(div().px_3().pt_3().pb_1().text_size(px(11.)).font_weight(FontWeight::SEMIBOLD).text_color(p.redup).child(judul_sesi(&nama(s))));
            for (jenis, isi) in per_jenis(k.karantina.iter().filter(|c| c.sesi == *s)) {
                let tunggal = isi.len() == 1;
                let kunci = (s.clone(), jenis.clone());
                let terbuka = tunggal || self.terbuka.contains(&kunci);
                let lipatan = ElementId::from(SharedString::from(format!("{}/{jenis}", s.display())));
                let bergerak = self.dilipat.contains_key(&lipatan);
                if !tunggal {
                    kelompok += 1;
                    let semua: Vec<PathBuf> = isi.iter().map(|c| c.isi.karantina.clone()).collect();
                    let n = semua.iter().filter(|x| self.pilih_karantina.contains(*x)).count();
                    let tanda = if n == 0 { "" } else if n == semua.len() { "✓" } else { "–" };
                    let ini = lipatan.clone();
                    d = d.child(
                        components::baris_tipis(p, motion::baris_dari(&lipatan))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                if !s.terbuka.remove(&kunci) {
                                    s.terbuka.insert(kunci.clone());
                                }
                                s.lipat(ini.clone(), cx);
                            }))
                            .child(div().id(("pilih-kelompok", kelompok)).child(components::kotak(p, p.biru, tanda)).on_click(cx.listener(move |s, _, _, cx| {
                                cx.stop_propagation();
                                let ada = semua.iter().any(|x| s.pilih_karantina.contains(x));
                                for x in &semua {
                                    if ada { s.pilih_karantina.remove(x) } else { s.pilih_karantina.insert(x.clone()) };
                                }
                                cx.notify();
                            })))
                            .child(div().flex_1().min_w_0().truncate().font_weight(FontWeight::MEDIUM).child(jenis.clone()))
                            .child(div().flex_none().text_size(px(11.)).text_color(p.redup).child(item(isi.len()).to_string()))
                            .child(components::ukuran(isi.iter().map(|c| c.isi.ukuran).sum()))
                            .child(div().flex_none().w(px(46.)).flex().justify_end().child(components::panah(p, terbuka))),
                    );
                }
                let mut daftar = div().flex().flex_col();
                for c in isi.into_iter().filter(|_| terbuka || bergerak) {
                    nomor += 1;
                    let (a, b, terang) = (c.isi.karantina.clone(), c.isi.karantina.clone(), p.teks);
                    let dicentang = if self.pilih_karantina.contains(&a) { "✓" } else { "" };
                    daftar = daftar.child(
                        components::baris_tipis(p, ElementId::Path(a.as_path().into())).when(!tunggal, |d| d.pl(px(34.)))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                if !s.pilih_karantina.remove(&a) {
                                    s.pilih_karantina.insert(a.clone());
                                }
                                cx.notify();
                            }))
                            .child(components::kotak(p, p.biru, dicentang))
                            .child(div().flex_1().min_w_0().truncate().text_color(p.redup).child(components::path(p, self.pusat.cfg.singkat(&c.isi.asal))))
                            .when(c.isi.terhapus_sebagian, |d| d.child(div().flex_none().text_size(px(11.)).text_color(p.galat).child(t!("partly deleted").to_string())))
                            .child(components::ukuran(c.isi.ukuran))
                            .child(
                                div().id(("pulih", nomor)).flex_none().w(px(46.)).text_right().text_size(px(11.)).text_color(p.redup).child(t!("Restore").to_string())
                                    .when(sibuk, |d| d.opacity(0.45))
                                    .when(!sibuk, |d| {
                                        d.cursor_pointer().tab_index(0).hover(move |s| s.text_color(terang)).fokus(p, move |s| s.text_color(terang))
                                            .on_click(cx.listener(move |s, _, _, cx| {
                                                cx.stop_propagation();
                                                let x = b.clone();
                                                s.mulai(|p| p.pulihkan(vec![x]), cx);
                                            }))
                                    }),
                            ),
                    );
                }
                if terbuka || bergerak {
                    d = d.child(motion::lipatan(lipatan, terbuka, bergerak, Some(self.gulir.clone()), daftar));
                }
            }
        }
        d
    }

    /// Item karantina yang kena tombol bawah: pilihan, atau semuanya jika tidak ada yang dicentang.
    pub(in crate::ui) fn sasaran_karantina(&self) -> Vec<PathBuf> {
        let k = self.pusat.lihat();
        let semua = self.pilih_karantina.is_empty();
        k.karantina.iter().map(|c| c.isi.karantina.clone()).filter(|p| semua || self.pilih_karantina.contains(p)).collect()
    }

    pub(in crate::ui) fn bilah_karantina(&self, p: &Palet, cx: &mut Context<Self>) -> Option<Div> {
        let k = self.pusat.lihat();
        if k.karantina.is_empty() {
            return None;
        }
        let semua = self.pilih_karantina.is_empty();
        let kena = k.karantina.iter().filter(|c| semua || self.pilih_karantina.contains(&c.isi.karantina));
        let (n, u) = kena.fold((0, 0), |(n, u), c| (n + 1, u + c.isi.ukuran));
        drop(k);
        let kerja = self.kerja();
        let bisa = kerja.is_none();
        // tanpa pilihan, keduanya berlaku untuk seluruh isi Stash
        let teks = if semua { t!("All {0}, {1}", item(n), ukuran_ui(u)) } else { t!("{0} selected, {1}", item(n), ukuran_ui(u)) };
        let bilah = components::bilah(p, teks);
        if let Some(j @ (Kerja::Pulihkan | Kerja::Hapus)) = kerja {
            return Some(bilah.child(self.tombol_berjalan(p, "stash-berjalan", sebutan(j))));
        }
        let pulihkan = components::berangka(components::tombol(p, "pulihkan", t!("Restore"), bisa), n, p.garis).when(bisa, |d| {
            d.on_click(cx.listener(|s, _, _, cx| {
                let x = s.sasaran_karantina();
                s.mulai(|p| p.pulihkan(x), cx);
            }))
        });
        let hapus = components::berangka(components::tombol_isi(p, "hapus", t!("Delete"), p.merah, bisa), n, rgba(components::DI_ATAS_WARNA)).when(bisa, |d| {
            d.on_click(cx.listener(|s, _, _, cx| {
                let x = s.sasaran_karantina();
                s.buka_dialog(Dialog::HapusStash(x), cx);
            }))
        });
        Some(bilah.child(pulihkan).child(hapus))
    }

    pub(in crate::ui) fn dialog_karantina(&self, p: &Palet, sasaran: &[PathBuf]) -> IsiDialog {
        let k = self.pusat.lihat();
        let kena: Vec<_> = k.karantina.iter().filter(|c| sasaran.contains(&c.isi.karantina)).collect();
        let total: u64 = kena.iter().map(|c| c.isi.ukuran).sum();
        let tunggal: Vec<_> = kena.iter().filter(|c| c.isi.berisiko).collect();
        let peringatan = (!tunggal.is_empty()).then(|| {
            div().flex().flex_col().gap(px(2.)).text_size(px(11.)).text_color(p.galat)
                .child(t!("These are the only copies of work that was never pushed:").to_string())
                .children(tunggal.iter().take(5).map(|c| div().truncate().child(self.pusat.cfg.singkat(&c.isi.asal))))
                .when(tunggal.len() > 5, |d| d.child(t!("and {0} more", tunggal.len() - 5).to_string()))
                .into_any_element()
        });
        let rincian = div().id("rincian-hapus").flex().flex_col().children(per_jenis(kena.iter().copied()).into_iter().map(|(j, isi)| {
            div().flex_none().flex().gap_4().py(px(3.)).text_sm()
                .child(div().flex_1().min_w_0().child(j))
                .child(div().flex_none().text_color(p.redup).child(item(isi.len()).to_string()))
                .child(components::ukuran(isi.iter().map(|c| c.isi.ukuran).sum()))
        }));
        IsiDialog {
            judul: t!("Delete {0}, {1}?", item(kena.len()), ukuran_ui(total)),
            ket: t!("This removes the files from disk. They cannot be restored."),
            badan: peringatan.into_iter().chain([self.gulir_dialog.bungkus(p, rincian.pr_3()).max_h(px(220.)).into_any_element()]).collect(),
            tombol: t!("Delete"),
            batal: Some(t!("Cancel")),
            bahaya: true,
        }
    }
}

/// Isi karantina dikelompokkan per jenis, yang terbesar di atas.
pub(in crate::ui) fn per_jenis<'a>(isi: impl Iterator<Item = &'a IsiKarantina>) -> Vec<(String, Vec<&'a IsiKarantina>)> {
    let mut per: HashMap<String, Vec<&IsiKarantina>> = HashMap::new();
    for c in isi {
        per.entry(c.jenis.to_string()).or_default().push(c);
    }
    let mut per: Vec<_> = per.into_iter().collect();
    per.iter_mut().for_each(|(_, v)| v.sort_by_key(|c| std::cmp::Reverse(c.isi.ukuran)));
    per.sort_by_key(|(j, v)| (std::cmp::Reverse(v.iter().map(|c| c.isi.ukuran).sum::<u64>()), j.clone()));
    per
}

/// "20261224-205441-..." menjadi "Moved 2026-12-24 at 20:54".
pub(in crate::ui) fn judul_sesi(n: &str) -> String {
    match (n.get(0..4), n.get(4..6), n.get(6..8), n.get(9..11), n.get(11..13)) {
        (Some(t), Some(b), Some(h), Some(j), Some(m)) => t!("Moved {0} at {1}", format!("{t}-{b}-{h}"), format!("{j}:{m}")).to_string(),
        _ => n.to_string(),
    }
}
