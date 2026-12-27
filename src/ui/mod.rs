//! Jendela aplikasi (GPUI). Semua keputusan aman atau tidak tetap diambil oleh `safety.rs`;
//! di sini hanya tampilan dan pilihan pengguna.
mod components;
mod context_menu;
use context_menu::MenuPath;
mod dialog;
mod exclude;
mod filter;
mod search;
mod selection;
mod frame;
mod first_scan;
mod loading;
mod menu;
mod messages;
mod motion;
mod navigation;
mod pages;
mod permissions;
use permissions::Izin;
mod project_editor;
mod project_git;
mod project_commit;
mod project_rebuild;
mod scroll;
mod theme;
mod updates;
mod window_state;
#[cfg(test)]
mod window_tests;

use crate::apps::Aplikasi;
use crate::history::Aksi;
use crate::impact::jelaskan;
use crate::language::Teks;
use crate::leftovers::{self, Cara};
use crate::rules::{Config, Kategori, Level};
use crate::scan::Item;
use crate::state::{Hasil, Id, IsiKarantina, Keadaan, Kerja, Pencarian, Pusat, Tahap, item};
use crate::t;
use crate::trash::{Benda, Galat};
use crate::util::*;
use gpui::{prelude::*, *};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use dialog::*;
use scroll::Gulir;
use exclude::*;
use navigation::*;
use messages::*;
use theme::*;

/// Jarak antara dua pemeriksaan versi baru selama aplikasi terbuka.
const JEDA_PERIKSA: Duration = Duration::from_secs(24 * 3600);
/// Jarak antara dua pemeriksaan aplikasi yang dibuka atau ditutup.
const JEDA_TERBUKA: Duration = Duration::from_secs(5);

actions!(togok, [Keluar, Kembali, Berikutnya, Sebelumnya]);

struct Jendela {
    pusat: Arc<Pusat>,
    layar: Layar,
    /// Layar sambutan sedang menggantikan seluruh isi jendela.
    sambutan: bool,
    ringkasan_pertama: bool,
    folder_ada: HashSet<PathBuf>,
    fokus_lepas: Vec<FocusHandle>,
    gulir_folder: Gulir,
    galat_folder: Option<Teks>,
    fokus_folder: FocusHandle,
    fokus_proyek: FocusHandle,
    editor_proyek: Option<project_editor::Editor>,
    /// Item yang sudah pernah muncul; item aman terpilih otomatis hanya saat pertama kali terlihat.
    dikenal: HashSet<Id>,
    patokan: selection::Patokan,
    dipilih: HashSet<Id>,
    pilih_karantina: HashSet<PathBuf>,
    /// Kelompok karantina yang isinya sedang ditampilkan: (sesi, jenis).
    terbuka: HashSet<(PathBuf, String)>,
    /// Lipatan yang sedang membuka atau menutup, dan sejak kapan.
    dilipat: HashMap<ElementId, Instant>,
    /// Nama jenis proyek menurut aturan; urutannya tetap selama aplikasi terbuka.
    jenis: Vec<String>,
    per_proyek: bool,
    git_proyek: project_git::Pemeriksaan,
    commit: project_commit::Form,
    pemulihan: project_rebuild::Pemulihan,
    /// Indeks stabil selama jendela terbuka, termasuk saat ukuran berubah di tengah pindai.
    proyek_dev: Vec<Option<PathBuf>>,
    dialog: Option<Dialog>,
    dialog_memudar: Option<Dialog>,
    pemberitahuan: Option<Kabar>,
    /// Hasil pembersihan terakhir yang masih ditampilkan di layar utama.
    selesai: bool,
    root_diminta: bool,
    aplikasi_terbuka: Option<PathBuf>,
    /// Tab Removed di halaman Apps, dan yang dicentang di sana.
    lihat_bekas: bool,
    pilih_bekas: HashSet<PathBuf>,
    /// Aplikasi yang sedang dipindah, supaya tandanya muncul di baris yang benar.
    /// Bersihkan data yang sedang berjalan, bukan Uninstall.
    membersihkan: bool,
    dicopot: Vec<PathBuf>,
    /// Perintah root sudah disalin; daftarnya dibaca ulang begitu pengguna kembali ke jendela ini.
    menunggu_root: bool,
    /// Pembaruan sudah terpasang dan aplikasinya sedang ditutup untuk dibuka ulang.
    dibuka_ulang: bool,
    /// Jendela ini sedang di depan.
    di_depan: bool,
    menunggu_izin: Option<Izin>,
    ulang_izin: Option<Izin>,
    ikon: HashMap<PathBuf, Arc<Image>>,
    versi: u64,
    /// Yang tampil di Big files, dihitung sekali setiap datanya berubah.
    di_besar: HashSet<Id>,
    filter_file: filter::Filter,
    filter_app: filter::Filter,
    fokus_cari: FocusHandle,
    /// Ukuran terpilih per grup.
    terpilih: [u64; N],
    jumlah_pilihan: usize,
    dampak_pilihan: Option<(Teks, bool)>,
    disorot: Option<usize>,
    /// Dari mana isi halaman ini masuk.
    arah: (f32, f32),
    keyboard: bool,
    gulir: Gulir,
    /// Posisi gulir halaman yang ditinggalkan, dipakai lagi saat kembali.
    posisi: HashMap<usize, Point<Pixels>>,
    gulir_dialog: Gulir,
    fokus: FocusHandle,
    fokus_batal: FocusHandle,
    fokus_lanjut: FocusHandle,
    fokus_abort: FocusHandle,
    /// Repo yang sudah ditawarkan lanjut/batalkan syncnya, agar dialog tidak muncul ulang.
    sync_ditawarkan: Option<PathBuf>,
    fokus_sebelum_dialog: Option<FocusHandle>,
    letak: window_state::Catatan,
}

impl Jendela {
    fn baru(pusat: Arc<Pusat>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        motion::perbarui_gerak();
        cx.observe_window_appearance(window, |_, _, cx| cx.notify()).detach();
        // baris yang diklik hilang bersama halamannya; tanpa fokus, Escape, Tab, dan pintasan tidak sampai ke jendela
        Self::ingat_letak(window, cx);
        cx.on_focus_lost(window, |s, w, _| s.fokus.focus(w)).detach();
        cx.observe_window_activation(window, |s, window, cx| {
            let kembali = window.is_window_active() && !s.di_depan;
            s.di_depan = window.is_window_active();
            if kembali {
                s.kembali_izin(cx);
                s.pusat.periksa_terbuka(true); // mungkin baru saja menutup aplikasi yang diminta
            }
            if s.di_depan && std::mem::take(&mut s.menunggu_root) {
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
        cx.spawn(async move |ini, cx| {
            loop {
                cx.background_executor().timer(JEDA_TERBUKA).await;
                let periksa = |s: &mut Self, _: &mut Context<Self>| if s.di_depan { s.pusat.periksa_terbuka(false) };
                if ini.update(cx, periksa).is_err() {
                    break;
                }
            }
        })
        .detach();
        if crate::channel::PRODUCTION && pusat.cfg.mac_asli {
            pusat.cfg.sumber.bereskan(); // sisa unduhan yang tidak jadi dipasang
            let p = pusat.clone();
            cx.spawn(async move |_, cx| {
                loop {
                    if p.cfg.setelan.periksa_otomatis() {
                        p.periksa_pembaruan();
                    }
                    cx.background_executor().timer(JEDA_PERIKSA).await;
                }
            })
            .detach();
        }
        let sambutan = pusat.cfg.setelan.perlu_sambutan();
        if !sambutan {
            pusat.pindai();
        }
        window.set_rem_size(px(14.)); // semua ukuran teks dan jarak mengikuti ini
        let (fokus, fokus_lanjut) = (cx.focus_handle(), cx.focus_handle());
        if sambutan { &fokus_lanjut } else { &fokus }.focus(window);
        Self {
            jenis: pusat.cfg.jenis(),
            per_proyek: false,
            git_proyek: Default::default(),
            commit: Default::default(),
            pemulihan: Default::default(),
            proyek_dev: vec![None],
            folder_ada: pusat.cfg.proyek.kini().dev_roots.iter().filter(|p| p.is_dir()).cloned().collect(),
            fokus_lepas: pusat.cfg.proyek.kini().dev_roots.iter().map(|_| cx.focus_handle()).collect(),
            gulir_folder: Gulir::default(),
            galat_folder: None,
            fokus_folder: cx.focus_handle(),
            fokus_proyek: cx.focus_handle().tab_stop(true),
            editor_proyek: None,
            ringkasan_pertama: pusat.cfg.setelan.perlu_ringkasan(),
            pusat,
            layar: Layar::Utama,
            sambutan,
            dikenal: HashSet::new(),
            patokan: Default::default(),
            dipilih: HashSet::new(),
            pilih_karantina: HashSet::new(),
            terbuka: HashSet::new(),
            dilipat: HashMap::new(),
            dialog: None,
            dialog_memudar: None,
            pemberitahuan: None,
            selesai: false,
            root_diminta: false,
            aplikasi_terbuka: None,
            lihat_bekas: false,
            pilih_bekas: HashSet::new(),
            membersihkan: false,
            dicopot: vec![],
            menunggu_root: false,
            dibuka_ulang: false,
            di_depan: true,
            menunggu_izin: None,
            ulang_izin: None,
            ikon: HashMap::new(),
            versi: 0,
            di_besar: HashSet::new(),
            filter_file: Default::default(),
            filter_app: Default::default(),
            fokus_cari: cx.focus_handle().tab_index(0),
            terpilih: [0; N],
            jumlah_pilihan: 0,
            dampak_pilihan: None,
            disorot: None,
            arah: (0., 0.),
            keyboard: false,
            gulir: Gulir::default(),
            posisi: HashMap::new(),
            gulir_dialog: Gulir::default(),
            fokus,
            fokus_batal: cx.focus_handle(),
            fokus_lanjut,
            fokus_abort: cx.focus_handle(),
            sync_ditawarkan: None,
            fokus_sebelum_dialog: None,
            letak: Default::default(),
        }
    }

    fn sinkron(&mut self, cx: &mut Context<Self>) {
        self.periksa_izin(cx);
        if motion::perbarui_gerak() {
            self.dilipat.clear();
            self.dialog_memudar = None;
            cx.notify();
        }
        let pusat = self.pusat.clone();
        let k = pusat.lihat();
        if self.ringkasan_pertama && k.sudah_pindai && k.kerja.is_none() && !self.sambutan
            && self.dialog.is_none() && self.editor_proyek.is_none() {
            self.ringkasan_pertama = false;
            self.buka_dialog(Dialog::PindaiPertama(first_scan::Ringkasan::baru(&pusat.cfg, &k)), cx);
        }
        if k.versi == self.versi {
            return;
        }
        self.versi = k.versi;
        let mut dikenal: HashSet<_> = self.proyek_dev.iter().flatten().collect();
        let baru: Vec<_> = k.items.values().filter_map(|i| i.proyek.as_ref())
            .filter(|p| dikenal.insert(p)).cloned().map(Some).collect();
        self.proyek_dev.extend(baru);
        self.dipilih.retain(|i| k.items.get(i).is_some_and(|x| x.level != Level::Catatan));
        self.dikenal.retain(|i| k.items.contains_key(i));
        for (id, i) in &k.items {
            if i.dipakai.is_some() {
                // dilepas selama aplikasinya terbuka; yang aman terpilih lagi begitu aplikasinya ditutup
                if self.dipilih.remove(id) {
                    self.dikenal.remove(id);
                }
            } else if self.dikenal.insert(*id) && i.level == Level::Aman {
                self.dipilih.insert(*id);
            }
        }
        self.pilih_karantina.retain(|p| k.karantina.iter().any(|c| c.isi.karantina == *p));
        let apps = k.aplikasi.as_deref().unwrap_or_default();
        self.pilih_bekas.retain(|p| apps.iter().any(|a| a.bekas && a.path == *p && a.bisa_dibereskan()));
        for a in apps {
            if let Some(b) = a.ikon.as_ref().filter(|_| !self.ikon.contains_key(&a.path)) {
                self.ikon.insert(a.path.clone(), Arc::new(Image::from_bytes(ImageFormat::Png, b.to_vec())));
            }
        }
        self.patokan.item = self.patokan.item.filter(|id| self.dipilih.contains(id));
        self.patokan.bekas = self.patokan.bekas.take().filter(|x| self.pilih_bekas.contains(x));
        self.patokan.stash = self.patokan.stash.take().filter(|x| self.pilih_karantina.contains(x));
        self.di_besar = k.tampil_besar();
        self.hitung(&k);
        let terpasang = k.pembaruan.tahap == Tahap::Terpasang;
        drop(k);
        self.periksa_perintah(cx);
        cx.notify();
        if terpasang && !std::mem::replace(&mut self.dibuka_ulang, true) {
            cx.restart();
        }
    }

    /// Hitung ulang ukuran terpilih per grup.
    fn hitung(&mut self, k: &Keadaan) {
        let pilihan = self.dipilih.iter().filter_map(|id| k.items.get(id))
            .filter(|i| grup(i).is_some() && i.bisa());
        let mut baru = [0; N];
        self.jumlah_pilihan = 0;
        let sasaran = sasaran_utama(pilihan);
        self.dampak_pilihan = jelaskan(sasaran.iter().copied());
        for i in sasaran {
            if let Some(g) = grup(i) {
                baru[g] += i.ukuran;
                self.jumlah_pilihan += 1;
            }
        }
        self.terpilih = baru;
    }

    fn pilihan_berubah(&mut self, cx: &mut Context<Self>) {
        self.selesai = false;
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
        self.patokan = Default::default();
        self.arah = motion::arah(self.layar, l);
        self.posisi.insert(self.layar.nomor(), self.gulir.posisi());
        // kembali dari rincian: daftarnya masih di tempat tadi
        match self.posisi.get(&l.nomor()).filter(|_| l != self.layar && self.layar.induk() == l) {
            Some(x) => self.gulir.pulihkan(*x),
            None => self.gulir.ke_atas(),
        }
        (self.layar, self.disorot, self.pemberitahuan) = (l, None, None);
        self.periksa_proyek(cx);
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
    fn centang(&mut self, cocok: impl Fn(&Self, &Item) -> bool, tujuan: Layar, cx: &mut Context<Self>) {
        let (semua, aman) = {
            let k = self.pusat.lihat();
            let isi = |aman: bool| -> Vec<Id> { k.items.iter().filter(|(_, i)| i.bisa() && cocok(self, i) && (!aman || i.level == Level::Aman)).map(|(id, _)| *id).collect() };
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
            Layar::Jenis(j) => self.dalam_kelompok(j, i),
            Layar::Info => i.kategori == Kategori::Note,
            Layar::Besar => self.di_besar.contains(&id) && self.filter_file.file(i),
            _ => false,
        }
    }

    /// True jika halaman ini masih menampilkan bayangan karena isinya belum ada.
    fn belum_berisi(&self) -> bool {
        let k = self.pusat.lihat();
        match self.layar {
            Layar::Aplikasi => k.aplikasi.is_none(),
            Layar::Root => k.root.is_none(),
            Layar::Sampah => k.sampah.is_none(),
            Layar::Besar => self.di_besar.is_empty(),
            _ => self.tampil_item() && !k.items.iter().any(|(id, i)| self.tampil(*id, i)),
        }
    }

    fn tampil_item(&self) -> bool {
        matches!(self.layar, Layar::Developer | Layar::Jenis(_) | Layar::Rincian(_) | Layar::Besar)
    }
}

/// Sama seperti buang_anak pada eksekusi, tanpa menyalin seluruh item
/// atau membandingkan semua pasangan pada setiap pembaruan pemindaian.
fn sasaran_utama<'a>(pilih: impl Iterator<Item = &'a Item>) -> Vec<&'a Item> {
    let daftar: Vec<_> = pilih.map(|i| (i, PathBuf::from(i.path.to_string_lossy().to_lowercase()))).collect();
    let jalur: HashSet<_> = daftar.iter().map(|(_, path)| path.as_path()).collect();
    daftar.iter().filter(|(_, path)| !path.ancestors().skip(1).any(|p| jalur.contains(p)))
        .map(|(i, _)| *i).collect()
}

#[cfg(test)]
mod uji_pilihan {
    use super::{Item, Kategori, Level, sasaran_utama};
    #[test]
    fn jumlah_dan_ukuran_sesuai_eksekusi() {
        let mut items = Vec::new();
        for (nama, ukuran) in [("/demo/Project", 100), ("/demo/project/build", 20), ("/demo/project-b", 7)] {
            let mut i = Item::baru(Kategori::Project, nama.into(), Level::Tinjau, "");
            i.ukuran = ukuran;
            items.push(i);
        }
        let pilih = sasaran_utama(items.iter());
        assert_eq!(pilih.len(), 2);
        assert_eq!(pilih.iter().map(|i| i.ukuran).sum::<u64>(), 107);
        assert_eq!(pilih.len(), crate::scan::buang_anak(items.clone()).len());
    }
}

impl Render for Jendela {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.dialog.is_some() && self.fokus_sebelum_dialog.is_none() {
            self.fokus_sebelum_dialog = Some(window.focused(cx).unwrap_or_else(|| self.fokus.clone()));
            self.fokus_dialog(window, false);
        } else if matches!(self.dialog, Some(Dialog::Commit)) && self.commit.hasil.is_some() && !self.fokus_batal.is_focused(window) {
            self.fokus_batal.focus(window);
        } else if self.dialog.is_none() {
            if let Some(sebelum) = self.fokus_sebelum_dialog.take() {
                sebelum.focus(window);
            }
        }
        let judul = if self.editor_proyek.is_some() { t!("Projects") } else if self.sambutan { t!("Welcome") } else { self.judul_halaman() };
        let nama = format!("{} — {judul}", crate::channel::NAME);
        if window.window_title() != nama {
            window.set_window_title(&nama);
        }
        let p = Palet { keyboard: self.keyboard, ..palet(window) };
        let dasar = div().size_full().relative().flex().bg(p.latar).text_color(p.teks).font_family(".SystemUIFont").track_focus(&self.fokus)
            .on_action(cx.listener(|s, _: &Berikutnya, w, cx| {
                s.keyboard = true;
                if s.sambutan && s.editor_proyek.is_none() { s.fokus_sambutan(w, false); } else if s.dialog.is_some() { s.fokus_dialog(w, false); } else { w.focus_next(); }
                cx.notify();
            }))
            .on_action(cx.listener(|s, _: &Sebelumnya, w, cx| {
                s.keyboard = true;
                if s.sambutan && s.editor_proyek.is_none() { s.fokus_sambutan(w, true); } else if s.dialog.is_some() { s.fokus_dialog(w, true); } else { w.focus_prev(); }
                cx.notify();
            }))
            .capture_any_mouse_down(cx.listener(|s, _, _, cx| {
                if std::mem::take(&mut s.keyboard) {
                    cx.notify();
                }
            }));
        if let Some(editor) = &self.editor_proyek {
            return editor.gambar(&p, dasar, &self.pusat.cfg, cx);
        }
        if self.sambutan {
            return self.gambar_sambutan(&p, dasar, cx);
        }
        let gulir = |d: Div| self.gulir.bungkus(&p, div().id(("isi", self.layar.nomor())).px(px(12.)).pb_4().child(d)).size_full();
        let isi = match self.layar {
            Layar::Utama => self.utama(&p, cx).size_full(),
            Layar::Developer => gulir(self.developer(&p, cx)),
            Layar::Jenis(_) | Layar::Rincian(_) | Layar::Info => gulir(self.rincian(&p, cx)),
            Layar::Karantina => gulir(self.karantina(&p, cx)),
            Layar::Besar => gulir(self.besar(&p, cx)),
            Layar::Sampah => gulir(self.sampah(&p, cx)),
            Layar::Root => gulir(self.root(&p, cx)),
            Layar::Riwayat => gulir(self.riwayat(&p, cx)),
            Layar::Aplikasi => gulir(self.aplikasi(&p, cx)),
            Layar::Setelan => gulir(self.setelan(&p, cx)),
            Layar::Tindakan(n) => gulir(self.tindakan(&p, n, cx)),
        };
        self.layani_menu(dasar, window, cx)
            .on_action(cx.listener(|s, _: &Kembali, w, cx| {
                if s.fokus_cari.is_focused(w) && s.dialog.is_none() {
                    s.filter_mut().input = Default::default();
                    s.fokus.focus(w);
                    s.hasil_berubah(cx);
                    return;
                }
                if s.tutup_dialog(cx).is_none() {
                    s.buka(s.layar.induk(), cx);
                }
                cx.notify();
            }))
            .child(self.sidebar(&p, cx))
            .child(
                div().flex_1().min_w_0().h_full().flex().flex_col()
                    .child(self.kepala(&p, judul, cx))
                    .children(self.alat_filter(&p, cx))
                    .children(self.pesan(&p, cx))
                    .child(div().flex_1().min_h_0().overflow_hidden().child(motion::masuk((if self.belum_berisi() { "bayangan" } else { "layar" }, self.layar.nomor()), self.arah, isi)))
                    .child(self.kaki(&p, cx)),
            )
            .children(self.gambar_dialog(&p, cx))
    }
}

struct Kesalahan(SharedString);

impl Render for Kesalahan {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let p = palet(window);
        div().size_full().flex().flex_col().gap_3().p_8().pt(px(48.)).bg(p.latar).text_color(p.teks).font_family(".SystemUIFont")
            .child(div().judul_halaman().child(t!("The togok config could not be read").to_string()))
            .child(div().text_sm().child(self.0.clone()))
            .child(div().text_sm().text_color(p.redup).child(t!("Fix that file, then open the app again. Nothing was changed.").to_string()))
    }
}

fn opsi(cx: &App, lebar: f32, tinggi: f32) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(lebar), px(tinggi)), cx))),
        window_min_size: Some(size(px(window_state::TERKECIL.0), px(window_state::TERKECIL.1))),
        titlebar: Some(TitlebarOptions { title: Some(crate::channel::NAME.into()), appears_transparent: true, traffic_light_position: None }),
        ..Default::default()
    }
}

/// True jika sedang memindah, memulihkan, menghapus, atau menukar aplikasinya sendiri; aplikasi menunggu sampai selesai.
fn jangan_putus(p: &Pusat) -> bool {
    let k = p.lihat();
    k.pembaruan.tahap == Tahap::Memasang || matches!(k.kerja, Some((k, _)) if k != Kerja::Pindai)
}

fn umum(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-q", Keluar, None),
        KeyBinding::new("cmd-w", Keluar, None),
        KeyBinding::new("escape", Kembali, None),
        KeyBinding::new("tab", Berikutnya, None),
        KeyBinding::new("shift-tab", Sebelumnya, None),
    ]);
    menu::pasang(cx);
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
        let o = window_state::opsi_awal(&pusat.cfg, cx);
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
