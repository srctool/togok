//! Overview: cincin dan ringkasan per grup.
use super::*;

impl Jendela {
    pub(in crate::ui) fn utama(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let k = self.pusat.lihat();
        let (kerja, sudah) = (k.kerja.as_ref().map(|k| k.0), k.sudah_pindai);
        let sibuk = kerja.is_some();
        let n = self.dipilih.iter().filter(|id| k.items.get(id).is_some_and(|i| grup(i).is_some())).count();
        let hasil = k.hasil.as_ref().filter(|(j, _)| self.selesai && *j == Kerja::Bersihkan).map(|(_, h)| h.clone());
        let baris = self.baris_grup(p, &k, cx);
        let info: u64 = k.items.values().filter(|i| i.kategori == Kategori::Note).map(|i| i.ukuran).sum();
        drop(k);
        let abai = self.pusat.cfg.kecuali.daftar().len();
        let terang = p.teks;
        let tautan = |id: &'static str, teks: Teks| {
            div().id(id).flex_none().px_3().py_1().rounded_lg().text_size(px(12.)).text_color(p.redup).cursor_pointer().tab_index(0)
                .hover(move |s| s.text_color(terang)).fokus(p, move |s| s.text_color(terang)).child(format!("{teks}  ›"))
        };

        let total: f32 = self.terpilih.iter().sum();
        let bisa = total > 0. && !sibuk;
        let bawah = div().flex().flex_col().items_center().gap_2().min_h(px(84.));
        let bawah = match hasil {
            Some(h) if !sibuk => {
                let judul = judul_hasil(Kerja::Bersihkan, &h).unwrap_or_default();
                bawah.child(div().max_w(px(210.)).text_center().text_sm().text_color(p.redup).child(if h.jumlah > 0 { t!("Disk space is freed once you delete the stash.").to_string() } else { judul }))
                    .child(
                        div().flex().gap_2()
                            .when(h.jumlah > 0, |d| {
                                d.child(components::tombol(p, "tinjau", t!("Review changes"), true).on_click(cx.listener(|s, _, _, cx| {
                                    let n = s.pusat.lihat().riwayat.len();
                                    s.buka(if n > 0 { Layar::Tindakan(n - 1) } else { Layar::Riwayat }, cx);
                                })))
                            })
                            .child(components::tombol(p, "selesai", t!("Done"), true).on_click(cx.listener(|s, _, _, cx| {
                                s.selesai = false;
                                cx.notify();
                            }))),
                    )
                    .children(dilewati(p, &h).map(|d| d.max_w(px(220.))))
            }
            _ => bawah
                .child(if kerja == Some(Kerja::Bersihkan) {
                    self.tombol_berjalan(p, "menyimpan", sebutan(Kerja::Bersihkan)).into_any_element()
                } else {
                    components::berangka(components::tombol_isi(p, "bersihkan", t!("Stash"), p.biru, bisa).px(px(20.)), n, rgba(components::DI_ATAS_WARNA)).when(bisa, |d| {
                    d.on_click(cx.listener(|s, _, _, cx| {
                        // pilihan di Big files tidak terlihat di sini, jadi tidak ikut
                        let ids = {
                            let k = s.pusat.lihat();
                            s.dipilih.iter().copied().filter(|id| k.items.get(id).is_some_and(|i| grup(i).is_some())).collect()
                        };
                        (s.selesai, s.disorot) = (true, None);
                        s.mulai(|x| x.bersihkan(ids), cx);
                    }))
                    }).into_any_element()
                })
                .child(div().max_w(px(190.)).text_center().text_size(px(11.)).text_color(p.redup).child(t!("You can restore it from Stash").to_string()))
                .when(!sibuk, |d| {
                    d.child(components::tombol(p, "pindai", t!("Scan again"), true).on_click(cx.listener(|s, _, _, cx| {
                        s.selesai = false;
                        s.mulai(|x| x.pindai(), cx);
                    })))
                }),
        };

        div().flex_1().min_h_0().flex().items_center().gap_8().px_6().pb_5()
            .child(div().flex_none().w(px(225.)).flex().flex_col().items_center().gap_4().child(self.cincin(p)).child(bawah))
            .child(
                self.gulir.bungkus(p, div().id("daftar").flex().flex_col().gap_1()
                    .children(baris)
                    .when(info > 0 && sudah, |d| {
                        d.child(tautan("info", t!("{0} more is managed by its own apps", ukuran_ui(info))).mt_2().on_click(cx.listener(|s, _, _, cx| s.buka(Layar::Info, cx))))
                    })
                    .when(abai > 0, |d| {
                        let teks = if abai == 1 { t!("1 ignored") } else { t!("{0} ignored", abai) };
                        d.child(tautan("abai", teks).on_click(cx.listener(|s, _, _, cx| s.buka(Layar::Setelan, cx))))
                    })).flex_1().min_w_0().max_h_full(),
            )
    }

    pub(in crate::ui) fn cincin(&self, p: &Palet) -> AnyElement {
        let k = self.pusat.lihat();
        let sibuk = k.kerja.as_ref().map(|(j, s)| (*j, s.clone()));
        let hasil = k.hasil.as_ref().filter(|(j, _)| self.selesai && *j == Kerja::Bersihkan).map(|(_, h)| (h.jumlah, h.ukuran));
        drop(k);
        let (terpilih, disorot) = (self.terpilih, self.disorot);
        let total: f32 = terpilih.iter().sum();
        // hanya digambar dari nol saat pertama kali; sekembalinya dari halaman lain langsung penuh
        let pertama = !self.posisi.contains_key(&Layar::Utama.nomor());
        let (jalur, biru) = (p.jalur, p.biru);

        let gambar = div().absolute().inset_0();
        let gambar = if sibuk.is_some() {
            self.berulang("putar", Duration::from_millis(1400), gambar, move |d, t| d.child(components::anel(vec![(t, t + 0.22, biru, 8.)], jalur, 8.)))
        } else if hasil.is_some_and(|h| h.0 > 0) {
            motion::bergerak("selesai", Some([0.]), [1.], motion::TENANG, move |[t]| gambar.child(components::anel(vec![(0., t, rgb(0x3fae6a), 8.)], jalur, 8.))).into_any_element()
        } else {
            // cincinnya digambar sampai penuh, dan surut jika semua pilihan dilepas
            let ukuran: [f32; N + 1] = std::array::from_fn(|i| if i < N { terpilih[i] } else if total > 0. { 1. } else { 0. });
            let sorot: [f32; N] = std::array::from_fn(|i| if disorot == Some(i) { 1. } else { 0. });
            motion::bergerak("cincin", pertama.then_some([0.; N + 1]), ukuran, motion::TENANG, move |ukuran| {
                motion::bergerak("sorot", None, sorot, motion::CEPAT, move |sorot| gambar.child(components::anel(busur_grup(&ukuran, &sorot), jalur, 8.)))
            })
            .into_any_element()
        };

        let besar = |s: String| div().text_size(px(25.)).line_height(px(30.)).font_weight(FontWeight::BOLD).child(s);
        // angkanya menghitung naik atau turun, juga saat berpindah ke ukuran satu grup
        let (tujuan, lama) = match disorot.filter(|_| sibuk.is_none()) {
            Some(g) => (terpilih[g], motion::CEPAT),
            None => (total, motion::TENANG),
        };
        let angka = motion::bergerak("angka", pertama.then_some([0.]), [tujuan], lama, move |[u]| besar(ukuran_ui(u as u64)));
        let ket = |s: String| div().max_w(px(130.)).text_center().text_size(px(11.)).text_color(p.redup).child(s);
        let tengah = div().absolute().inset_0().flex().flex_col().items_center().justify_center().gap_1();
        let tengah = match (&sibuk, hasil, disorot) {
            (Some((Kerja::Pindai, s)), ..) => tengah.child(angka).child(ket(s.to_string())),
            (Some((_, s)), ..) => tengah.child(ket(s.to_string())),
            (None, Some((n, u)), _) if n > 0 => tengah.child(besar(ukuran_ui(u))).child(ket(t!("in the stash").to_string())),
            (None, _, Some(g)) => tengah.child(angka).child(ket(GRUP[g].judul().to_string())),
            _ => tengah.child(angka).child(ket(t!("selected").to_string())),
        };
        div().relative().flex_none().size(px(180.)).child(gambar).child(tengah).into_any_element()
    }

    pub(in crate::ui) fn baris_grup(&self, p: &Palet, k: &Keadaan, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let memindai = k.memindai();
        let mut hasil = Vec::new();
        for (g, grup) in GRUP.iter().enumerate() {
            let di_grup = || k.items.iter().filter(move |(_, i)| self::grup(i) == Some(g));
            let isi: Vec<(&Id, &Item)> = di_grup().filter(|(_, i)| i.bisa()).collect();
            let dipakai = di_grup().filter(|(_, i)| i.dipakai.is_some()).count();
            let total: u64 = isi.iter().map(|(_, i)| i.ukuran).sum();
            let n = isi.iter().filter(|(id, _)| self.dipilih.contains(id)).count();
            let ada = !isi.is_empty() || dipakai > 0 || di_grup().any(|(_, i)| i.terkunci);
            let ket = match (!isi.is_empty(), n, k.sudah_pindai) {
                (false, ..) if dipakai > 0 => t!("{0} in use, quit the apps first", dipakai).to_string(),
                (false, _, true) => t!("Nothing to clean").to_string(),
                (false, _, false) => Teks::kunci(grup.ket, vec![]).to_string(),
                (true, 0, _) => t!("{0}, review before selecting", item(isi.len())).to_string(),
                (true, n, _) if dipakai > 0 => t!("{0} of {1} selected, {2} in use", n, item(isi.len()), dipakai).to_string(),
                (true, n, _) => t!("{0} of {1} selected", n, item(isi.len())).to_string(),
            };
            let (warna, sorot) = (rgb(grup.warna), p.sorot);
            let tujuan = if g == DEVELOPER { Layar::Developer } else { Layar::Rincian(g) };
            let tanda = if n == 0 { "" } else if n == isi.len() { "✓" } else { "–" };
            let baris = div().id(("grup", g)).flex_none().flex().items_center().gap_3().px_3().py(px(5.)).rounded_lg()
                .when(!ada, |d| d.opacity(0.5))
                .when(ada, |d| {
                    d.cursor_pointer().tab_index(0).hover(move |s| s.bg(sorot)).fokus(p, move |s| s.bg(sorot))
                        .on_hover(cx.listener(move |s, masuk: &bool, _, cx| {
                            s.disorot = if *masuk && s.terpilih[g] > 0. { Some(g) } else { s.disorot.filter(|x| *x != g) };
                            cx.notify();
                        }))
                        .on_click(cx.listener(move |s, _, _, cx| s.buka(tujuan, cx)))
                })
                .child(
                    div().id(("centang", g)).p_1().child(components::kotak(p, warna, tanda)).when(ada, |d| {
                        d.on_click(cx.listener(move |s, _, _, cx| {
                            cx.stop_propagation();
                            s.centang(|i| self::grup(i) == Some(g), tujuan, cx);
                        }))
                    }),
                )
                .child(
                    div().flex_1().min_w_0()
                        .child(div().font_weight(FontWeight::MEDIUM).child(grup.judul().to_string()))
                        .child(div().text_size(px(11.)).text_color(p.redup).child(ket)),
                )
                .when(!ada && memindai, |d| d.child(self.ukuran_menyusul(p, ("grup-menyusul", g))))
                .when(ada, |d| d.when(total > 0, |d| d.child(components::ukuran(total))).child(components::panah(p, false)));
            hasil.push(baris.into_any_element());
        }
        hasil
    }
}

/// Busur per grup dari ukurannya; angka terakhir `ukuran` menentukan berapa bagian cincin yang sudah digambar.
/// `sorot` 1 berarti grup itu sedang ditunjuk: busurnya menebal dan yang lain meredup.
fn busur_grup(ukuran: &[f32; N + 1], sorot: &[f32; N]) -> Vec<(f32, f32, Rgba, f32)> {
    let total = ukuran[..N].iter().sum::<f32>().max(1.);
    let ada: f32 = sorot.iter().sum::<f32>().min(1.);
    let mut awal = 0.;
    (0..N).filter(|i| ukuran[*i] > 0.).map(|i| {
        let mulai = awal;
        awal += ukuran[i] / total * ukuran[N];
        (mulai, awal, Rgba { a: 1. - 0.67 * (ada - sorot[i]).max(0.), ..rgb(GRUP[i].warna) }, 8. + 3. * sorot[i])
    }).collect()
}
