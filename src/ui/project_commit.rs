//! Tinjau perubahan Git secara terpisah dari pilihan pembersihan.
use super::*;
use crate::git::commit::{self, Cara, Tinjauan};

#[derive(Default)]
pub(super) struct Form {
    tinjauan: Option<Arc<Tinjauan>>,
    pilih: Vec<bool>,
    fokus: Vec<FocusHandle>,
    pub(super) pesan: search::Input,
    pub(super) berjalan: bool,
    pub(super) hasil: Option<Result<Teks, Teks>>,
    konflik: Option<Box<commit::Konflik>>,
}

impl Form {
    fn siap(&self) -> bool {
        !self.berjalan && self.hasil.is_none() && self.pilih.contains(&true) && !self.pesan.teks.trim().is_empty()
    }

    fn siap_konflik(&self) -> bool {
        self.konflik.as_ref().is_some_and(|k| k.siap())
    }
}

impl Jendela {
    pub(super) fn tombol_commit(&self, p: &Palet, repo: PathBuf, aktif: bool, cx: &mut Context<Self>) -> Div {
        let aktif = aktif && self.git_proyek.menyiapkan.is_none();
        let langsung = repo.clone();
        div()
            .flex()
            .items_center()
            .gap(px(1.))
            .child(
                components::tombol(p, "commit", t!("Commit…"), aktif)
                    .debug_selector(|| "commit".into())
                    .when(aktif, |d| d.on_click(cx.listener(move |s, _, _, cx| s.siapkan_commit(langsung.clone(), Cara::Commit, cx)))),
            )
            .child(
                components::petunjuk(
                    components::tombol(p, "opsi-commit", "▾", aktif).debug_selector(|| "opsi-commit".into()),
                    t!("Commit and push options"),
                )
                .when(aktif, |d| {
                    d.on_click(cx.listener(move |s, _, _, cx| {
                        let menu = [Cara::Commit, Cara::Push, Cara::Sync].map(|c| Some((c, c.judul())));
                        let pilihan = context_menu::tampilkan(&menu);
                        let repo = repo.clone();
                        let proyek = s.proyek_terbuka().cloned();
                        cx.spawn(async move |ini, cx| {
                            let Ok(n) = pilihan.await else { return };
                            let Some(Some((cara, _))) = menu.get(n) else { return };
                            let _ = ini.update(cx, |s, cx| {
                                if proyek.as_ref() == s.proyek_terbuka() && s.dialog.is_none() {
                                    s.siapkan_commit(repo, *cara, cx);
                                }
                            });
                        })
                        .detach();
                    }))
                }),
            )
    }

    pub(super) fn siapkan_commit(&mut self, repo: PathBuf, cara: Cara, cx: &mut Context<Self>) {
        if self.sibuk() || self.dialog.is_some() || self.git_proyek.menyiapkan.is_some() {
            return;
        }
        self.pemberitahuan = None;
        let baca = cx.background_executor().spawn(async move { commit::tinjau(&repo, cara) });
        self.git_proyek.menyiapkan = Some(cx.spawn(async move |ini, cx| {
            let hasil = baca.await;
            let _ = ini.update(cx, |s, cx| {
                s.git_proyek.menyiapkan = None;
                if s.dialog.is_some() || s.sibuk() {
                    return;
                }
                match hasil {
                    Ok(r) => {
                        s.commit = Form {
                            pilih: r.files.iter().map(|f| f.status != '?').collect(),
                            fokus: if r.staged { vec![] } else { r.files.iter().map(|_| cx.focus_handle()).collect() },
                            tinjauan: Some(Arc::new(r)),
                            ..Default::default()
                        };
                        s.buka_dialog(Dialog::Commit, cx);
                    }
                    Err(e) => s.pemberitahuan = Some(e.into()),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Tawarkan sync yang terputus saat proyek dibuka lagi: lanjut atau batal.
    pub(super) fn buka_konflik(&mut self, repo: PathBuf, k: commit::Konflik, cx: &mut Context<Self>) {
        match commit::tinjau_sinkron(&repo) {
            Ok(r) => {
                self.commit = Form { tinjauan: Some(Arc::new(r)), konflik: Some(Box::new(k)), ..Default::default() };
                self.buka_dialog(Dialog::Commit, cx);
            }
            Err(e) => self.pemberitahuan = Some(e.into()),
        }
    }

    pub(super) fn fokus_commit(&self, w: &mut Window, balik: bool) {
        let f = &self.commit;
        if f.berjalan {
            return;
        }
        // Saat konflik, hanya tombol batal, Abort Sync, dan lanjut yang tampil di dialog.
        if let Some(k) = &f.konflik {
            let mut tombol = vec![&self.fokus_batal, &self.fokus_abort];
            if k.siap() {
                tombol.push(&self.fokus_lanjut);
            }
            let n = tombol.len();
            let tujuan = match tombol.iter().position(|t| t.is_focused(w)) {
                Some(i) => tombol[(i + if balik { n - 1 } else { 1 }) % n],
                None => &self.fokus_batal,
            };
            tujuan.focus(w);
            return;
        }
        let mut tombol = vec![&self.fokus_batal];
        if f.hasil.is_none() {
            tombol.extend(&f.fokus);
            tombol.push(&self.fokus_cari);
            if f.siap() {
                tombol.push(&self.fokus_lanjut);
            }
        }
        let n = tombol.len();
        let tujuan = match tombol.iter().position(|t| t.is_focused(w)) {
            Some(i) => tombol[(i + if balik { n - 1 } else { 1 }) % n],
            None if f.hasil.is_none() => &self.fokus_cari,
            _ => &self.fokus_batal,
        };
        tujuan.focus(w);
        if let Some(i) = f.fokus.iter().position(|x| x == tujuan) {
            self.gulir_dialog.ke_baris(i);
        }
    }

    fn kirim_commit(&mut self, cx: &mut Context<Self>) {
        let f = &mut self.commit;
        if f.berjalan || f.hasil.is_some() {
            return;
        }
        let Some(r) = f.tinjauan.clone() else { return };
        let tugas = if let Some(k) = f.konflik.as_ref() {
            if !k.siap() {
                return;
            }
            commit::Tugas::Atasi(k.clone(), commit::Aksi::Lanjut)
        } else if f.siap() {
            commit::Tugas::Buat(f.pilih.clone(), f.pesan.teks.clone())
        } else {
            return;
        };
        self.jalankan_tugas(r, tugas, cx);
    }

    fn aksi_konflik(&mut self, aksi: commit::Aksi, cx: &mut Context<Self>) {
        let f = &mut self.commit;
        if f.berjalan || f.hasil.is_some() {
            return;
        }
        let Some(k) = f.konflik.clone() else { return };
        let Some(r) = f.tinjauan.clone() else { return };
        self.jalankan_tugas(r, commit::Tugas::Atasi(k, aksi), cx);
    }

    fn jalankan_tugas(&mut self, r: Arc<Tinjauan>, tugas: commit::Tugas, cx: &mut Context<Self>) {
        let Some(hasil) = self.pusat.commit(r, tugas) else {
            self.commit.hasil = Some(Err(t!("Another task is running. Try again when it finishes.")));
            cx.notify();
            return;
        };
        self.commit.berjalan = true;
        cx.spawn(async move |ini, cx| {
            let hasil = hasil.await.unwrap_or_else(|_| Err(t!("Git was interrupted. Check git status and git log before retrying.")));
            let _ = ini.update(cx, |s, cx| {
                s.commit.berjalan = false;
                // Konflik mengembalikan daftar terbaru; galat resolusi tinggal di Konflik.
                // Err berarti keadaan repo berubah dari luar Togok, jadi dialog cukup menampilkan hasil.
                match hasil {
                    Ok(commit::Hasil::Selesai(x)) => {
                        s.commit.konflik = None;
                        s.commit.hasil = Some(Ok(x));
                    }
                    Ok(commit::Hasil::Konflik(k)) => {
                        s.commit.konflik = Some(k);
                        s.commit.hasil = None;
                    }
                    Err(e) => {
                        s.commit.konflik = None;
                        s.commit.hasil = Some(Err(e));
                    }
                }
                s.gulir_dialog.ke_atas();
                s.periksa_proyek(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn dialog_commit(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let f = &self.commit;
        let r = f.tinjauan.as_ref().expect("dialog setelah tinjauan siap");
        let lokasi = self.pusat.cfg.singkat(&r.repo).escape_debug().to_string();
        let judul = r.cara.judul();
        let mut kartu = div()
            .occlude()
            .w(px(544.))
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .rounded_xl()
            .bg(p.kartu)
            .border_1()
            .border_color(p.garis)
            .shadow_lg()
            .text_sm()
            .child(div().font_weight(FontWeight::SEMIBOLD).text_size(px(15.)).child(judul.to_string()))
            .child(components::petunjuk(div().id("repo-commit").truncate().child(lokasi.clone()), lokasi.into()));
        let tutup = components::tombol(p, "batal-commit", if f.hasil.is_some() { t!("Done") } else { t!("Cancel") }, true)
            .debug_selector(|| "batal-commit".into())
            .track_focus(&self.fokus_batal)
            .on_click(cx.listener(|s, _, _, cx| {
                s.tutup_dialog(cx);
            }));
        if f.berjalan {
            kartu = kartu.child(self.sedang(p, "commit-berjalan", t!("Working with Git…")));
        } else if let Some(k) = &f.konflik {
            // Merge berhenti sebelum push: tawarkan resolusi per file, lalu lanjutkan.
            let selesai = k.files.iter().filter(|b| b.pilihan.is_some()).count();
            let baris = div().id("konflik-commit").flex().flex_col().pr_3().children(k.files.iter().enumerate().map(|(i, file)| {
                let nama = file.path.escape_debug().to_string();
                let (warna, ket) = match file.pilihan {
                    Some(commit::Pilihan::Lokal) => (p.hijau, t!("Kept yours")),
                    Some(commit::Pilihan::Remote) => (p.hijau, t!("Used remote")),
                    Some(commit::Pilihan::Edit) => (p.hijau, t!("Used your edit")),
                    None => (p.kuning, t!("Needs a choice")),
                };
                let aksi = |id: (&'static str, usize), label: Teks, klik: commit::Aksi| {
                    components::tombol(p, id, label, true)
                        .debug_selector(move || format!("{}-{}", id.0, id.1))
                        .on_click(cx.listener(move |s, _, _, cx| s.aksi_konflik(klik.clone(), cx)))
                };
                div()
                    .id(("konflik-file", i))
                    .flex_none()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .px_1()
                    .py_1()
                    .rounded_md()
                    .child(components::petunjuk(
                        div().id(("konflik-path", i)).flex_1().min_w_0().truncate().child(nama.clone()),
                        nama.into(),
                    ))
                    .child(div().keterangan().text_color(warna).child(ket.to_string()))
                    .children(if file.pilihan.is_some() {
                        vec![aksi(("konflik-edit", i), t!("Use Edited File"), commit::Aksi::Pilih(i, commit::Pilihan::Edit))]
                    } else {
                        vec![
                            aksi(("konflik-lokal", i), t!("Keep Mine"), commit::Aksi::Pilih(i, commit::Pilihan::Lokal)),
                            aksi(("konflik-remote", i), t!("Use Remote"), commit::Aksi::Pilih(i, commit::Pilihan::Remote)),
                            aksi(("konflik-editor", i), t!("Open in Editor"), commit::Aksi::Editor(i)),
                        ]
                    })
            }));
            if let Some(e) = &k.galat {
                kartu = kartu.child(div().id("galat-konflik").pr_3().text_color(p.kuning).child(e.to_string()));
            }
            kartu = kartu
                .child(div().keterangan().text_color(p.redup).child(t!("Merge stopped before pushing. Your commit is kept.").to_string()))
                .child(self.gulir_dialog.bungkus(p, baris).max_h(px(220.)))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().keterangan().text_color(p.redup).child(t!("{0} of {1} resolved", selesai, k.files.len()).to_string()))
                        .child(
                            components::tombol(p, "konflik-abort", t!("Abort Sync"), true)
                                .debug_selector(|| "konflik-abort".into())
                                .track_focus(&self.fokus_abort)
                                .on_click(cx.listener(|s, _, _, cx| s.aksi_konflik(commit::Aksi::Batal, cx))),
                        )
                        .child(tutup)
                        .child(
                            components::tombol_isi(p, "konflik-lanjut", t!("Continue & Push"), p.biru, f.siap_konflik())
                                .debug_selector(|| "konflik-lanjut".into())
                                .when(f.siap_konflik(), |b| {
                                    b.track_focus(&self.fokus_lanjut).on_click(cx.listener(|s, _, _, cx| s.kirim_commit(cx)))
                                }),
                        ),
                );
        } else if let Some(hasil) = &f.hasil {
            let (warna, pesan) = match hasil {
                Ok(x) => (p.hijau, x),
                Err(e) => (p.kuning, e),
            };
            let isi = div().id("hasil-commit").debug_selector(|| "hasil-commit".into()).pr_3().text_color(warna).child(pesan.to_string());
            kartu = kartu.child(self.gulir_dialog.bungkus(p, isi).max_h(px(220.))).child(div().flex().justify_end().child(tutup));
        } else {
            let target = match (r.cara, &r.tujuan) {
                (Cara::Commit, _) => t!("Local branch · {0}", &r.cabang),
                (_, Some(t)) => t!("{0} → {1}/{2} · Includes earlier unpushed commits.", &r.cabang, &t.remote, &t.cabang),
                (_, None) => t!("{0} · No single remote destination. Only a local commit can be made.", &r.cabang),
            };
            let total = f.pilih.iter().filter(|x| **x).count();
            let ket = if r.staged {
                t!("Only staged changes will be committed. Other edits stay local.")
            } else {
                t!("Select files across this repository. New files start unchecked.")
            };
            let files = div().id("files-commit").flex().flex_col().pr_3().children(r.files.iter().enumerate().map(|(i, file)| {
                let nama = file.path.escape_debug().to_string();
                let aksi = match file.status {
                    '?' => t!("New"),
                    'D' => t!("Deleted"),
                    'A' => t!("Added"),
                    _ => t!("Modified"),
                };
                let sorot = p.sorot;
                div()
                    .id(("file-commit", i))
                    .debug_selector(move || format!("file-commit-{i}"))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_1()
                    .py_1()
                    .rounded_md()
                    .when(!r.staged, |d| {
                        d.track_focus(&f.fokus[i])
                            .cursor_pointer()
                            .hover(move |x| x.bg(sorot))
                            .fokus(p, move |x| x.bg(sorot))
                            .child(components::kotak(p, if f.pilih[i] { "✓" } else { "" }))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.commit.pilih[i] = !s.commit.pilih[i];
                                cx.notify();
                            }))
                    })
                    .child(components::petunjuk(
                        div().id(("path-commit", i)).flex_1().min_w_0().truncate().child(nama.clone()),
                        nama.into(),
                    ))
                    .child(div().keterangan().text_color(p.redup).child(aksi.to_string()))
            }));
            kartu = kartu
                .child(components::petunjuk(
                    div()
                        .id("tujuan-commit")
                        .truncate()
                        .keterangan()
                        .text_color(if r.cara != Cara::Commit && r.tujuan.is_none() { p.kuning } else { p.redup })
                        .child(target.to_string()),
                    target,
                ))
                .when(r.cara == Cara::Sync && r.tujuan.is_some(), |d| {
                    d.child(div().keterangan().child(t!("Fetch and merge before pushing. Conflicts pause the merge.").to_string()))
                })
                .child(div().keterangan().text_color(p.redup).child(ket.to_string()))
                .child(self.gulir_dialog.bungkus(p, files).max_h(px(150.)))
                .child(
                    div()
                        .flex()
                        .child(self.kolom_teks(p, "pesan-commit", t!("Commit message"), cx).debug_selector(|| "pesan-commit".into())),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div().flex_1().keterangan().text_color(p.redup).child(t!("{0} of {1} files", total, r.files.len()).to_string()),
                        )
                        .child(tutup)
                        .child(
                            components::tombol_isi(p, "kirim-commit", judul, p.biru, f.siap())
                                .debug_selector(|| "kirim-commit".into())
                                .when(f.siap(), |b| {
                                    b.track_focus(&self.fokus_lanjut).on_click(cx.listener(|s, _, _, cx| s.kirim_commit(cx)))
                                }),
                        ),
                );
        }
        div().absolute().inset_0().occlude().flex().items_center().justify_center().bg(hsla(0., 0., 0., 0.5)).child(kartu)
    }
}
