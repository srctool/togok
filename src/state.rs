//! Keadaan aplikasi untuk UI: hasil pindai, isi karantina, dan satu pekerjaan latar.
//! Tidak tahu apa-apa tentang tampilan, jadi bisa diuji tanpa membuka jendela.
use crate::apps::{self, Aplikasi};
use crate::big_files;
use crate::git::commit;
use crate::history::{self, Aksi, Pencatat, Tindakan};
use crate::language::Teks;
use crate::leftovers::{AplikasiTerpasang, SisaRoot};
use crate::quarantine::{self, Isi};
use crate::removed_apps;
use crate::rules::{Config, Kategori, Level};
use crate::running;
use crate::safety::tandai_terpakai;
use crate::scan::{Item, buang_anak, pindai_semua};
use crate::t;
use crate::trash::{self, Benda, Galat};
use crate::update::Rilis;
use crate::util::*;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

pub type Id = u64;

pub fn item(n: usize) -> Teks {
    if n == 1 { t!("1 item") } else { t!("{0} items", n) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kerja {
    Pindai,
    Bersihkan,
    Pulihkan,
    Hapus,
    Copot,
    KosongkanTrash,
    HapusRiwayat,
    Commit,
}

#[derive(Clone, Debug, Default)]
pub struct Hasil {
    pub jumlah: usize,
    pub ukuran: u64,
    /// (path, sebab)
    pub lewat: Vec<(String, Teks)>,
    pub gagal: Option<Teks>,
}

impl Hasil {
    fn gagal(s: Teks) -> Self {
        Self { gagal: Some(s), ..Self::default() }
    }

    fn gabung(&mut self, h: Self) {
        self.jumlah += h.jumlah;
        self.ukuran += h.ukuran;
        self.lewat.extend(h.lewat);
        self.gagal = self.gagal.take().or(h.gagal);
    }
}

#[derive(Clone, Debug)]
pub struct IsiKarantina {
    pub sesi: PathBuf,
    pub isi: Isi,
    pub jenis: Teks,
}

/// Pencarian file besar, yang berjalan terpisah dari pemindaian biasa.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pencarian {
    #[default]
    Belum,
    /// `lagi`: ada yang berubah selagi mencari, jadi perlu diulang.
    Berjalan { lagi: bool },
    Selesai,
}

/// Sejauh mana pembaruan Togok sudah berjalan.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tahap {
    #[default]
    Belum,
    Memeriksa,
    Terbaru,
    Ada,
    /// Jumlah byte yang sudah masuk; setelah penuh, unduhannya masih diperiksa.
    Mengunduh(u64),
    Siap,
    Memasang,
    /// Sudah ditukar; tinggal dibuka ulang.
    Terpasang,
}

#[derive(Clone, Debug, Default)]
pub struct Pembaruan {
    pub tahap: Tahap,
    pub rilis: Option<Rilis>,
    /// Sebab langkah terakhir gagal. Tahapnya kembali ke sebelum langkah itu.
    pub galat: Option<Teks>,
}

#[derive(Default)]
pub struct Keadaan {
    pub items: BTreeMap<Id, Item>,
    pub tertahan: HashMap<Id, Teks>,
    pub sudah_pindai: bool,
    pub besar: Pencarian,
    /// Ada yang dikeluarkan dari daftar Exclude dan belum pernah diukur.
    pub perlu_pindai: bool,
    /// Item sebelum ditandai "ignored", supaya bisa dikembalikan tanpa memindai ulang.
    semula: HashMap<Id, Item>,
    /// Yang masuk daftar Exclude setelah pemindaian terakhir selesai.
    baru_dikecualikan: Vec<PathBuf>,
    pub kerja: Option<(Kerja, Teks)>,
    pub hasil: Option<(Kerja, Hasil)>,
    pub karantina: Vec<IsiKarantina>,
    /// Yang terlama dulu, jadi nomor urutnya tidak berubah.
    pub riwayat: Vec<Tindakan>,
    pub aplikasi: Option<Vec<Aplikasi>>,
    mengukur: bool,
    /// Ada perubahan saat daftar aplikasi sedang dihitung, jadi perlu dihitung sekali lagi.
    ukur_lagi: bool,
    pub root: Option<Vec<SisaRoot>>,
    /// Isi Trash saat terakhir dilihat; None sebelum halamannya dibuka.
    pub sampah: Option<Result<Vec<Benda>, Galat>>,
    memuat_sampah: bool,
    pub pembaruan: Pembaruan,
    pub disk: (u64, u64),
    /// Naik setiap kali ada yang berubah, supaya UI tahu kapan harus menggambar ulang.
    pub versi: u64,
    nomor: Id,
}

pub struct Pusat {
    pub cfg: Config,
    keadaan: Mutex<Keadaan>,
    /// Aplikasi yang terbuka saat terakhir diperiksa.
    terbuka: Mutex<BTreeSet<String>>,
    memeriksa_terbuka: AtomicBool,
}

// yang cepat dulu supaya daftar segera terisi
const URUTAN: [&[Kategori]; 7] = [
    &[Kategori::Cache, Kategori::Junk],
    &[Kategori::Xcode],
    &[Kategori::Leftover],
    &[Kategori::Android],
    &[Kategori::Note],
    &[Kategori::Active],
    &[Kategori::Dev, Kategori::Project],
];

impl Keadaan {
    pub fn boleh_atur_folder(&self) -> bool {
        self.kerja.is_none() && !self.mengganti_aplikasi() && !matches!(self.besar, Pencarian::Berjalan { .. })
    }

    pub fn memindai(&self) -> bool {
        matches!(self.kerja, Some((Kerja::Pindai, _)))
    }

    /// Aplikasinya sedang ditukar dan sebentar lagi dibuka ulang.
    pub fn mengganti_aplikasi(&self) -> bool {
        matches!(self.pembaruan.tahap, Tahap::Memasang | Tahap::Terpasang)
    }

    /// Ganti item yang kena `lama` dengan `baru`.
    fn ganti_items(&mut self, lama: impl Fn(&Item) -> bool, baru: Vec<Item>) {
        self.items.retain(|_, i| !lama(i));
        self.tambah_items(baru);
        let Self { items, tertahan, semula, .. } = self;
        tertahan.retain(|id, _| items.contains_key(id));
        semula.retain(|id, _| items.contains_key(id));
    }

    /// Yang ditampilkan di Big files. File yang tidak bisa dipilih sendiri diwakili folder dari hasil
    /// pemindaian yang memuatnya, karena folder itu bisa dipilih atau punya penjelasan yang lebih tepat.
    pub fn tampil_besar(&self) -> HashSet<Id> {
        let (besar, lain): (Vec<_>, Vec<_>) = self.items.iter().partition(|(_, i)| i.kategori == Kategori::Besar);
        let wakil = |b: &Item| {
            let memuat = lain.iter().filter(|(_, w)| !w.diabaikan && di_dalam(&b.path, &w.path));
            memuat.max_by_key(|(_, w)| (w.level != Level::Catatan, w.path.as_os_str().len())).map(|(id, _)| **id)
        };
        besar.iter().map(|(id, b)| if b.level == Level::Catatan && !b.diabaikan { wakil(b).unwrap_or(**id) } else { **id }).collect()
    }

    fn tambah_items(&mut self, baru: Vec<Item>) {
        for i in baru {
            self.nomor += 1;
            self.items.insert(self.nomor, i);
        }
    }
}

impl Pusat {
    pub fn baru(cfg: Config) -> Arc<Self> {
        let p = Arc::new(Self { cfg, keadaan: Mutex::default(), terbuka: Mutex::default(), memeriksa_terbuka: AtomicBool::new(false) });
        p.segarkan();
        p
    }

    pub fn lihat(&self) -> MutexGuard<'_, Keadaan> {
        self.keadaan.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn ubah<R>(&self, f: impl FnOnce(&mut Keadaan) -> R) -> R {
        let mut k = self.lihat();
        k.versi += 1;
        f(&mut k)
    }

    /// Baca ulang isi karantina dan ruang disk.
    pub fn segarkan(&self) {
        let isi = quarantine::daftar(&self.cfg)
            .into_iter()
            .flat_map(|(s, d)| d.into_iter().map(move |i| (s.clone(), i)))
            .map(|(sesi, isi)| IsiKarantina { jenis: quarantine::jenis_isi(&isi, &self.cfg).into(), sesi, isi })
            .collect();
        let (d, r) = (disk(&self.cfg.home), history::baca(&self.cfg));
        self.ubah(|k| (k.karantina, k.disk, k.riwayat) = (isi, d, r));
    }

    /// Mulai pekerjaan di latar. False jika masih ada yang berjalan.
    fn mulai(self: &Arc<Self>, kerja: Kerja, f: impl FnOnce(&Pusat) -> Hasil + Send + 'static) -> bool {
        let bisa = self.ubah(|k| {
            let bisa = k.kerja.is_none() && !k.mengganti_aplikasi();
            if bisa {
                (k.kerja, k.hasil) = (Some((kerja, t!("Starting"))), None);
            }
            bisa
        });
        if bisa {
            let p = self.clone();
            std::thread::spawn(move || {
                let hasil = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&p)))
                    .unwrap_or_else(|_| Hasil { gagal: Some(t!("something went wrong inside the app")), ..Hasil::default() });
                p.segarkan();
                p.ubah(|k| (k.kerja, k.hasil) = (None, Some((kerja, hasil))));
            });
        }
        bisa
    }

    /// Gunakan slot kerja yang sama dengan Stash. Jendela menunggu sampai Git selesai.
    pub(crate) fn commit(self: &Arc<Self>, r: Arc<commit::Tinjauan>, tugas: commit::Tugas)
        -> Option<futures_channel::oneshot::Receiver<Result<commit::Hasil, Teks>>> {
        let (tx, rx) = futures_channel::oneshot::channel();
        self.mulai(Kerja::Commit, move |p| {
            p.pesan(r.cara.judul());
            let hasil = commit::jalankan(&r, tugas);
            let _ = tx.send(hasil);
            Hasil::default()
        }).then_some(rx)
    }

    fn pesan(&self, teks: Teks) {
        self.ubah(|k| {
            if let Some(x) = &mut k.kerja {
                x.1 = teks;
            }
        });
    }

    pub fn pindai(self: &Arc<Self>) -> bool {
        self.mulai(Kerja::Pindai, move |p| {
            p.ubah(|k| {
                k.ganti_items(|i| i.kategori != Kategori::Besar, vec![]);
                (k.sudah_pindai, k.perlu_pindai) = (false, false);
            });
            for grup in URUTAN {
                let mut baru = pindai_semua(&p.cfg, grup, p.cfg.min_mb, &|s| p.pesan(s));
                baru.iter_mut().for_each(|i| _ = i.abaikan(&p.cfg)); // daftarnya bisa berubah selagi memindai
                p.ubah(|k| k.tambah_items(baru));
            }
            p.ubah(|k| {
                k.sudah_pindai = true;
                k.baru_dikecualikan.clear(); // selama memindai belum tentu sempat diukur
            });
            Hasil::default()
        })
    }

    /// Cari file besar di latar. Dipanggil lagi selagi mencari berarti hasilnya diulang dari awal.
    pub fn cari_besar(self: &Arc<Self>) {
        let sedang = self.ubah(|k| {
            let sedang = matches!(k.besar, Pencarian::Berjalan { .. });
            k.besar = Pencarian::Berjalan { lagi: sedang };
            sedang
        });
        if sedang {
            return;
        }
        let p = self.clone();
        std::thread::spawn(move || while p.cari_besar_sekali() {});
    }

    /// True jika perlu diulang.
    fn cari_besar_sekali(&self) -> bool {
        let mut temu = big_files::cari(&self.cfg);
        tandai_terpakai(&mut temu, &self.cfg);
        self.ubah(|k| {
            temu.iter_mut().for_each(|i| _ = i.abaikan(&self.cfg)); // daftarnya bisa berubah selagi mencari
            k.ganti_items(|i| i.kategori == Kategori::Besar, temu);
            k.baru_dikecualikan.clear();
            let lagi = k.besar == Pencarian::Berjalan { lagi: true };
            k.besar = if lagi { Pencarian::Berjalan { lagi: false } } else { Pencarian::Selesai };
            lagi
        })
    }

    /// Hasil dari folder lama tidak boleh tetap menjadi sasaran Stash.
    /// Kembalikan true jika sebelumnya sudah ada pemindaian yang perlu diulang.
    pub fn atur_folder(&self, folder: &[&std::path::Path]) -> Result<bool, Teks> {
        self.ubah_proyek(|| {
            let lama = self.cfg.proyek.kini();
            // Disk yang dilepas tidak boleh menghalangi perubahan pada folder lain.
            for p in folder {
                if !lama.dev_roots.iter().any(|r| r == p) {
                    std::fs::read_dir(p).map_err(|e| t!("Could not open {0}. {1}", self.cfg.singkat(p), e.to_string()))?;
                }
            }
            self.cfg.proyek.atur_folder(folder)?;
            Ok(self.cfg.proyek.kini().dev_roots != lama.dev_roots)
        })
    }

    pub(crate) fn tandai_proyek(&self, daftar: &[(PathBuf, crate::projects::Tanda)]) -> Result<bool, Teks> {
        self.ubah_proyek(|| {
            let proyek = self.cfg.proyek.kini();
            for (path, _) in daftar {
                if !proyek.di_dalam_akar(path) || !path.is_dir() || crate::util::nyata(path) != *path {
                    return Err(t!("A project folder changed. Reopen the list and try again."));
                }
            }
            if daftar.is_empty() && proyek.diketahui { return Ok(false); }
            self.cfg.proyek.tandai(daftar)?;
            Ok(true)
        })
    }

    fn ubah_proyek(&self, simpan: impl FnOnce() -> Result<bool, Teks>) -> Result<bool, Teks> {
        self.ubah(|k| {
            if !k.boleh_atur_folder() { return Err(t!("Wait for the current task to finish.")); }
            if !simpan()? { return Ok(false); }
            let ulang = k.sudah_pindai;
            k.ganti_items(|_| true, vec![]);
            k.besar = Pencarian::Belum;
            k.sudah_pindai = false;
            k.perlu_pindai = false;
            Ok(ulang)
        })
    }

    /// Ubah batas Big files; daftarnya ikut dicari ulang jika sudah pernah dibuka.
    pub fn atur_min_besar(self: &Arc<Self>, mb: u64) -> Result<(), Teks> {
        self.cfg.setelan.atur_min_besar(mb)?;
        let dibuka = self.ubah(|k| k.besar != Pencarian::Belum);
        if dibuka {
            self.cari_besar();
        }
        Ok(())
    }

    pub fn bersihkan(self: &Arc<Self>, ids: Vec<Id>) -> bool {
        self.mulai(Kerja::Bersihkan, move |p| {
            let pilih = {
                let k = p.lihat();
                ids.iter().filter_map(|i| k.items.get(i)).filter(|i| i.level != Level::Catatan).cloned().collect()
            };
            let pilih = buang_anak(pilih);
            p.pesan(t!("Stashing {0}", item(pilih.len())));
            let h = match quarantine::pindahkan(&pilih, &p.cfg) {
                Ok(h) => h,
                Err(e) => return Hasil { gagal: Some(e.to_string().into()), ..Hasil::default() },
            };
            p.ubah(|k| {
                // item di dalam folder yang baru dipindah ikut hilang dari daftar
                k.items.retain(|_, i| !h.pindah.iter().any(|c| di_dalam(&i.path, &c.asal)));
                k.tertahan = k.items.iter()
                    .filter_map(|(id, i)| h.dilewati.iter().find(|(j, _)| j.path == i.path).map(|(_, s)| (*id, s.clone())))
                    .collect();
            });
            Hasil {
                jumlah: h.pindah.len(),
                ukuran: h.pindah.iter().map(|c| c.ukuran).sum(),
                lewat: h.dilewati.iter().map(|(i, s)| (p.cfg.singkat(&i.path), s.clone())).collect(),
                gagal: None,
            }
        })
    }

    fn pilihan(&self, pilih: &[PathBuf]) -> Vec<IsiKarantina> {
        self.lihat().karantina.iter().filter(|c| pilih.contains(&c.isi.karantina)).cloned().collect()
    }

    pub fn pulihkan(self: &Arc<Self>, pilih: Vec<PathBuf>) -> bool {
        self.mulai(Kerja::Pulihkan, move |p| {
            let mut catat = match Pencatat::mulai(&p.cfg, Aksi::Restore) {
                Ok(c) => c,
                Err(e) => return Hasil { gagal: Some(e.to_string().into()), ..Hasil::default() },
            };
            let (daftar, mut h) = (p.pilihan(&pilih), Hasil::default());
            for (n, c) in daftar.iter().enumerate() {
                p.pesan(t!("Restoring {0} of {1}", n + 1, daftar.len()));
                match quarantine::pulihkan(&c.sesi, Some(std::slice::from_ref(&c.isi.karantina)), &p.cfg, &mut catat) {
                    Ok((pulih, lewat)) => {
                        h.jumlah += pulih.len();
                        h.ukuran += pulih.iter().map(|x| x.ukuran).sum::<u64>();
                        h.lewat.extend(lewat.into_iter().map(|(a, s)| (p.cfg.singkat(&a), s)));
                    }
                    Err(e) => h.lewat.push((p.cfg.singkat(&c.isi.asal), e.to_string().into())),
                }
            }
            h
        })
    }

    /// Hapus permanen. UI hanya memanggil ini setelah dialog konfirmasi.
    pub fn hapus(self: &Arc<Self>, pilih: Vec<PathBuf>) -> bool {
        self.mulai(Kerja::Hapus, move |p| {
            let mut catat = match Pencatat::mulai(&p.cfg, Aksi::Delete) {
                Ok(c) => c,
                Err(e) => return Hasil { gagal: Some(e.to_string().into()), ..Hasil::default() },
            };
            let (daftar, mut h) = (p.pilihan(&pilih), Hasil::default());
            for (n, c) in daftar.iter().enumerate() {
                p.pesan(t!("Deleting {0} of {1}: {2}", n + 1, daftar.len(), p.cfg.singkat(&c.isi.asal)));
                match quarantine::hapus(&c.sesi, Some(std::slice::from_ref(&c.isi.karantina)), &p.cfg, &mut catat) {
                    Ok(()) => (h.jumlah, h.ukuran) = (h.jumlah + 1, h.ukuran + c.isi.ukuran),
                    Err(e) => h.lewat.push((p.cfg.singkat(&c.isi.asal), e.to_string().into())),
                }
            }
            h
        })
    }

    /// Lihat isi Trash di latar, satu kali pada satu waktu.
    pub fn muat_sampah(self: &Arc<Self>) {
        if self.ubah(|k| std::mem::replace(&mut k.memuat_sampah, true)) {
            return;
        }
        let p = self.clone();
        std::thread::spawn(move || {
            let isi = trash::buka(&p.cfg).isi();
            p.ubah(|k| (k.sampah, k.memuat_sampah) = (Some(isi), false));
        });
    }

    /// Hapus permanen `benda` dari Trash. UI hanya memanggil ini setelah dialog konfirmasi.
    pub fn kosongkan_sampah(self: &Arc<Self>, benda: Vec<Benda>) -> bool {
        let ini = self.clone();
        self.mulai(Kerja::KosongkanTrash, move |p| {
            p.pesan(t!("Emptying the Trash"));
            let mut catat = match Pencatat::mulai(&p.cfg, Aksi::Empty) {
                Ok(c) => c,
                Err(e) => return Hasil::gagal(e.to_string().into()),
            };
            let (folder, mut h) = (trash::folder(&p.cfg), Hasil::default());
            let hasil = trash::buka(&p.cfg).kosongkan(&benda, &mut |b| {
                let ukuran = b.ukuran.unwrap_or(0);
                (h.jumlah, h.ukuran) = (h.jumlah + 1, h.ukuran + ukuran);
                if let Err(e) = catat.catat_path(&folder.join(&b.nama), ukuran, "Trash".into(), String::new()) {
                    h.gagal = Some(t!("history could not be written: {0}", e.to_string()));
                }
            });
            match hasil {
                Ok(sisa) => h.lewat = sisa,
                Err(g) => h.gagal = Some(g.into()),
            }
            ini.muat_sampah();
            h
        })
    }

    pub fn hapus_riwayat(self: &Arc<Self>) -> bool {
        self.mulai(Kerja::HapusRiwayat, |p| match history::kosongkan(&p.cfg) {
            Ok(()) => Hasil { jumlah: p.lihat().riwayat.len(), ..Hasil::default() },
            Err(e) => Hasil::gagal(e.to_string().into()),
        })
    }

    /// Daftar aplikasi langsung tampil, lalu ukurannya menyusul satu per satu. Tanpa `ukur_ulang`,
    /// yang datanya tidak berubah memakai ukuran sebelumnya.
    pub fn muat_aplikasi(self: &Arc<Self>, ukur_ulang: bool) {
        let sedang = self.ubah(|k| {
            k.ukur_lagi = k.mengukur;
            std::mem::replace(&mut k.mengukur, true)
        });
        if sedang {
            return;
        }
        let p = self.clone();
        std::thread::spawn(move || {
            let apps = apps::daftar(&p.cfg);
            p.ubah(|k| if k.aplikasi.is_none() { k.aplikasi = Some(apps.clone()) });
            let root = removed_apps::root(&p.cfg);
            let mut hilang = removed_apps::hilang(&p.cfg, &root);
            let semua = p.ubah(|k| {
                // yang dibuang lewat Finder tetap diingat: datanya bisa saja hanya dikenali dari namanya
                let lama: Vec<Aplikasi> = k.aplikasi.take().unwrap_or_default();
                let mut ingat = lama.clone();
                ingat.retain(|a| !a.path.exists() && (a.data.iter().any(|d| d.0.exists()) || a.review.iter().any(|d| d.0.exists())) && !hilang.iter().any(|h| h.path == a.path));
                ingat.iter_mut().for_each(|a| (a.bekas, a.kunci) = (true, None));
                hilang.iter_mut().for_each(|h| h.data.retain(|d| !ingat.iter().any(|a| a.data.iter().any(|x| x.0 == d.0) || a.review.iter().any(|x| x.0 == d.0))));
                hilang.retain(|h| !h.bersih());
                let mut semua: Vec<Aplikasi> = apps.into_iter().chain(ingat).chain(hilang).collect();
                if !ukur_ulang {
                    for a in &mut semua {
                        let jalur = |a: &Aplikasi| a.data.iter().map(|d| d.0.clone()).chain(a.review.iter().map(|d| d.0.clone())).collect::<BTreeSet<_>>();
                        if let Some(l) = lama.iter().find(|l| l.terukur && l.path == a.path && jalur(l) == jalur(a)) {
                            (a.ukuran, a.data, a.review, a.terukur, a.catatan) = (l.ukuran, l.data.clone(), l.review.clone(), true, l.catatan.clone());
                            if a.bekas {
                                a.dibuka = l.dibuka.clone();
                            }
                        }
                    }
                }
                (k.aplikasi, k.root) = (Some(semua.clone()), Some(root));
                semua.retain(|a| !a.terukur);
                semua
            });
            paralel(semua, |mut a| {
                a.ukur();
                p.ubah(|k| {
                    if let Some(x) = k.aplikasi.iter_mut().flatten().find(|x| x.path == a.path) {
                        *x = a;
                    }
                });
            });
            let lagi = p.ubah(|k| {
                k.mengukur = false;
                k.aplikasi.iter_mut().for_each(|v| v.sort_by_key(|a| std::cmp::Reverse(a.total())));
                std::mem::take(&mut k.ukur_lagi)
            });
            if lagi {
                p.muat_aplikasi(false);
            }
        });
    }

    /// Lihat lagi item mana yang sedang dipakai, di latar. Tanpa `paksa`, hanya jika ada aplikasi yang
    /// dibuka atau ditutup sejak pemeriksaan terakhir.
    pub fn periksa_terbuka(self: &Arc<Self>, paksa: bool) {
        if self.lihat().kerja.is_some() || self.memeriksa_terbuka.swap(true, Ordering::AcqRel) {
            return;
        }
        let p = self.clone();
        std::thread::spawn(move || {
            let kini = running::aplikasi_terbuka();
            let berubah = std::mem::replace(&mut *p.terbuka.lock().unwrap_or_else(|e| e.into_inner()), kini.clone()) != kini;
            if paksa || berubah {
                p.perbarui_terbuka();
            }
            p.memeriksa_terbuka.store(false, Ordering::Release);
        });
    }

    fn perbarui_terbuka(&self) {
        let mut salinan = self.lihat().items.clone();
        tandai_terpakai(salinan.values_mut(), &self.cfg);
        let sama = |k: &Keadaan| k.items.iter().all(|(id, i)| salinan.get(id).is_none_or(|s| s.dipakai == i.dipakai));
        if sama(&self.lihat()) {
            return; // tidak ada yang perlu digambar ulang
        }
        self.ubah(|k| {
            for (id, i) in &mut k.items {
                // bisa saja baru dikecualikan selagi diperiksa
                if let Some(s) = salinan.remove(id).filter(|_| i.level != Level::Catatan) {
                    i.dipakai = s.dipakai;
                }
            }
        });
    }

    /// Tidak ada pekerjaan latar apa pun yang masih berjalan.
    pub fn diam(&self) -> bool {
        let k = self.lihat();
        let memperbarui = matches!(k.pembaruan.tahap, Tahap::Memeriksa | Tahap::Mengunduh(_) | Tahap::Memasang);
        k.kerja.is_none() && !self.memeriksa_terbuka.load(Ordering::Acquire) && !k.mengukur && !k.memuat_sampah && !memperbarui && !matches!(k.besar, Pencarian::Berjalan { .. })
    }

    pub fn melihat_sampah(&self) -> bool {
        self.lihat().memuat_sampah
    }

    pub fn mengukur_aplikasi(&self) -> bool {
        self.lihat().mengukur
    }

    /// Pindahkan aplikasi dan datanya ke Stash. Selama aplikasinya masih ada, datanya dicocokkan
    /// ulang; jika sudah dibuang lewat Finder, dipakai hasil pencocokan saat aplikasinya masih ada.
    pub fn copot(self: &Arc<Self>, daftar: Vec<PathBuf>) -> bool {
        let ini = self.clone();
        self.mulai(Kerja::Copot, move |p| {
            let apps = AplikasiTerpasang::baru(&p.cfg.folder_aplikasi);
            let (mut hasil, mut hilang) = (Hasil::default(), Vec::new());
            for path in daftar {
                let app = p.lihat().aplikasi.iter().flatten().find(|a| a.path == path).cloned();
                match app {
                    None => hasil.gabung(Hasil::gagal(t!("the app is no longer in the list"))),
                    Some(a) if path.exists() => hasil.gabung(p.copot_satu(&a)),
                    Some(a) if apps.punya(&a.nama, &a.id.to_lowercase()) => hasil.gabung(Hasil::gagal(t!("{0} is installed again; refresh the list first", &a.nama))),
                    Some(a) => hilang.push(a),
                }
            }
            if !hilang.is_empty() {
                hasil.gabung(p.simpan_bekas(hilang));
            }
            ini.muat_aplikasi(false); // sisa di folder sistem baru dikenali setelah aplikasinya hilang
            hasil
        })
    }

    fn hasil_pindah(&self, h: &quarantine::Hasil) -> Hasil {
        self.ubah(|k| k.items.retain(|_, i| !h.pindah.iter().any(|c| di_dalam(&i.path, &c.asal))));
        Hasil {
            jumlah: h.pindah.len(),
            ukuran: h.pindah.iter().map(|c| c.ukuran).sum(),
            lewat: h.dilewati.iter().map(|(i, s)| (self.cfg.singkat(&i.path), s.clone())).collect(),
            gagal: None,
        }
    }

    /// Perbarui satu aplikasi di daftar; yang tidak menyisakan apa pun dikeluarkan.
    fn perbarui(&self, app: Aplikasi) {
        self.ubah(|k| {
            k.root = None;
            let Some(v) = &mut k.aplikasi else { return };
            if !app.bekas || !app.bersih() {
                v.iter_mut().filter(|a| a.path == app.path).for_each(|a| *a = app.clone());
            } else {
                v.retain(|a| a.path != app.path);
            }
        });
    }

    fn simpan_bekas(&self, apps: Vec<Aplikasi>) -> Hasil {
        self.pesan(if apps.len() == 1 { t!("Stashing data of {0}", &apps[0].nama) } else { t!("Stashing data of {0} apps", apps.len()) });
        let h = match quarantine::simpan_bekas(apps.iter().map(|a| (a.nama.clone(), a.items())).collect(), &self.cfg) {
            Ok(h) => h,
            Err(e) => return Hasil::gagal(e.to_string().into()),
        };
        for mut a in apps {
            a.data.retain(|d| d.0.exists());
            a.bekas = true;
            self.perbarui(a);
        }
        self.hasil_pindah(&h)
    }

    fn copot_satu(&self, lama: &Aplikasi) -> Hasil {
        let path = &lama.path;
        self.pesan(t!("Uninstalling {0}", &lama.nama));
        let Some(mut app) = apps::daftar(&self.cfg).into_iter().find(|a| a.path == *path) else {
            return Hasil::gagal(t!("the app changed; refresh the list first"));
        };
        app.ukur();
        if let Some(s) = app.kunci {
            return Hasil::gagal(s);
        }
        let h = match quarantine::copot(&app.nama, &app.items(), &self.cfg) {
            Ok(h) => h,
            Err(e) => return Hasil::gagal(e.to_string().into()),
        };
        let mut hasil = self.hasil_pindah(&h);
        app.data.retain(|d| d.0.exists());
        if !path.exists() {
            // periksa ulang: yang masih ada harus disebut beserta alasannya, bukan ditinggal diam-diam
            app = apps::tersisa(&app, &self.cfg);
            app.ukur();
            app.bekas = true;
            hasil.lewat.extend(app.ditahan.iter().map(|(p, s)| (self.cfg.singkat(p), s.clone())));
        }
        self.perbarui(app);
        hasil
    }

    /// Pindahkan cache dan log satu aplikasi ke Stash; aplikasinya dan pengaturannya tetap.
    pub fn clean_data(self: &Arc<Self>, app: PathBuf) -> bool {
        self.mulai(Kerja::Copot, move |p| {
            let Some(mut a) = apps::daftar(&p.cfg).into_iter().find(|x| x.path == app) else {
                return Hasil::gagal(t!("the app changed; refresh the list first"));
            };
            a.ukur();
            let items = a.cache_items(&p.cfg);
            if items.is_empty() {
                return Hasil::gagal(t!("no cache left for {0}", &a.nama));
            }
            p.pesan(t!("Cleaning {0}", &a.nama));
            let h = match quarantine::stash_cache(&a.nama, &items, &p.cfg) {
                Ok(h) => h,
                Err(e) => return Hasil::gagal(e.to_string().into()),
            };
            let hasil = p.hasil_pindah(&h);
            a.data.retain(|d| d.0.exists());
            p.perbarui(a);
            hasil
        })
    }

    /// Tambahkan ke daftar Exclude. Yang sudah terlanjur ditemukan langsung ditandai.
    /// Hasilnya sebab untuk path yang tidak bisa ditambahkan.
    pub fn kecualikan(self: &Arc<Self>, daftar: &[PathBuf]) -> Vec<Teks> {
        let (mut masuk, mut gagal) = (Vec::new(), Vec::new());
        for p in daftar {
            match self.cfg.kecuali.tambah(p) {
                Ok(()) => masuk.push(p.clone()),
                Err(s) => gagal.push(s),
            }
        }
        self.ubah(|k| {
            if k.sudah_pindai || k.besar == Pencarian::Selesai {
                k.baru_dikecualikan.extend(masuk);
            }
        });
        self.kecuali_berubah();
        gagal
    }

    /// Keluarkan dari daftar Exclude. Yang sudah diukur sebelum ditandai langsung kembali.
    pub fn batal_kecuali(self: &Arc<Self>, daftar: &[PathBuf]) -> Result<(), Teks> {
        let mut cari_besar = false;
        let hasil = daftar.iter().try_for_each(|p| {
            self.cfg.kecuali.hapus(p)?;
            self.ubah(|k| {
                let n = k.baru_dikecualikan.len();
                k.baru_dikecualikan.retain(|x| x != p);
                let belum_diukur = k.baru_dikecualikan.len() == n;
                k.perlu_pindai |= belum_diukur && k.sudah_pindai;
                cari_besar |= belum_diukur && k.besar != Pencarian::Belum;
            });
            Ok(())
        });
        self.kecuali_berubah();
        if cari_besar {
            self.cari_besar();
        }
        hasil
    }

    fn kecuali_berubah(self: &Arc<Self>) {
        let apps = self.ubah(|k| {
            let Keadaan { items, semula, .. } = k;
            items.retain(|id, i| {
                let asli = i.clone();
                if i.abaikan(&self.cfg) {
                    if !asli.diabaikan {
                        semula.insert(*id, asli);
                    }
                    return true;
                }
                match semula.remove(id) {
                    Some(x) => *i = x,
                    None => return !i.diabaikan, // belum pernah diukur, baru muncul setelah dipindai ulang
                }
                true
            });
            k.tertahan.retain(|id, _| k.items.get(id).is_some_and(|i| !i.diabaikan));
            k.root = None;
            k.aplikasi.is_some()
        });
        if apps {
            self.muat_aplikasi(false);
        }
    }

    /// Jalankan satu langkah pembaruan di latar. False jika sekarang belum boleh.
    fn langkah(self: &Arc<Self>, boleh: impl Fn(&Keadaan) -> bool, selama: Tahap, f: impl FnOnce(&Pusat) -> Result<Tahap, Teks> + Send + 'static) -> bool {
        if !crate::channel::PRODUCTION && self.cfg.sumber.app.is_none() {
            return false;
        }
        let semula = self.ubah(|k| {
            boleh(k).then(|| {
                k.pembaruan.galat = None;
                std::mem::replace(&mut k.pembaruan.tahap, selama)
            })
        });
        let Some(semula) = semula else { return false };
        let p = self.clone();
        std::thread::spawn(move || {
            let hasil = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&p))).unwrap_or_else(|_| Err(t!("something went wrong inside the app")));
            p.ubah(|k| match hasil {
                Ok(t) => k.pembaruan.tahap = t,
                Err(g) => (k.pembaruan.tahap, k.pembaruan.galat) = (semula, Some(g)),
            });
        });
        true
    }

    fn rilis(&self) -> Result<Rilis, Teks> {
        self.lihat().pembaruan.rilis.clone().ok_or(t!("there is no update"))
    }

    /// Cari versi baru Togok.
    pub fn periksa_pembaruan(self: &Arc<Self>) -> bool {
        self.langkah(|k| matches!(k.pembaruan.tahap, Tahap::Belum | Tahap::Terbaru | Tahap::Ada), Tahap::Memeriksa, |p| {
            let rilis = p.cfg.sumber.cari()?;
            let tahap = if rilis.is_some() { Tahap::Ada } else { Tahap::Terbaru };
            p.ubah(|k| k.pembaruan.rilis = rilis);
            Ok(tahap)
        })
    }

    pub fn unduh_pembaruan(self: &Arc<Self>) -> bool {
        self.langkah(|k| k.pembaruan.tahap == Tahap::Ada, Tahap::Mengunduh(0), |p| {
            let mut terakhir = 0;
            p.cfg.sumber.unduh(&p.rilis()?, &mut |n| {
                if n != std::mem::replace(&mut terakhir, n) {
                    p.ubah(|k| k.pembaruan.tahap = Tahap::Mengunduh(n));
                }
            })?;
            Ok(Tahap::Siap)
        })
    }

    /// Ganti aplikasinya. Tidak selama ada yang sedang dipindah atau dihapus, karena sesudahnya
    /// aplikasi dibuka ulang.
    pub fn pasang_pembaruan(self: &Arc<Self>) -> bool {
        let boleh = |k: &Keadaan| k.pembaruan.tahap == Tahap::Siap && (k.kerja.is_none() || k.memindai());
        self.langkah(boleh, Tahap::Memasang, |p| p.cfg.sumber.pasang(&p.rilis()?).map(|()| Tahap::Terpasang))
    }

    /// Cari lokasi yang butuh root, sekali saja, di latar.
    pub fn muat_root(self: &Arc<Self>) {
        let p = self.clone();
        std::thread::spawn(move || {
            let r = removed_apps::root(&p.cfg);
            p.ubah(|k| k.root = Some(r));
        });
    }
}
