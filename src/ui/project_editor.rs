//! Pilihan proyek sementara. Hanya Save yang mengubah projects.json.
use super::*;
use crate::projects::{Daftar, Tanda, activity::{self, Saran}};
use std::path::Path;

struct Baris {
    path: PathBuf,
    nama: String,
    batas: Tanda,
    lama: Tanda,
    tanda: Tanda,
    saran: Option<Saran>,
}

pub(super) struct Editor {
    proyek: Arc<Daftar>,
    baris: Vec<Baris>,
    gulir: Gulir,
    galat: Option<Teks>,
    pencarian: Option<Arc<()>>,
    terbatas: Option<bool>,
}

impl Editor {
    fn buka(proyek: Arc<Daftar>) -> Result<Self, Teks> {
        let mut editor = Self { proyek, baris: vec![], gulir: Gulir::default(), galat: None, pencarian: None, terbatas: None };
        let gagal = |e: std::io::Error| t!("Could not list projects. {0}", e.to_string());
        let mut paths = HashSet::new();
        let mut terbaca = false;
        for akar in &editor.proyek.dev_roots {
            let isi = match std::fs::read_dir(akar) {
                Ok(isi) => isi,
                Err(e) => {
                    editor.galat = Some(t!("Could not open {0}. {1}", akar.display().to_string(), e.to_string()));
                    continue;
                }
            };
            terbaca = true;
            for entri in isi {
                let entri = entri.map_err(gagal)?;
                if entri.file_type().map_err(gagal)?.is_dir() && !entri.file_name().to_string_lossy().starts_with('.') {
                    paths.insert(entri.path());
                }
            }
            if akar.join(".git").exists() { paths.insert(akar.clone()); }
        }
        if !terbaca && let Some(e) = editor.galat.take() { return Err(e); }
        // Tanda lama dan proyek bertingkat tetap bisa dikelola saat editor dibuka lagi.
        for p in &editor.proyek.dilindungi {
            if editor.proyek.di_dalam_akar(p) && p.is_dir() { paths.insert(p.clone()); }
        }
        for p in paths { editor.tambah(p); }
        editor.urutkan();
        Ok(editor)
    }

    fn tambah(&mut self, path: PathBuf) {
        let nama = match self.proyek.dev_roots.as_slice() {
            [akar] if path == *akar => t!("Projects folder").to_string(),
            [akar] => path.strip_prefix(akar).unwrap_or(&path).display().to_string(),
            _ => path.display().to_string(),
        };
        let batas = self.proyek.batas(&path);
        let lama = self.proyek.pilihan.iter().rev().find(|(p, _)| *p == path).map_or(Tanda::Biasa, |(_, t)| *t);
        self.baris.push(Baris { path, nama, batas, lama, tanda: lama, saran: None });
    }

    fn sertakan(&mut self, path: &Path) {
        let path = nyata(path);
        if !self.proyek.di_dalam_akar(&path) || !path.is_dir() {
            self.galat = Some(t!("Choose a folder inside one of your project locations."));
            return;
        }
        self.galat = None;
        // Pindahkan ke atas agar pengguna langsung melihat pilihan Finder.
        if let Some(n) = self.baris.iter().position(|b| b.path == path) {
            self.baris[..=n].rotate_right(1);
        } else {
            self.tambah(path);
            self.baris.rotate_right(1);
        }
        self.gulir.ke_atas();
    }

    fn urutkan(&mut self) {
        self.baris.sort_by_cached_key(|b| (b.tanda != Tanda::Aktif, b.saran.is_none(), b.nama.to_lowercase(), b.nama.clone()));
    }

    fn hasil_saran(&mut self, hasil: activity::Hasil) {
        self.pencarian = None;
        self.terbatas = Some(hasil.terbatas);
        let mut saran: HashMap<_, _> = hasil.daftar.into_iter().collect();
        for b in &mut self.baris { b.saran = saran.remove(&b.path); }
        for (path, a) in saran {
            self.tambah(path);
            self.baris.last_mut().unwrap().saran = Some(a);
        }
        self.urutkan();
        self.gulir.ke_atas();
    }

    fn ubahan(&self) -> Vec<(PathBuf, Tanda)> {
        self.baris.iter().filter(|b| b.lama != b.tanda).map(|b| (b.path.clone(), b.tanda)).collect()
    }

    pub(super) fn gambar(&self, p: &Palet, dasar: Div, cfg: &Config, cx: &mut Context<Jendela>) -> Div {
        let mencari = self.pencarian.is_some();
        let kembali = cx.listener(|s, _, w, cx| s.tutup_proyek(w, cx));
        let mut daftar = div().id("daftar-proyek").flex().flex_col().pr_4();
        if self.baris.is_empty() {
            daftar = daftar.child(div().py_4().text_color(p.redup).child(t!("No project folders found. Choose a subfolder or add another location.").to_string()));
        }
        for (n, baris) in self.baris.iter().enumerate() {
            let aktif = if baris.tanda == Tanda::Aktif { t!("Pinned active") } else { t!("Pin Active") };
            let opsi = [("biasa", Tanda::Biasa, t!("Default")), ("aktif", Tanda::Aktif, aktif), ("lindung", Tanda::Dilindungi, t!("Protected"))];
            let aturan = match baris.batas {
                Tanda::Biasa => None,
                Tanda::Aktif => Some(t!("Active in config.toml")),
                Tanda::Dilindungi => Some(t!("Protected in config.toml")),
            };
            let saran = baris.saran.filter(|_| baris.tanda == Tanda::Biasa && baris.batas == Tanda::Biasa);
            let nama = if self.proyek.dev_roots.len() > 1 { cfg.singkat(&baris.path) } else { baris.nama.clone() };
            let lokasi = div().id(("nama-proyek", n)).flex_1().min_w_0().truncate().child(nama)
                .children(saran.map(|a| {
                    let alasan = match (a.git > 0, a.sumber > 0) {
                        (true, true) => t!("Git {0} · Source {1}", tanggal(a.git), tanggal(a.sumber)),
                        (true, _) => t!("Git commit {0}", tanggal(a.git)),
                        _ => t!("Source changed {0}", tanggal(a.sumber)),
                    };
                    div().id(("saran", n)).debug_selector(move || format!("saran-{n}")).keterangan()
                        .text_color(p.aksen).child(t!("Suggested · {0}", alasan).to_string())
                }))
                .children(aturan.map(|teks| div().keterangan().text_color(p.redup).child(teks.to_string())));
            daftar = daftar.child(div().flex_none().flex().items_center().gap_2().py_2().border_b_1().border_color(p.garis)
                .child(components::petunjuk(lokasi, baris.path.display().to_string().into()))
                .children(opsi.into_iter().map(|(id, tanda, nama)| {
                    let dipilih = tanda == baris.tanda;
                    let boleh = tanda == Tanda::Biasa || baris.batas == Tanda::Biasa ||
                        (baris.batas == Tanda::Aktif && tanda == Tanda::Dilindungi);
                    let warna = match tanda {
                        Tanda::Biasa => p.teks,
                        Tanda::Aktif => p.aksen,
                        Tanda::Dilindungi => p.hijau,
                    };
                    let sorot = p.sorot;
                    div().id((id, n)).flex_none().rounded_md().px_2().py(px(3.)).keterangan()
                        .debug_selector(move || format!("proyek-{id}-{n}").into())
                        .text_color(p.redup).border_1().border_color(transparent_black())
                        .when(dipilih, |b| b.bg(latar_status(warna)).border_color(if tanda == Tanda::Biasa { p.garis } else { warna })
                            .font_weight(FontWeight::SEMIBOLD).text_color(warna))
                        .when(!boleh && !dipilih, |b| b.opacity(0.45))
                        .child(nama.to_string())
                        .when(boleh, |b| b.tab_index(0).cursor_pointer().hover(move |s| s.bg(sorot))
                            .fokus(p, move |s| s.bg(sorot)).on_click(cx.listener(move |s, _, _, cx| {
                            if let Some(editor) = &mut s.editor_proyek {
                                editor.baris[n].tanda = tanda;
                                editor.galat = None;
                                cx.notify();
                            }
                        })))
                })));
        }
        let simpan = !self.baris.is_empty() && (!self.proyek.diketahui || self.baris.iter().any(|b| b.lama != b.tanda));
        let akar = match self.proyek.dev_roots.as_slice() {
            [akar] => cfg.singkat(akar),
            daftar => t!("{0} project locations", daftar.len()).to_string(),
        };
        let perubahan = self.baris.iter().filter(|b| b.lama != b.tanda).count();
        let ringkas = match perubahan {
            0 if !self.proyek.diketahui && simpan => t!("Save to confirm you have no active projects."),
            0 if self.baris.len() == 1 => t!("1 folder"),
            0 => t!("{0} folders", self.baris.len()),
            1 => t!("1 unsaved change"),
            n => t!("{0} unsaved changes", n),
        };
        dasar.justify_center().on_action(cx.listener(|s, _: &Kembali, w, cx| s.tutup_proyek(w, cx)))
            .child(div().w(px(680.)).h_full().pt_8().pb_5().flex().flex_col().gap_3().text_sm()
                .child(div().flex().items_center().gap_3()
                    .child(div().flex_1().min_w_0().child(div().judul_halaman().child(t!("Projects").to_string()))
                        .child(div().truncate().text_color(p.redup).child(akar)))
                    .child(components::tombol(p, "cari-aktif", if mencari { t!("Checking…") } else { t!("Find Active") }, !mencari)
                        .debug_selector(|| "cari-aktif".into())
                        .when(!mencari, |d| d.on_click(cx.listener(|s, _, _, cx| s.cari_aktif(cx)))))
                    .child(components::tombol(p, "tambah-proyek", t!("Add Folder…"), true)
                        .on_click(cx.listener(|s, _, _, cx| s.tambah_proyek(cx)))))
                .child(div().text_color(p.redup)
                    .child(div().child(t!("Pin Active keeps a project active until you choose Default. Protected keeps everything.").to_string()))
                    .child(div().child(t!("Default follows parent folders and config.toml. Review active builds manually before cleanup.").to_string())))
                .child(div().keterangan().text_color(p.redup).child(
                    if mencari { t!("Checking Git commits and source files…") }
                    else if self.terbatas == Some(true) { t!("Some folders couldn’t be read. Suggestions may be incomplete.") }
                    else if self.terbatas.is_some() && !self.baris.iter().any(|b| b.saran.is_some()) {
                        t!("No new suggestions in the last {0} days. You can still pin a project.", activity::HARI)
                    } else { t!("Find Active suggests projects with commits or source edits in the last {0} days. You decide what to pin.", activity::HARI) }.to_string()))
                .child(self.gulir.bungkus(p, daftar).flex_1())
                .when_some(self.galat.as_ref(), |d, e| d.child(div().keterangan().text_color(p.galat).child(e.to_string())))
                .child(div().flex().items_center().justify_end().gap_3()
                    .child(div().flex_1().keterangan().text_color(p.redup).child(ringkas.to_string()))
                    .child(components::tombol(p, "batal-proyek", t!("Cancel"), true).on_click(kembali))
                    .child(components::tombol_isi(p, "simpan-proyek", t!("Save"), p.biru, simpan)
                        .debug_selector(|| "simpan-proyek".into())
                        .when(simpan, |d| d.on_click(cx.listener(|s, _, w, cx| s.simpan_proyek(w, cx)))))))
    }
}

impl Jendela {
    pub(super) fn buka_proyek(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.galat_folder = None;
        match Editor::buka(self.pusat.cfg.proyek.kini()) {
            Ok(editor) => {
                self.editor_proyek = Some(editor);
                self.fokus.focus(w);
            }
            Err(e) => self.galat_folder = Some(e),
        }
        cx.notify();
    }

    fn cari_aktif(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.editor_proyek else { return };
        if editor.pencarian.is_some() { return; }
        let daftar = editor.baris.iter().map(|b| b.path.clone()).collect();
        let lewati = editor.baris.iter().filter(|b| b.tanda != Tanda::Biasa).map(|b| b.path.clone()).collect();
        let token = Arc::new(());
        let tugas = Arc::downgrade(&token);
        let sesi = tugas.clone();
        editor.pencarian = Some(token);
        let pusat = self.pusat.clone();
        let pekerjaan = cx.background_executor().spawn(async move {
            activity::cari(&pusat.cfg, daftar, lewati, || tugas.strong_count() == 0)
        });
        cx.spawn(async move |ini, cx| {
            let hasil = pekerjaan.await;
            let _ = ini.update(cx, |s, cx| {
                if sesi.upgrade().is_none() { return; }
                if let Some(editor) = &mut s.editor_proyek {
                    editor.hasil_saran(hasil);
                    cx.notify();
                }
            });
        }).detach();
        cx.notify();
    }

    fn tambah_proyek(&mut self, cx: &mut Context<Self>) {
        let pilihan = cx.prompt_for_paths(PathPromptOptions {
            files: false, directories: true, multiple: false, prompt: Some(t!("Add Folder").into()),
        });
        cx.spawn(async move |ini, cx| {
            let Ok(hasil) = pilihan.await else { return };
            let _ = ini.update(cx, |s, cx| {
                let Some(editor) = &mut s.editor_proyek else { return };
                match hasil {
                    Ok(Some(paths)) => if let Some(p) = paths.first() { editor.sertakan(p); },
                    Ok(None) => return,
                    Err(e) => editor.galat = Some(t!("Could not choose a folder. {0}", e.to_string())),
                }
                cx.notify();
            });
        }).detach();
    }

    fn tutup_proyek(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.editor_proyek = None;
        self.fokus_proyek.focus(w);
        cx.notify();
    }

    fn simpan_proyek(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.editor_proyek else { return };
        match self.pusat.tandai_proyek(&editor.ubahan()) {
            Ok(ulang) => {
                self.tutup_proyek(w, cx);
                self.sinkron(cx);
                if ulang { self.pindai_lagi(cx); }
            }
            Err(e) => {
                editor.galat = Some(e);
                cx.notify();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Config, Editor, Tanda};
    use std::fs;

    #[test]
    fn folder_bertingkat_ditampilkan_kembali_dan_tidak_boleh_keluar_dari_akar() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().canonicalize().unwrap();
        let dev = home.join("Projects");
        let api = dev.join("team/api");
        fs::create_dir_all(&api).unwrap();
        fs::create_dir(dev.join(".git-cache")).unwrap();
        std::os::unix::fs::symlink(&home, dev.join("outside")).unwrap();
        let cfg = Config::muat_dari(&home).unwrap();
        let mut e = Editor::buka(cfg.proyek.kini()).unwrap();
        assert_eq!(e.baris.len(), 1);
        e.sertakan(&dev.join("outside"));
        assert!(e.galat.is_some() && e.baris.len() == 1);
        e.sertakan(&api);
        e.baris[0].tanda = Tanda::Aktif;
        e.sertakan(&api);
        assert_eq!(e.baris.len(), 2);
        assert_eq!(e.ubahan(), [(api.clone(), Tanda::Aktif)]);
        cfg.proyek.tandai(&e.ubahan()).unwrap();
        let e = Editor::buka(Config::muat_dari(&home).unwrap().proyek.kini()).unwrap();
        assert!(e.baris.iter().any(|b| b.nama == "team/api" && b.tanda == Tanda::Aktif));
        assert!(e.ubahan().is_empty());
    }
}
