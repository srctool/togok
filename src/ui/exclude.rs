//! Exclude, Include, dan Undo dari daftar mana pun.
use super::*;

/// Nama grup sorot untuk satu baris daftar.
pub(super) const BARIS: &str = "baris";

/// Baru tampak saat baris bergrup `BARIS` itu disorot, supaya daftarnya tetap tenang.
pub(super) fn muncul_saat_disorot(p: &Palet, tautan: Stateful<Div>) -> Stateful<Div> {
    let terang = p.teks;
    tautan.opacity(0.).group_hover(BARIS, |s| s.opacity(1.)).fokus(p, move |s| s.opacity(1.).text_color(terang))
}

#[derive(Clone)]
pub(super) struct Urung {
    pub(super) path: Vec<PathBuf>,
    /// Yang tadinya tercentang.
    pub(super) dipilih: Vec<Id>,
}

impl Jendela {
    /// "Exclude" di sebuah baris, atau "Include" jika semua path-nya sudah ada di daftar.
    pub(super) fn kecualikan_ini(p: &Palet, id: impl Into<ElementId>, sebutan: String, path: Vec<PathBuf>, daftar: &[PathBuf], cx: &mut Context<Self>) -> Stateful<Div> {
        let sudah = path.iter().all(|x| daftar.contains(x));
        muncul_saat_disorot(p, components::tautan(p, id, if sudah { t!("Include") } else { t!("Exclude") }))
            .on_click(cx.listener(move |s, _, _, cx| {
                cx.stop_propagation();
                if sudah { s.ikutkan(&sebutan, &path, cx) } else { s.kecualikan(&sebutan, &path, cx) }
            }))
    }

    pub(super) fn kecualikan(&mut self, sebutan: &str, path: &[PathBuf], cx: &mut Context<Self>) {
        let lama = self.pusat.cfg.kecuali.daftar();
        let gagal = self.pusat.kecualikan(path);
        let masuk: Vec<PathBuf> = self.pusat.cfg.kecuali.daftar().into_iter().filter(|x| !lama.contains(x)).collect();
        let dipilih = {
            let k = self.pusat.lihat();
            self.dipilih.iter().copied().filter(|id| k.items.get(id).is_some_and(|i| i.diabaikan)).collect()
        };
        self.pemberitahuan = Some(if gagal.is_empty() {
            Kabar { teks: t!("{0} is now on your Exclude list.", sebutan), urung: Some(Urung { path: masuk, dipilih }) }
        } else {
            Teks::gabung(gagal, "; ").into()
        });
        self.muat_ulang_root(cx);
    }

    pub(super) fn ikutkan(&mut self, sebutan: &str, path: &[PathBuf], cx: &mut Context<Self>) {
        self.pemberitahuan = Some(match self.pusat.batal_kecuali(path) {
            Err(s) => s,
            Ok(()) if self.pusat.lihat().perlu_pindai && self.tampil_item() => t!("{0} is off your Exclude list. Scan again to see it here.", sebutan),
            Ok(()) => t!("{0} is off your Exclude list.", sebutan),
        }.into());
        self.muat_ulang_root(cx);
    }

    pub(super) fn urungkan(&mut self, u: &Urung, cx: &mut Context<Self>) {
        self.pemberitahuan = self.pusat.batal_kecuali(&u.path).err().map(Kabar::from);
        self.dipilih.extend(&u.dipilih); // yang tidak bisa dipilih lagi disaring oleh `sinkron`
        self.muat_ulang_root(cx);
    }

    /// Daftar Exclude juga berlaku di folder sistem. Halamannya dimuat saat dibuka, kecuali sedang terbuka.
    pub(super) fn muat_ulang_root(&mut self, cx: &mut Context<Self>) {
        self.root_diminta = self.layar == Layar::Root;
        if self.root_diminta {
            self.pusat.muat_root();
        }
        cx.notify();
    }

    pub(super) fn pilih_kecuali(&mut self, cx: &mut Context<Self>) {
        let pilihan = cx.prompt_for_paths(PathPromptOptions { files: true, directories: true, multiple: true, prompt: Some(t!("Exclude").into()) });
        cx.spawn(async move |ini, cx| {
            let Ok(hasil) = pilihan.await else { return };
            let _ = ini.update(cx, |s, cx| {
                s.pemberitahuan = match hasil {
                    Ok(None) => return,
                    Ok(Some(d)) => {
                        s.root_diminta = false;
                        let gagal = s.pusat.kecualikan(&d);
                        (!gagal.is_empty()).then(|| Teks::gabung(gagal, "; ").into())
                    }
                    Err(e) => Some(t!("Failed: {0}", e.to_string()).into()),
                };
                cx.notify();
            });
        })
        .detach();
    }
}
