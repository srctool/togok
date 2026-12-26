//! Status dari hasil baca sebenarnya. Membuka Settings tidak memicu permintaan izin.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Izin { Disk, Finder }

impl Jendela {
    pub(super) fn buka_izin(&mut self, izin: Izin, cx: &mut Context<Self>) {
        self.menunggu_izin = Some(izin);
        cx.open_url(match izin {
            Izin::Disk => "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles",
            Izin::Finder => "x-apple.systempreferences:com.apple.preference.security?Privacy_Automation",
        });
    }

    pub(super) fn kembali_izin(&mut self, cx: &mut Context<Self>) {
        if let Some(izin) = self.menunggu_izin.take() {
            self.ulang_izin = Some(izin);
            self.periksa_izin(cx);
        }
    }

    pub(super) fn periksa_izin(&mut self, cx: &mut Context<Self>) {
        let Some(izin) = self.ulang_izin else { return };
        if !self.di_depan || self.dialog.is_some() || self.editor_proyek.is_some() || self.sibuk() {
            return;
        }
        if izin == Izin::Finder && self.pusat.melihat_sampah() { return; }
        self.ulang_izin = None;
        match izin {
            Izin::Disk => self.pindai_lagi(cx),
            Izin::Finder => self.pusat.muat_sampah(),
        }
    }

    pub(super) fn setelan_izin(&self, p: &Palet, cx: &mut Context<Self>) -> Div {
        let melihat = self.pusat.melihat_sampah();
        let k = self.pusat.lihat();
        let terbatas = k.items.values().any(|i| i.terkunci && !i.diabaikan);
        let disk = if k.memindai() { t!("Scanning…") }
            else if !k.sudah_pindai { t!("Not scanned") }
            else if terbatas { t!("Limited access") }
            else { t!("No blocked folders reported") };
        let finder = match &k.sampah {
            _ if melihat => t!("Checking…"),
            None => t!("Not checked"),
            Some(Ok(_)) => t!("Trash accessible"),
            Some(Err(Galat::Dilarang)) => t!("Finder access denied"),
            Some(Err(_)) => t!("Couldn’t open Finder Trash"),
        };
        let baris = |izin, judul: Teks, status: Teks, pesan: Teks, masalah| {
            let id = if izin == Izin::Disk { "izin-disk" } else { "izin-finder" };
            let aktif = k.kerja.is_none() && (izin == Izin::Disk || !melihat);
            div().flex().items_center().gap_3()
                .child(div().flex_1().min_w_0()
                    .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(judul.to_string()))
                    .child(div().keterangan().text_color(if masalah { p.kuning } else { p.redup }).child(status.to_string()))
                    .child(div().keterangan().text_color(p.redup).child(pesan.to_string())))
                .child(components::tombol(p, id, t!("System Settings…"), aktif).debug_selector(move || id.into())
                    .when(aktif, |b| b.on_click(cx.listener(move |s, _, _, cx| s.buka_izin(izin, cx)))))
        };
        div().flex().flex_col().gap_3().px_3()
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t!("macOS permissions").to_string()))
            .child(baris(Izin::Disk, t!("Full Disk Access"), disk,
                t!("Lets {0} scan protected app folders. Without it, blocked folders are skipped. Returning starts a scan.", crate::channel::NAME), terbatas))
            .child(baris(Izin::Finder, t!("Automation → Finder"), finder,
                t!("If {0} can’t read Trash directly, it needs Finder to list or empty it. Returning only refreshes the list.", crate::channel::NAME),
                matches!(k.sampah, Some(Err(_)))))
    }
}
