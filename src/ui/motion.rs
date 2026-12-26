//! Gerak: perubahan yang halus, bukan melompat. Semuanya langsung selesai jika Reduce Motion
//! menyala di macOS.
use super::*;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

/// Untuk perubahan kecil: centang, panah, isi yang dibuka, dan dialog.
pub(super) const CEPAT: Duration = Duration::from_millis(200);
/// Untuk pergantian halaman.
const HALAMAN: Duration = Duration::from_millis(260);
/// Untuk ukuran: cincin, angka, dan batang.
pub(super) const TENANG: Duration = Duration::from_millis(600);

thread_local! {
    static GERAK: Cell<bool> = const { Cell::new(true) };
}

#[cfg(all(target_os = "macos", not(test)))]
unsafe extern "C" {
    fn togok_reduce_motion() -> bool;
}

/// Dipanggil dari thread UI saat membuka jendela dan saat sinkronisasi.
pub(super) fn perbarui_gerak() -> bool {
    // SAFETY: fungsi AppKit ini hanya membaca preferensi, tanpa menyimpan referensi.
    #[cfg(all(target_os = "macos", not(test)))]
    let aktif = !unsafe { togok_reduce_motion() };
    #[cfg(all(not(target_os = "macos"), not(test)))]
    let aktif = true;
    #[cfg(test)]
    let aktif = false; // letak baris di uji jendela harus pasti
    GERAK.replace(aktif) != aktif
}

pub(super) fn boleh_gerak() -> bool {
    GERAK.get()
}

/// Beberapa angka yang bergerak bersama ke tujuannya. Jika tujuannya berubah di tengah jalan,
/// geraknya berlanjut dari tempat terakhir.
#[derive(Clone, Copy)]
struct Perjalanan<const M: usize> {
    dari: [f32; M],
    ke: [f32; M],
    mulai: Instant,
    lama: Duration,
}

impl<const M: usize> Perjalanan<M> {
    fn diam(di: [f32; M], lama: Duration, kini: Instant) -> Self {
        Self { dari: di, ke: di, mulai: kini, lama }
    }

    fn tuju(&mut self, ke: [f32; M], kini: Instant) {
        if !boleh_gerak() {
            *self = Self::diam(ke, self.lama, kini);
        } else if ke != self.ke {
            (self.dari, self.ke, self.mulai) = (self.di(kini).0, ke, kini);
        }
    }

    /// Letaknya pada `kini`, dan apakah sudah sampai.
    fn di(&self, kini: Instant) -> ([f32; M], bool) {
        let t = kini.saturating_duration_since(self.mulai).as_secs_f32() / self.lama.as_secs_f32();
        if t >= 1. || self.dari == self.ke {
            return (self.ke, true);
        }
        let t = 1. - (1. - t).powi(4); // cepat di awal, melambat di akhir
        (std::array::from_fn(|i| self.dari[i] + (self.ke[i] - self.dari[i]) * t), false)
    }
}

type Susun<S> = Box<dyn FnOnce(Option<S>, &mut Window) -> (AnyElement, S)>;

/// Elemen yang mengingat `S` selama masih tampil, dan disusun ulang di setiap bingkai.
pub(super) struct Ingat<S> {
    id: ElementId,
    susun: Option<Susun<S>>,
}

impl<S: 'static> IntoElement for Ingat<S> {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl<S: 'static> Element for Ingat<S> {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, id: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, AnyElement) {
        let susun = self.susun.take().expect("disusun sekali per bingkai");
        window.with_element_state(id.expect("selalu punya id"), |lama, window| {
            let (mut isi, baru) = susun(lama, window);
            ((isi.request_layout(window, cx), isi), baru)
        })
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, isi: &mut AnyElement, window: &mut Window, cx: &mut App) {
        isi.prepaint(window, cx);
    }

    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, isi: &mut AnyElement, _: &mut (), window: &mut Window, cx: &mut App) {
        isi.paint(window, cx);
    }
}

/// Elemen yang disusun dari angka yang selalu bergerak halus ke `ke`. `awal` adalah letaknya saat pertama
/// kali tampil; None berarti langsung di tujuan, sehingga yang bergerak hanya perubahan sesudahnya.
pub(super) fn bergerak<E: IntoElement, const M: usize>(
    id: impl Into<ElementId>, awal: Option<[f32; M]>, ke: [f32; M], lama: Duration, susun: impl FnOnce([f32; M]) -> E + 'static,
) -> Ingat<impl Copy + 'static> {
    let susun: Susun<Perjalanan<M>> = Box::new(move |s, window| {
        let kini = Instant::now();
        let mut s = s.unwrap_or_else(|| Perjalanan::diam(awal.unwrap_or(ke), lama, kini));
        s.tuju(ke, kini);
        let (nilai, sampai) = s.di(kini);
        if !sampai {
            window.request_animation_frame();
        }
        (susun(nilai).into_any_element(), s)
    });
    Ingat { id: id.into(), susun: Some(susun) }
}

pub(super) struct Lipatan {
    gerak: Perjalanan<1>,
    /// Tinggi isinya, diukur setiap kali digambar.
    tinggi: Rc<Cell<f32>>,
}

/// Isi yang membuka dan menutup setinggi isinya. `baru` jika memang baru saja dibuka atau ditutup; kalau
/// tidak, isinya langsung tampil. Dengan `gulir`, daftarnya ikut bergulir supaya yang dibuka terlihat.
pub(super) fn lipatan(id: impl Into<ElementId>, terbuka: bool, baru: bool, gulir: Option<Gulir>, isi: impl IntoElement) -> Ingat<Lipatan> {
    let isi = div().flex_none().flex().flex_col().child(isi);
    let ke = if terbuka { 1. } else { 0. };
    let susun: Susun<Lipatan> = Box::new(move |s, window| {
        let kini = Instant::now();
        let awal = if baru && boleh_gerak() { 1. - ke } else { ke };
        let mut s = s.unwrap_or_else(|| Lipatan { gerak: Perjalanan::diam([awal], CEPAT, kini), tinggi: Rc::default() });
        s.gerak.tuju([ke], kini);
        let ([t], sampai) = s.gerak.di(kini);
        let luar = div().flex_none().flex().flex_col().child(isi);
        if sampai && terbuka {
            return (luar.into_any_element(), s); // tingginya kembali mengikuti isi
        }
        if !sampai {
            window.request_animation_frame();
        }
        let (tinggi, ukur) = (s.tinggi.get() * t, s.tinggi.clone());
        let luar = luar.overflow_hidden().h(px(tinggi)).opacity(t).on_children_prepainted(move |daerah, _, _| {
            let Some(d) = daerah.first() else { return };
            ukur.set(d.size.height.into());
            if let Some(g) = gulir.as_ref().filter(|_| terbuka) {
                g.tampakkan(d.top(), d.top() + px(tinggi));
            }
        });
        (luar.into_any_element(), s)
    });
    Ingat { id: id.into(), susun: Some(susun) }
}

/// Id baris yang punya `lipatan`, supaya panah dan centangnya tidak tertukar saat urutan daftarnya berubah.
pub(super) fn baris_dari(lipatan: &ElementId) -> ElementId {
    ElementId::NamedChild(Box::new(lipatan.clone()), "baris".into())
}

/// Isi yang baru muncul bergeser dari `arah` ke tempatnya.
pub(super) fn masuk(id: impl Into<ElementId>, arah: (f32, f32), d: Div) -> AnyElement {
    if !boleh_gerak() {
        return d.into_any_element();
    }
    d.with_animation(id, Animation::new(HALAMAN).with_easing(ease_out_quint()), move |d, t| {
        d.relative().left(px(arah.0 * (1. - t))).top(px(arah.1 * (1. - t))).opacity(t)
    })
    .into_any_element()
}

/// Masuk ke rincian datang dari kanan, kembali datang dari kiri, dan antar menu mengikuti urutannya.
pub(super) fn arah(dari: Layar, ke: Layar) -> (f32, f32) {
    let urutan = |l: Layar| MENU.iter().position(|m| m.0 == l.induk());
    if dari != ke && ke.induk() == dari {
        (18., 0.)
    } else if dari != ke && dari.induk() == ke {
        (-18., 0.)
    } else if urutan(ke) >= urutan(dari) {
        (0., 10.)
    } else {
        (0., -10.)
    }
}

impl Jendela {
    /// Tandai sebuah lipatan baru dibuka atau ditutup. Isinya tetap digambar sampai selesai menutup.
    pub(super) fn lipat(&mut self, id: ElementId, cx: &mut Context<Self>) {
        if !boleh_gerak() || self.keyboard {
            self.dilipat.remove(&id);
            cx.notify();
            return;
        }
        let kini = Instant::now();
        self.dilipat.insert(id.clone(), kini);
        Self::setelah_gerak(cx, move |s| {
            if s.dilipat.get(&id) == Some(&kini) {
                s.dilipat.remove(&id);
            }
        });
    }

    /// Jalankan sesudah gerak pendek selesai, lalu gambar ulang.
    pub(super) fn setelah_gerak(cx: &mut Context<Self>, f: impl FnOnce(&mut Self) + 'static) {
        cx.spawn(async move |ini, cx| {
            cx.background_executor().timer(CEPAT + Duration::from_millis(60)).await;
            let _ = ini.update(cx, |s, cx| {
                f(s);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

#[cfg(test)]
mod uji {
    use super::{Duration, Instant, Layar, MENU, Perjalanan, arah};

    #[test]
    fn gerak_berbalik_dari_tempat_terakhir_dan_selalu_sampai() {
        let t0 = Instant::now();
        let ms = |n| t0 + Duration::from_millis(n);
        let mut g = Perjalanan::diam([0., 10.], Duration::from_millis(200), t0);
        assert_eq!(g.di(ms(50)), ([0., 10.], true)); // diam: tidak meminta bingkai baru
        g.tuju([1., 0.], t0);
        let ([a, b], sampai) = g.di(ms(60));
        assert!((0.5..1.).contains(&a) && (0. ..5.).contains(&b) && !sampai);
        // berbalik di tengah jalan tidak melompat
        g.tuju([0., 10.], ms(60));
        assert_eq!(g.di(ms(60)).0, [a, b]);
        assert!(g.di(ms(100)).0[0] < a);
        assert_eq!(g.di(ms(260)), ([0., 10.], true));
        // tujuan yang sama tidak mengulang geraknya
        g.tuju([0., 10.], ms(300));
        assert_eq!(g.di(ms(300)), ([0., 10.], true));
    }

    #[test]
    fn reduce_motion_menyelesaikan_gerak_yang_berlangsung() {
        let t = Instant::now();
        let mut g = Perjalanan::diam([0.], super::TENANG, t);
        g.tuju([1.], t);
        let kini = t + super::CEPAT;
        assert!(!g.di(kini).1);
        let sebelumnya = super::GERAK.replace(false);
        g.tuju([1.], kini);
        let hasil = g.di(kini);
        g.tuju([2.], kini);
        super::GERAK.set(sebelumnya);
        assert_eq!(hasil, ([1.], true));
        assert_eq!(g.di(kini), ([2.], true));
    }

    #[test]
    fn arah_mengikuti_letak_halaman() {
        use Layar::*;
        assert!(arah(Developer, Jenis(1)).0 > 0. && arah(Jenis(1), Developer).0 < 0.);
        assert!(arah(Utama, Rincian(1)).0 > 0. && arah(Tindakan(3), Riwayat).0 < 0.);
        assert!(arah(Utama, Sampah).1 > 0. && arah(Setelan, Aplikasi).1 < 0.);
        // dari hasil di Overview langsung ke satu tindakan: menunya ikut turun
        assert!(arah(Utama, Tindakan(3)).1 > 0.);
        assert!(MENU.iter().all(|m| m.0.induk() == m.0));
    }
}
