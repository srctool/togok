//! Area yang bisa digulir, dengan batang tipis di tepi kanan yang menunjukkan posisinya.
//! Batangnya hanya ada jika isinya tidak muat, dan bisa digeser atau diklik.
use super::*;
use std::cell::Cell;
use std::rc::Rc;

/// Lebar daerah yang menerima mouse; batangnya sendiri lebih tipis.
const LEBAR: f32 = 11.;
const TERPENDEK: f32 = 28.;
const TEPI: f32 = 3.;

#[derive(Clone, Default)]
pub(super) struct Gulir {
    pegangan: ScrollHandle,
    /// Selama digeser: jarak mouse dari ujung atas batang.
    geser: Rc<Cell<Option<f32>>>,
    disorot: Rc<Cell<bool>>,
}

/// Letak batang di jalurnya, dalam piksel.
struct Batang {
    awal: f32,
    panjang: f32,
    /// Sejauh apa batang bisa bergerak.
    ruang: f32,
}

impl Batang {
    /// `sisa` adalah tinggi isi yang tidak terlihat. None jika semuanya sudah terlihat.
    fn hitung(jalur: f32, terlihat: f32, sisa: f32, posisi: f32) -> Option<Self> {
        if sisa < 1. || jalur <= TERPENDEK {
            return None;
        }
        let panjang = (jalur * terlihat / (terlihat + sisa)).max(TERPENDEK);
        let ruang = jalur - panjang;
        Some(Self { awal: (posisi / sisa).clamp(0., 1.) * ruang, panjang, ruang })
    }
}

/// Sejauh apa daftar perlu digulir. `atas` dihitung dari tepi atas yang terlihat, `lewat` dari tepi bawahnya.
/// Baris judulnya tidak pernah ikut tergulir ke luar.
fn kurang_terlihat(atas: f32, lewat: f32) -> f32 {
    const JUDUL: f32 = 30.;
    const JARAK: f32 = 10.;
    (lewat + JARAK).min(atas - JUDUL).max(0.)
}

impl Gulir {
    pub(super) fn ke_baris(&self, indeks: usize) {
        self.pegangan.scroll_to_item(indeks);
    }

    pub(super) fn ke_atas(&self) {
        self.pulihkan(Point::default());
    }

    pub(super) fn posisi(&self) -> Point<Pixels> {
        self.pegangan.offset()
    }

    pub(super) fn pulihkan(&self, posisi: Point<Pixels>) {
        self.pegangan.set_offset(posisi);
    }

    /// Gulir secukupnya supaya isi dari `atas` sampai `bawah` terlihat bersama baris judul di atasnya.
    pub(super) fn tampakkan(&self, atas: Pixels, bawah: Pixels) {
        let terlihat = self.pegangan.bounds();
        let geser = kurang_terlihat(f32::from(atas - terlihat.top()), f32::from(bawah - terlihat.bottom()));
        if geser > 0. {
            let kini = self.posisi();
            self.pulihkan(point(kini.x, kini.y - px(geser)));
        }
    }

    fn batang(&self, daerah: Bounds<Pixels>) -> Option<Batang> {
        let tinggi = f32::from(daerah.size.height);
        Batang::hitung(tinggi - 2. * TEPI, tinggi, self.pegangan.max_offset().height.into(), -f32::from(self.pegangan.offset().y))
    }

    /// Gulir supaya ujung atas batang berada di `y`, dihitung dari awal jalur.
    fn ke(&self, y: f32, b: &Batang) {
        if b.ruang > 0. {
            let posisi = (y / b.ruang).clamp(0., 1.) * f32::from(self.pegangan.max_offset().height);
            self.pegangan.set_offset(point(self.pegangan.offset().x, px(-posisi)));
        }
    }

    /// Tinggi atau tinggi maksimum diatur pada hasilnya, bukan pada `isi`.
    pub(super) fn bungkus(&self, p: &Palet, isi: Stateful<Div>) -> Div {
        div().relative().flex().flex_col().min_h_0()
            .child(isi.flex_grow().min_h_0().overflow_y_scroll().track_scroll(&self.pegangan))
            .child(self.penanda(p).absolute().top_0().bottom_0().right_0().w(px(LEBAR)))
    }

    fn penanda(&self, p: &Palet) -> Canvas<Option<(Hitbox, Batang)>> {
        let (ini, saat_siap, warna) = (self.clone(), self.clone(), p.redup);
        canvas(
            // daerah gulir disusun lebih dulu, jadi ukurannya di sini sudah yang terbaru
            move |daerah, window, _| Some((window.insert_hitbox(daerah, HitboxBehavior::BlockMouseExceptScroll), saat_siap.batang(daerah)?)),
            move |daerah, siap, window, _| {
                let Some((kena, b)) = siap else {
                    ini.geser.set(None);
                    return;
                };
                let aktif = ini.geser.get().is_some() || kena.is_hovered(window);
                ini.disorot.set(aktif);
                let tebal = if aktif { 7. } else { 5. };
                let kotak = Bounds::new(point(daerah.right() - px(tebal + 2.), daerah.top() + px(TEPI + b.awal)), size(px(tebal), px(b.panjang)));
                window.paint_quad(fill(kotak, Rgba { a: if aktif { 0.75 } else { 0.45 }, ..warna }).corner_radii(px(tebal / 2.)));

                let y = move |m: Point<Pixels>| f32::from(m.y - daerah.top()) - TEPI;
                let (g, tekan) = (ini.clone(), kena.clone());
                window.on_mouse_event(move |e: &MouseDownEvent, fase, window, cx| {
                    let (Some(b), true) = (g.batang(daerah), fase.bubble() && e.button == MouseButton::Left && tekan.is_hovered(window)) else { return };
                    let jarak = y(e.position) - b.awal;
                    // klik di luar batang: batangnya pindah ke sana
                    let jarak = if (0. ..=b.panjang).contains(&jarak) { jarak } else { b.panjang / 2. };
                    g.geser.set(Some(jarak));
                    g.ke(y(e.position) - jarak, &b);
                    cx.stop_propagation();
                    window.refresh();
                });
                let g = ini.clone();
                window.on_mouse_event(move |e: &MouseMoveEvent, fase, window, cx| {
                    if !fase.bubble() {
                        return;
                    }
                    if e.pressed_button != Some(MouseButton::Left) {
                        g.geser.set(None);
                    }
                    if let (Some(jarak), Some(b)) = (g.geser.get(), g.batang(daerah)) {
                        g.ke(y(e.position) - jarak, &b);
                        cx.stop_propagation();
                        window.refresh();
                    } else if kena.is_hovered(window) != g.disorot.get() {
                        window.refresh();
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, fase, window, _| {
                    if fase.bubble() && ini.geser.take().is_some() {
                        window.refresh();
                    }
                });
            },
        )
    }
}

#[cfg(test)]
mod uji {
    use super::{Batang, kurang_terlihat};

    #[test]
    fn yang_dibuka_digulir_secukupnya() {
        assert_eq!(kurang_terlihat(100., -50.), 0.); // sudah terlihat semua
        assert_eq!(kurang_terlihat(300., 40.), 50.);
        assert_eq!(kurang_terlihat(130., 400.), 100.); // lebih tinggi dari jendela: judulnya tetap di atas
        assert_eq!(kurang_terlihat(10., 400.), 0.);
    }

    #[test]
    fn batang_mengikuti_posisi_dan_tidak_ada_jika_semuanya_terlihat() {
        assert!(Batang::hitung(400., 400., 0., 0.).is_none());
        let di = |posisi: f32| Batang::hitung(400., 400., 1200., posisi).map(|b| (b.awal, b.panjang)).unwrap();
        assert_eq!((di(0.), di(600.), di(1200.)), ((0., 100.), (150., 100.), (300., 100.)));
        // isi yang sangat panjang tetap punya batang yang bisa dipegang, dan ujungnya tetap tercapai
        let b = Batang::hitung(400., 400., 400_000., 400_000.).unwrap();
        assert_eq!((b.panjang, b.awal + b.panjang), (super::TERPENDEK, 400.));
    }
}
