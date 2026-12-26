//! Menu macOS untuk baris yang diklik, terpisah dari pilihan global.
use super::*;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AksiPath {
    Finder,
    Salin,
    Kecualikan,
    Ikutkan,
}

struct Sasaran {
    lokasi: Option<PathBuf>,
    kecuali: Vec<PathBuf>,
    nama: String,
}

impl Sasaran {
    fn menu(&self, daftar: &[PathBuf], ada: bool) -> Vec<Option<(AksiPath, Teks)>> {
        use AksiPath::*;
        let mut menu = Vec::new();
        if let Some(path) = &self.lokasi {
            let item = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
            let grup = self.kecuali.len() > 1;
            if ada {
                menu.push(Some((Finder, if grup { t!("Show “{0}” in Finder", item.as_ref()) } else { t!("Show in Finder") })));
            }
            if path.to_str().is_some() {
                menu.push(Some((Salin, if grup { t!("Copy Path of “{0}”", item.as_ref()) } else { t!("Copy Path") })));
            }
        }
        let n = self.kecuali.len();
        if n > 0 {
            if !menu.is_empty() {
                menu.push(None);
            }
            menu.push(Some(if self.kecuali.iter().all(|x| daftar.contains(x)) {
                (Ikutkan, if n == 1 { t!("Include") } else { t!("Include {0} Paths", n) })
            } else {
                (Kecualikan, if n == 1 { t!("Exclude") } else { t!("Exclude {0} Paths", n) })
            }));
        }
        menu
    }

    fn buka(&self, s: &Jendela, cx: &mut Context<Jendela>) {
        if s.dialog.is_some() { return; }
        let ada = self.lokasi.as_ref().is_some_and(|p| p.symlink_metadata().is_ok());
        let menu = self.menu(&s.pusat.cfg.kecuali.daftar(), ada);
        if menu.is_empty() { return; }
        let hasil = tampilkan(&menu);
        let (lokasi, path) = (self.lokasi.clone(), self.kecuali.clone());
        let nama = if self.nama.is_empty() { lokasi.as_ref().map(|x| s.pusat.cfg.singkat(x)).unwrap_or_default() } else { self.nama.clone() };
        cx.spawn(async move |ini, cx| {
            let Ok(indeks) = hasil.await else { return };
            let Some(Some((aksi, _))) = menu.get(indeks) else { return };
            let _ = ini.update(cx, |s, cx| {
                if s.dialog.is_some() { return; }
                match aksi {
                    AksiPath::Finder => {
                        if let Some(x) = lokasi { cx.reveal_path(&x); }
                    }
                    AksiPath::Salin => {
                        if let Some(x) = lokasi.as_deref().and_then(Path::to_str) {
                            cx.write_to_clipboard(ClipboardItem::new_string(x.to_owned()));
                        }
                    }
                    AksiPath::Kecualikan => s.kecualikan(&nama, &path, cx),
                    AksiPath::Ikutkan => s.ikutkan(&nama, &path, cx),
                }
            });
        }).detach();
    }
}

impl Jendela {
    /// ⌘Return. Berkasnya bisa sudah dipindah sejak dipindai.
    fn tampilkan(&mut self, path: &Path, cx: &mut Context<Self>) {
        if path.symlink_metadata().is_ok() {
            cx.reveal_path(path);
        } else {
            self.pemberitahuan = Some(t!("{0} is no longer there.", self.pusat.cfg.singkat(path)).into());
            cx.notify();
        }
    }
}

pub(super) trait MenuPath: InteractiveElement + Sized {
    fn menu_path(self, path: &Path, bisa: bool, cx: &Context<Jendela>) -> Self {
        let path = path.to_owned();
        self.menu_grup(Some(path.clone()), if bisa { vec![path] } else { vec![] }, String::new(), cx)
    }

    fn menu_grup(self, lokasi: Option<PathBuf>, mut kecuali: Vec<PathBuf>, nama: String, cx: &Context<Jendela>) -> Self {
        let lokasi = lokasi.filter(|p| p.is_absolute());
        kecuali.retain(|p| p.is_absolute());
        if lokasi.is_none() && kecuali.is_empty() { return self; }
        let sasaran = Sasaran { lokasi, kecuali, nama };
        let ini = self.debug_selector(|| penanda(sasaran.lokasi.as_deref()));
        let ini = match sasaran.lokasi.clone() {
            Some(x) => ini.on_action(cx.listener(move |s, _: &menu::TampilkanDiFinder, _, cx| s.tampilkan(&x, cx))),
            None => ini,
        };
        ini.on_mouse_down(MouseButton::Right, cx.listener(move |s, _, w, cx| {
            cx.stop_propagation();
            if s.fokus_cari.is_focused(w) { s.fokus.focus(w); } // Exclude dari menu ini bisa langsung di-⌘Z
            sasaran.buka(s, cx);
        }))
    }
}

impl<E: InteractiveElement> MenuPath for E {}

/// Nama baris untuk uji jendela. Tidak dipakai di luar uji.
fn penanda(lokasi: Option<&Path>) -> String {
    format!("baris:{}", lokasi.and_then(Path::file_name).unwrap_or_default().to_string_lossy())
}

#[cfg(target_os = "macos")]
pub(super) fn tampilkan<T>(menu: &[Option<(T, Teks)>]) -> futures_channel::oneshot::Receiver<usize> {
    use futures_channel::oneshot;
    use std::ffi::{CString, c_char, c_void};
    unsafe extern "C" {
        fn togok_menu(titles: *const *const c_char, count: usize, context: *mut c_void, finish: extern "C" fn(*mut c_void, usize));
    }
    extern "C" fn selesai(context: *mut c_void, pilihan: usize) {
        // SAFETY: AppKit memanggil ini tepat sekali, juga saat menu dibatalkan.
        let tx = unsafe { Box::from_raw(context.cast::<oneshot::Sender<usize>>()) };
        if let Some(n) = pilihan.checked_sub(1) { let _ = tx.send(n); }
    }
    let (tx, rx) = oneshot::channel::<usize>();
    let judul: Vec<_> = menu.iter().map(|x| x.as_ref().map(|(_, t)| CString::new(t.to_string().replace('\0', "�")).expect("NUL sudah diganti"))).collect();
    let ptr: Vec<_> = judul.iter().map(|x| x.as_ref().map_or(std::ptr::null(), |s| s.as_ptr())).collect();
    // SAFETY: dipanggil di thread UI. AppKit menyalin judul sebelum fungsi kembali.
    unsafe { togok_menu(ptr.as_ptr(), ptr.len(), Box::into_raw(Box::new(tx)).cast(), selesai) };
    rx
}

#[cfg(not(target_os = "macos"))]
pub(super) fn tampilkan<T>(_: &[Option<(T, Teks)>]) -> futures_channel::oneshot::Receiver<usize> {
    futures_channel::oneshot::channel().1
}

#[cfg(test)]
mod tests {
    use super::{AksiPath::*, Sasaran};
    use std::path::PathBuf;

    #[test]
    fn riwayat_dan_stash_tidak_bisa_dikecualikan() {
        let s = Sasaran { lokasi: Some("/data/file".into()), kecuali: vec![], nama: String::new() };
        let aksi = |ada| s.menu(&[], ada).into_iter().flatten().map(|x| x.0).collect::<Vec<_>>();
        assert_eq!(aksi(true), [Finder, Salin]);
        assert_eq!(aksi(false), [Salin]);
    }

    #[test]
    fn grup_mengikuti_daftar_exclude_dan_menyebut_jumlah_path() {
        let paths = vec![PathBuf::from("/data/a"), PathBuf::from("/data/b")];
        let s = Sasaran { lokasi: Some(paths[0].clone()), kecuali: paths.clone(), nama: String::new() };
        let menu = s.menu(&paths[..1], true);
        assert_eq!(menu.iter().map(|x| x.as_ref().map(|(a, _)| *a)).collect::<Vec<_>>(),
            [Some(Finder), Some(Salin), None, Some(Kecualikan)]);
        assert_eq!(menu[3].as_ref().unwrap().1.to_string(), "Exclude 2 Paths");
        assert_eq!(s.menu(&paths, true)[3].as_ref().unwrap().0, Ikutkan);
    }
}
