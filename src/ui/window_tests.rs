//! Uji jendela tanpa layar: klik dan pintasan tiruan pada `Jendela` sungguhan, di HOME sementara.
use super::*;
use crate::quarantine::Isi;
use crate::state::IsiKarantina;
use core::prelude::v1::test; // bukan `gpui::test`
use std::fs;

const SHIFT: Modifiers = Modifiers { control: false, alt: false, shift: true, platform: false, function: false };
const CMD: Modifiers = Modifiers { platform: true, shift: false, ..SHIFT };
const CMD_SHIFT: Modifiers = Modifiers { platform: true, ..SHIFT };

struct Uji {
    cx: VisualTestContext,
    /// Lemah, supaya jendela yang ditutup benar-benar dilepas.
    v: WeakEntity<Jendela>,
    home: PathBuf,
    _t: tempfile::TempDir,
}

impl Uji {
    /// Profil yang sudah melewati layar sambutan.
    fn baru() -> Self {
        Self::profil(|home| {
            let setelan = Config::muat_dari(home).unwrap().setelan;
            setelan.sambutan_selesai().unwrap();
            setelan.ringkasan_selesai().unwrap();
        })
    }

    fn profil(siapkan: impl FnOnce(&std::path::Path)) -> Self {
        let t = tempfile::tempdir().unwrap();
        let home = fs::canonicalize(t.path()).unwrap();
        siapkan(&home);
        let mut cfg = Config::muat_dari(&home).unwrap();
        assert!(!cfg.mac_asli);
        (cfg.folder_aplikasi, cfg.path_perintah) = (vec![], vec![]);
        let pusat = Pusat::baru(cfg);
        let mut cx = TestAppContext::single();
        cx.update(umum);
        let (v, cx) = cx.add_window_view(|w, cx| Jendela::baru(pusat, w, cx));
        // milik sendiri: konteks dari `add_window_view` dibebaskan saat `quit`
        let cx = VisualTestContext::from_window(cx.window_handle(), cx);
        let mut u = Self { cx, v: v.downgrade(), home, _t: t };
        u.tunggu();
        u
    }

    /// Tunggu pekerjaan latar, lalu gambar ulang.
    fn tunggu(&mut self) {
        let pusat = self.baca(|s| s.pusat.clone());
        for _ in 0..600 {
            if pusat.diam() { break; }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(pusat.diam());
        self.ubah(|s, cx| s.sinkron(cx));
    }

    fn v(&self) -> Entity<Jendela> {
        self.v.upgrade().expect("jendela masih terbuka")
    }

    fn baca<R>(&self, f: impl FnOnce(&Jendela) -> R) -> R {
        let v = self.v();
        self.cx.read(|cx| f(v.read(cx)))
    }

    fn ubah(&mut self, f: impl FnOnce(&mut Jendela, &mut Context<Jendela>)) {
        let v = self.v();
        self.cx.update(|_, cx| v.update(cx, f));
        self.cx.run_until_parked();
    }

    fn keadaan(&mut self, f: impl FnOnce(&mut Keadaan)) {
        self.ubah(|s, cx| {
            {
                let mut k = s.pusat.lihat();
                f(&mut k);
                k.versi += 1;
            }
            s.sinkron(cx);
        });
    }

    /// Isi hasil pindai dengan file sungguhan di HOME sementara: (id, kategori, level, nama, ukuran, jenis).
    fn items(&mut self, isi: &[(Id, Kategori, Level, &str, u64, &str)]) {
        let home = self.home.clone();
        self.keadaan(|k| {
            k.items = isi.iter().map(|&(id, kategori, level, nama, ukuran, jenis)| {
                let path = home.join(nama);
                fs::write(&path, "x").unwrap();
                let mut i = Item::baru(kategori, path, level, "uji");
                (i.ukuran, i.jenis) = (ukuran, jenis.into());
                (id, i)
            }).collect();
        });
    }

    fn stash(&mut self, isi: &[(&str, &str)]) {
        let sesi = self.home.join("stash/20261224-205441-1");
        self.keadaan(|k| {
            k.karantina = isi.iter().map(|&(nama, jenis)| IsiKarantina {
                sesi: sesi.clone(),
                isi: Isi { asal: PathBuf::from("/asal").join(nama), karantina: sesi.join(nama), ukuran: 1, terhapus_sebagian: false, jenis: String::new(), alasan: String::new(), berisiko: false },
                jenis: jenis.into(),
            }).collect();
        });
    }

    fn buka(&mut self, l: Layar) {
        self.ubah(|s, cx| s.buka(l, cx));
        self.tunggu();
    }

    /// Klik nama barisnya, bukan kotaknya. Tombol di ujung kanan tidak ikut kena.
    fn klik(&mut self, baris: &'static str, tombol: Modifiers) {
        let b = self.cx.debug_bounds(baris).unwrap_or_else(|| panic!("{baris} tidak tampil"));
        self.cx.simulate_click(point(b.left() + px(60.), b.center().y), tombol);
    }

    /// Tekan lalu lepas. GPUI baru menganggap Return sebagai klik saat tombolnya dilepas.
    fn tekan(&mut self, tombol: &str) {
        for t in tombol.split(' ') {
            self.cx.simulate_keystrokes(t);
            self.cx.simulate_event(KeyUpEvent { keystroke: Keystroke::parse(t).unwrap() });
        }
    }

    fn dipilih(&self) -> Vec<Id> {
        let mut d: Vec<_> = self.baca(|s| s.dipilih.iter().copied().collect());
        d.sort();
        d
    }

    /// Yang ditanyakan macOS untuk meredupkan item menu.
    fn tersedia(&mut self, aksi: &dyn Action) -> bool {
        self.cx.update(|w, cx| { w.draw(cx).clear(); w.is_action_available(aksi, cx) })
    }

    /// Item di halaman ini. `debug_bounds` tidak bisa dipakai: GPUI tidak melupakan baris yang hilang.
    fn tampil(&self) -> Vec<Id> {
        self.baca(|s| s.pusat.lihat().items.iter().filter(|(id, i)| s.tampil(**id, i)).map(|(id, _)| *id).collect())
    }
}

impl Drop for Uji {
    fn drop(&mut self) {
        if !std::thread::panicking() { self.cx.quit(); }
    }
}

fn besar(u: &mut Uji) {
    use Kategori::Besar;
    u.items(&[
        (1, Besar, Level::Tinjau, "a.iso", 50, ""), (2, Besar, Level::Tinjau, "b.zip", 40, ""),
        (3, Besar, Level::Tinjau, "c.iso", 30, ""), (4, Besar, Level::Catatan, "d.iso", 20, ""),
        (5, Besar, Level::Tinjau, "e.iso", 10, ""),
    ]);
    u.keadaan(|k| k.besar = Pencarian::Selesai);
    u.buka(Layar::Besar);
}

fn cari(u: &mut Uji, teks: &str) {
    let v = u.v();
    u.cx.update(|w, cx| v.read(cx).fokus_cari.focus(w));
    u.cx.simulate_input(teks);
}

#[test]
fn klik_shift_dan_command_di_big_files() {
    let mut u = Uji::baru();
    besar(&mut u);
    u.klik("baris:a.iso", Modifiers::default());
    assert_eq!(u.dipilih(), [1]);
    u.klik("baris:e.iso", SHIFT);
    assert_eq!(u.dipilih(), [1, 2, 3, 5]); // yang tidak bisa dipilih dilewati
    u.klik("baris:b.zip", SHIFT);
    assert_eq!(u.dipilih(), [1, 2]);
    u.klik("baris:e.iso", CMD);
    assert_eq!(u.dipilih(), [1, 2, 5]);
    u.klik("baris:c.iso", CMD_SHIFT);
    assert_eq!(u.dipilih(), [1, 2, 3, 5]);
    u.klik("baris:d.iso", CMD);
    assert_eq!(u.dipilih(), [1, 2, 3, 5]);
}

#[test]
fn filter_menyimpan_pilihan_tersembunyi_sampai_yang_terakhir_dilepas() {
    let mut u = Uji::baru();
    besar(&mut u);
    u.klik("baris:a.iso", Modifiers::default());
    u.klik("baris:e.iso", SHIFT);
    cari(&mut u, "iso");
    assert_eq!(u.baca(|s| s.filter().input.query.clone()), "iso");
    assert_eq!(u.tampil(), [1, 3, 4, 5]);
    assert_eq!(u.baca(|s| s.cakupan().to_string()), "1 selected item is hidden and won’t be processed.");
    // rentang di hasil filter tidak menyentuh yang tersembunyi
    u.klik("baris:c.iso", SHIFT);
    assert_eq!(u.dipilih(), [1, 2, 3]);
    for x in ["baris:a.iso", "baris:c.iso"] { u.klik(x, CMD); }
    assert_eq!(u.dipilih(), [2]);
    u.cx.simulate_keystrokes("escape"); // fokusnya di baris, jadi filternya tetap
    assert_eq!(u.baca(|s| s.layar), Layar::Besar);
    u.ubah(|s, cx| { *s.filter_mut() = Default::default(); s.hasil_berubah(cx); });
    u.klik("baris:b.zip", CMD);
    assert_eq!(u.dipilih(), [] as [Id; 0]);
}

#[test]
fn rentang_developer_hanya_mengubah_item_aman() {
    let mut u = Uji::baru();
    let [a, b, c] = u.baca(|s| [0, 1, 2].map(|j| s.jenis[j].clone()));
    let nama = |j: &str| -> &'static str { format!("jenis:{j}").leak() };
    use Kategori::Dev;
    u.items(&[(1, Dev, Level::Aman, "a1", 50, &a), (2, Dev, Level::Tinjau, "a2", 1, &a), (3, Dev, Level::Aman, "b1", 40, &b), (4, Dev, Level::Aman, "c1", 30, &c)]);
    u.ubah(|s, cx| { s.dipilih.clear(); s.pilihan_berubah(cx); });
    u.buka(Layar::Developer);
    u.klik(nama(&a), CMD);
    assert_eq!(u.dipilih(), [1]);
    u.klik(nama(&c), SHIFT);
    assert_eq!(u.dipilih(), [1, 3, 4]);
    u.klik(nama(&b), SHIFT);
    assert_eq!(u.dipilih(), [1, 3]);
    assert_eq!(u.baca(|s| s.layar), Layar::Developer);
    u.klik(nama(&a), Modifiers::default());
    assert_eq!(u.baca(|s| s.layar), Layar::Jenis(0));
}

#[test]
fn rentang_stash_melewati_kelompok_tertutup() {
    let mut u = Uji::baru();
    u.stash(&[("a", "Satu"), ("b1", "Dua"), ("b2", "Dua"), ("c", "Tiga")]);
    u.buka(Layar::Karantina);
    let pilih = |u: &Uji| {
        let mut d: Vec<_> = u.baca(|s| s.pilih_karantina.iter().map(|p| nama(p)).collect());
        d.sort();
        d
    };
    assert!(u.cx.debug_bounds("baris:b1").is_none());
    u.klik("baris:a", Modifiers::default());
    u.klik("baris:c", SHIFT);
    assert_eq!(pilih(&u), ["a", "c"]);
}

#[test]
fn rentang_apps_hanya_di_tab_removed() {
    let mut u = Uji::baru();
    let home = u.home.clone();
    u.keadaan(|k| k.aplikasi = Some(["Satu", "Dua", "Tiga"].iter().zip([30, 20, 10]).map(|(n, ukuran)| {
        let data = home.join(n);
        fs::write(&data, "x").unwrap();
        Aplikasi { nama: n.to_string(), path: format!("/Applications/{n}.app").into(), data: vec![(data, ukuran)], bekas: true, terukur: true, ..Default::default() }
    }).collect()));
    u.ubah(|s, cx| { s.lihat_bekas = true; s.buka(Layar::Aplikasi, cx); });
    u.klik("baris:Satu", CMD);
    u.klik("baris:Tiga", SHIFT);
    assert_eq!(u.baca(|s| s.pilih_bekas.len()), 3);
    u.klik("baris:Dua", CMD);
    assert_eq!(u.baca(|s| s.pilih_bekas.len()), 2);
    assert!(u.baca(|s| s.aplikasi_terbuka.is_none()));
}

#[test]
fn pintasan_halaman_tetap_bekerja_setelah_fokusnya_hilang() {
    let mut u = Uji::baru();
    besar(&mut u);
    u.klik("baris:a.iso", Modifiers::default()); // baris yang difokus hilang bersama halamannya
    u.ubah(|s, cx| s.buka(Layar::Utama, cx));
    for (n, m) in MENU.iter().enumerate() {
        u.cx.simulate_keystrokes(&format!("cmd-{}", n + 1));
        assert_eq!(u.baca(|s| s.layar), m.0);
        u.tunggu();
    }
    u.cx.simulate_keystrokes("cmd-1 cmd-,");
    assert_eq!(u.baca(|s| s.layar), Layar::Setelan);
}

#[test]
fn cari_hanya_tersedia_di_halaman_berfilter() {
    let mut u = Uji::baru();
    assert!(!u.tersedia(&menu::Cari));
    u.cx.simulate_keystrokes("cmd-f");
    let v = u.v();
    assert!(!u.cx.update(|w, cx| v.read(cx).fokus_cari.is_focused(w)));
    besar(&mut u);
    assert!(u.tersedia(&menu::Cari));
    cari(&mut u, "zip");
    u.cx.simulate_keystrokes("cmd-f"); // teks lama terpilih, jadi langsung diganti
    u.cx.simulate_input("iso");
    assert_eq!(u.baca(|s| s.filter().input.query.clone()), "iso");
    // kolom pencarian Apps tidak ikut terfokus
    u.cx.simulate_keystrokes("cmd-3");
    u.cx.simulate_input("x");
    assert_eq!(u.baca(|s| s.filter().input.query.clone()), "");
}

#[test]
fn pindai_lagi_menunggu_pekerjaan_dan_dialog() {
    let mut u = Uji::baru();
    besar(&mut u);
    let sebelum = u.baca(|s| s.pusat.lihat().versi);
    u.ubah(|s, cx| s.buka_dialog(Dialog::HapusRiwayat, cx));
    assert!(!u.tersedia(&menu::PindaiLagi) && !u.tersedia(&menu::KeHalaman(0)));
    u.cx.simulate_keystrokes("cmd-r cmd-1");
    assert_eq!(u.baca(|s| (s.layar, s.pusat.lihat().versi)), (Layar::Besar, sebelum));
    u.cx.simulate_keystrokes("escape");
    u.keadaan(|k| k.kerja = Some((Kerja::Bersihkan, "".into())));
    assert!(!u.tersedia(&menu::PindaiLagi) && u.tersedia(&menu::KeHalaman(0)));
    u.keadaan(|k| k.kerja = None);
    u.items(&[(7, Kategori::Cache, Level::Aman, "lama", 1, "")]);
    u.cx.simulate_keystrokes("cmd-r");
    u.tunggu();
    // hasil lama diganti hasil pindai HOME sementara, dan halamannya tetap
    assert!(u.baca(|s| !s.pusat.lihat().items.contains_key(&7) && s.layar == Layar::Besar));
}

#[test]
fn escape_kembali_dari_baris_yang_diklik() {
    let mut u = Uji::baru();
    let a = u.baca(|s| s.jenis[0].clone());
    u.items(&[(1, Kategori::Dev, Level::Aman, "a1", 50, &a)]);
    u.buka(Layar::Developer);
    u.klik(format!("jenis:{a}").leak(), Modifiers::default());
    assert_eq!(u.baca(|s| s.layar), Layar::Jenis(0));
    u.cx.simulate_keystrokes("escape");
    assert_eq!(u.baca(|s| s.layar), Layar::Developer);
}

#[test]
fn pilih_semua_hanya_menambah_item_aman_yang_tampak() {
    let mut u = Uji::baru();
    let a = u.baca(|s| s.jenis[0].clone());
    use Kategori::{Besar, Cache, Dev};
    u.items(&[(1, Dev, Level::Aman, "a1", 50, &a), (2, Dev, Level::Tinjau, "a2", 9, &a), (3, Cache, Level::Aman, "c", 5, ""),
        (4, Besar, Level::Tinjau, "x.iso", 90, ""), (5, Dev, Level::Catatan, "a3", 9, &a)]);
    let kosongkan = |u: &mut Uji| u.ubah(|s, cx| { s.dipilih.clear(); s.pilihan_berubah(cx); });
    kosongkan(&mut u);
    u.cx.simulate_keystrokes("cmd-a"); // Overview: semua grup
    assert_eq!(u.dipilih(), [1, 3]);
    kosongkan(&mut u);
    u.buka(Layar::Jenis(0));
    u.klik("baris:a2", Modifiers::default());
    u.cx.simulate_keystrokes("cmd-a");
    assert_eq!(u.dipilih(), [1, 2]); // yang dipilih sendiri tetap
    // Big files hanya berisi yang perlu ditinjau
    u.keadaan(|k| k.besar = Pencarian::Selesai);
    u.buka(Layar::Besar);
    u.cx.simulate_keystrokes("cmd-a");
    assert_eq!(u.dipilih(), [1, 2]);
    assert!(u.baca(|s| s.pemberitahuan.is_some()));
    u.buka(Layar::Riwayat);
    assert!(!u.tersedia(&menu::PilihSemua));
}

#[test]
fn pilih_semua_di_kolom_cari_memilih_teksnya() {
    let mut u = Uji::baru();
    besar(&mut u);
    cari(&mut u, "iso");
    u.cx.simulate_keystrokes("cmd-a");
    u.cx.simulate_input("zip");
    assert_eq!(u.baca(|s| s.filter().input.query.clone()), "zip");
    assert!(u.dipilih().is_empty() && u.baca(|s| s.pemberitahuan.is_none()));
}

#[test]
fn pilih_semua_di_stash_dan_apps() {
    let mut u = Uji::baru();
    u.stash(&[("a", "Satu"), ("b1", "Dua"), ("b2", "Dua")]);
    u.buka(Layar::Karantina);
    u.cx.simulate_keystrokes("cmd-a");
    assert_eq!(u.baca(|s| s.pilih_karantina.len()), 3); // sama dengan tombol Select all
    let app = |n: &str, catatan| Aplikasi { nama: n.into(), path: format!("/Applications/{n}.app").into(), data: vec![("/x".into(), 1)], bekas: true, terukur: true, catatan, ..Default::default() };
    u.keadaan(|k| k.aplikasi = Some(vec![app("Satu", None), app("Dua", Some(t!("Review")))]));
    u.buka(Layar::Aplikasi);
    assert!(!u.tersedia(&menu::PilihSemua)); // tab Installed tidak punya pilihan
    u.ubah(|s, cx| { s.lihat_bekas = true; cx.notify(); });
    u.cx.simulate_keystrokes("cmd-a");
    assert_eq!(u.baca(|s| s.pilih_bekas.iter().map(|p| nama(p)).collect::<Vec<_>>()), ["Satu.app"]);
}

#[test]
fn tampilkan_di_finder_mengikuti_baris_yang_difokus() {
    let mut u = Uji::baru();
    besar(&mut u);
    assert!(!u.tersedia(&menu::TampilkanDiFinder));
    u.klik("baris:a.iso", Modifiers::default());
    assert!(u.tersedia(&menu::TampilkanDiFinder));
    fs::remove_file(u.home.join("a.iso")).unwrap();
    u.cx.simulate_keystrokes("cmd-enter");
    assert_eq!(u.baca(|s| s.pemberitahuan.as_ref().map(|k| k.teks.to_string())).as_deref(), Some("~/a.iso is no longer there."));
    assert_eq!(u.dipilih(), [1]); // tidak ikut mencentang barisnya
}

#[test]
fn urungkan_exclude_kecuali_selagi_mengetik() {
    let mut u = Uji::baru();
    besar(&mut u);
    let path = u.home.join("a.iso");
    assert!(!u.tersedia(&menu::Urungkan));
    u.klik("baris:a.iso", Modifiers::default());
    u.ubah(|s, cx| s.kecualikan("a.iso", &[path], cx));
    u.tunggu();
    let daftar = |u: &Uji| u.baca(|s| s.pusat.cfg.kecuali.daftar().len());
    assert!(daftar(&u) == 1 && u.dipilih().is_empty());
    cari(&mut u, "iso");
    u.cx.simulate_keystrokes("cmd-z");
    assert_eq!(daftar(&u), 1);
    u.cx.simulate_keystrokes("enter cmd-z"); // Return keluar dari kolom pencarian
    u.tunggu();
    assert!(daftar(&u) == 0 && !u.tersedia(&menu::Urungkan));
    assert_eq!(u.dipilih(), [1]); // centangnya ikut kembali
}

#[test]
fn ukuran_jendela_disimpan_setelah_jeda_dan_saat_keluar() {
    let mut u = Uji::baru();
    let file = u.home.join(crate::channel::DATA_DIR).join("window.json");
    let lebar = |f: &PathBuf| serde_json::from_slice::<serde_json::Value>(&fs::read(f).unwrap()).unwrap()["width"].as_f64();
    let _ = fs::remove_file(&file);
    u.cx.simulate_resize(size(px(1000.), px(600.)));
    u.cx.run_until_parked();
    assert!(!file.exists()); // masih digeser
    u.cx.executor().advance_clock(Duration::from_millis(600));
    u.cx.run_until_parked();
    assert_eq!(lebar(&file), Some(1000.));
    u.cx.simulate_resize(size(px(1100.), px(600.)));
    u.cx.update(|w, _| w.remove_window()); // ditutup sebelum jedanya habis
    u.cx.run_until_parked();
    assert_eq!(lebar(&file), Some(1100.));
}

/// Yang akan terjadi jika aplikasinya dibuka lagi.
fn disambut_lagi(u: &Uji) -> bool {
    Config::muat_dari(&u.home).unwrap().setelan.perlu_sambutan()
}

fn sudah_pindai(u: &Uji) -> bool {
    u.baca(|s| s.pusat.lihat().sudah_pindai)
}

#[test]
fn sambutan_menahan_pindai_sampai_dimulai() {
    let mut u = Uji::profil(|_| {});
    assert!(u.baca(|s| s.sambutan) && !sudah_pindai(&u) && disambut_lagi(&u));
    for aksi in [&menu::PindaiLagi as &dyn Action, &menu::BukaSetelan, &menu::KeHalaman(3), &menu::PilihSemua] {
        assert!(!u.tersedia(aksi));
    }
    u.cx.simulate_keystrokes("cmd-r cmd-4");
    u.tunggu();
    assert!(u.baca(|s| s.sambutan && s.layar == Layar::Utama) && !sudah_pindai(&u));
    let b = u.cx.debug_bounds("mulai-sambutan").unwrap();
    u.cx.simulate_click(b.center(), Modifiers::default());
    u.tunggu();
    assert!(!u.baca(|s| s.sambutan) && sudah_pindai(&u) && !disambut_lagi(&u));
    assert!(u.baca(|s| matches!(s.dialog, Some(Dialog::PindaiPertama(_)))));
    u.tekan("tab enter");
    assert!(!Config::muat_dari(&u.home).unwrap().setelan.perlu_ringkasan());
    u.cx.simulate_keystrokes("cmd-4"); // fokusnya kembali ke jendela
    assert_eq!(u.baca(|s| s.layar), Layar::Besar);
}

#[test]
fn sambutan_dilewati_tanpa_memindai() {
    for tombol in ["escape", "tab tab enter", "shift-tab enter", "tab tab tab tab tab enter"] {
        let mut u = Uji::profil(|_| {});
        u.tekan(tombol);
        u.tunggu();
        assert!(!u.baca(|s| s.sambutan) && !sudah_pindai(&u) && !disambut_lagi(&u), "{tombol}");
        assert!(u.tersedia(&menu::PindaiLagi));
    }
    let mut u = Uji::profil(|_| {});
    let b = u.cx.debug_bounds("lewati-sambutan").unwrap();
    u.cx.simulate_click(b.center(), Modifiers::default());
    assert!(!u.baca(|s| s.sambutan) && !sudah_pindai(&u) && !disambut_lagi(&u));
    let mut u = Uji::profil(|_| {});
    u.tekan("enter"); // tombol utamanya sudah difokus
    u.tunggu();
    assert!(sudah_pindai(&u));
}

#[test]
fn sambutan_tetap_bisa_dilewati_jika_gagal_disimpan() {
    let mut u = Uji::profil(|home| fs::create_dir_all(home.join(crate::channel::DATA_DIR).join("settings.tmp")).unwrap());
    u.tekan("enter");
    u.tunggu();
    assert!(!u.baca(|s| s.sambutan) && sudah_pindai(&u) && disambut_lagi(&u));
    assert!(u.baca(|s| s.pemberitahuan.as_ref().is_some_and(|k| k.teks.to_string().starts_with("could not save the setting"))));
}

#[test]
fn sambutan_muat_di_jendela_terkecil() {
    let mut u = Uji::profil(|_| {});
    u.cx.simulate_resize(size(px(window_state::TERKECIL.0), px(window_state::TERKECIL.1)));
    u.cx.update(|w, cx| w.draw(cx).clear());
    let b = u.cx.debug_bounds("mulai-sambutan").unwrap();
    assert!(f32::from(b.bottom()) < window_state::TERKECIL.1 - 16., "{b:?}");
}

#[test]
fn lokasi_proyek_terdeteksi_dan_diganti_sebelum_pindai() {
    let mut u = Uji::profil(|home| fs::create_dir(home.join("Projects")).unwrap());
    assert!(u.baca(|s| !s.folder_ada.is_empty() && s.pusat.cfg.proyek.kini().dev_roots == [u.home.join("Projects")]));
    let v = u.v();
    u.tekan("tab");
    assert!(u.cx.update(|w, cx| v.read(cx).fokus_folder.is_focused(w)));
    let baru = u.home.join("Kode Saya");
    fs::create_dir(&baru).unwrap();
    u.ubah(|s, cx| s.atur_folder(&[&baru], cx));
    assert!(u.baca(|s| s.sambutan && s.galat_folder.is_none()) && !sudah_pindai(&u));
    assert_eq!(Config::muat_dari(&u.home).unwrap().proyek.kini().dev_roots, [baru]);
    u.tekan("escape");
    assert!(!sudah_pindai(&u));
    u.tekan("cmd-,");
    assert!(u.cx.debug_bounds("pilih-folder").is_some());
    let reset = u.cx.debug_bounds("folder-asal").unwrap();
    u.cx.simulate_click(reset.center(), Modifiers::default());
    u.tunggu();
    assert_eq!(Config::muat_dari(&u.home).unwrap().proyek.kini().dev_roots, [u.home.join("Projects")]);
    assert!(!sudah_pindai(&u));
}

#[test]
fn folder_gagal_tidak_mengubah_pilihan_atau_memulai_scan() {
    let mut u = Uji::profil(|_| {});
    assert!(u.baca(|s| s.folder_ada.is_empty()));
    let awal = u.baca(|s| s.pusat.cfg.proyek.kini().dev_roots[0].clone());
    for folder in [u.home.join("hilang"), u.home.clone(), u.home.join("Library")] {
        if folder.ends_with("Library") { fs::create_dir_all(&folder).unwrap(); }
        u.ubah(|s, cx| s.atur_folder(&[&folder], cx));
        assert!(u.baca(|s| s.galat_folder.is_some() && s.pusat.cfg.proyek.kini().dev_roots[0] == awal));
        assert!(!sudah_pindai(&u));
    }
    u.cx.simulate_resize(size(px(window_state::TERKECIL.0), px(window_state::TERKECIL.1)));
    u.cx.update(|w, cx| w.draw(cx).clear());
    let b = u.cx.debug_bounds("mulai-sambutan").unwrap();
    assert!(f32::from(b.bottom()) < window_state::TERKECIL.1 - 8., "{b:?}");
}

#[test]
fn ganti_folder_membuang_sasaran_lama_dan_memindai_ulang() {
    let mut u = Uji::baru();
    let baru = u.home.join("Code");
    fs::create_dir(&baru).unwrap();
    u.items(&[(777, Kategori::Dev, Level::Aman, "lama", 200, "Rust")]);
    u.keadaan(|k| k.besar = Pencarian::Berjalan { lagi: false });
    u.ubah(|s, cx| s.atur_folder(&[&baru], cx));
    assert!(u.baca(|s| s.galat_folder.is_some() && s.dipilih.contains(&777)));
    u.keadaan(|k| k.besar = Pencarian::Belum);
    u.ubah(|s, cx| s.atur_folder(&[&baru], cx));
    u.tunggu();
    assert!(sudah_pindai(&u));
    assert!(u.baca(|s| s.galat_folder.is_none() && !s.dipilih.contains(&777) && !s.pusat.lihat().items.contains_key(&777)));
    assert!(u.home.join("lama").exists());
}

fn klik_proyek(u: &mut Uji, id: &'static str) {
    u.cx.update(|w, cx| w.draw(cx).clear());
    let b = u.cx.debug_bounds(id).unwrap_or_else(|| panic!("{id} tidak tampil"));
    u.cx.simulate_click(b.center(), Modifiers::default());
    u.cx.run_until_parked();
}

#[test]
fn proyek_sambutan_simpan_batal_dan_edit_di_settings() {
    let mut u = Uji::profil(|home| {
        for nama in ["Alpha", "Beta", ".hidden"] {
            fs::create_dir_all(home.join("Development").join(nama)).unwrap();
        }
    });
    u.cx.simulate_resize(size(px(800.), px(480.)));
    u.tekan("tab tab enter");
    assert!(u.baca(|s| s.editor_proyek.is_some()));
    assert!(!u.tersedia(&menu::PindaiLagi));
    klik_proyek(&mut u, "proyek-aktif-0");
    u.tekan("escape");
    assert!(u.baca(|s| s.editor_proyek.is_none() && !s.pusat.cfg.proyek.file().exists()));
    klik_proyek(&mut u, "atur-proyek");
    klik_proyek(&mut u, "proyek-aktif-0");
    klik_proyek(&mut u, "proyek-lindung-1");
    klik_proyek(&mut u, "simpan-proyek");
    assert!(u.baca(|s| s.sambutan && s.editor_proyek.is_none()) && !sudah_pindai(&u));
    let proyek = Config::muat_dari(&u.home).unwrap().proyek.kini();
    let (a, b) = (u.home.join("Development/Alpha"), u.home.join("Development/Beta"));
    assert_eq!(proyek.aktif, [a.clone()]);
    assert!(proyek.boleh_build(&a) && proyek.dilindungi.contains(&b) && !proyek.boleh_build(&b));
    u.tekan("escape");
    u.buka(Layar::Setelan);
    klik_proyek(&mut u, "atur-proyek");
    klik_proyek(&mut u, "proyek-biasa-0");
    klik_proyek(&mut u, "simpan-proyek");
    let proyek = Config::muat_dari(&u.home).unwrap().proyek.kini();
    assert!(proyek.aktif.is_empty() && proyek.diketahui);
    assert_eq!(proyek.dilindungi, [b]);
    assert!(!sudah_pindai(&u));
}

#[test]
fn editor_mempertahankan_config_dan_memindai_ulang_setelah_simpan() {
    let isi = "# aturan manual\ndev_root = \"~/Projects\"\nprotected = [\"Alpha\"]\n";
    let mut u = Uji::profil(|home| {
        for nama in ["Alpha", "Beta"] { fs::create_dir_all(home.join("Projects").join(nama)).unwrap(); }
        let profil = home.join(crate::channel::DATA_DIR);
        fs::create_dir_all(&profil).unwrap();
        fs::write(profil.join("config.toml"), isi).unwrap();
        let setelan = Config::muat_dari(home).unwrap().setelan;
        setelan.sambutan_selesai().unwrap();
        setelan.ringkasan_selesai().unwrap();
    });
    u.items(&[(991, Kategori::Dev, Level::Aman, "lama", 555, "Rust")]);
    u.buka(Layar::Setelan);
    klik_proyek(&mut u, "atur-proyek");
    klik_proyek(&mut u, "proyek-aktif-0");
    klik_proyek(&mut u, "proyek-aktif-1");
    klik_proyek(&mut u, "simpan-proyek");
    u.tunggu();
    let proyek = Config::muat_dari(&u.home).unwrap().proyek.kini();
    assert_eq!(proyek.aktif, [u.home.join("Projects/Beta")]);
    assert!(proyek.dilindungi.contains(&u.home.join("Projects/Alpha")));
    assert_eq!(fs::read_to_string(u.home.join(crate::channel::DATA_DIR).join("config.toml")).unwrap(), isi);
    assert!(sudah_pindai(&u) && !u.dipilih().contains(&991));
}

#[test]
fn editor_tetap_terbuka_saat_proyek_hilang() {
    let mut u = Uji::profil(|home| fs::create_dir_all(home.join("Projects/Alpha")).unwrap());
    klik_proyek(&mut u, "atur-proyek");
    klik_proyek(&mut u, "proyek-aktif-0");
    fs::rename(u.home.join("Projects/Alpha"), u.home.join("Projects/Beta")).unwrap();
    klik_proyek(&mut u, "simpan-proyek");
    assert!(u.baca(|s| s.editor_proyek.is_some() && !s.pusat.cfg.proyek.file().exists()));
    u.tekan("escape");
    assert!(u.baca(|s| s.sambutan && s.editor_proyek.is_none()));
}

#[test]
fn izin_disk_menunggu_pekerjaan_dan_hanya_memindai_sekali() {
    let mut u = Uji::baru();
    u.items(&[(7, Kategori::Cache, Level::Catatan, "tertutup", 1, "")]);
    u.keadaan(|k| k.items.get_mut(&7).unwrap().terkunci = true);
    u.buka(Layar::Setelan);
    u.klik("izin-disk", Modifiers::default());
    assert!(u.baca(|s| s.menunggu_izin == Some(Izin::Disk)));
    u.keadaan(|k| k.kerja = Some((Kerja::Bersihkan, "".into())));
    u.ubah(|s, cx| s.kembali_izin(cx));
    assert!(u.baca(|s| s.ulang_izin == Some(Izin::Disk) && s.pusat.lihat().items[&7].terkunci));
    u.keadaan(|k| k.kerja = None);
    u.tunggu();
    assert!(u.baca(|s| s.ulang_izin.is_none() && !s.pusat.lihat().items.contains_key(&7)));
    u.items(&[(8, Kategori::Cache, Level::Aman, "baru", 1, "")]);
    u.ubah(|s, cx| s.kembali_izin(cx));
    u.tunggu();
    assert!(u.baca(|s| s.pusat.lihat().items.contains_key(&8)));
}

#[test]
fn izin_finder_memuat_ulang_trash_tanpa_menghapus_atau_memindai_disk() {
    let mut u = Uji::profil(|home| fs::create_dir(home.join(".Trash")).unwrap());
    u.tekan("escape");
    let file = u.home.join(".Trash/contoh");
    fs::write(&file, "isi").unwrap();
    u.keadaan(|k| k.sampah = Some(Err(Galat::Dilarang)));
    u.buka(Layar::Setelan);
    u.klik("izin-finder", Modifiers::default());
    assert!(u.baca(|s| s.menunggu_izin == Some(Izin::Finder)));
    u.ubah(|s, cx| s.kembali_izin(cx));
    u.tunggu();
    assert!(u.baca(|s| matches!(&s.pusat.lihat().sampah, Some(Ok(isi)) if isi.len() == 1)));
    assert!(!sudah_pindai(&u) && file.exists());
}

#[test]
fn ringkasan_setelah_skip_menunggu_hasil_dan_hanya_muncul_sekali() {
    use crate::projects::Tanda;
    let mut u = Uji::profil(|home| {
        for nama in ["Alpha", "Beta"] {
            fs::create_dir_all(home.join("Development").join(nama)).unwrap();
        }
    });
    u.cx.simulate_resize(size(px(800.), px(480.)));
    u.tekan("escape");
    let root = u.home.join("Development");
    u.baca(|s| s.pusat.cfg.proyek.tandai(&[
        (root.join("Alpha"), Tanda::Aktif), (root.join("Beta"), Tanda::Dilindungi),
    ])).unwrap();
    u.keadaan(|k| k.kerja = Some((Kerja::Pindai, "".into())));
    let home = u.home.clone();
    u.keadaan(|k| {
        for (id, nama) in [(1, "app"), (2, "app/build")] {
            let mut i = Item::baru(Kategori::Dev, home.join(nama), Level::Tinjau, "");
            i.ukuran = 4096;
            k.items.insert(id, i);
        }
        for n in 0..41 {
            let mut i = Item::baru(Kategori::Cache, home.join(format!("blocked-{}", n % 40)), Level::Catatan, "");
            i.terkunci = true;
            k.items.insert(n + 3, i);
        }
        k.sudah_pindai = true;
    });
    assert!(u.baca(|s| s.dialog.is_none()));
    u.keadaan(|k| k.kerja = None);
    u.baca(|s| {
        let Some(Dialog::PindaiPertama(r)) = &s.dialog else { panic!("ringkasan tidak muncul") };
        assert_eq!((r.jumlah, r.ukuran, r.tertutup.len()), (1, 4096, 40));
        assert_eq!(r.dilindungi, [("~/Development/Alpha".into(), true), ("~/Development/Beta".into(), false)]);
    });
    let b = u.cx.debug_bounds("isi-ringkasan").unwrap();
    assert!(b.size.height <= px(211.) && b.bottom() < px(430.), "{b:?}");
    u.tekan("escape");
    assert!(!Config::muat_dari(&home).unwrap().setelan.perlu_ringkasan());
    u.tekan("cmd-r");
    u.tunggu();
    assert!(u.baca(|s| s.dialog.is_none()));
}

#[test]
fn developer_berganti_mode_tanpa_mengubah_pilihan_atau_mencampur_cache() {
    let mut u = Uji::profil(|home| {
        fs::create_dir(home.join("Development")).unwrap();
        let profil = home.join(crate::channel::DATA_DIR);
        fs::create_dir_all(&profil).unwrap();
        fs::write(profil.join("settings.json"), "{}").unwrap();
    });
    u.cx.simulate_resize(size(px(800.), px(480.)));
    let [a,b] = u.baca(|s| [0,1].map(|j| s.jenis[j].clone()));
    u.items(&[(1, Kategori::Dev, Level::Aman, "a", 40, &a),
        (2, Kategori::Active, Level::Tinjau, "b", 10, &b),
        (3, Kategori::Dev, Level::Aman, "c", 25, &a),
        (4, Kategori::Cache, Level::Aman, "cache", 90, &a)]);
    let root = u.home.join("Development");
    u.keadaan(|k| {
        for (id, i) in &mut k.items {
            if *id != 4 { i.proyek = Some(root.join(if *id == 3 { "two/api" } else { "one/api" })); }
        }
    });
    u.buka(Layar::Developer);
    let toggle = |u: &mut Uji, id| {
        let b = u.cx.debug_bounds(id).unwrap();
        u.cx.simulate_click(b.center(), Modifiers::default());
    };
    toggle(&mut u, "by-project");
    assert_eq!(u.dipilih(), [1,3,4]);
    u.klik("jenis:one/api", CMD);
    assert_eq!(u.dipilih(), [3,4]);
    u.klik("jenis:two/api", SHIFT);
    assert_eq!(u.dipilih(), [1,3]);
    u.klik("jenis:one/api", Modifiers::default());
    assert_eq!(u.tampil(), [1,2]);
    let rekap = u.cx.debug_bounds("rekap-proyek").unwrap();
    assert!(rekap.right() <= px(800.) && rekap.bottom() < px(400.));
    u.tekan("escape");
    u.klik("jenis:Shared caches & SDKs", Modifiers::default());
    assert_eq!(u.tampil(), [4]);
    // GPUI menyimpan debug_bounds dari frame sebelumnya. Periksa sumber tampilan saat ini.
    assert!(u.baca(|s| s.proyek_terbuka().is_none() && s.judul_halaman().to_string() == "Shared caches & SDKs"));
    u.tekan("escape");
    toggle(&mut u, "by-technology");
    assert_eq!(u.dipilih(), [1,3]);
    u.klik(format!("jenis:{a}").leak(), Modifiers::default());
    assert_eq!(u.tampil(), [1,3,4]);
}

#[test]
fn proyek_dengan_dependensi_terlindung_saja_bisa_ditinjau() {
    let mut u = Uji::baru();
    let root = u.baca(|s| s.pusat.cfg.proyek.kini().dev_roots[0].join("mobile"));
    u.items(&[(1, Kategori::Active, Level::Catatan, "deps", 1 << 30, "JavaScript")]);
    u.keadaan(|k| {
        let i = k.items.get_mut(&1).unwrap();
        i.proyek = Some(root);
        i.dependensi = true;
    });
    u.buka(Layar::Developer);
    let b = u.cx.debug_bounds("by-project").unwrap();
    u.cx.simulate_click(b.center(), Modifiers::default());
    u.klik("jenis:mobile", Modifiers::default());
    assert!(u.cx.debug_bounds("rekap-proyek").is_some());
    assert_eq!(u.tampil(), [1]);
    u.tekan("cmd-a");
    assert!(u.dipilih().is_empty());
}

#[test]
fn saran_tidak_menyimpan_otomatis_dan_proyek_lama_bisa_disematkan() {
    let mut u = Uji::profil(|home| {
        let root = home.join("Projects");
        fs::create_dir_all(root.join("Alpha")).unwrap();
        fs::create_dir(root.join("Dormant")).unwrap();
        fs::write(root.join("Alpha/app.ts"), "x").unwrap();
    });
    u.cx.simulate_resize(size(px(800.), px(480.)));
    klik_proyek(&mut u, "atur-proyek");
    klik_proyek(&mut u, "cari-aktif");
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert!(u.cx.debug_bounds("saran-0").is_some());
    assert!(u.cx.debug_bounds("saran-1").is_none());
    assert!(u.baca(|s| !s.pusat.cfg.proyek.file().exists()));
    klik_proyek(&mut u, "proyek-aktif-1");
    klik_proyek(&mut u, "simpan-proyek");
    let tersimpan = || Config::muat_dari(&u.home).unwrap().proyek.kini();
    assert_eq!(tersimpan().aktif, [u.home.join("Projects/Dormant")]);
    assert!(!sudah_pindai(&u));
    klik_proyek(&mut u, "atur-proyek");
    klik_proyek(&mut u, "cari-aktif");
    klik_proyek(&mut u, "proyek-biasa-0");
    u.tekan("escape");
    assert_eq!(Config::muat_dari(&u.home).unwrap().proyek.kini().aktif.len(), 1);
    klik_proyek(&mut u, "atur-proyek");
    klik_proyek(&mut u, "proyek-biasa-0");
    klik_proyek(&mut u, "simpan-proyek");
    assert!(Config::muat_dari(&u.home).unwrap().proyek.kini().aktif.is_empty());
}

#[test]
fn periksa_git_di_proyek_dapat_disegarkan_tanpa_mengubah_pilihan() {
    let mut u = Uji::baru();
    let root = u.baca(|s| s.pusat.cfg.proyek.kini().dev_roots[0].join("git-ui"));
    fs::create_dir_all(&root).unwrap();
    assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(&root).status().unwrap().success());
    u.items(&[(1, Kategori::Dev, Level::Aman, "build", 800, "Rust")]);
    u.keadaan(|k| k.items.get_mut(&1).unwrap().proyek = Some(root.clone()));
    u.buka(Layar::Developer);
    klik_proyek(&mut u, "by-project");
    klik_proyek(&mut u, "jenis:git-ui");
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert!(u.cx.debug_bounds("risiko-git-0").is_some());
    assert!(u.cx.debug_bounds("risiko-git-1").is_none());
    fs::write(root.join("main.rs"), "x").unwrap();
    klik_proyek(&mut u, "ulang-git");
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert!(u.cx.debug_bounds("risiko-git-1").is_some());
    assert_eq!(u.dipilih(), [1]);
}

#[test]
fn proyek_di_dalam_monorepo_memakai_alasan_dari_repo_induknya() {
    let mut u = Uji::baru();
    let akar = u.baca(|s| s.pusat.cfg.proyek.kini().dev_roots[0].clone());
    let [web, lepas] = ["mono/apps/web", "tanpa-git"].map(|x| akar.join(x));
    for p in [&web, &lepas] { fs::create_dir_all(p).unwrap(); }
    assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(akar.join("mono")).status().unwrap().success());
    u.items(&[(1, Kategori::Active, Level::Tinjau, "build", 800, "Rust"), (2, Kategori::Dev, Level::Aman, "lain", 400, "Rust")]);
    u.keadaan(|k| for (id, p) in [(1, &web), (2, &lepas)] { k.items.get_mut(&id).unwrap().proyek = Some(p.clone()); });
    u.buka(Layar::Developer);
    klik_proyek(&mut u, "by-project");
    klik_proyek(&mut u, "jenis:tanpa-git");
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert!(u.cx.debug_bounds("ulang-git").is_some());
    assert!(u.cx.debug_bounds("repo-induk").is_none() && u.cx.debug_bounds("risiko-git-0").is_none());
    u.tekan("escape");
    klik_proyek(&mut u, "jenis:mono/apps/web");
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert!(u.cx.debug_bounds("repo-induk").is_some() && u.cx.debug_bounds("risiko-git-0").is_some());
}

#[test]
fn beberapa_lokasi_di_sambutan_developer_dan_settings() {
    let mut u = Uji::profil(|home| {
        for nama in ["Projects", "Kode"] {
            let app = home.join(nama).join("app");
            fs::create_dir_all(app.join("node_modules")).unwrap();
            fs::write(app.join("package.json"), "{}").unwrap();
            fs::write(app.join("node_modules/index.js"), "x").unwrap();
        }
        let profil = home.join(crate::channel::DATA_DIR);
        fs::create_dir_all(&profil).unwrap();
        fs::write(profil.join("config.toml"), "min_mb = 0").unwrap();
    });
    u.cx.simulate_resize(size(px(800.), px(480.)));
    let [awal, kedua, anak] = ["Projects", "Kode", "Kode/app"].map(|p| u.home.join(p));
    u.ubah(|s, cx| s.tambah_folder(&[kedua.clone(), anak.clone(), awal.clone()], cx));
    assert!(!sudah_pindai(&u));
    assert_eq!(Config::muat_dari(&u.home).unwrap().proyek.kini().dev_roots, [awal.clone(), kedua.clone(), anak]);
    u.cx.update(|w, cx| w.draw(cx).clear());
    let b = u.cx.debug_bounds("mulai-sambutan").unwrap();
    assert!(b.bottom() < px(464.), "{b:?}");
    klik_proyek(&mut u, "lepas-folder-1");
    assert_eq!(u.baca(|s| s.pusat.cfg.proyek.kini().dev_roots.clone()), [awal.clone(), kedua.join("app")]);
    u.ubah(|s, cx| s.tambah_folder(std::slice::from_ref(&kedua), cx));
    klik_proyek(&mut u, "lepas-folder-1");
    klik_proyek(&mut u, "atur-proyek");
    klik_proyek(&mut u, "cari-aktif");
    u.cx.update(|w, cx| w.draw(cx).clear());
    for id in ["saran-0", "saran-1"] { assert!(u.cx.debug_bounds(id).is_some(), "{id}"); }
    u.tekan("escape");
    klik_proyek(&mut u, "mulai-sambutan");
    u.tunggu();
    u.tekan("escape");
    u.buka(Layar::Developer);
    klik_proyek(&mut u, "by-project");
    u.cx.update(|w, cx| w.draw(cx).clear());
    for id in ["jenis:~/Projects/app", "jenis:~/Kode/app"] { assert!(u.cx.debug_bounds(id).is_some(), "{id}"); }
    u.buka(Layar::Setelan);
    klik_proyek(&mut u, "lepas-folder-0");
    u.tunggu();
    assert_eq!(Config::muat_dari(&u.home).unwrap().proyek.kini().dev_roots, [kedua.clone()]);
    let hasil = u.baca(|s| s.pusat.lihat().items.values().filter_map(|i| i.proyek.clone()).collect::<Vec<_>>());
    assert_eq!(hasil, [kedua.join("app")]);
    assert!(awal.join("app/node_modules/index.js").exists());
}

#[test]
fn lokasi_offline_tidak_menghalangi_perubahan_folder_lain() {
    let mut u = Uji::profil(|_| {});
    let [satu, dua, tiga] = ["Satu", "Dua", "Tiga"].map(|p| u.home.join(p));
    for p in [&satu, &dua, &tiga] { fs::create_dir(p).unwrap(); }
    u.ubah(|s, cx| s.tambah_folder(&[satu.clone(), dua.clone()], cx));
    fs::remove_dir(&satu).unwrap();
    u.ubah(|s, cx| s.tambah_folder(std::slice::from_ref(&tiga), cx));
    assert_eq!(Config::muat_dari(&u.home).unwrap().proyek.kini().dev_roots, [satu, dua.clone(), tiga.clone()]);
    klik_proyek(&mut u, "atur-proyek");
    assert!(u.baca(|s| s.editor_proyek.is_some()));
    u.tekan("escape");
    klik_proyek(&mut u, "lepas-folder-0");
    assert_eq!(Config::muat_dari(&u.home).unwrap().proyek.kini().dev_roots, [dua, tiga]);
}

#[test]
fn salin_perintah_workspace_dari_rincian_proyek_tanpa_menjalankannya() {
    let mut u = Uji::baru();
    let mono = u.home.join("Development/Tim Saya");
    let web = mono.join("apps/web");
    fs::create_dir_all(&web).unwrap();
    fs::write(mono.join("package.json"), r#"{"private":true,"workspaces":["apps/*"]}"#).unwrap();
    fs::write(mono.join("pnpm-lock.yaml"), "").unwrap();
    fs::write(web.join("package.json"), "{}").unwrap();
    u.items(&[(1, Kategori::Dev, Level::Aman, "deps", 600, "JavaScript")]);
    u.keadaan(|k| {
        let i = k.items.get_mut(&1).unwrap();
        i.proyek = Some(web.clone());
        i.path = web.join("node_modules");
        i.dependensi = true;
    });
    u.cx.simulate_resize(size(px(800.), px(480.)));
    u.buka(Layar::Developer);
    klik_proyek(&mut u, "by-project");
    klik_proyek(&mut u, "jenis:Tim Saya/apps/web");
    klik_proyek(&mut u, "salin-perintah-0");
    let clipboard = |u: &mut Uji| u.cx.update(|_, cx| cx.read_from_clipboard().and_then(|x| x.text()));
    assert_eq!(clipboard(&mut u), Some(format!("cd '{}' && pnpm install --frozen-lockfile", mono.display())));
    fs::write(web.join("package-lock.json"), "{}").unwrap();
    klik_proyek(&mut u, "ulang-git");
    klik_proyek(&mut u, "salin-perintah-0");
    assert_eq!(clipboard(&mut u), Some(format!("cd '{}' && npm ci", web.display())));
    assert_eq!(u.dipilih(), [1]);
    assert!(!web.join("node_modules").exists() && !mono.join("node_modules").exists());
    assert!(!u.baca(|s| s.menunggu_root || s.dialog.is_some()));
}

#[test]
fn commit_di_rincian_menunggu_konfirmasi_dan_tidak_memilih_file_baru() {
    let mut u = Uji::baru();
    let repo = u.home.join("Development/Uji commit");
    fs::create_dir_all(&repo).unwrap();
    let git = |args: &[&str]| {
        let hasil = std::process::Command::new("git").current_dir(&repo).args(args).output().unwrap();
        assert!(hasil.status.success(), "{args:?}");
        String::from_utf8(hasil.stdout).unwrap().trim().to_string()
    };
    git(&["init", "-q", "-b", "main"]);
    for (key, value) in [("user.name", "Tester"), ("user.email", "tester@example.org"), ("commit.gpgSign", "false"), ("core.hooksPath", "/dev/null")] {
        git(&["config", key, value]);
    }
    fs::write(repo.join("a.txt"),"awal").unwrap();
    git(&["add","a.txt"]);
    git(&["commit","-qm","awal"]);
    fs::write(repo.join("a.txt"),"edit").unwrap();
    for i in 0..25 { fs::write(repo.join(format!("baru-{i}.txt")), "baru").unwrap(); }
    u.items(&[(1, Kategori::Dev, Level::Aman, "build", 800, "Rust")]);
    u.keadaan(|k| k.items.get_mut(&1).unwrap().proyek = Some(repo.clone()));
    u.cx.simulate_resize(size(px(800.), px(480.)));
    u.buka(Layar::Developer);
    klik_proyek(&mut u, "by-project");
    klik_proyek(&mut u, "jenis:Uji commit");
    klik_proyek(&mut u, "commit");
    assert!(u.baca(|s| matches!(s.dialog, Some(Dialog::Commit))));
    assert!(!u.tersedia(&menu::PindaiLagi));
    klik_proyek(&mut u, "kirim-commit"); // belum ada pesan
    assert!(u.baca(|s| !s.commit.berjalan));
    u.tekan("escape");
    assert!(u.baca(|s| s.dialog.is_none()));
    assert_eq!(git(&["diff","--cached","--name-only"]), "");
    klik_proyek(&mut u, "commit");
    u.cx.update(|w, cx| w.draw(cx).clear());
    let bounds = u.cx.debug_bounds("kirim-commit").unwrap();
    assert!(bounds.bottom() < px(464.) && bounds.right() < px(800.), "{bounds:?}");
    u.cx.simulate_input("pesan awal");
    u.tekan("cmd-a");
    u.cx.simulate_input("Perbaiki layar 📦");
    assert_eq!(u.baca(|s| s.commit.pesan.teks.clone()), "Perbaiki layar 📦");
    klik_proyek(&mut u, "file-commit-1");
    assert_eq!(git(&["log", "-1", "--format=%s"]), "awal");
    klik_proyek(&mut u, "kirim-commit");
    assert!(u.baca(|s| s.commit.berjalan));
    u.tekan("escape");
    assert!(u.baca(|s| matches!(s.dialog, Some(Dialog::Commit))));
    u.tunggu();
    u.cx.run_until_parked();
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert!(u.cx.debug_bounds("hasil-commit").is_some());
    assert_eq!(git(&["log", "-1", "--format=%s"]), "Perbaiki layar 📦");
    assert_eq!(git(&["diff","HEAD^","HEAD","--name-only"]), "a.txt\nbaru-0.txt");
    klik_proyek(&mut u, "batal-commit");
    assert!(u.baca(|s| s.dialog.is_none() && s.filter_app.input.query.is_empty()));
    assert_eq!(u.dipilih(), [1]);
}

#[test]
fn sync_konflik_tampilkan_file_lalu_lanjut_dan_push() {
    let mut u = Uji::baru();
    let repo = u.home.join("Development/Uji sync");
    fs::create_dir_all(&repo).unwrap();
    let jalan = |dir: &std::path::Path, args: &[&str]| {
        let hasil = std::process::Command::new("git").current_dir(dir).args(args).output().unwrap();
        assert!(hasil.status.success(), "{args:?}: {}", String::from_utf8_lossy(&hasil.stderr));
        String::from_utf8(hasil.stdout).unwrap().trim().to_string()
    };
    let git = |args: &[&str]| jalan(&repo, args);
    let setel = |dir: &std::path::Path| {
        for (key, value) in [("user.name", "Tester"), ("user.email", "tester@example.org"), ("commit.gpgSign", "false"), ("core.hooksPath", "/dev/null")] {
            jalan(dir, &["config", key, value]);
        }
    };
    git(&["init", "-q", "-b", "main"]);
    setel(&repo);
    fs::write(repo.join("a.txt"), "awal").unwrap();
    git(&["add", "a.txt"]);
    git(&["commit", "-qm", "awal"]);
    let remote = u.home.join("Development/uji-remote.git");
    fs::create_dir(&remote).unwrap();
    jalan(&remote, &["init", "-q", "--bare", "-b", "main"]);
    git(&["remote", "add", "origin", remote.to_str().unwrap()]);
    git(&["push", "-q", "-u", "origin", "main"]);
    let lain = u.home.join("Development/uji-lain");
    jalan(&u.home.join("Development"), &["clone", "-q", remote.to_str().unwrap(), lain.to_str().unwrap()]);
    setel(&lain);
    fs::write(lain.join("a.txt"), "remote").unwrap();
    jalan(&lain, &["commit", "-qam", "remote"]);
    jalan(&lain, &["push", "-q", "origin", "main"]);
    fs::write(repo.join("a.txt"), "lokal").unwrap();
    u.items(&[(1, Kategori::Dev, Level::Aman, "target", 800, "Rust")]);
    u.keadaan(|k| k.items.get_mut(&1).unwrap().proyek = Some(repo.clone()));
    u.cx.simulate_resize(size(px(800.), px(480.)));
    u.buka(Layar::Developer);
    klik_proyek(&mut u, "by-project");
    klik_proyek(&mut u, "jenis:Uji sync");
    u.ubah(|s, cx| s.siapkan_commit(repo.clone(), crate::git::commit::Cara::Sync, cx));
    assert!(u.baca(|s| matches!(s.dialog, Some(Dialog::Commit))));
    u.cx.simulate_input("Perbaiki konflik");
    klik_proyek(&mut u, "kirim-commit");
    assert!(u.baca(|s| s.commit.berjalan));
    u.tunggu();
    u.cx.update(|w, cx| w.draw(cx).clear());
    // Konflik: file tampil dengan tiga pilihan, commit lokal tetap, remote belum maju.
    assert!(u.cx.debug_bounds("konflik-lokal-0").is_some());
    assert!(u.cx.debug_bounds("konflik-remote-0").is_some());
    assert!(u.cx.debug_bounds("konflik-editor-0").is_some());
    let remote_kepala = jalan(&remote, &["rev-parse", "HEAD"]);
    assert_eq!(git(&["log", "-1", "--format=%s"]), "Perbaiki konflik");
    assert_eq!(jalan(&lain, &["rev-parse", "HEAD"]), remote_kepala);
    // Continue & Push ditolak sebelum file dipilih: tetap di dialog konflik.
    klik_proyek(&mut u, "konflik-lanjut");
    u.tunggu();
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert!(u.cx.debug_bounds("konflik-lokal-0").is_some());
    assert_eq!(git(&["log", "-1", "--format=%s"]), "Perbaiki konflik");
    // Keep Mine, lalu Continue & Push.
    klik_proyek(&mut u, "konflik-lokal-0");
    assert!(u.baca(|s| s.commit.berjalan));
    u.tunggu();
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert_eq!(fs::read_to_string(repo.join("a.txt")).unwrap(), "lokal");
    assert!(u.cx.debug_bounds("konflik-edit-0").is_some());
    klik_proyek(&mut u, "konflik-lanjut");
    assert!(u.baca(|s| s.commit.berjalan));
    u.tunggu();
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert!(u.cx.debug_bounds("hasil-commit").is_some());
    assert_eq!(git(&["rev-parse", "HEAD"]), jalan(&remote, &["rev-parse", "HEAD"]));
    let induk = git(&["log", "-1", "--format=%P"]);
    assert_eq!(induk.split(' ').count(), 2, "{induk}");
    assert_eq!(fs::read_to_string(repo.join("a.txt")).unwrap(), "lokal");
    klik_proyek(&mut u, "batal-commit");
    assert!(u.baca(|s| s.dialog.is_none()));
}

#[test]
fn sync_konflik_batal_dan_tawarkan_saat_dibuka_lagi() {
    let mut u = Uji::baru();
    let repo = u.home.join("Development/Uji batal");
    fs::create_dir_all(&repo).unwrap();
    let jalan = |dir: &std::path::Path, args: &[&str]| {
        let hasil = std::process::Command::new("git").current_dir(dir).args(args).output().unwrap();
        assert!(hasil.status.success(), "{args:?}: {}", String::from_utf8_lossy(&hasil.stderr));
        String::from_utf8(hasil.stdout).unwrap().trim().to_string()
    };
    let git = |args: &[&str]| jalan(&repo, args);
    let setel = |dir: &std::path::Path| {
        for (key, value) in [("user.name", "Tester"), ("user.email", "tester@example.org"), ("commit.gpgSign", "false"), ("core.hooksPath", "/dev/null")] {
            jalan(dir, &["config", key, value]);
        }
    };
    git(&["init", "-q", "-b", "main"]);
    setel(&repo);
    fs::write(repo.join("a.txt"), "awal").unwrap();
    git(&["add", "a.txt"]);
    git(&["commit", "-qm", "awal"]);
    let remote = u.home.join("Development/uji-remote.git");
    fs::create_dir(&remote).unwrap();
    jalan(&remote, &["init", "-q", "--bare", "-b", "main"]);
    git(&["remote", "add", "origin", remote.to_str().unwrap()]);
    git(&["push", "-q", "-u", "origin", "main"]);
    let lain = u.home.join("Development/uji-lain");
    jalan(&u.home.join("Development"), &["clone", "-q", remote.to_str().unwrap(), lain.to_str().unwrap()]);
    setel(&lain);
    fs::write(lain.join("a.txt"), "remote").unwrap();
    jalan(&lain, &["commit", "-qam", "remote"]);
    jalan(&lain, &["push", "-q", "origin", "main"]);
    fs::write(repo.join("a.txt"), "lokal").unwrap();
    u.items(&[(1, Kategori::Dev, Level::Aman, "target", 800, "Rust")]);
    u.keadaan(|k| k.items.get_mut(&1).unwrap().proyek = Some(repo.clone()));
    u.cx.simulate_resize(size(px(800.), px(480.)));
    u.buka(Layar::Developer);
    klik_proyek(&mut u, "by-project");
    klik_proyek(&mut u, "jenis:Uji batal");
    u.ubah(|s, cx| s.siapkan_commit(repo.clone(), crate::git::commit::Cara::Sync, cx));
    u.cx.simulate_input("Perbaiki konflik");
    klik_proyek(&mut u, "kirim-commit");
    assert!(u.baca(|s| s.commit.berjalan));
    u.tunggu();
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert!(u.cx.debug_bounds("konflik-abort").is_some());
    let sebelum = git(&["rev-parse", "HEAD"]);
    let remote_kepala = jalan(&remote, &["rev-parse", "HEAD"]);
    // Togok ditutup di tengah konflik: dialog hilang, merge dan penanda tinggal di disk.
    klik_proyek(&mut u, "batal-commit");
    assert!(u.baca(|s| s.dialog.is_none()));
    fs::write(repo.join("z.txt"), "bebas").unwrap();
    // Buka lagi: sync terputus dikenali dan dialog konflik ditawarkan.
    klik_proyek(&mut u, "ulang-git");
    let mut tampil = false;
    for _ in 0..200 {
        u.cx.update(|w, cx| w.draw(cx).clear());
        u.cx.run_until_parked();
        if u.baca(|s| s.dialog.is_some()) {
            tampil = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(tampil, "dialog konflik harus ditawarkan saat proyek dibuka lagi");
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert!(u.cx.debug_bounds("konflik-lokal-0").is_some());
    assert!(u.cx.debug_bounds("konflik-abort").is_some());
    // Abort Sync: kembali ke keadaan sebelum sync, commit lokal dan file bebas utuh.
    klik_proyek(&mut u, "konflik-abort");
    assert!(u.baca(|s| s.commit.berjalan));
    u.tunggu();
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert!(u.cx.debug_bounds("hasil-commit").is_some());
    assert_eq!(git(&["rev-parse", "HEAD"]), sebelum);
    assert!(!repo.join(".git/MERGE_HEAD").exists());
    assert!(!repo.join(".git/togok-sync").exists());
    assert_eq!(fs::read_to_string(repo.join("a.txt")).unwrap(), "lokal");
    assert_eq!(fs::read_to_string(repo.join("z.txt")).unwrap(), "bebas");
    assert_eq!(jalan(&remote, &["rev-parse", "HEAD"]), remote_kepala);
    assert_eq!(git(&["status", "--porcelain", "--untracked-files=no"]), "");
    // Setelah batal, membuka ulang tidak menawarkan sync lagi.
    klik_proyek(&mut u, "batal-commit");
    klik_proyek(&mut u, "ulang-git");
    for _ in 0..20 {
        u.cx.update(|w, cx| w.draw(cx).clear());
        u.cx.run_until_parked();
    }
    assert!(u.baca(|s| s.dialog.is_none()));
}
