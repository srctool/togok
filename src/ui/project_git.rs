//! Baca Git hanya untuk proyek yang dibuka. Tugas jendela dibatalkan saat berpindah halaman.
use super::*;

#[derive(Default)]
pub(super) struct Pemeriksaan {
    tugas: Option<Task<()>>,
    pub(super) menyiapkan: Option<Task<()>>,
    /// Repo yang diperiksa dan alasannya. None jika tidak ada repo.
    hasil: Option<(PathBuf, Vec<Teks>)>,
}

/// Proyek aktif bisa berupa subfolder monorepo, jadi `.git` dicari sampai folder pengembangan.
fn repo_dari(path: &std::path::Path, akar: &std::path::Path) -> std::io::Result<Option<PathBuf>> {
    for p in path.ancestors().take_while(|p| p.starts_with(akar)) {
        if p.join(".git").try_exists()? { return Ok(Some(p.to_path_buf())); }
    }
    Ok(None)
}

impl Jendela {
    pub(super) fn proyek_terbuka(&self) -> Option<&PathBuf> {
        match self.layar {
            Layar::Jenis(j) if self.per_proyek => self.proyek_dev[j].as_ref(),
            _ => None,
        }
    }

    pub(super) fn periksa_proyek(&mut self, cx: &mut Context<Self>) {
        self.git_proyek = Pemeriksaan::default();
        self.pemulihan = Default::default();
        self.periksa_perintah(cx);
        let Some(path) = self.proyek_terbuka().cloned() else { return };
        let pusat = self.pusat.clone();
        let baca = cx.background_executor().spawn(async move {
            let proyek = pusat.cfg.proyek.kini();
            let akar = proyek.akar_dari(&path)?;
            match repo_dari(&path, akar) {
                Ok(repo) => repo.map(|r| {
                    let tertunda = crate::git::commit::sync_tertunda(&r).ok().flatten();
                    let m = crate::git::masalah(&r, &pusat.cfg);
                    (r, m, tertunda)
                }),
                Err(_) => Some((path, vec![t!("Git metadata could not be read.")], None)),
            }
        });
        self.git_proyek.tugas = Some(cx.spawn(async move |ini, cx| {
            let hasil = baca.await;
            let _ = ini.update(cx, |s, cx| {
                if let Some((repo, m, tertunda)) = hasil {
                    s.git_proyek.hasil = Some((repo.clone(), m));
                    // Sync terputus dikenali saat proyek dibuka lagi: tawarkan lanjut atau batal.
                    if let Some(k) = tertunda
                        && s.sync_ditawarkan.as_ref() != Some(&repo)
                        && s.dialog.is_none()
                        && !s.sibuk()
                    {
                        s.sync_ditawarkan = Some(repo.clone());
                        s.buka_konflik(repo, k, cx);
                    }
                }
                s.git_proyek.tugas = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn alasan_git(&self, p: &Palet, aktif: bool, cx: &mut Context<Self>) -> Div {
        let dasar = div().mx_3().mb_3().flex().flex_col().gap_1().keterangan().text_color(p.redup);
        if self.git_proyek.tugas.is_some() {
            return dasar.child(self.sedang(p, "baca-git", t!("Checking local Git history…")));
        }
        let (judul, warna, ket) = match &self.git_proyek.hasil {
            None => (t!("No Git repository here"), p.redup, t!("Check your backup before removing the project.")),
            Some((_, m)) if m.is_empty() => (t!("No local Git warnings"), p.teks, t!("Remote availability hasn’t been verified.")),
            Some(_) => (t!("Review before removing this project"), p.kuning,
                t!("Keep a backup or mark the project Protected in Manage Projects.")),
        };
        let induk = self.git_proyek.hasil.as_ref().map(|h| &h.0).filter(|r| Some(*r) != self.proyek_terbuka());
        dasar.child(div().flex().items_center().justify_between()
            .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(warna).child(judul.to_string()))
            .child(div().flex().items_center().gap_3()
                .when_some(self.git_proyek.hasil.as_ref(), |d, (repo, _)| d.child(self.tombol_commit(p, repo.clone(), aktif, cx)))
                .child(components::tautan(p, "ulang-git", t!("Check again")).debug_selector(|| "ulang-git".into())
                    .on_click(cx.listener(|s, _, _, cx| s.periksa_proyek(cx))))))
            .when(self.git_proyek.menyiapkan.is_some(), |d| d.child(self.sedang(p, "cek-commit", t!("Checking files…"))))
            .children(induk.map(|r| div().debug_selector(|| "repo-induk".into())
                .child(t!("Part of the repository {0}. These checks cover all of it.", self.pusat.cfg.singkat(r)).to_string())))
            .children(self.git_proyek.hasil.iter().flat_map(|h| &h.1).enumerate().map(|(n, alasan)| {
                div().id(("risiko-git", n)).debug_selector(move || format!("risiko-git-{n}"))
                    .text_color(p.teks).child(format!("• {alasan}"))
            }))
            .child(ket.to_string())
    }
}
