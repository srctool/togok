//! Apps: yang terpasang, dan sisa dari yang sudah dihapus.
use super::*;

impl Jendela {
    /// Dua daftar: yang terpasang, dan yang sudah dihapus tetapi datanya masih ada.
    pub(in crate::ui) fn aplikasi(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let sibuk = self.sibuk();
        let mengukur = self.pusat.mengukur_aplikasi();
        let k = self.pusat.lihat();
        let Some(semua) = &k.aplikasi else { return komponen::kosong(p, t!("Looking for apps...")) };
        let (terang, sorot) = (p.teks, p.sorot);
        let tab = |id: &'static str, judul: Teks, bekas: bool| {
            let aktif = self.lihat_bekas == bekas;
            let n = semua.iter().filter(|a| a.bekas == bekas).count();
            div().id(id).flex().gap(px(6.)).px_2().py(px(2.)).rounded_md().text_size(px(12.)).text_color(if aktif { p.teks } else { p.redup }).cursor_pointer().tab_index(0)
                .when(aktif, |d| d.bg(sorot).font_weight(FontWeight::MEDIUM)).hover(move |s| s.text_color(terang)).focus(move |s| s.text_color(terang).bg(sorot))
                .on_click(cx.listener(move |s, _, _, cx| {
                    (s.lihat_bekas, s.aplikasi_terbuka) = (bekas, None);
                    cx.notify();
                }))
                .child(judul.to_string())
                .child(div().text_color(p.redup).font_weight(FontWeight::NORMAL).child(n.to_string()))
        };
        let daftar: Vec<&Aplikasi> = semua.iter().filter(|a| a.bekas == self.lihat_bekas).collect();
        let kecuali = self.pusat.cfg.kecuali.daftar();
        let total = ukuran_ui(daftar.iter().map(|a| a.total()).sum());
        let ringkas = if mengukur {
            t!("Measuring...")
        } else if self.lihat_bekas {
            t!("{0} left behind by apps that are no longer on this Mac. Nothing is selected for you.", total)
        } else {
            t!("{0} with their data. Apple apps are not listed.", total)
        };
        let mut d = div().flex().flex_col().text_sm()
            .child(
                div().flex().items_center().gap_1().px_1()
                    .child(tab("terpasang", t!("Installed"), false))
                    .child(tab("bekas", t!("Removed"), true))
                    .child(div().flex_1())
                    .when(!mengukur && !sibuk, |d| {
                        d.child(
                            div().id("segarkan").px_2().text_size(px(11.)).text_color(p.redup).cursor_pointer().tab_index(0)
                                .hover(move |s| s.text_color(terang)).focus(move |s| s.text_color(terang))
                                .child(t!("Refresh").to_string())
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.pusat.muat_aplikasi(true);
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .child(div().px_3().pt_2().pb_1().text_size(px(11.)).text_color(p.redup).child(ringkas.to_string()));
        if daftar.is_empty() && !mengukur {
            d = d.child(komponen::kosong(p, if self.lihat_bekas { t!("No data of removed apps was found.") } else { t!("No apps found.") }));
        }
        for (n, a) in daftar.into_iter().enumerate() {
            let terbuka = self.aplikasi_terbuka.as_ref() == Some(&a.path);
            let (path, centang) = (a.path.clone(), a.path.clone());
            let kapan = match (a.dibuka.is_empty(), a.bekas) {
                (true, _) => None,
                (_, true) => Some(t!("changed {0}", &a.dibuka)),
                (_, false) => Some(t!("opened {0}", &a.dibuka)),
            };
            let gambar = match self.ikon.get(&a.path) {
                Some(g) => img(g.clone()).size(px(18.)).into_any_element(),
                None => svg().path("apps").size(px(13.)).text_color(p.redup).into_any_element(),
            };
            let tanda = if self.pilih_bekas.contains(&a.path) { "✓" } else { "" };
            // yang terpasang diwakili bundelnya; yang sudah dihapus tinggal datanya
            let (milik, sebutan) = if !a.bekas {
                (vec![a.path.clone()], a.nama.clone())
            } else if a.data.is_empty() {
                (a.ditahan.iter().map(|d| d.0.clone()).filter(|x| kecuali.contains(x)).collect(), t!("Data of {0}", &a.nama).to_string())
            } else {
                (a.data.iter().map(|d| d.0.clone()).collect(), t!("Data of {0}", &a.nama).to_string())
            };
            d = d.child(
                komponen::baris_tipis(p, ("app", n)).group(BARIS)
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.aplikasi_terbuka = if s.aplikasi_terbuka.as_ref() == Some(&path) { None } else { Some(path.clone()) };
                        cx.notify();
                    }))
                    .when(a.bekas, |d| {
                        let bisa = !a.data.is_empty();
                        d.child(div().id(("centang-app", n)).flex_none().p_1().when(!bisa, |d| d.opacity(0.3)).child(komponen::kotak(p, p.biru, tanda)).when(bisa, |d| {
                            d.on_click(cx.listener(move |s, _, _, cx| {
                                cx.stop_propagation();
                                if !s.pilih_bekas.remove(&centang) {
                                    s.pilih_bekas.insert(centang.clone());
                                }
                                cx.notify();
                            }))
                        }))
                    })
                    .child(div().flex_none().size(px(18.)).flex().items_center().justify_center().child(gambar))
                    .child(div().flex_1().min_w_0().truncate().font_weight(FontWeight::MEDIUM).child(a.nama.clone()))
                    .when(!milik.is_empty(), |d| d.child(Self::kecualikan_ini(p, ("kecuali-app", n), sebutan, milik, &kecuali, cx)))
                    .children(kapan.map(|t| div().flex_none().text_size(px(11.)).text_color(p.redup).child(t.to_string())))
                    .child(if a.terukur { komponen::ukuran(a.total()) } else { komponen::ukuran(0).invisible() })
                    .child(div().flex_none().w(px(10.)).text_color(p.redup).child(if terbuka { "⌄" } else { "›" })),
            );
            if terbuka {
                d = d.child(self.isi_aplikasi(p, n, a, sibuk, &kecuali, cx));
            }
        }
        d
    }

    pub(in crate::ui) fn isi_aplikasi(&self, p: &Palet, n: usize, a: &Aplikasi, sibuk: bool, kecuali: &[PathBuf], cx: &mut Context<Self>) -> Div {
        let ada = !a.bekas;
        let mut nomor = 0usize;
        let mut baris = |path: &PathBuf, kiri: String, kanan: String, bisa: bool| {
            nomor += 1;
            div().group(BARIS).flex().gap_3()
                .child(div().flex_1().min_w_0().truncate().child(kiri))
                .when(bisa, |d| d.child(Self::kecualikan_ini(p, ("kecuali-data", nomor), self.pusat.cfg.singkat(path), vec![path.clone()], kecuali, cx)))
                .child(div().flex_none().child(kanan))
        };
        let singkat = |x: &PathBuf| self.pusat.cfg.singkat(x);
        let mut daftar = Vec::new();
        if ada {
            daftar.push(baris(&a.path, singkat(&a.path), ukuran_ui(a.ukuran), true));
        }
        daftar.extend(a.data.iter().map(|(x, u)| baris(x, singkat(x), ukuran_ui(*u), true)));
        daftar.extend(a.ditahan.iter().map(|(x, s)| {
            baris(x, t!("Kept: {0} ({1})", singkat(x), s.clone()).to_string(), String::new(), kecuali.contains(x)).opacity(0.75)
        }));
        let (lihat, copot) = (a.path.clone(), a.path.clone());
        // aplikasi yang terkunci baru bisa dilanjutkan setelah dibuang lewat Finder
        let bisa = !sibuk && a.terukur && if ada { a.kunci.is_none() } else { !a.data.is_empty() };
        let catatan: Vec<&Teks> = a.kunci.iter().chain(&a.catatan).collect();
        div().flex().flex_col().gap(px(2.)).ml_3().mr_3().mb_2().pl_3().py_1().border_l_1().border_color(p.garis).text_size(px(11.)).text_color(p.redup)
            .children(daftar)
            .children(catatan.into_iter().map(|s| div().text_color(p.kuning).child(s.to_string())))
            .child(
                div().flex().items_center().gap_2().pt_1()
                    .child(div().flex_1().min_w_0().child(if ada { t!("Everything above moves to the stash, except what is kept.") } else { t!("The app is gone. Its data was found by the name {0}.", &a.id) }.to_string()))
                    .when(ada, |d| d.child(komponen::tombol(p, ("lihat-app", n), t!("Show"), true).on_click(move |_, _, cx| cx.reveal_path(&lihat))))
                    .child(komponen::tombol(p, ("copot", n), if ada { t!("Uninstall") } else { t!("Stash data") }, bisa).when(bisa, |d| {
                        d.on_click(cx.listener(move |s, _, _, cx| {
                            s.root_diminta = false;
                            let x = copot.clone();
                            s.mulai(|p| p.copot(vec![x]), cx);
                        }))
                    })),
            )
    }

    /// Hanya di tab Removed: di sana beberapa aplikasi bisa dipilih sekaligus.
    pub(in crate::ui) fn bilah_aplikasi(&self, p: &Palet, cx: &mut Context<Self>) -> Option<Div> {
        let k = self.pusat.lihat();
        let semua: Vec<&Aplikasi> = k.aplikasi.iter().flatten().filter(|a| self.lihat_bekas && a.bekas && !a.data.is_empty()).collect();
        if semua.is_empty() {
            return None;
        }
        // yang baru saja berubah mungkin masih dipakai, jadi harus dipilih sendiri
        let aman: HashSet<PathBuf> = semua.iter().filter(|a| a.catatan.is_none()).map(|a| a.path.clone()).collect();
        let kena: Vec<PathBuf> = semua.iter().map(|a| a.path.clone()).filter(|p| self.pilih_bekas.contains(p)).collect();
        let u = semua.iter().filter(|a| self.pilih_bekas.contains(&a.path)).map(|a| a.total()).sum();
        drop(k);
        let teks = match kena.len() {
            0 => t!("Nothing selected"),
            1 => t!("1 app selected, {0}", ukuran_ui(u)),
            n => t!("{0} apps selected, {1}", n, ukuran_ui(u)),
        };
        let (kosongkan, bisa) = (!kena.is_empty(), !kena.is_empty() && !self.sibuk());
        let bisa_pilih = kosongkan || !aman.is_empty();
        Some(
            komponen::bilah(p, teks)
                .child(komponen::tombol(p, "pilih-semua", if kosongkan { t!("Select none") } else { t!("Select all") }, bisa_pilih).when(bisa_pilih, |d| {
                    d.on_click(cx.listener(move |s, _, _, cx| {
                        s.pilih_bekas = if kosongkan { HashSet::new() } else { aman.clone() };
                        cx.notify();
                    }))
                }))
                .child(komponen::tombol_isi(p, "simpan-bekas", t!("Stash"), p.biru, bisa).when(bisa, |d| {
                    d.on_click(cx.listener(move |s, _, _, cx| {
                        s.root_diminta = false;
                        let kena = kena.clone();
                        s.mulai(|p| p.copot(kena), cx);
                    }))
                })),
        )
    }
}
