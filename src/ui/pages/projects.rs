//! Lokasi yang sama dipakai saat pertama masuk dan di Settings.
use super::*;

fn opsi_folder() -> PathPromptOptions {
    PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(t!("Choose Folder").into()) }
}

impl Jendela {
    pub(in crate::ui) fn folder_proyek(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let cfg = &self.pusat.cfg;
        let proyek = cfg.proyek.kini();
        let path = cfg.singkat(&proyek.dev_root);
        let aktif = self.pusat.lihat().boleh_atur_folder();
        let judul = if self.folder_ada { t!("Projects folder") } else { t!("Projects folder not found") };
        let tombol = components::tombol(p, "pilih-folder", t!("Choose Folder…"), aktif)
            .debug_selector(|| "pilih-folder".into())
            .when(self.sambutan, |d| d.track_focus(&self.fokus_folder))
            .when(aktif, |d| d.on_click(cx.listener(|s, _, _, cx| s.pilih_folder(cx))));
        let lokasi = div().id("lokasi-proyek").flex_1().min_w_0()
            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(judul.to_string()))
            .child(div().keterangan().text_color(if self.folder_ada { p.redup } else { p.kuning })
                .truncate().child(path.clone()));
        div().flex().flex_col().gap_1().px_3()
            .when(self.sambutan, |d| d.py_2().rounded_lg().bg(p.sorot))
            .child(div().flex().items_center().gap_2()
                .child(components::petunjuk(lokasi, path.into()))
                .when(!self.sambutan && proyek.dev_root != cfg.proyek.folder_dasar(), |d| {
                    let dasar = cfg.singkat(cfg.proyek.folder_dasar());
                    let reset = components::tombol(p, "folder-asal", t!("Reset"), aktif)
                        .debug_selector(|| "folder-asal".into())
                        .when(aktif, |d| d.on_click(cx.listener(|s, _, _, cx| s.atur_folder(None, cx))));
                    d.child(components::petunjuk(reset, t!("Use {0}", dasar)))
                })
                .child(tombol)
                .when(self.folder_ada, |d| {
                    d.child(components::tombol(p, "atur-proyek", t!("Manage Projects…"), aktif)
                        .track_focus(&self.fokus_proyek).debug_selector(|| "atur-proyek".into())
                        .when(aktif, |b| b.on_click(cx.listener(|s, _, w, cx| s.buka_proyek(w, cx)))))
                }))
            .when_some(self.galat_folder.as_ref(), |d, e| d.child(div().keterangan().text_color(p.galat).child(e.to_string())))
            .when(!aktif, |d| d.child(div().keterangan().text_color(p.redup).child(t!("Wait for the current task to finish before changing folders.").to_string())))
    }

    pub(in crate::ui) fn pilih_folder(&mut self, cx: &mut Context<Self>) {
        let pilihan = cx.prompt_for_paths(opsi_folder());
        cx.spawn(async move |ini, cx| {
            let Ok(hasil) = pilihan.await else { return };
            let _ = ini.update(cx, |s, cx| match hasil {
                Ok(Some(paths)) => {
                    if let Some(path) = paths.first() { s.atur_folder(Some(path), cx); }
                }
                Ok(None) => {}
                Err(e) => {
                    s.galat_folder = Some(t!("Could not choose a folder. {0}", e.to_string()));
                    cx.notify();
                }
            });
        }).detach();
    }

    pub(in crate::ui) fn atur_folder(&mut self, folder: Option<&std::path::Path>, cx: &mut Context<Self>) {
        self.galat_folder = None;
        match self.pusat.atur_folder(folder) {
            Ok(ulang) => {
                self.folder_ada = self.pusat.cfg.proyek.kini().dev_root.is_dir();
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
    fn finder_memilih_satu_folder() {
        let opsi = super::opsi_folder();
        assert!(opsi.directories && !opsi.files && !opsi.multiple);
    }
}
