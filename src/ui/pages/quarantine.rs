//! Stash: yang sudah dipindah dan masih bisa dikembalikan.
use super::*;

impl Jendela {
    /// Satu baris per jenis; diklik untuk melihat isinya. Isi yang hanya satu langsung ditampilkan.
    pub(in crate::ui) fn karantina(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let sibuk = self.sibuk();
        let k = self.pusat.lihat();
        if k.karantina.is_empty() {
            return components::keadaan(p, "stash", t!("Stash is empty"), t!("Items you move here can be restored until you delete them."))
                .child(components::tombol(p, "lihat-utama", t!("Go to Overview"), true)
                    .on_click(cx.listener(|s, _, _, cx| s.buka(Layar::Utama, cx))));
        }
        let total: u64 = k.karantina.iter().map(|c| c.isi.ukuran).sum();
        let mut d = div().flex().flex_col().text_sm()
            .child(div().px_3().text_color(p.redup).child(t!("{0} · {1} still on disk. Delete to free space.", item(k.karantina.len()), ukuran_ui(total)).to_string()));
        let mut sesi: Vec<&PathBuf> = k.karantina.iter().map(|c| &c.sesi).collect();
        sesi.dedup();
        let daftar_sesi: Vec<_> = sesi.into_iter().rev().map(|s| {
            (s, per_jenis(k.karantina.iter().filter(|c| c.sesi == *s)))
        }).collect();
        // Baris dari kelompok tertutup tidak masuk rentang, termasuk saat animasi penutupan.
        let mut urutan = Vec::new();
        for (s, kelompok) in &daftar_sesi {
            for (jenis, isi) in kelompok {
                if isi.len() == 1 || self.terbuka.contains(&((*s).clone(), jenis.clone())) {
                    urutan.extend(isi.iter().map(|c| c.isi.karantina.clone()));
                }
            }
        }
        let urutan: Arc<[PathBuf]> = urutan.into();
        let (mut nomor, mut kelompok) = (0usize, 0usize);
        for (s, grup) in daftar_sesi {
            d = d.child(components::judul_bagian(p.redup, judul_sesi(&nama(s))));
            for (jenis, isi) in grup {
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
                    let fokus = p.sorot;
                    let risiko = isi.iter().filter(|c| c.isi.berisiko).count();
                    let ini = lipatan.clone();
                    d = d.child(
                        components::baris_tipis(p, motion::baris_dari(&lipatan))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                if !s.terbuka.remove(&kunci) {
                                    s.terbuka.insert(kunci.clone());
                                }
                                s.lipat(ini.clone(), cx);
                            }))
                            .child(div().id(("pilih-kelompok", kelompok)).tab_index(0).fokus(p, move |s| s.bg(fokus)).child(components::kotak(p, tanda)).on_click(cx.listener(move |s, _, _, cx| {
                                cx.stop_propagation();
                                s.patokan.stash = None;
                                let ada = semua.iter().any(|x| s.pilih_karantina.contains(x));
                                for x in &semua {
                                    if ada { s.pilih_karantina.remove(x) } else { s.pilih_karantina.insert(x.clone()) };
                                }
                                cx.notify();
                            })))
                            .child(div().flex_1().min_w_0().truncate().font_weight(FontWeight::MEDIUM).child(jenis.clone()))
                            .when(risiko > 0, |d| d.child(components::status(p.galat, t!("{0} local-only", risiko))))
                            .child(div().flex_none().keterangan().text_color(p.redup).child(item(isi.len()).to_string()))
                            .child(components::ukuran(isi.iter().map(|c| c.isi.ukuran).sum()))
                            .child(div().flex_none().w(px(46.)).flex().justify_end().child(components::panah(p, terbuka))),
                    );
                }
                let mut daftar = div().flex().flex_col();
                for c in isi.into_iter().filter(|_| terbuka || bergerak) {
                    nomor += 1;
                    let (a, b, terang) = (c.isi.karantina.clone(), c.isi.karantina.clone(), p.teks);
                    let urutan = urutan.clone();
                    let terkunci = sibuk || c.isi.terhapus_sebagian;
                    let dicentang = if self.pilih_karantina.contains(&a) { "✓" } else { "" };
                    daftar = daftar.child(
                        components::petunjuk(components::baris_tipis(p, ElementId::Path(a.as_path().into())), {
                            let asal = self.pusat.cfg.singkat(&c.isi.asal);
                            if c.isi.berisiko && !c.isi.alasan.is_empty() { t!("{0}\n{1}", asal, &c.isi.alasan) } else { asal.into() }
                        }).when(!tunggal, |d| d.pl(px(34.)))
                            .menu_path(&a, false, cx)
                            .on_click(cx.listener(move |s, ev: &ClickEvent, _, cx| {
                                if !terbuka { return; }
                                selection::pilih(&mut s.pilih_karantina, &mut s.patokan.stash, &urutan, &a, ev.modifiers());
                                cx.notify();
                            }))
                            .child(components::kotak(p, dicentang))
                            .child(div().flex_1().min_w_0().truncate().text_color(p.redup).child(components::path(p, jalur_ringkas(&self.pusat.cfg.singkat(&c.isi.asal)))))
                            .when(c.isi.berisiko, |d| d.child(components::status(p.galat, t!("Local-only work"))))
                            .when(c.isi.terhapus_sebagian, |d| d.child(components::status(p.galat, t!("Partly deleted"))))
                            .child(components::ukuran(c.isi.ukuran))
                            .child(
                                div().id(("pulih", nomor)).flex_none().w(px(46.)).text_right().keterangan().text_color(p.redup).child(t!("Restore").to_string())
                                    .when(terkunci, |d| d.opacity(0.45))
                                    .when(!terkunci, |d| {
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

    pub(in crate::ui) fn bilah_karantina(&self, p: &Palet, cx: &mut Context<Self>) -> Option<Div> {
        let k = self.pusat.lihat();
        if k.karantina.is_empty() {
            return None;
        }
        let semua: Vec<_> = k.karantina.iter().map(|c| c.isi.karantina.clone()).collect();
        let target = sasaran(&semua, &self.pilih_karantina);
        let n = target.len();
        let penuh = n == semua.len();
        let kena = k.karantina.iter().filter(|c| self.pilih_karantina.contains(&c.isi.karantina));
        let pulih_bisa = !kena.clone().any(|c| c.isi.terhapus_sebagian);
        let (u, risiko) = kena.fold((0, 0usize), |(u, r), c| (u + c.isi.ukuran, r + usize::from(c.isi.berisiko)));
        drop(k);
        let kerja = self.kerja();
        let bisa = kerja.is_none() && n > 0;
        let teks = if n == 0 { t!("Nothing selected") } else if risiko > 0 {
            t!("{0} selected · {1} · {2} local-only", n, ukuran_ui(u), risiko)
        } else { t!("{0} selected · {1}", item(n), ukuran_ui(u)) };
        let bilah = components::bilah(p, teks);
        if let Some(j @ (Kerja::Pulihkan | Kerja::Hapus)) = kerja {
            return Some(bilah.child(self.tombol_berjalan(p, "stash-berjalan", sebutan(j))));
        }
        let pilih = components::tombol(p, "semua-stash", if penuh { t!("Deselect all") } else { t!("Select all {0}", semua.len()) }, kerja.is_none())
            .when(kerja.is_none(), |d| d.on_click(cx.listener(move |s, _, _, cx| {
                s.patokan.stash = None;
                s.pilih_karantina.clear();
                if !penuh { s.pilih_karantina.extend(semua.iter().cloned()); }
                cx.notify();
            })));
        let pulih = target.clone();
        let pulihkan = components::berangka(components::tombol(p, "pulihkan", t!("Restore"), bisa && pulih_bisa), n, p.garis).when(bisa && pulih_bisa, |d| {
            d.on_click(cx.listener(move |s, _, _, cx| {
                let x = pulih.clone();
                s.mulai(|p| p.pulihkan(x), cx);
            }))
        });
        let hapus = components::berangka(components::tombol(p, "hapus", t!("Delete…"), bisa).text_color(p.galat), n, p.garis).when(bisa, |d| {
            d.on_click(cx.listener(move |s, _, _, cx| {
                let x = target.clone();
                s.buka_dialog(Dialog::HapusStash(x), cx);
            }))
        });
        Some(bilah.child(pilih).child(pulihkan).child(hapus))
    }

    pub(in crate::ui) fn dialog_karantina(&self, p: &Palet, sasaran: &[PathBuf]) -> IsiDialog {
        let k = self.pusat.lihat();
        let kena: Vec<_> = k.karantina.iter().filter(|c| sasaran.contains(&c.isi.karantina)).collect();
        let total: u64 = kena.iter().map(|c| c.isi.ukuran).sum();
        let risiko = kena.iter().filter(|c| c.isi.berisiko).count();
        let peringatan = (risiko > 0).then(|| div().text_sm().text_color(p.galat)
            .child(t!("Projects that may contain local-only work: {0}", risiko).to_string()).into_any_element());
        let rincian = div().id("rincian-hapus").flex().flex_col().children(kena.iter().map(|c| {
            div().flex_none().py_1().text_sm()
                .child(div().text_color(if c.isi.berisiko { p.galat } else { p.teks }).child(self.pusat.cfg.singkat(&c.isi.asal)))
                .child(div().text_color(p.redup).keterangan().child(format!("{} · {}", judul_sesi(&nama(&c.sesi)), ukuran_ui(c.isi.ukuran))))
                .when(c.isi.berisiko, |d| {
                    let alasan = if c.isi.alasan.is_empty() { t!("Local-only work").to_string() } else { c.isi.alasan.clone() };
                    d.child(div().keterangan().text_color(p.galat).child(alasan))
                })
        }));
        IsiDialog {
            judul: t!("Delete {0}, {1}?", item(kena.len()), ukuran_ui(total)),
            ket: t!("This removes the files from disk. They cannot be restored."),
            badan: peringatan.into_iter().chain([self.gulir_dialog.bungkus(p, rincian.pr_3()).max_h(px(220.)).into_any_element()]).collect(),
            tombol: t!("Delete permanently"),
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

fn jalur_ringkas(path: &str) -> String {
    let mut bagian = path.rsplitn(3, '/');
    match (bagian.next(), bagian.next(), bagian.next()) {
        (Some(nama), Some(induk), Some(_)) if path.chars().count() > 44 => format!("…/{induk}/{nama}"),
        _ => path.to_owned(),
    }
}

fn sasaran(semua: &[PathBuf], pilihan: &HashSet<PathBuf>) -> Vec<PathBuf> {
    semua.iter().filter(|x| pilihan.contains(*x)).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::{sasaran, PathBuf, HashSet};
    #[test]
    fn melepas_terakhir_tidak_memilih_semua() {
        let semua = vec![PathBuf::from("a"), PathBuf::from("b")];
        let mut pilihan = HashSet::from([semua[0].clone()]);
        assert_eq!(sasaran(&semua, &pilihan), semua[..1]);
        pilihan.clear();
        assert!(sasaran(&semua, &pilihan).is_empty());
        pilihan.extend(semua.clone());
        assert_eq!(sasaran(&semua, &pilihan), semua);
    }
}
