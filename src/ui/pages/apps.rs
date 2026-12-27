//! Apps: yang terpasang, dan sisa dari yang sudah dihapus.
use super::*;

/// Id lipatan sebuah aplikasi.
fn lipatan(path: &std::path::Path) -> ElementId {
    ElementId::Path(path.into())
}

/// Yang ditunjukkan di Finder: aplikasinya, atau data terbesarnya jika aplikasinya sudah tidak ada.
fn untuk_finder(a: &Aplikasi) -> Option<PathBuf> {
    if !a.bekas {
        return Some(a.path.clone());
    }
    let data = a.data.iter().max_by_key(|d| d.1).map(|d| d.0.clone());
    data.or_else(|| a.isi_root().map(|i| PathBuf::from(&i.path)).find(|x| x.is_absolute()))
}

impl Jendela {
    /// Dua daftar: yang terpasang, dan yang sudah dihapus tetapi datanya masih ada.
    pub(in crate::ui) fn aplikasi(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let kerja = self.kerja();
        let sibuk = kerja.is_some();
        let mengukur = self.pusat.mengukur_aplikasi();
        let k = self.pusat.lihat();
        let Some(semua) = &k.aplikasi else { return self.memuat(p, t!("Looking for apps...")) };
        let (terang, sorot) = (p.teks, p.sorot);
        let tab = |id: &'static str, judul: Teks, bekas: bool| {
            let aktif = self.lihat_bekas == bekas;
            let n = semua.iter().filter(|a| a.bekas == bekas).count();
            div().id(id).flex().gap(px(6.)).px_2().py(px(2.)).rounded_md().text_size(px(12.)).text_color(if aktif { p.teks } else { p.redup }).cursor_pointer().tab_index(0)
                .when(aktif, |d| d.bg(sorot).font_weight(FontWeight::MEDIUM)).hover(move |s| s.text_color(terang)).fokus(p, move |s| s.text_color(terang).bg(sorot))
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.patokan.bekas = None;
                    (s.lihat_bekas, s.aplikasi_terbuka) = (bekas, None);
                    s.hasil_berubah(cx);
                }))
                .child(judul.to_string())
                .child(div().text_color(p.redup).font_weight(FontWeight::NORMAL).child(n.to_string()))
        };
        let mut daftar: Vec<&Aplikasi> = semua.iter().filter(|a| a.bekas == self.lihat_bekas && self.filter_app.app(a)).collect();
        self.filter_app.urut_app(&mut daftar);
        let urutan: Arc<[PathBuf]> = daftar.iter().filter(|a| a.bekas && a.bisa_dibereskan()).map(|a| a.path.clone()).collect();
        let kecuali = self.pusat.cfg.kecuali.daftar();
        let total = ukuran_ui(daftar.iter().map(|a| a.total()).sum());
        let ringkas = if mengukur {
            self.sedang(p, "mengukur", t!("Measuring..."))
        } else if self.filter_app.aktif() {
            div().child(t!("{0} matching apps · {1}", daftar.len(), total).to_string())
        } else if self.lihat_bekas {
            div().child(t!("{0} left behind by apps that are no longer on this Mac. Nothing is selected for you.", total).to_string())
        } else {
            div().child(t!("{0} with their data. Apple apps are not listed.", total).to_string())
        };
        let d = div().flex().flex_col().text_sm()
            .child(
                div().flex().items_center().gap_1().px_1()
                    .child(tab("terpasang", t!("Installed"), false))
                    .child(tab("bekas", t!("Removed"), true))
                    .child(div().flex_1())
                    .when(!mengukur && !sibuk, |d| {
                        d.child(
                            div().id("segarkan").px_2().keterangan().text_color(p.redup).cursor_pointer().tab_index(0)
                                .hover(move |s| s.text_color(terang)).fokus(p, move |s| s.text_color(terang))
                                .child(t!("Refresh").to_string())
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.pusat.muat_aplikasi(true);
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .child(ringkas.px_3().pt_2().pb_1().keterangan().text_color(p.redup));
        if daftar.is_empty() {
            if self.filter_app.aktif() && !mengukur { return d.child(self.kosong_filter(p)); }
            if mengukur { return d.child(self.daftar_bayangan(p)); }
            return d.child(if self.lihat_bekas {
                components::keadaan(p, "apps", t!("No leftover data found"), t!("Check Installed to review apps that are still on your Mac."))
            } else {
                components::keadaan(p, "apps", t!("No apps found"), t!("Refresh after installing an app in Applications. Apple apps are excluded."))
            });
        }
        let mut isi = div().flex().flex_col();
        for (n, a) in daftar.into_iter().enumerate() {
            let terbuka = self.aplikasi_terbuka.as_ref() == Some(&a.path);
            let bergerak = self.dilipat.contains_key(&lipatan(&a.path));
            let (path, centang) = (a.path.clone(), a.path.clone());
            let kapan = match (a.dibuka.is_empty(), a.bekas) {
                (true, _) => None,
                (_, true) => Some(t!("changed {0}", &a.dibuka)),
                (_, false) => Some(t!("opened {0}", &a.dibuka)),
            };
            let gambar = match self.ikon.get(&a.path) {
                Some(g) => img(g.clone()).size(px(18.)).into_any_element(),
                None => svg().path("apps").size(px(IKON)).text_color(p.redup).into_any_element(),
            };
            let tanda = if self.pilih_bekas.contains(&a.path) { "✓" } else { "" };
            // yang terpasang diwakili bundelnya; yang sudah dihapus tinggal datanya
            let (milik, sebutan) = if !a.bekas {
                (vec![a.path.clone()], a.nama.clone())
            } else {
                let sistem = a.isi_root().map(|i| PathBuf::from(&i.path)).filter(|x| x.is_absolute());
                let mut milik: Vec<PathBuf> = a.data.iter().map(|d| d.0.clone()).chain(sistem).collect();
                if milik.is_empty() {
                    milik = a.ditahan.iter().map(|d| d.0.clone()).filter(|x| kecuali.contains(x)).collect();
                }
                (milik, t!("Data of {0}", &a.nama).to_string())
            };
            let bisa = a.bekas && a.bisa_dibereskan();
            let baris = urutan.clone();
            let dipindah = kerja == Some(Kerja::Copot) && self.dicopot.contains(&a.path);
            isi = isi.child(
                components::baris_tipis(p, motion::baris_dari(&lipatan(&a.path))).group(BARIS)
                    .menu_grup(untuk_finder(a).or_else(|| milik.first().cloned()), milik.clone(), sebutan.clone(), cx)
                    .on_click(cx.listener(move |s, ev: &ClickEvent, _, cx| {
                        let tombol = ev.modifiers();
                        if bisa && (tombol.shift || tombol.platform) {
                            selection::pilih(&mut s.pilih_bekas, &mut s.patokan.bekas, &baris, &path, tombol);
                            cx.notify();
                        } else {
                            s.buka_aplikasi(&path, cx);
                        }
                    }))
                    .when(a.bekas, |d| {
                        let urutan = urutan.clone();
                        d.child(div().id(("centang-app", n)).when(bisa, |d| d.tab_index(0).fokus(p, move |s| s.bg(sorot))).flex_none().p_1().when(!bisa, |d| d.opacity(0.3)).child(components::kotak(p, tanda)).when(bisa, |d| {
                            d.on_click(cx.listener(move |s, ev: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                selection::pilih(&mut s.pilih_bekas, &mut s.patokan.bekas, &urutan, &centang, ev.modifiers());
                                cx.notify();
                            }))
                        }))
                    })
                    .child(div().flex_none().size(px(18.)).flex().items_center().justify_center().child(gambar))
                    .child(div().flex_1().min_w_0().truncate().font_weight(FontWeight::MEDIUM).child(a.nama.clone()))
                    .when(!milik.is_empty(), |d| d.child(Self::kecualikan_ini(p, ("kecuali-app", n), sebutan, milik, &kecuali, cx)))
                    .when(a.peringatan().next().is_some(), |d| d.child(components::status(p.kuning, t!("Review"))))
                    .when(!a.peringatan().next().is_some() && a.needs_review(), |d| d.child(components::status(p.kuning, t!("Review"))))
                    .when(a.butuh_root(), |d| d.child(components::status(p.kuning, t!("Needs root"))))
                    .children(kapan.map(|t| div().flex_none().keterangan().text_color(p.redup).child(t.to_string())))
                    .child(if a.terukur { components::ukuran(a.total()) } else { self.ukuran_menyusul(p, ("app-menyusul", n)) })
                    .child(if dipindah { self.pemutar(p, ("dipindah", n)) } else { components::panah(p, terbuka).into_any_element() }),
            );
            if terbuka || bergerak {
                let dalam = self.isi_aplikasi(p, n, a, (sibuk, dipindah), &kecuali, cx);
                isi = isi.child(motion::lipatan(lipatan(&a.path), terbuka, bergerak, Some(self.gulir.clone()), dalam));
            }
        }
        // berpindah tab: daftarnya datang dari sisi tab yang dibuka
        let tujuan = if self.lihat_bekas { 1. } else { 0. };
        d.child(motion::bergerak("tab", None, [tujuan], motion::CEPAT, move |[t]| isi.relative().left(px(24. * (tujuan - t))).opacity(1. - (tujuan - t).abs())))
    }

    /// Hanya satu aplikasi yang terbuka. Yang tadinya terbuka menutup bersamaan.
    fn buka_aplikasi(&mut self, path: &PathBuf, cx: &mut Context<Self>) {
        let lama = self.aplikasi_terbuka.take();
        if lama.as_ref() != Some(path) {
            self.aplikasi_terbuka = Some(path.clone());
            self.lipat(lipatan(path), cx);
        }
        if let Some(x) = lama {
            self.lipat(lipatan(&x), cx);
        }
    }

    pub(in crate::ui) fn isi_aplikasi(&self, p: &Palet, n: usize, a: &Aplikasi, (sibuk, dipindah): (bool, bool), kecuali: &[PathBuf], cx: &mut Context<Self>) -> Div {
        let ada = !a.bekas;
        let mut nomor = 0usize;
        let mut baris = |path: &PathBuf, kiri: String, kanan: String, alasan: Option<&Teks>, bisa: bool| {
            nomor += 1;
            div().group(BARIS).flex().gap_3().menu_path(path, bisa, cx)
                .child(div().flex_1().min_w_0().truncate().child(kiri))
                .when(path.is_absolute(), |d| {
                    let lihat = path.clone();
                    let tautan = components::petunjuk(components::tautan(p, ("lihat-data", nomor), t!("Show")), t!("Show in Finder"));
                    d.child(muncul_saat_disorot(p, tautan).on_click(move |_, _, cx| cx.reveal_path(&lihat)))
                })
                .when(bisa, |d| d.child(Self::kecualikan_ini(p, ("kecuali-data", nomor), self.pusat.cfg.singkat(path), vec![path.clone()], kecuali, cx)))
                .children(alasan.map(|s| div().flex_none().keterangan().child(s.to_string())))
                .child(div().flex_none().child(kanan))
        };
        let singkat = |x: &PathBuf| self.pusat.cfg.singkat(x);
        let mut daftar = Vec::new();
        if ada {
            daftar.push(baris(&a.path, singkat(&a.path), ukuran_ui(a.ukuran), Some(&t!("the app itself")), true));
        }
        // kelompokkan data menurut jenisnya, supaya alasannya berdampingan dengan jenisnya
        let mut kelompok: Vec<(Teks, Vec<&(PathBuf, u64)>)> = Vec::new();
        for d in &a.data {
            let k = crate::apps::kind(&d.0, &self.pusat.cfg);
            if let Some((_, isi)) = kelompok.iter_mut().find(|(x, _)| x == &k) {
                isi.push(d);
            } else {
                kelompok.push((k, vec![d]));
            }
        }
        for (k, isi) in &kelompok {
            daftar.push(div().pt(px(3.)).font_weight(FontWeight::MEDIUM).child(k.to_string()));
            daftar.extend(isi.iter().map(|(x, u)| baris(x, singkat(x), ukuran_ui(*u), a.reasons.get(x), true)));
        }
        if !a.review.is_empty() {
            let ukuran: u64 = a.review.iter().map(|d| d.1).sum();
            daftar.push(div().pt(px(3.)).font_weight(FontWeight::MEDIUM).text_color(p.kuning).child(t!("Needs review · {0}", ukuran_ui(ukuran)).to_string()));
            daftar.extend(a.review.iter().map(|(x, u, s)| {
                let kuning = ["may hold your documents", "shared group container"].iter().any(|k| s.to_string().contains(k));
                baris(x, singkat(x), ukuran_ui(*u), Some(s), true).when(kuning, |d| d.text_color(p.kuning))
            }));
        }
        daftar.extend(a.isi_root().map(|i| {
            let x = PathBuf::from(&i.path);
            // yang tidak bisa dipindah lewat perintah cukup disebut jenisnya; caranya ada di peringatan
            let ket = if i.cara == Cara::Tidak { i.jenis.clone() } else { t!("needs root") };
            let kanan = if i.ukuran > 0 { t!("{0}, {1}", ket, ukuran_ui(i.ukuran)) } else { ket };
            baris(&x, i.path.clone(), kanan.to_string(), None, x.is_absolute())
        }));
        daftar.extend(a.ditahan.iter().map(|(x, s)| {
            baris(x, t!("Kept: {0} ({1})", singkat(x), s.clone()).to_string(), String::new(), None, kecuali.contains(x)).opacity(0.75)
        }));
        let copot = a.path.clone();
        // aplikasi yang terkunci baru bisa dilanjutkan setelah dibuang lewat Finder
        let bisa = !sibuk && a.terukur && if ada { a.kunci.is_none() } else { a.bisa_dibereskan() };
        let banyak = if ada { 1 } else { 0 } + a.data.len() + a.isi_root().filter(|i| i.cara != Cara::Tidak).count() + if a.bekas { a.review.len() } else { 0 };
        let total = t!("Total {0} · {1} items", ukuran_ui(a.moving_total()), banyak);
        div().flex().flex_col().gap(px(2.)).ml_3().mr_3().mb_2().pl_3().py_1().border_l_1().border_color(p.garis).keterangan().text_color(p.redup)
            .children(daftar)
            .children(a.peringatan().map(|s| div().text_color(p.kuning).child(s.to_string())))
            .child(
                div().flex().items_center().gap_2().pt_1()
                    .child(div().flex_1().min_w_0().child(if ada { if a.review.is_empty() { t!("Everything above moves to the stash, except what is kept.") } else { t!("Needs review is not selected for you. Check it, then move it yourself.") } } else { t!("The app is gone. Its data was found by the name {0}.", &a.id) }.to_string()))
                    .children(untuk_finder(a).map(|x| components::tombol(p, ("lihat-app", n), t!("Show in Finder"), true).on_click(move |_, _, cx| cx.reveal_path(&x))))
                    .child(div().flex_none().text_color(p.redup).child(total.to_string()))
                    .child(if dipindah {
                        let label = if !ada { sebutan(Kerja::Copot) } else if self.cleaning { t!("Cleaning...") } else { t!("Uninstalling...") };
                        self.tombol_berjalan(p, ("menyalin", n), label).keterangan().into_any_element()
                    } else {
                        let app = a.path.clone();
                        let ada_cache = ada && a.terukur && !a.cache_items(&self.pusat.cfg).is_empty();
                        div().flex().items_center().gap_2()
                            .when(ada_cache && !sibuk, |d| d.child(
                                components::tombol(p, ("clean-app", n), t!("Clean data"), true)
                                    .on_click(cx.listener(move |s, _, _, cx| s.clean_data_app(app.clone(), cx)))
                            ))
                            .child(
                                components::tombol(p, ("copot", n), if ada { t!("Uninstall") } else { if a.data.is_empty() && a.review.is_empty() { t!("Review command…") } else { t!("Stash {0} data", &a.nama) } }, bisa)
                                    .when(bisa, |d| d.on_click(cx.listener(move |s, _, _, cx| s.bereskan_aplikasi(vec![copot.clone()], cx))))
                            )
                            .into_any_element()
                    }),
            )
    }

    /// Bersihkan cache dan log aplikasi tanpa memindahkan aplikasinya atau pengaturannya.
    fn clean_data_app(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        (self.root_diminta, self.dicopot, self.cleaning) = (false, vec![path.clone()], true);
        self.mulai(|p| p.clean_data(path), cx);
    }

    /// Yang milik pengguna langsung dipindah. Yang di folder sistem ditawarkan sebagai satu perintah.
    fn bereskan_aplikasi(&mut self, kena: Vec<PathBuf>, cx: &mut Context<Self>) {
        let (langsung, jumlah, perintah) = {
            let k = self.pusat.lihat();
            let apps: Vec<&Aplikasi> = k.aplikasi.iter().flatten().filter(|a| kena.contains(&a.path)).collect();
            let akar = || apps.iter().flat_map(|a| a.isi_root()).filter(|i| i.cara != Cara::Tidak);
            let langsung: Vec<PathBuf> = apps.iter().filter(|a| !a.bekas || !a.data.is_empty() || !a.review.is_empty()).map(|a| a.path.clone()).collect();
            (langsung, akar().count(), leftovers::perintah(akar()))
        };
        if !langsung.is_empty() {
            (self.root_diminta, self.dicopot, self.cleaning) = (false, langsung.clone(), false);
            self.mulai(|p| p.copot(langsung), cx);
        }
        if let Some(x) = perintah {
            self.buka_dialog(Dialog::ButuhRoot(jumlah, x), cx);
        }
    }

    /// Yang baru saja berubah mungkin masih dipakai, jadi harus dipilih sendiri.
    pub(in crate::ui) fn bekas_disarankan(&self) -> HashSet<PathBuf> {
        let k = self.pusat.lihat();
        let tampil = k.aplikasi.iter().flatten().filter(|a| a.bekas && a.bisa_dibereskan() && self.filter_app.app(a));
        tampil.filter(|a| a.peringatan().next().is_none() && !a.needs_review()).map(|a| a.path.clone()).collect()
    }

    /// Hanya di tab Removed: di sana beberapa aplikasi bisa dipilih sekaligus.
    pub(in crate::ui) fn bilah_aplikasi(&self, p: &Palet, cx: &mut Context<Self>) -> Option<Div> {
        let aman = self.bekas_disarankan();
        let k = self.pusat.lihat();
        let semua: Vec<&Aplikasi> = k.aplikasi.iter().flatten().filter(|a| self.lihat_bekas && a.bekas && a.bisa_dibereskan() && self.filter_app.app(a)).collect();
        if semua.is_empty() {
            return None;
        }
        let kena: Vec<PathBuf> = semua.iter().map(|a| a.path.clone()).filter(|p| self.pilih_bekas.contains(p)).collect();
        let hapus = kena.clone();
        let jumlah = |f: fn(&Aplikasi) -> u64| semua.iter().filter(|a| self.pilih_bekas.contains(&a.path)).map(|a| f(a)).sum::<u64>();
        let hanya_sistem = !kena.is_empty() && semua.iter().filter(|a| self.pilih_bekas.contains(&a.path)).all(|a| a.data.is_empty() && a.review.is_empty());
        let (u, akar) = (jumlah(Aplikasi::total), jumlah(Aplikasi::ukuran_root));
        drop(k);
        let teks = match kena.len() {
            0 => t!("Nothing selected"),
            1 => t!("1 app selected, {0}", ukuran_ui(u)),
            n => t!("{0} apps selected, {1}", n, ukuran_ui(u)),
        };
        let teks = if akar > 0 { t!("{0} ({1} needs root)", teks, ukuran_ui(akar)) } else { teks };
        let kerja = self.kerja();
        let (kosongkan, bisa) = (!kena.is_empty(), !kena.is_empty() && kerja.is_none());
        let bisa_pilih = kosongkan || !aman.is_empty();
        let bilah = components::bilah(p, teks);
        if kerja == Some(Kerja::Copot) {
            return Some(bilah.child(self.tombol_berjalan(p, "bekas-berjalan", sebutan(Kerja::Copot))));
        }
        let label = if hanya_sistem { t!("Review command…") } else { t!("Stash") };
        let simpan = components::berangka(components::tombol_isi(p, "simpan-bekas", label, p.biru, bisa), kena.len(), rgba(components::DI_ATAS_WARNA));
        Some(
            bilah
                .child(components::tombol(p, "pilih-semua", if kosongkan { t!("Select none") } else { t!("Select recommended ({0})", aman.len()) }, bisa_pilih).when(bisa_pilih, |d| {
                    d.on_click(cx.listener(move |s, _, _, cx| {
                        s.patokan.bekas = None;
                        if kosongkan {
                            for path in &hapus { s.pilih_bekas.remove(path); }
                        } else {
                            s.pilih_bekas.extend(aman.iter().cloned());
                        }
                        cx.notify();
                    }))
                }))
                .child(simpan.when(bisa, |d| d.on_click(cx.listener(move |s, _, _, cx| s.bereskan_aplikasi(kena.clone(), cx))))),
        )
    }
}

#[cfg(test)]
mod uji {
    use super::{Aplikasi, untuk_finder};
    use crate::leftovers::{Cara, IsiRoot, SisaRoot};
    use std::path::PathBuf;

    #[test]
    fn finder_menunjukkan_yang_masih_ada() {
        let di = |a: &Aplikasi| untuk_finder(a).map(|x| x.display().to_string());
        let data = |x: &str, u| (PathBuf::from(x), u);
        let mut a = Aplikasi { path: "/Applications/A.app".into(), data: vec![data("/h/kecil", 1), data("/h/besar", 9)], ..Default::default() };
        assert_eq!(di(&a).as_deref(), Some("/Applications/A.app"));
        a.bekas = true;
        assert_eq!(di(&a).as_deref(), Some("/h/besar"));
        // tinggal di folder sistem; ekstensi sistem tidak punya path
        let isi = |x: &str| IsiRoot { path: x.into(), jenis: "x".to_string().into(), ukuran: 0, cara: Cara::Pindah };
        a.data.clear();
        a.root = vec![SisaRoot { isi: vec![isi("com.a (ID)"), isi("/Library/A")], ..Default::default() }];
        assert_eq!(di(&a).as_deref(), Some("/Library/A"));
        a.root.clear();
        assert_eq!(di(&a), None);
    }
}
