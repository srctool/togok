//! Lokasi yang sama dipakai saat pertama masuk dan di Settings.
use super::*;

fn opsi_folder() -> PathPromptOptions {
    PathPromptOptions { files: false, directories: true, multiple: true, prompt: Some(t!("Add Folders").into()) }
}

impl Jendela {
    pub(in crate::ui) fn folder_proyek(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let cfg = &self.pusat.cfg;
        let proyek = cfg.proyek.kini();
        let akar = &proyek.dev_roots;
        let aktif = self.pusat.lihat().boleh_atur_folder();
        let tombol = components::tombol(p, "pilih-folder", t!("Add Folders…"), aktif)
            .debug_selector(|| "pilih-folder".into())
            .when(self.sambutan, |d| d.track_focus(&self.fokus_folder))
            .when(aktif, |d| d.on_click(cx.listener(|s, _, _, cx| s.pilih_folder(cx))));
        let daftar = div().id("lokasi-proyek").flex().flex_col()
            .when(self.sambutan, |d| d.pr_3())
            .children(akar.iter().enumerate().map(|(n, folder)| {
                let path = cfg.singkat(folder);
                let lokasi = div().id(("lokasi", n)).flex_1().min_w_0().keterangan().text_color(p.redup)
                    .truncate().child(components::path(p, path.clone()));
                div().flex_none().flex().items_center().gap_2().min_h(px(24.))
                    .child(components::petunjuk(lokasi, path.into()))
                    .when(!self.folder_ada.contains(folder), |d| d.child(components::status(p.kuning, t!("Not found"))))
                    .when(akar.len() > 1, |d| {
                        let lepas = components::tombol(p, ("lepas-folder", n), t!("Remove"), aktif)
                            .debug_selector(move || format!("lepas-folder-{n}"))
                            .when_some(self.fokus_lepas.get(n).filter(|_| self.sambutan), |d, f| d.track_focus(f))
                            .when(aktif, |d| d.on_click(cx.listener(move |s, _, w, cx| {
                                let proyek = s.pusat.cfg.proyek.kini();
                                let mut folder: Vec<_> = proyek.dev_roots.iter().map(PathBuf::as_path).collect();
                                folder.remove(n);
                                s.atur_folder(&folder, cx);
                                if s.sambutan { s.fokus_folder.focus(w); }
                            })));
                        d.child(components::petunjuk(lepas, t!("Remove from this list. Files stay in place.")))
                    })
            }));
        div().flex().flex_col().gap_1().px_3()
            .when(self.sambutan, |d| d.py_2().rounded_lg().bg(p.sorot))
            .child(div().flex().items_center().gap_2()
                .child(div().flex_1().text_sm().font_weight(FontWeight::MEDIUM).child(t!("Project locations").to_string()))
                .when(!self.sambutan && proyek.folder_dipilih, |d| {
                    let dasar = cfg.singkat(cfg.proyek.folder_dasar());
                    let reset = components::tombol(p, "folder-asal", t!("Reset"), aktif)
                        .debug_selector(|| "folder-asal".into())
                        .when(aktif, |d| d.on_click(cx.listener(|s, _, _, cx| s.atur_folder(&[], cx))));
                    d.child(components::petunjuk(reset, t!("Use only {0}", dasar)))
                })
                .child(tombol)
                .when(!self.folder_ada.is_empty(), |d| {
                    d.child(components::tombol(p, "atur-proyek", t!("Manage Projects…"), aktif)
                        .track_focus(&self.fokus_proyek).debug_selector(|| "atur-proyek".into())
                        .when(aktif, |b| b.on_click(cx.listener(|s, _, w, cx| s.buka_proyek(w, cx)))))
                }))
            .child(if self.sambutan { self.gulir_folder.bungkus(p, daftar).max_h(px(48.)) } else { div().child(daftar) })
            .when_some(self.galat_folder.as_ref(), |d, e| {
                let pesan = div().id("galat-folder").keterangan().text_color(p.galat).truncate().child(e.to_string());
                d.child(components::petunjuk(pesan, e.clone()))
            })
            .when(!aktif, |d| d.child(div().keterangan().text_color(p.redup).child(t!("Wait for the current task to finish before changing folders.").to_string())))
    }

    fn pilih_folder(&mut self, cx: &mut Context<Self>) {
        let pilihan = cx.prompt_for_paths(opsi_folder());
        cx.spawn(async move |ini, cx| {
            let Ok(hasil) = pilihan.await else { return };
            let _ = ini.update(cx, |s, cx| match hasil {
                Ok(Some(paths)) => s.tambah_folder(&paths, cx),
                Ok(None) => {}
                Err(e) => {
                    s.galat_folder = Some(t!("Could not choose folders. {0}", e.to_string()));
                    cx.notify();
                }
            });
        }).detach();
    }

    pub(in crate::ui) fn tambah_folder(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        if paths.is_empty() { return; }
        let cfg = &self.pusat.cfg;
        let proyek = cfg.proyek.kini();
        let mut semua: Vec<_> = proyek.dev_roots.iter().map(PathBuf::as_path).collect();
        // Jangan simpan lokasi tebakan jika belum ada folder pengembangan.
        if !proyek.folder_dipilih && !cfg.file_config.exists() && self.folder_ada.is_empty() {
            semua.clear();
        }
        semua.extend(paths.iter().map(PathBuf::as_path));
        self.atur_folder(&semua, cx);
    }

    pub(in crate::ui) fn atur_folder(&mut self, folder: &[&std::path::Path], cx: &mut Context<Self>) {
        self.galat_folder = None;
        match self.pusat.atur_folder(folder) {
            Ok(ulang) => {
                let proyek = self.pusat.cfg.proyek.kini();
                self.folder_ada = proyek.dev_roots.iter().filter(|p| p.is_dir()).cloned().collect();
                self.fokus_lepas = proyek.dev_roots.iter().map(|_| cx.focus_handle()).collect();
                self.sinkron(cx);
                if ulang { self.pindai_lagi(cx); }
            }
            Err(e) => self.galat_folder = Some(e),
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn finder_memilih_beberapa_folder() {
        let opsi = super::opsi_folder();
        assert!(opsi.directories && !opsi.files && opsi.multiple);
    }
}
