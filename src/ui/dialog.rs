//! Dialog: persetujuan untuk tindakan yang tidak bisa dibatalkan, dan pemberitahuan.
use super::*;

#[derive(Clone)]
pub(super) enum Dialog {
    Commit,
    HapusStash(Vec<PathBuf>),
    KosongkanTrash(Vec<Benda>),
    HapusRiwayat,
    /// Hanya memberi tahu.
    PindaiPertama(first_scan::Ringkasan),
    PerintahTersalin(String),
    /// (jumlah, perintah) untuk sisa di folder sistem yang ikut dipilih di Apps.
    ButuhRoot(usize, String),
}

/// Isi dialog, disusun oleh halaman yang memintanya.
pub(super) struct IsiDialog {
    pub(super) judul: Teks,
    pub(super) ket: Teks,
    pub(super) badan: Vec<AnyElement>,
    pub(super) tombol: Teks,
    /// Tulisan tombol untuk menutup tanpa melakukan apa-apa; None jika dialognya hanya memberi tahu.
    pub(super) batal: Option<Teks>,
    /// Ada yang akan terhapus.
    pub(super) bahaya: bool,
}

impl Jendela {
    /// Tab dan Shift-Tab hanya berputar di antara kontrol dialog.
    pub(super) fn fokus_dialog(&self, w: &mut Window, balik: bool) {
        if matches!(self.dialog, Some(Dialog::Commit)) {
            self.fokus_commit(w, balik);
            return;
        }
        if matches!(self.dialog, Some(Dialog::PerintahTersalin(_) | Dialog::PindaiPertama(_))) || self.fokus_batal.is_focused(w) {
            self.fokus_lanjut.focus(w);
        } else {
            self.fokus_batal.focus(w);
        }
    }

    pub(super) fn buka_dialog(&mut self, d: Dialog, cx: &mut Context<Self>) {
        self.gulir_dialog.ke_atas();
        self.dialog = Some(d);
        cx.notify();
    }

    /// None jika tidak ada dialog. Gambarnya masih tampil sebentar selama memudar.
    pub(super) fn tutup_dialog(&mut self, cx: &mut Context<Self>) -> Option<Dialog> {
        if matches!(self.dialog, Some(Dialog::Commit)) {
            if self.commit.berjalan { return Some(Dialog::Commit); }
            self.commit = Default::default();
            cx.notify();
            return self.dialog.take();
        }
        let d = self.dialog.take()?;
        if matches!(d, Dialog::PindaiPertama(_)) {
            if let Err(e) = self.pusat.cfg.setelan.ringkasan_selesai() {
                self.pemberitahuan = Some(e.into());
            }
        }
        if !motion::boleh_gerak() || self.keyboard {
            self.dialog_memudar = None;
            cx.notify();
            return Some(d);
        }
        self.dialog_memudar = Some(d.clone());
        Self::setelah_gerak(cx, |s| s.dialog_memudar = None);
        Some(d)
    }

    /// Pengguna menekan tombol utama dialog.
    fn setujui(&mut self, d: Dialog, cx: &mut Context<Self>) {
        match d {
            Dialog::Commit => {} // memakai tombol konfirmasi sendiri
            Dialog::HapusStash(x) => self.mulai(|p| p.hapus(x), cx),
            Dialog::KosongkanTrash(x) => self.mulai(|p| p.kosongkan_sampah(x), cx),
            Dialog::HapusRiwayat => self.mulai(|p| p.hapus_riwayat(), cx),
            Dialog::PerintahTersalin(_) | Dialog::PindaiPertama(_) => cx.notify(),
            Dialog::ButuhRoot(_, x) => self.salin_perintah(x, cx),
        }
    }

    pub(super) fn gambar_dialog(&self, p: &Palet, cx: &mut Context<Self>) -> Option<AnyElement> {
        let terbuka = self.dialog.is_some();
        let isi = match self.dialog.as_ref().or(self.dialog_memudar.as_ref())? {
            Dialog::Commit => return Some(self.dialog_commit(p, cx).into_any_element()),
            Dialog::HapusStash(x) => self.dialog_karantina(p, x),
            Dialog::KosongkanTrash(x) => self.dialog_sampah(x),
            Dialog::HapusRiwayat => self.dialog_riwayat(),
            Dialog::PindaiPertama(r) => self.dialog_ringkasan(p, r),
            Dialog::PerintahTersalin(x) => self.dialog_perintah(p, x),
            Dialog::ButuhRoot(n, x) => self.dialog_butuh_root(p, *n, x),
        };
        let kartu = div().when(terbuka, |d| d.occlude()).w(px(380.)).flex().flex_col().gap_3().p_4().rounded_xl().bg(p.kartu).border_1().border_color(p.garis).shadow_lg()
            .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(isi.judul.to_string()))
            .child(div().text_sm().text_color(p.redup).child(isi.ket.to_string()))
            .children(isi.badan)
            .child(
                div().flex().items_center().justify_end().gap_3()
                    .when_some(isi.batal, |d, teks| {
                        d.child(components::tombol(p, "batal", teks, terbuka).when(terbuka, |b| b.track_focus(&self.fokus_batal).on_click(cx.listener(|s, _, _, cx| {
                            s.tutup_dialog(cx);
                        }))))
                    })
                    .child(components::tombol_isi(p, "lanjut", isi.tombol, if isi.bahaya { p.merah } else { p.biru }, terbuka).when(terbuka, |b| b.track_focus(&self.fokus_lanjut).on_click(cx.listener(|s, _, _, cx| {
                        if let Some(d) = s.tutup_dialog(cx) {
                            s.setujui(d, cx);
                        }
                    })))),
            );
        let tirai = div().absolute().inset_0().when(terbuka, |d| d.occlude()).flex().items_center().justify_center().bg(hsla(0., 0., 0., 0.5));
        let gambar = motion::bergerak("dialog", Some([0.]), [if terbuka { 1. } else { 0. }], motion::CEPAT, move |[t]| {
            tirai.opacity(t).child(kartu.relative().top(px(14. * (1. - t))))
        });
        Some(gambar.into_any_element())
    }
}
