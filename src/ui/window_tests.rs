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
        Self::profil(|home| Config::muat_dari(home).unwrap().setelan.sambutan_selesai().unwrap())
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
    u.cx.simulate_keystrokes("cmd-4"); // fokusnya kembali ke jendela
    assert_eq!(u.baca(|s| s.layar), Layar::Besar);
}

#[test]
fn sambutan_dilewati_tanpa_memindai() {
    for tombol in ["escape", "tab enter", "shift-tab enter", "tab tab tab enter"] {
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
