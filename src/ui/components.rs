//! Bagian kecil yang dipakai di banyak halaman. Tidak tahu apa-apa tentang keadaan aplikasi.
use super::*;
use motion::{CEPAT, TENANG, bergerak};
use std::f32::consts::{FRAC_PI_2, TAU};

pub(super) fn tombol(p: &Palet, id: impl Into<ElementId>, teks: impl Into<SharedString>, aktif: bool) -> Stateful<Div> {
    let d = div().id(id).flex_none().px_2().py(px(2.)).rounded_md().bg(p.sorot).border_1().border_color(p.sorot)
        .text_size(px(11.5)).text_color(p.teks).whitespace_nowrap().child(teks.into());
    if aktif {
        let (garis, fokus) = (p.garis, p.biru);
        d.cursor_pointer().tab_index(0).hover(move |s| s.border_color(garis).bg(garis)).active(|s| s.opacity(0.65)).fokus(p, move |s| s.border_color(fokus))
    } else {
        d.opacity(0.45)
    }
}

/// Keterangan yang muncul saat sebuah tombol disorot.
struct Petunjuk(SharedString);

impl Render for Petunjuk {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let p = palet(window);
        div().px_2().py(px(2.)).rounded_md().bg(p.kartu).border_1().border_color(p.garis).text_color(p.teks).text_size(px(11.)).font_family(".SystemUIFont").child(self.0.clone())
    }
}

pub(super) fn petunjuk(tombol: Stateful<Div>, teks: Teks) -> Stateful<Div> {
    let teks = SharedString::from(teks);
    tombol.tooltip(move |_, cx| cx.new(|_| Petunjuk(teks.clone())).into())
}

pub(super) fn tombol_ikon(p: &Palet, id: impl Into<ElementId>, ikon: &'static str, keterangan: Teks) -> Stateful<Div> {
    let (garis, fokus) = (p.garis, p.biru);
    let d = div().id(id).flex_none().p(px(4.)).rounded_md().bg(p.sorot).border_1().border_color(p.sorot).cursor_pointer().tab_index(0)
        .hover(move |s| s.border_color(garis).bg(garis)).active(|s| s.opacity(0.65)).fokus(p, move |s| s.border_color(fokus))
        .child(svg().path(ikon).size(px(14.)).text_color(p.teks));
    petunjuk(d, keterangan)
}

pub(super) fn tombol_isi(p: &Palet, id: impl Into<ElementId>, teks: impl Into<SharedString>, warna: Rgba, aktif: bool) -> Stateful<Div> {
    let d = div().id(id).flex_none().px_3().py(px(3.)).rounded_md().border_1().text_sm().border_color(warna).bg(warna)
        .text_color(white()).font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().child(teks.into());
    if aktif {
        let fokus = p.teks;
        d.cursor_pointer().tab_index(0).hover(|s| s.opacity(0.88)).active(|s| s.opacity(0.75)).fokus(p, move |s| s.border_color(fokus))
    } else {
        d.opacity(0.4)
    }
}

/// Latar angka di atas tombol berwarna.
pub(super) const DI_ATAS_WARNA: u32 = 0xffffff3d;

/// Tambahkan jumlah yang akan kena ke sebuah tombol, misalnya "Delete 3".
pub(super) fn berangka(tombol: Stateful<Div>, n: usize, latar: Rgba) -> Stateful<Div> {
    let angka = div().flex_none().min_w(px(16.)).px(px(4.)).rounded_full().bg(latar).text_center().text_size(px(10.)).line_height(px(15.)).font_weight(FontWeight::SEMIBOLD);
    tombol.flex().items_center().gap(px(6.)).when(n > 0, |d| d.child(angka.child(n.to_string())))
}

/// Bulatan centang. Isinya membesar dari tengah saat dipilih; induknya harus punya id sendiri.
pub(super) fn kotak(p: &Palet, warna: Rgba, isi: &'static str) -> impl IntoElement {
    let redup = p.redup;
    bergerak("kotak", None, [if isi.is_empty() { 0. } else { 1. }], CEPAT, move |[t]| {
        let besar = 15. * (0.4 + 0.6 * t);
        let tepi = (13. - besar) / 2.; // dihitung dari dalam garis tepi
        div().relative().flex_none().size(px(15.)).rounded_full().border_1().border_color(if t > 0.5 { warna } else { redup }).when(t > 0., |d| {
            d.child(
                div().absolute().left(px(tepi)).top(px(tepi)).size(px(besar)).rounded_full().bg(warna).opacity(t).flex().items_center().justify_center()
                    .text_size(px(9.)).text_color(white()).font_weight(FontWeight::BOLD).child(isi),
            )
        })
    })
}

/// Panah di ujung baris. Berputar ke bawah selama isinya terbuka.
pub(super) fn panah(p: &Palet, terbuka: bool) -> impl IntoElement {
    let warna = p.redup;
    bergerak("panah", None, [if terbuka { 1. } else { 0. }], CEPAT, move |[t]| {
        svg().path("chevron").flex_none().size(px(12.)).text_color(warna).with_transformation(Transformation::rotate(radians(t * FRAC_PI_2)))
    })
}

/// Tindakan kecil berupa tulisan saja.
pub(super) fn tautan(p: &Palet, id: impl Into<ElementId>, teks: impl Into<SharedString>) -> Stateful<Div> {
    let terang = p.teks;
    div().id(id).flex_none().text_size(px(11.)).text_color(p.redup).whitespace_nowrap().cursor_pointer().tab_index(0)
        .hover(move |s| s.text_color(terang)).fokus(p, move |s| s.text_color(terang)).child(teks.into())
}

/// Path dengan nama folder terakhir ditebalkan.
pub(super) fn path(p: &Palet, s: String) -> StyledText {
    let potong = s.rfind('/').map_or(0, |i| i + 1);
    let tebal = HighlightStyle { color: Some(p.teks.into()), font_weight: Some(FontWeight::MEDIUM), ..Default::default() };
    let akhir = s.len();
    StyledText::new(s).with_highlights([(potong..akhir, tebal)])
}

pub(super) fn ukuran(u: u64) -> Div {
    div().flex_none().w(px(62.)).text_right().text_sm().font_weight(FontWeight::MEDIUM).child(ukuran_ui(u))
}

pub(super) fn kosong(p: &Palet, teks: Teks) -> Div {
    div().py_12().text_center().text_color(p.redup).child(teks.to_string())
}

pub(super) fn batang(p: &Palet, isi: f32, warna: Rgba) -> Div {
    let isi = bergerak("batang", Some([0.]), [isi.clamp(0.02, 1.)], TENANG, move |[t]| div().h_full().rounded_full().bg(warna).w(relative(t)));
    div().w_full().h(px(3.)).rounded_full().bg(p.jalur).child(isi)
}

pub(super) fn baris_tipis(p: &Palet, id: impl Into<ElementId>) -> Stateful<Div> {
    let (sorot, tekan) = (p.sorot, p.garis);
    div().id(id).flex_none().flex().items_center().gap_3().h(px(26.)).px_3().rounded_lg()
        .cursor_pointer().tab_index(0).hover(move |s| s.bg(sorot)).active(move |s| s.bg(tekan)).fokus(p, move |s| s.bg(sorot))
}

/// Cincin dengan beberapa busur di atas jalur setebal `tebal_jalur`. Tiap busur: (awal, akhir, warna,
/// tebal), dalam pecahan satu putaran.
pub(super) fn anel(busur: Vec<(f32, f32, Rgba, f32)>, jalur: Rgba, tebal_jalur: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let pusat = b.center();
            let r = f32::from(b.size.width.min(b.size.height)) / 2. - tebal_jalur;
            let mut gores = |a: f32, z: f32, warna: Rgba, tebal: f32| {
                let titik = |t: f32| {
                    let s = (t - 0.25) * TAU;
                    point(pusat.x + px(r * s.cos()), pusat.y + px(r * s.sin()))
                };
                let langkah = ((z - a) * 8.).ceil().max(1.) as usize;
                let mut garis = PathBuilder::stroke(px(tebal));
                garis.move_to(titik(a));
                for i in 1..=langkah {
                    garis.arc_to(point(px(r), px(r)), px(0.), false, true, titik(a + (z - a) * i as f32 / langkah as f32));
                }
                if let Ok(g) = garis.build() {
                    window.paint_path(g, warna);
                }
            };
            gores(0., 1., jalur, tebal_jalur);
            let celah: f32 = if busur.len() > 1 { 0.004 } else { 0. };
            for (a, z, warna, tebal) in busur {
                // busur yang sangat kecil tetap digambar tipis supaya warnanya terlihat
                if z - a > 0.0005 {
                    gores(a + celah.min((z - a) / 4.), z - celah.min((z - a) / 4.), warna, tebal);
                }
            }
        },
    )
    .size_full()
}

/// "~1.2 GB" kuning untuk yang dikarantina, "+" hijau untuk yang dipulihkan, "-" merah untuk yang dihapus.
pub(super) fn selisih(p: &Palet, aksi: Aksi, ukuran: u64) -> (String, Rgba) {
    let warna = match aksi {
        Aksi::Stash | Aksi::Uninstall => p.kuning,
        Aksi::Restore => p.hijau,
        Aksi::Delete | Aksi::Empty => p.galat,
    };
    (format!("{}{}", aksi.tanda(), ukuran_ui(ukuran)), warna)
}

/// Bilah bawah: keterangan di kiri, tombol ditambahkan di kanannya.
pub(super) fn bilah(p: &Palet, teks: Teks) -> Div {
    div().flex_none().flex().items_center().gap_2().px_6().py_2().border_t_1().border_color(p.garis)
        .child(div().flex_1().min_w_0().text_sm().text_color(p.redup).child(teks.to_string()))
}

impl From<Teks> for SharedString {
    fn from(t: Teks) -> Self {
        t.to_string().into()
    }
}
