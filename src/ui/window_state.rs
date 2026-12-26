//! Ukuran dan letak jendela, disimpan di `window.json` dalam profil aktif.
//! Bukan pengaturan: file yang rusak atau tidak bisa ditulis cukup diabaikan.
use super::*;
use serde::{Deserialize, Serialize};
use std::fs;
use std::rc::Rc;

const AWAL: (f32, f32) = (900., 540.);
pub(super) const TERKECIL: (f32, f32) = (800., 480.);
/// Bagian baris judul yang harus terlihat supaya jendelanya masih bisa digeser.
const PEGANGAN: (f32, f32) = (120., 40.);
/// Jarak atas dan bawah saat jendela diletakkan ulang, supaya tidak tertutup menu bar.
const TEPI: f32 = 40.;
/// Selama digeser, letaknya berubah puluhan kali per detik.
const JEDA_SIMPAN: Duration = Duration::from_millis(500);

/// Letak dihitung dari kiri atas layarnya.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Letak {
    #[serde(rename = "display")]
    layar: String,
    x: f32,
    y: f32,
    #[serde(rename = "width")]
    lebar: f32,
    #[serde(rename = "height")]
    tinggi: f32,
}

fn file(cfg: &Config) -> PathBuf {
    cfg.home.join(crate::channel::DATA_DIR).join("window.json")
}

fn nama_layar(d: &Rc<dyn PlatformDisplay>) -> Option<String> {
    d.uuid().ok().map(|u| u.to_string())
}

impl Letak {
    fn muat(cfg: &Config) -> Option<Self> {
        serde_json::from_slice(&fs::read(file(cfg)).ok()?).ok()
    }

    fn simpan(&self, cfg: &Config) -> std::io::Result<()> {
        let file = file(cfg);
        fs::create_dir_all(file.parent().unwrap_or(&cfg.home))?;
        let tmp = file.with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, file)
    }

    /// Tempat yang sama selama layarnya masih ada dan judulnya masih terjangkau; selain itu di tengah layar.
    fn daerah(&self, layar: Size<Pixels>, layar_sama: bool) -> Bounds<Pixels> {
        let (l, t) = (f32::from(layar.width), f32::from(layar.height));
        let muat = |isi: f32, terkecil: f32, ruang: f32| isi.min(ruang).max(terkecil);
        let (lebar, tinggi) = (muat(self.lebar, TERKECIL.0, l), muat(self.tinggi, TERKECIL.1, t));
        let terjangkau = self.x + lebar >= PEGANGAN.0 && self.x <= l - PEGANGAN.0 && self.y >= 0. && self.y <= t - PEGANGAN.1;
        if layar_sama && terjangkau {
            return Bounds::new(point(px(self.x), px(self.y)), size(px(lebar), px(tinggi)));
        }
        let tinggi = muat(tinggi, TERKECIL.1, t - 2. * TEPI);
        let tengah = |sisa: f32| px((sisa / 2.).floor().max(0.)); // tanpa setengah piksel, yang mengubah ukurannya
        Bounds::new(point(tengah(l - lebar), tengah(t - tinggi)), size(px(lebar), px(tinggi)))
    }
}

/// Letak terakhir yang belum tertulis.
#[derive(Default)]
pub(super) struct Catatan {
    baru: Option<Letak>,
    tunggu: Option<Task<()>>,
}

pub(super) fn opsi_awal(cfg: &Config, cx: &App) -> WindowOptions {
    let biasa = opsi(cx, AWAL.0, AWAL.1);
    let Some(letak) = Letak::muat(cfg) else { return biasa };
    let asal = cx.displays().into_iter().find(|d| nama_layar(d).is_some_and(|n| n == letak.layar));
    let layar_sama = asal.is_some();
    let Some(layar) = asal.or_else(|| cx.primary_display()) else { return biasa };
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(letak.daerah(layar.bounds().size, layar_sama))),
        display_id: Some(layar.id()),
        ..biasa
    }
}

impl Jendela {
    pub(super) fn ingat_letak(window: &mut Window, cx: &mut Context<Self>) {
        cx.observe_window_bounds(window, |s, w, cx| s.letak_berubah(w, cx)).detach();
        // ditutup atau keluar sebelum jedanya habis
        cx.on_release(|s, _| s.tulis_letak()).detach();
    }

    fn letak_berubah(&mut self, w: &Window, cx: &mut Context<Self>) {
        let Some(layar) = w.display(cx).as_ref().and_then(nama_layar) else { return };
        // selama layar penuh, yang diingat adalah ukuran sebelumnya
        let b = w.window_bounds().get_bounds();
        self.letak.baru = Some(Letak { layar, x: b.origin.x.into(), y: b.origin.y.into(), lebar: b.size.width.into(), tinggi: b.size.height.into() });
        self.letak.tunggu = Some(cx.spawn(async move |ini, cx| {
            cx.background_executor().timer(JEDA_SIMPAN).await;
            let _ = ini.update(cx, |s, _| s.tulis_letak());
        }));
    }

    fn tulis_letak(&mut self) {
        if let Some(l) = self.letak.baru.take() {
            let _ = l.simpan(&self.pusat.cfg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Config, Letak, file, fs, px, size};

    fn di(x: f32, y: f32, lebar: f32, tinggi: f32, layar: (f32, f32), sama: bool) -> [f32; 4] {
        let b = Letak { layar: "a".into(), x, y, lebar, tinggi }.daerah(size(px(layar.0), px(layar.1)), sama);
        [b.origin.x, b.origin.y, b.size.width, b.size.height].map(f32::from)
    }

    #[test]
    fn letak_dipertahankan_selama_masih_terjangkau() {
        let layar = (1440., 900.);
        assert_eq!(di(100., 60., 1000., 700., layar, true), [100., 60., 1000., 700.]);
        // sebagian di luar layar memang sengaja diletakkan begitu
        assert_eq!(di(-600., 60., 1000., 700., layar, true), [-600., 60., 1000., 700.]);
        // memenuhi layar di bawah menu bar
        assert_eq!(di(0., 33., 1440., 867., layar, true), [0., 33., 1440., 867.]);
    }

    #[test]
    fn jendela_di_luar_layar_dipindah_ke_tengah() {
        let layar = (1440., 900.);
        for (x, y) in [(-950., 60.), (1400., 60.), (100., 880.), (100., -20.), (f32::INFINITY, 0.), (f32::NAN, 0.)] {
            assert_eq!(di(x, y, 1000., 700., layar, true), [220., 100., 1000., 700.]);
        }
        // monitornya dilepas: letak lama tidak berlaku, ukurannya disesuaikan
        assert_eq!(di(100., 60., 1000., 700., layar, false), [220., 100., 1000., 700.]);
        assert_eq!(di(100., 60., 2400., 1300., layar, false), [0., 40., 1440., 820.]);
        assert_eq!(di(100., 60., 10., f32::NAN, layar, false)[2], 800.);
    }

    #[test]
    fn file_rusak_diabaikan() {
        let t = tempfile::tempdir().unwrap();
        let cfg = Config::muat_dari(t.path()).unwrap();
        assert_eq!(Letak::muat(&cfg), None);
        let l = Letak { layar: "a".into(), x: 1.5, y: 2., lebar: 900., tinggi: 540. };
        l.simpan(&cfg).unwrap();
        assert_eq!(Letak::muat(&cfg), Some(l));
        fs::write(file(&cfg), "{\"x\": \"kiri\"}").unwrap();
        assert_eq!(Letak::muat(&cfg), None);
    }
}
