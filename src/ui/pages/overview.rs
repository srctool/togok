//! Overview: cincin dan ringkasan per grup.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HasilPindai {
    Belum, Berjalan, Gagal, Kosong, Dipakai, Terbatas, Ada,
}

fn kondisi(k: &Keadaan) -> HasilPindai {
    if k.memindai() { return HasilPindai::Berjalan; }
    if !k.sudah_pindai {
        return if matches!(&k.hasil, Some((Kerja::Pindai, h)) if h.gagal.is_some()) {
            HasilPindai::Gagal
        } else { HasilPindai::Belum };
    }
    let mut hasil = HasilPindai::Kosong;
    for i in k.items.values().filter(|i| grup(i).is_some() && !i.diabaikan) {
        if i.terkunci { return HasilPindai::Terbatas; }
        if i.bisa() { hasil = HasilPindai::Ada; }
        else if i.dipakai.is_some() && hasil == HasilPindai::Kosong { hasil = HasilPindai::Dipakai; }
    }
    hasil
}

impl Jendela {
    pub(in crate::ui) fn utama(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let k = self.pusat.lihat();
        let (kerja, sudah) = (k.kerja.as_ref().map(|k| k.0), k.sudah_pindai);
        let sibuk = kerja.is_some();
        let status = kondisi(&k);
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

        let bawah = div().flex_none().max_w(px(220.)).text_center().text_size(px(12.)).text_color(p.redup);
        let bawah = match hasil {
            Some(h) if !sibuk => {
                let teks = if h.jumlah > 0 && h.gagal.is_none() && h.lewat.is_empty() {
                    t!("Ready to restore or delete.").to_string()
                } else {
                    judul_hasil(Kerja::Bersihkan, &h).unwrap_or_default()
                };
                bawah.child(teks).children(dilewati(p, &h))
            }
            _ => match status {
                HasilPindai::Belum => bawah.child(t!("Choose Start scan to check your Mac. Your files stay in place.").to_string()),
                HasilPindai::Berjalan => bawah.child(t!("Results appear as folders are checked. You can review them while the scan runs.").to_string()),
                HasilPindai::Gagal => bawah.child(t!("Results may be incomplete. Start a new scan to try again.").to_string()),
                HasilPindai::Kosong => bawah.child(t!("No cleanup items found in the folders scanned.").to_string())
                    .child(components::tautan(p, "lihat-besar", t!("Explore big files"))
                        .on_click(cx.listener(|s, _, _, cx| s.buka(Layar::Besar, cx)))),
                HasilPindai::Dipakai => bawah.child(t!("Quit the apps using these files, then scan again.").to_string()),
                HasilPindai::Terbatas | HasilPindai::Ada => bawah.child(t!("Stash is reversible. Only deletion frees disk space.").to_string()),
            },
        };

        div().flex_1().min_h_0().flex().items_center().gap_8().px_6().pb_5()
            .child(div().id("hasil-utama").flex_none().w(px(225.)).max_h_full().overflow_y_scroll().flex().flex_col().items_center().gap_4().child(self.cincin(p, status)).child(bawah))
            .child(
                self.gulir.bungkus(p, div().id("daftar").flex().flex_col().gap_1()
                    .children(baris)
                    .when(status == HasilPindai::Terbatas, |d| {
                        d.child(div().mx_3().mt_2().pt_2().border_t_1().border_color(p.garis)
                            .flex().items_center().gap_2()
                            .child(div().flex_1().min_w_0().keterangan().text_color(p.redup)
                                .child(div().text_color(p.kuning).font_weight(FontWeight::MEDIUM).child(t!("Limited access").to_string()))
                                .child(t!("Blocked folders are skipped. {0} scans again when you return.", crate::channel::NAME).to_string()))
                            .child(components::tombol(p, "izin-utama", t!("Full Disk Access…"), true)
                                .on_click(cx.listener(|s, _, _, cx| s.buka_izin(Izin::Disk, cx)))))
                    })
                    .when(info > 0 && sudah, |d| {
                        d.child(tautan("info", t!("{0} more is managed by its own apps", ukuran_ui(info))).mt_2().on_click(cx.listener(|s, _, _, cx| s.buka(Layar::Info, cx))))
                    })
                    .when(abai > 0, |d| {
                        let teks = if abai == 1 { t!("1 excluded") } else { t!("{0} excluded", abai) };
                        d.child(tautan("abai", teks).on_click(cx.listener(|s, _, _, cx| s.buka(Layar::Setelan, cx))))
                    })).flex_1().min_w_0().max_h_full(),
            )
    }

    pub(in crate::ui) fn bilah_utama(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let k = self.pusat.lihat();
        let kerja = k.kerja.as_ref().map(|x| x.0);
        if self.selesai && kerja.is_none() && let Some((Kerja::Bersihkan, h)) = &k.hasil {
            let teks = if h.jumlah > 0 {
                t!("{0} moved to Stash · {1}", item(h.jumlah), ukuran_ui(h.ukuran))
            } else {
                t!("Nothing was changed.")
            };
            return components::bilah(p, teks)
                .when(h.jumlah > 0, |d| {
                    d.child(components::tombol(p, "tinjau", t!("History"), true).on_click(cx.listener(|s, _, _, cx| {
                        let n = s.pusat.lihat().riwayat.len();
                        s.buka(if n > 0 { Layar::Tindakan(n - 1) } else { Layar::Riwayat }, cx);
                    })))
                    .child(components::tombol(p, "lihat-stash", t!("Open Stash"), true)
                        .on_click(cx.listener(|s, _, _, cx| s.buka(Layar::Karantina, cx))))
                })
                .child(components::tombol(p, "selesai", t!("Done"), true).on_click(cx.listener(|s, _, _, cx| {
                    s.selesai = false;
                    cx.notify();
                })));
        }
        drop(k);
        let n = self.jumlah_pilihan;
        let (teks, bisa) = ringkasan_pilihan(n, self.terpilih.iter().sum(), kerja);
        let bilah = components::bilah_dampak(p, teks, self.dampak_pilihan.clone());
        if kerja == Some(Kerja::Bersihkan) {
            return bilah.child(self.tombol_berjalan(p, "menyimpan", sebutan(Kerja::Bersihkan)));
        }
        bilah.child(components::tombol_stash(p, n, bisa).when(bisa, |d| {
            d.on_click(cx.listener(|s, _, _, cx| {
                // Pilihan khusus Big files tidak termasuk dalam Overview.
                let ids = {
                    let k = s.pusat.lihat();
                    s.dipilih.iter().copied().filter(|id| k.items.get(id).is_some_and(|i| grup(i).is_some() && i.bisa())).collect()
                };
                (s.selesai, s.disorot) = (true, None);
                s.mulai(|x| x.bersihkan(ids), cx);
            }))
        }))
    }

    fn cincin(&self, p: &Palet, status: HasilPindai) -> AnyElement {
        let k = self.pusat.lihat();
        let sibuk = k.kerja.as_ref().map(|(j, s)| (*j, s.clone()));
        let hasil = k.hasil.as_ref().filter(|(j, _)| self.selesai && *j == Kerja::Bersihkan).map(|(_, h)| (h.jumlah, h.ukuran));
        let parsial = k.hasil.as_ref().is_some_and(|(_, h)| !h.lewat.is_empty() || h.gagal.is_some());
        let selesai = if parsial { p.kuning } else { p.hijau };
        drop(k);
        let terpilih = self.terpilih;
        let disorot = self.disorot.filter(|&g| terpilih[g] > 0);
        let total: u64 = terpilih.iter().sum();
        // hanya digambar dari nol saat pertama kali; sekembalinya dari halaman lain langsung penuh
        let pertama = !self.posisi.contains_key(&Layar::Utama.nomor());
        let (jalur, biru) = (p.jalur, p.biru);

        let gambar = div().absolute().inset_0();
        let gambar = if sibuk.is_some() {
            self.berulang("putar", Duration::from_millis(1400), gambar, move |d, t| d.child(components::anel(vec![(t, t + 0.22, biru, 8.)], jalur, 8.)))
        } else if hasil.is_some_and(|h| h.0 > 0) {
            motion::bergerak("selesai", Some([0.]), [1.], motion::TENANG, move |[t]| gambar.child(components::anel(vec![(0., t, selesai, 8.)], jalur, 8.))).into_any_element()
        } else {
            // cincinnya digambar sampai penuh, dan surut jika semua pilihan dilepas
            let ukuran: [f32; N + 1] = std::array::from_fn(|i| if i < N { terpilih[i] as f32 } else if total > 0 { 1. } else { 0. });
            let sorot: [f32; N] = std::array::from_fn(|i| if disorot == Some(i) { 1. } else { 0. });
            motion::bergerak("cincin", pertama.then_some([0.; N + 1]), ukuran, motion::TENANG, move |ukuran| {
                motion::bergerak("sorot", None, sorot, motion::CEPAT, move |sorot| gambar.child(components::anel(busur_grup(&ukuran, &sorot), jalur, 8.)))
            })
            .into_any_element()
        };

        let besar = |s: String| div().text_size(px(25.)).line_height(px(30.)).font_weight(FontWeight::BOLD).child(s);
        // Hover hanya menyorot busur. Angka selalu sesuai sasaran tombol.
        let angka = besar(ukuran_ui(total));
        let ket = |s: String| div().max_w(px(130.)).text_center().keterangan().text_color(p.redup).child(s);
        let tengah = div().absolute().inset_0().flex().flex_col().items_center().justify_center().gap_1();
        let tengah = match (&sibuk, hasil) {
            (Some((Kerja::Pindai, s)), ..) => tengah
                .when(total > 0, |d| d.child(angka))
                .child(ket(s.to_string())),
            (Some((_, s)), ..) => tengah.child(ket(s.to_string())),
            (None, Some((n, u))) if n > 0 => tengah.child(besar(ukuran_ui(u))).child(ket(t!("{0} moved to Stash", item(n)).to_string())),
            _ if self.jumlah_pilihan == 0 => {
                let judul = match status {
                    HasilPindai::Belum => t!("Ready to scan"),
                    HasilPindai::Gagal => t!("Scan interrupted"),
                    HasilPindai::Kosong => t!("No items found"),
                    HasilPindai::Dipakai => t!("Items in use"),
                    HasilPindai::Terbatas => t!("Limited access"),
                    _ => t!("Nothing selected"),
                };
                tengah.child(div().text_sm().font_weight(FontWeight::MEDIUM).child(judul.to_string()))
            }
            _ => {
                let tengah = tengah.child(ket(t!("Selection by size").to_string())).child(angka);
                if let Some(g) = disorot {
                    tengah.child(div().flex().items_center().gap_1()
                        .child(div().flex_none().size(px(7.)).rounded_full().bg(rgb(GRUP[g].warna)))
                        .child(ket(format!("{} · {}", GRUP[g].judul(), porsi(terpilih[g], total)))))
                } else {
                    tengah.child(ket(item(self.jumlah_pilihan).to_string()))
                }
            }
        };
        div().relative().flex_none().size(px(180.)).child(gambar).child(tengah).into_any_element()
    }

    pub(in crate::ui) fn baris_grup(&self, p: &Palet, k: &Keadaan, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let memindai = k.memindai();
        let ukuran_pilihan = self.terpilih.iter().sum();
        let komposisi = k.kerja.is_none() && !(self.selesai && matches!(&k.hasil, Some((Kerja::Bersihkan, h)) if h.jumlah > 0));
        let mut hasil = Vec::new();
        for (g, grup) in GRUP.iter().enumerate() {
            let di_grup = || k.items.iter().filter(move |(_, i)| self::grup(i) == Some(g));
            let isi: Vec<(&Id, &Item)> = di_grup().filter(|(_, i)| i.bisa()).collect();
            let dipakai = di_grup().filter(|(_, i)| i.dipakai.is_some()).count();
            let total: u64 = isi.iter().map(|(_, i)| i.ukuran).sum();
            let n = isi.iter().filter(|(id, _)| self.dipilih.contains(id)).count();
            let terkunci = di_grup().filter(|(_, i)| i.terkunci).count();
            let aman = isi.iter().filter(|(_, i)| i.level == Level::Aman).count();
            let ada = !isi.is_empty() || dipakai > 0 || terkunci > 0;
            let mut ket = status_grup(grup, isi.len(), n, aman, dipakai, terkunci, k.sudah_pindai);
            let dicentang: u64 = isi.iter().filter(|(id, _)| self.dipilih.contains(id)).map(|(_, i)| i.ukuran).sum();
            if dicentang > self.terpilih[g] {
                ket.push_str(&t!(" · {0} included elsewhere", ukuran_ui(dicentang - self.terpilih[g])).to_string());
            }
            let (warna, sorot) = (rgb(grup.warna), p.sorot);
            let tujuan = if g == DEVELOPER { Layar::Developer } else { Layar::Rincian(g) };
            let tanda = if n == 0 { "" } else if n == isi.len() { "✓" } else { "–" };
            let baris = div().id(("grup", g)).flex_none().flex().items_center().gap_3().px_3().py(px(6.)).rounded_lg()
                .when(!ada, |d| d.opacity(0.5))
                .when(ada, |d| {
                    d.cursor_pointer().tab_index(0).hover(move |s| s.bg(sorot)).fokus(p, move |s| s.bg(sorot))
                        .on_hover(cx.listener(move |s, masuk: &bool, _, cx| {
                            s.disorot = if *masuk { Some(g) } else { s.disorot.filter(|x| *x != g) };
                            cx.notify();
                        }))
                        .on_click(cx.listener(move |s, _, _, cx| s.buka(tujuan, cx)))
                })
                .child(
                    div().id(("centang", g)).p_1()
                    .when(n > 0 || aman > 0, |d| d.child(components::kotak(p, tanda)))
                    .when(n == 0 && aman == 0, |d| d.child(div().size(px(15.)).flex().items_center().justify_center()
                        .child(div().size(px(7.)).rounded_full().bg(if ada { p.redup } else { p.jalur }))))
                    .when(n > 0 || aman > 0, |d| d.tab_index(0).fokus(p, move |s| s.bg(sorot))).when(n > 0 || aman > 0, |d| {
                        d.on_click(cx.listener(move |s, _, _, cx| {
                            cx.stop_propagation();
                            s.centang(|_, i| self::grup(i) == Some(g), tujuan, cx);
                        }))
                    }),
                )
                .child(
                    div().flex_1().min_w_0()
                        .child(div().font_weight(FontWeight::MEDIUM).child(grup.judul().to_string()))
                        .child(div().keterangan().text_color(if terkunci > 0 { p.kuning } else { p.redup }).child(ket)),
                )
                .when(!ada && memindai, |d| d.child(self.ukuran_menyusul(p, ("grup-menyusul", g))))
                .when(ada, |d| d.when(total > 0, |d| d.child(div().flex_none().flex().flex_col().items_end()
                    .child(div().flex().items_center().gap_1()
                        .when(komposisi && self.terpilih[g] > 0, |d| {
                            d.child(div().keterangan().text_color(p.redup).child(porsi(self.terpilih[g], ukuran_pilihan)))
                                .child(div().size(px(7.)).rounded_full().bg(warna))
                        })
                        .child(components::ukuran(self.terpilih[g])))
                    .child(div().keterangan().text_color(p.redup).child(t!("of {0}", ukuran_ui(total)).to_string())))).child(components::panah(p, false)));
            hasil.push(baris.into_any_element());
        }
        hasil
    }
}

/// Persentase dari total pilihan setelah folder bersarang dihitung sekali.
fn porsi(ukuran: u64, total: u64) -> String {
    if ukuran == 0 { return "0%".into(); }
    if ukuran == total { return "100%".into(); }
    let persen = 100. * ukuran as f64 / total as f64;
    if persen < 1. { "<1%".into() } else if persen > 99. { ">99%".into() } else { format!("{persen:.0}%") }
}

/// Busur per grup dari ukurannya; angka terakhir `ukuran` menentukan berapa bagian cincin yang sudah digambar.
/// `sorot` 1 berarti grup itu sedang ditunjuk: busurnya menebal dan yang lain meredup.
fn busur_grup(ukuran: &[f32; N + 1], sorot: &[f32; N]) -> Vec<(f32, f32, Rgba, f32)> {
    let total = ukuran[..N].iter().sum::<f32>().max(1.);
    let ada = (0..N).filter(|&i| ukuran[i] > 0.).map(|i| sorot[i]).sum::<f32>().min(1.);
    let mut awal = 0.;
    (0..N).filter(|i| ukuran[*i] > 0.).map(|i| {
        let mulai = awal;
        awal += ukuran[i] / total * ukuran[N];
        (mulai, awal, Rgba { a: 1. - 0.67 * (ada - sorot[i]).max(0.), ..rgb(GRUP[i].warna) }, 8. + 3. * sorot[i])
    }).collect()
}

fn status_grup(grup: &Grup, jumlah: usize, n: usize, aman: usize, dipakai: usize, terkunci: usize, selesai: bool) -> String {
    let mut bagian = Vec::new();
    if n > 0 {
        bagian.push(t!("{0} of {1} selected", n, item(jumlah)));
    } else if aman > 0 {
        bagian.push(t!("0 selected · {0} safe to select", aman));
    } else if jumlah > 0 {
        bagian.push(t!("Review {0}", item(jumlah)));
    }
    if dipakai > 0 { bagian.push(t!("{0} in use", dipakai)); }
    if terkunci > 0 { bagian.push(t!("{0} blocked by macOS", terkunci)); }
    if bagian.is_empty() {
        return if selesai { t!("Nothing to clean") } else { Teks::kunci(grup.ket, vec![]) }.to_string();
    }
    Teks::gabung(bagian, " · ").to_string()
}

fn ringkasan_pilihan(n: usize, ukuran: u64, kerja: Option<Kerja>) -> (Teks, bool) {
    match kerja {
        Some(j) if j != Kerja::Bersihkan => (sebutan(j), false),
        _ if n == 0 => (t!("Nothing selected"), false),
        _ => (t!("{0} selected · {1}", item(n), ukuran_ui(ukuran)), kerja.is_none()),
    }
}

#[cfg(test)]
mod tests {
    use super::{HasilPindai, kondisi, Keadaan, Item, Kategori, Level, t, GRUP, Kerja, N, busur_grup, porsi, rgb, ringkasan_pilihan, status_grup, ukuran_ui};

    #[test]
    fn hasil_kosong_hanya_setelah_pemindaian_selesai() {
        let mut k = Keadaan::default();
        assert_eq!(kondisi(&k), HasilPindai::Belum);
        k.kerja = Some((Kerja::Pindai, t!("Scanning...")));
        assert_eq!(kondisi(&k), HasilPindai::Berjalan);
        k.kerja = None;
        k.hasil = Some((Kerja::Pindai, crate::state::Hasil { gagal: Some(t!("Interrupted")), ..Default::default() }));
        assert_eq!(kondisi(&k), HasilPindai::Gagal);
        k.hasil = None;
        k.sudah_pindai = true;
        assert_eq!(kondisi(&k), HasilPindai::Kosong);
        let mut i = Item::baru(Kategori::Cache, "/demo/cache".into(), Level::Aman, "");
        i.dipakai = Some(t!("In use"));
        k.items.insert(1, i.clone());
        assert_eq!(kondisi(&k), HasilPindai::Dipakai);
        i.dipakai = None;
        k.items.insert(2, i.clone());
        assert_eq!(kondisi(&k), HasilPindai::Ada);
        i.terkunci = true;
        i.level = Level::Catatan;
        k.items.insert(3, i);
        assert_eq!(kondisi(&k), HasilPindai::Terbatas);
        k.items.get_mut(&3).unwrap().diabaikan = true;
        assert_eq!(kondisi(&k), HasilPindai::Ada);
    }

    #[test]
    fn legenda_dan_busur_mengikuti_ukuran_pilihan() {
        let mut ukuran = [0.; N + 1];
        let mut sorot = [0.; N];
        assert!(busur_grup(&ukuran, &sorot).is_empty());
        ukuran[0] = 75.;
        ukuran[2] = 25.;
        ukuran[N] = 1.;
        sorot[1] = 1.;
        let biasa = busur_grup(&ukuran, &sorot);
        assert_eq!(biasa.len(), 2);
        assert_eq!(biasa[0], (0., 0.75, rgb(GRUP[0].warna), 8.));
        assert_eq!(biasa[1], (0.75, 1., rgb(GRUP[2].warna), 8.));
        sorot[1] = 0.;
        sorot[2] = 1.;
        let aktif = busur_grup(&ukuran, &sorot);
        assert!(aktif[0].2.a < aktif[1].2.a);
        assert_eq!(aktif[1], (0.75, 1., rgb(GRUP[2].warna), 11.));
        assert_eq!(porsi(25, 100), "25%");
        assert_eq!(porsi(1, 1000), "<1%");
        assert_eq!(porsi(999, 1000), ">99%");
        assert_eq!(porsi(1, 1), "100%");
    }

    #[test]
    fn bilah_mengikuti_pilihan_dan_pekerjaan() {
        let (teks, aktif) = ringkasan_pilihan(2, 1 << 30, None);
        assert!(aktif);
        assert_eq!(teks.to_string(), format!("2 items selected · {}", ukuran_ui(1 << 30)));
        for kerja in [Kerja::Pindai, Kerja::Bersihkan] {
            assert!(!ringkasan_pilihan(2, 1 << 30, Some(kerja)).1);
        }
        let (teks, aktif) = ringkasan_pilihan(0, 0, None);
        assert!(!aktif);
        assert_eq!(teks.to_string(), "Nothing selected");
    }

    #[test]
    fn status_tidak_menyembunyikan_hambatan() {
        assert_eq!(status_grup(&GRUP[0], 0, 0, 0, 0, 2, true), "2 blocked by macOS");
        let s = status_grup(&GRUP[0], 2, 0, 1, 3, 1, true);
        assert!(s.contains("safe to select") && s.contains("in use") && s.contains("blocked"));
    }
}
