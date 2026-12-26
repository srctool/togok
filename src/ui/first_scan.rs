//! Hasil pemindaian pertama. Simpan hanya status penutupannya di profil.
use super::*;

#[derive(Clone)]
pub(super) struct Ringkasan {
    pub(super) jumlah: usize,
    pub(super) ukuran: u64,
    pub(super) tertutup: Vec<String>,
    pub(super) dilindungi: Vec<(String, bool)>,
}

impl Ringkasan {
    pub(super) fn baru(cfg: &Config, k: &Keadaan) -> Self {
        let tersedia = sasaran_utama(k.items.values().filter(|i| grup(i).is_some() && i.bisa()));
        let mut tertutup: Vec<_> = k.items.values().filter(|i| i.terkunci && !i.diabaikan)
            .map(|i| cfg.singkat(&i.path)).collect();
        tertutup.sort();
        tertutup.dedup();
        let proyek = cfg.proyek.kini();
        let aktif: HashSet<_> = proyek.berbuild.iter().collect();
        let mut dilindungi: Vec<_> = proyek.dilindungi.iter()
            .map(|p| (cfg.singkat(p), aktif.contains(p))).collect();
        dilindungi.sort();
        Self { jumlah: tersedia.len(), ukuran: tersedia.iter().map(|i| i.ukuran).sum(), tertutup, dilindungi }
    }
}

impl Jendela {
    pub(super) fn dialog_ringkasan(&self, p: &Palet, r: &Ringkasan) -> IsiDialog {
        let judul = |nama: Teks, jumlah: usize, warna| {
            div().flex_none().flex().items_center().justify_between().font_weight(FontWeight::SEMIBOLD)
                .child(nama.to_string()).child(div().text_color(warna).child(jumlah.to_string()))
        };
        let lokasi = |id, path: &String| {
            components::petunjuk(div().id(id).flex_1().min_w_0().truncate()
                .child(components::path(p, path.clone())), path.clone().into())
        };
        let isi = div().id("ringkasan-pindai").debug_selector(|| "isi-ringkasan".into()).flex().flex_col().pr_3().gap_1().keterangan().text_color(p.redup)
            .child(judul(t!("Blocked folders"), r.tertutup.len(), if r.tertutup.is_empty() { p.redup } else { p.kuning }))
            .when(!r.tertutup.is_empty(), |d| d.child(t!("Skipped during this scan. Review access in Settings.").to_string()))
            .children(r.tertutup.iter().enumerate().map(|(n, path)| {
                div().flex_none().flex().child(lokasi(("tertutup", n), path))
            }))
            .child(div().flex_none().mt_2().pt_2().border_t_1().border_color(p.garis)
                .child(judul(t!("Protected projects"), r.dilindungi.len(), p.hijau)))
            .when(r.dilindungi.is_empty(), |d| d.child(t!("Choose Manage Projects in Settings to protect a project.").to_string()))
            .when(r.dilindungi.iter().any(|(_, a)| *a), |d| d.child(t!("Only build output is offered for active projects.").to_string()))
            .children(r.dilindungi.iter().enumerate().map(|(n, (path, aktif))| {
                div().flex_none().flex().items_center().gap_2().child(lokasi(("lindung", n), path))
                    .child(div().flex_none().text_color(if *aktif { p.aksen } else { p.hijau })
                        .child(if *aktif { t!("Active") } else { t!("Protected") }.to_string()))
            }));
        IsiDialog {
            judul: t!("First scan complete"),
            ket: if r.jumlah == 0 { t!("No cleanup items are available in the folders scanned.") }
                else { t!("{0} available for review · {1}. Nothing was moved or deleted.", item(r.jumlah), ukuran_ui(r.ukuran)) },
            badan: vec![self.gulir_dialog.bungkus(p, isi).max_h(px(210.)).into_any_element()],
            tombol: t!("Done"),
            batal: None,
            bahaya: false,
        }
    }
}
