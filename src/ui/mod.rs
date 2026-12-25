//! Jendela aplikasi (GPUI). Semua keputusan aman atau tidak tetap diambil oleh `safety.rs`;
//! di sini hanya tampilan dan pilihan pengguna.
mod components;
mod dialog;
mod exclude;
mod frame;
mod loading;
mod messages;
mod navigation;
mod pages;
mod scroll;
mod theme;

use crate::apps::Aplikasi;
use crate::history::Aksi;
use crate::language::Teks;
use crate::leftovers::{self, Cara};
use crate::rules::{Config, Kategori, Level};
use crate::scan::Item;
use crate::state::{Hasil, Id, IsiKarantina, Keadaan, Kerja, Pencarian, Pusat, item};
use crate::t;
use crate::trash::{Benda, Galat};
use crate::util::*;
use gpui::{prelude::*, *};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use dialog::*;
use scroll::Gulir;
use exclude::*;
use navigation::*;
use messages::*;
use theme::*;

actions!(togok, [Keluar, Kembali, Berikutnya, Sebelumnya]);

struct Jendela {
    pusat: Arc<Pusat>,
    layar: Layar,
    /// Item yang sudah pernah muncul; item aman terpilih otomatis hanya saat pertama kali terlihat.
    dikenal: HashSet<Id>,
    dipilih: HashSet<Id>,
    pilih_karantina: HashSet<PathBuf>,
    /// Kelompok karantina yang isinya sedang ditampilkan: (sesi, jenis).
    terbuka: HashSet<(PathBuf, String)>,
    /// Nama jenis proyek menurut aturan; urutannya tetap selama aplikasi terbuka.
    jenis: Vec<String>,
    dialog: Option<Dialog>,
    pemberitahuan: Option<Kabar>,
    /// Hasil pembersihan terakhir yang masih ditampilkan di layar utama.
    selesai: bool,
    root_diminta: bool,
    aplikasi_terbuka: Option<PathBuf>,
    /// Tab Removed di halaman Apps, dan yang dicentang di sana.
    lihat_bekas: bool,
    pilih_bekas: HashSet<PathBuf>,
    /// Aplikasi yang sedang dipindah, supaya tandanya muncul di baris yang benar.
    dicopot: Vec<PathBuf>,
    /// Perintah root sudah disalin; daftarnya dibaca ulang begitu pengguna kembali ke jendela ini.
    menunggu_root: bool,
    ikon: HashMap<PathBuf, Arc<Image>>,
    versi: u64,
    /// Yang tampil di Big files, dihitung sekali setiap datanya berubah.
    di_besar: HashSet<Id>,
    /// Ukuran terpilih per grup: sebelum dan sesudah perubahan terakhir, untuk animasi cincin.
    dari: [f32; N],
    ke: [f32; N],
    ubahan: usize,
    disorot: Option<usize>,
    gerak: bool,
    gulir: Gulir,
    gulir_dialog: Gulir,
    fokus: FocusHandle,
}

impl Jendela {
    fn baru(pusat: Arc<Pusat>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_window_appearance(window, |_, _, cx| cx.notify()).detach();
        cx.observe_window_activation(window, |s, window, cx| {
            if window.is_window_active() && std::mem::take(&mut s.menunggu_root) {
                s.pusat.muat_aplikasi(false); // sekaligus membaca ulang halaman Needs root
                cx.notify();
            }
        })
        .detach();
        // pekerjaan berjalan di thread lain; cukup lihat nomor versinya beberapa kali per detik
        cx.spawn(async move |ini, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(100)).await;
                if ini.update(cx, |s: &mut Self, cx| s.sinkron(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        pusat.pindai();
        window.set_rem_size(px(14.)); // semua ukuran teks dan jarak mengikuti ini
        let fokus = cx.focus_handle();
        fokus.focus(window);
        let (_, kurangi) = run("/usr/bin/defaults", ["read", "com.apple.universalaccess", "reduceMotion"], 5);
        Self {
            jenis: pusat.cfg.jenis(),
            pusat,
            layar: Layar::Utama,
            dikenal: HashSet::new(),
            dipilih: HashSet::new(),
            pilih_karantina: HashSet::new(),
            terbuka: HashSet::new(),
            dialog: None,
            pemberitahuan: None,
            selesai: false,
            root_diminta: false,
            aplikasi_terbuka: None,
            lihat_bekas: false,
            pilih_bekas: HashSet::new(),
            dicopot: vec![],
            menunggu_root: false,
            ikon: HashMap::new(),
            versi: 0,
            di_besar: HashSet::new(),
            dari: [0.; N],
            ke: [0.; N],
            ubahan: 0,
            disorot: None,
            gerak: kurangi.trim() != "1",
            gulir: Gulir::default(),
            gulir_dialog: Gulir::default(),
            fokus,
        }
    }

    fn sinkron(&mut self, cx: &mut Context<Self>) {
        let pusat = self.pusat.clone();
        let k = pusat.lihat();
        if k.versi == self.versi {
            return;
        }
        self.versi = k.versi;
        self.dipilih.retain(|i| k.items.get(i).is_some_and(|x| x.level != Level::Catatan));
        self.dikenal.retain(|i| k.items.contains_key(i));
        for (id, i) in &k.items {
            if self.dikenal.insert(*id) && i.level == Level::Aman {
                self.dipilih.insert(*id);
            }
        }
        self.pilih_karantina.retain(|p| k.karantina.iter().any(|c| c.isi.karantina == *p));
        let apps = k.aplikasi.as_deref().unwrap_or_default();
        self.pilih_bekas.retain(|p| apps.iter().any(|a| a.path == *p && a.bisa_dibereskan()));
        for a in apps {
            if let Some(b) = a.ikon.as_ref().filter(|_| !self.ikon.contains_key(&a.path)) {
                self.ikon.insert(a.path.clone(), Arc::new(Image::from_bytes(ImageFormat::Png, b.to_vec())));
            }
        }
        self.di_besar = k.tampil_besar();
        self.hitung(&k);
        drop(k);
        cx.notify();
    }

    /// Hitung ulang ukuran terpilih per grup dan mulai animasinya jika berubah.
    fn hitung(&mut self, k: &Keadaan) {
        let pilih: Vec<&Item> = self.dipilih.iter().filter_map(|i| k.items.get(i)).collect();
        let proyek: Vec<&Item> = pilih.iter().copied().filter(|i| i.kategori == Kategori::Project).collect();
        let mut baru = [0.; N];
        for i in &pilih {
            // isi proyek yang ikut terpilih utuh jangan dihitung dua kali
            if i.kategori != Kategori::Project && proyek.iter().any(|p| di_dalam(&i.path, &p.path)) {
                continue;
            }
            if let Some(g) = grup(i) {
                baru[g] += i.ukuran as f32;
            }
        }
        if baru != self.ke {
            (self.dari, self.ke) = (self.ke, baru);
            self.ubahan += 1;
        }
    }

    fn pilihan_berubah(&mut self, cx: &mut Context<Self>) {
        let pusat = self.pusat.clone();
        self.hitung(&pusat.lihat());
        cx.notify();
    }

    /// Pekerjaan yang sedang berjalan.
    fn kerja(&self) -> Option<Kerja> {
        self.pusat.lihat().kerja.as_ref().map(|k| k.0)
    }

    fn sibuk(&self) -> bool {
        self.kerja().is_some()
    }

    fn mulai(&mut self, f: impl FnOnce(&Arc<Pusat>) -> bool, cx: &mut Context<Self>) {
        self.pemberitahuan = None;
        if !f(&self.pusat) {
            self.pemberitahuan = Some(t!("Something is still running.").into());
        }
        cx.notify();
    }

    fn buka(&mut self, l: Layar, cx: &mut Context<Self>) {
        (self.layar, self.disorot, self.pemberitahuan) = (l, None, None);
        self.gulir.ke_atas();
        if l == Layar::Aplikasi && self.pusat.lihat().aplikasi.is_none() {
            self.pusat.muat_aplikasi(true);
        }
        if l == Layar::Root && !self.root_diminta {
            self.root_diminta = true;
            self.pusat.muat_root();
        }
        if l == Layar::Besar && self.pusat.lihat().besar == Pencarian::Belum {
            self.pusat.cari_besar();
        }
        if l == Layar::Sampah {
            self.pusat.muat_sampah(); // isinya bisa berubah di Finder kapan saja
        }
        cx.notify();
    }

    /// Centang sekaligus hanya memilih item aman. Yang perlu ditinjau harus dibuka dan dipilih sendiri.
    fn centang(&mut self, cocok: impl Fn(&Item) -> bool, tujuan: Layar, cx: &mut Context<Self>) {
        let (semua, aman) = {
            let k = self.pusat.lihat();
            let isi = |aman: bool| -> Vec<Id> { k.items.iter().filter(|(_, i)| cocok(i) && (!aman || i.level == Level::Aman)).map(|(id, _)| *id).collect() };
            (isi(false), isi(true))
        };
        if semua.iter().any(|i| self.dipilih.contains(i)) {
            semua.iter().for_each(|i| {
                self.dipilih.remove(i);
            });
        } else if aman.is_empty() {
            return self.buka(tujuan, cx);
        } else {
            self.dipilih.extend(aman);
        }
        self.pilihan_berubah(cx);
    }

    /// Item yang ditampilkan halaman yang sedang terbuka.
    fn tampil(&self, id: Id, i: &Item) -> bool {
        match self.layar {
            Layar::Rincian(g) => grup(i) == Some(g),
            Layar::Developer => grup(i) == Some(DEVELOPER),
            Layar::Jenis(j) => i.jenis == self.jenis[j],
            Layar::Info => i.kategori == Kategori::Note,
            Layar::Besar => self.di_besar.contains(&id),
            _ => false,
        }
    }

    fn tampil_item(&self) -> bool {
        matches!(self.layar, Layar::Developer | Layar::Jenis(_) | Layar::Rincian(_) | Layar::Besar)
    }
}

impl Render for Jendela {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palet(window);
        let gulir = |d: Div| self.gulir.bungkus(&p, div().id(("isi", self.layar.nomor())).px(px(12.)).pb_4().child(d)).size_full();
        let isi = match self.layar {
            Layar::Utama => self.utama(&p, cx).size_full(),
            Layar::Developer => gulir(self.developer(&p, cx)),
            Layar::Jenis(_) => gulir(self.rincian(&p, rgb(GRUP[DEVELOPER].warna), cx)),
            Layar::Rincian(g) => gulir(self.rincian(&p, rgb(GRUP[g].warna), cx)),
            Layar::Info => gulir(self.rincian(&p, p.redup, cx)),
            Layar::Karantina => gulir(self.karantina(&p, cx)),
            Layar::Besar => gulir(self.besar(&p, cx)),
            Layar::Sampah => gulir(self.sampah(&p, cx)),
            Layar::Root => gulir(self.root(&p, cx)),
            Layar::Riwayat => gulir(self.riwayat(&p, cx)),
            Layar::Aplikasi => gulir(self.aplikasi(&p, cx)),
            Layar::Setelan => gulir(self.setelan(&p, cx)),
            Layar::Tindakan(n) => gulir(self.tindakan(&p, n)),
        };
        div().size_full().relative().flex().bg(p.latar).text_color(p.teks).font_family(".SystemUIFont")
            .track_focus(&self.fokus)
            .on_action(cx.listener(|s, _: &Kembali, _, cx| {
                if s.dialog.take().is_none() {
                    s.buka(s.layar.induk(), cx);
                }
                cx.notify();
            }))
            .on_action(|_: &Berikutnya, w, _| w.focus_next())
            .on_action(|_: &Sebelumnya, w, _| w.focus_prev())
            .child(self.sidebar(&p, cx))
            .child(
                div().flex_1().min_w_0().h_full().flex().flex_col()
                    .child(self.kepala(&p, cx))
                    .children(self.pesan(&p, cx))
                    .child(div().flex_1().min_h_0().child(self.masuk(("layar", self.layar.nomor()), isi)))
                    .children(self.bilah(&p, cx)),
            )
            .children(self.gambar_dialog(&p, cx))
    }
}

struct Kesalahan(SharedString);

impl Render for Kesalahan {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let p = palet(window);
        div().size_full().flex().flex_col().gap_3().p_8().pt(px(48.)).bg(p.latar).text_color(p.teks).font_family(".SystemUIFont")
            .child(div().text_lg().font_weight(FontWeight::BOLD).child(t!("The togok config could not be read").to_string()))
            .child(div().text_sm().child(self.0.clone()))
            .child(div().text_sm().text_color(p.redup).child(t!("Fix that file, then open the app again. Nothing was changed.").to_string()))
    }
}

fn opsi(cx: &App, lebar: f32, tinggi: f32) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(lebar), px(tinggi)), cx))),
        window_min_size: Some(size(px(800.), px(480.))),
        titlebar: Some(TitlebarOptions { title: Some("Togok".into()), appears_transparent: true, traffic_light_position: None }),
        ..Default::default()
    }
}

/// True jika sedang memindah, memulihkan, atau menghapus; aplikasi menunggu sampai selesai.
fn jangan_putus(p: &Pusat) -> bool {
    matches!(p.lihat().kerja, Some((k, _)) if k != Kerja::Pindai)
}

fn umum(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-q", Keluar, None),
        KeyBinding::new("cmd-w", Keluar, None),
        KeyBinding::new("escape", Kembali, None),
        KeyBinding::new("tab", Berikutnya, None),
        KeyBinding::new("shift-tab", Sebelumnya, None),
    ]);
    cx.set_menus(vec![Menu { name: "Togok".into(), items: vec![MenuItem::action(t!("Quit"), Keluar)] }]);
    cx.on_window_closed(|cx| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
    cx.activate(true);
}

pub fn jalankan(cfg: Config) -> i32 {
    let pusat = Pusat::baru(cfg);
    Application::new().with_assets(Ikon).run(move |cx| {
        let p = pusat.clone();
        cx.on_action(move |_: &Keluar, cx| {
            if !jangan_putus(&p) {
                cx.quit();
            }
        });
        umum(cx);
        let o = opsi(cx, 900., 540.);
        let hasil = cx.open_window(o, |window, cx| {
            let p = pusat.clone();
            window.on_window_should_close(cx, move |_, _| !jangan_putus(&p));
            cx.new(|cx| Jendela::baru(pusat, window, cx))
        });
        if let Err(e) = hasil {
            eprintln!("togok: jendela tidak bisa dibuka: {e}");
            cx.quit();
        }
    });
    0
}

pub fn tampilkan_kesalahan(pesan: String) -> i32 {
    eprintln!("togok: {pesan}");
    Application::new().run(move |cx| {
        cx.on_action(|_: &Keluar, cx| cx.quit());
        umum(cx);
        let o = opsi(cx, 800., 480.);
        if cx.open_window(o, |_, cx| cx.new(|_| Kesalahan(pesan.into()))).is_err() {
            cx.quit();
        }
    });
    1
}
