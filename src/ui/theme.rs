//! Warna untuk mode terang dan gelap, dan ikon menu.
use super::*;

pub(super) struct Ikon;

impl AssetSource for Ikon {
    fn load(&self, path: &str) -> Result<Option<std::borrow::Cow<'static, [u8]>>> {
        let isi: &[u8] = match path {
            "overview" => include_bytes!("../../assets/menu/overview.svg"),
            "developer" => include_bytes!("../../assets/menu/developer.svg"),
            "bigfiles" => include_bytes!("../../assets/menu/big.svg"),
            "terminal" => include_bytes!("../../assets/menu/terminal.svg"),
            "apps" => include_bytes!("../../assets/menu/apps.svg"),
            "stash" => include_bytes!("../../assets/menu/stash.svg"),
            "restore" => include_bytes!("../../assets/menu/restore.svg"),
            "trash" => include_bytes!("../../assets/menu/trash.svg"),
            "history" => include_bytes!("../../assets/menu/history.svg"),
            "root" => include_bytes!("../../assets/menu/root.svg"),
            "settings" => include_bytes!("../../assets/menu/settings.svg"),
            "chevron" => include_bytes!("../../assets/menu/chevron.svg"),
            _ => return Ok(None),
        };
        Ok(Some(isi.into()))
    }

    fn list(&self, _: &str) -> Result<Vec<SharedString>> {
        Ok(MENU.iter().map(|m| m.1.into()).collect())
    }
}

/// Ukuran logis yang dipakai bersama oleh semua halaman.
pub(super) const IKON: f32 = 15.;
pub(super) const TINGGI_BARIS: f32 = 28.;

pub(super) fn latar_status(warna: Rgba) -> Rgba {
    Rgba { a: 0.08, ..warna }
}

pub(super) trait Tipografi: Styled + Sized {
    fn judul_halaman(self) -> Self {
        self.text_size(px(18.)).line_height(px(24.)).font_weight(FontWeight::SEMIBOLD)
    }

    fn keterangan(self) -> Self {
        self.text_size(px(11.5)).line_height(px(16.))
    }
}

impl<E: Styled> Tipografi for E {}

pub(super) struct Palet {
    pub(super) latar: Rgba,
    pub(super) sisi: Rgba,
    pub(super) kartu: Rgba,
    pub(super) garis: Rgba,
    pub(super) teks: Rgba,
    pub(super) redup: Rgba,
    pub(super) aksen: Rgba,
    pub(super) biru: Rgba,
    pub(super) merah: Rgba,
    pub(super) galat: Rgba,
    pub(super) kuning: Rgba,
    pub(super) hijau: Rgba,
    pub(super) jalur: Rgba,
    pub(super) sorot: Rgba,
    /// Terakhir berpindah dengan Tab. Setelah klik, fokusnya tidak perlu terlihat.
    pub(super) keyboard: bool,
}

pub(super) trait Fokus: InteractiveElement {
    fn fokus(self, p: &Palet, f: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        let garis = p.aksen;
        if !p.keyboard {
            return self;
        }
        // Cincin fokus tidak mengubah ukuran kontrol.
        self.focus(move |s| f(s).shadow(vec![BoxShadow {
            color: garis.into(), offset: point(px(0.), px(0.)), blur_radius: px(0.), spread_radius: px(2.),
        }]))
    }
}

impl<E: InteractiveElement> Fokus for E {}

pub(super) fn palet(w: &Window) -> Palet {
    palet_tampilan(w.appearance())
}

fn palet_tampilan(tampilan: WindowAppearance) -> Palet {
    let c = rgb;
    match tampilan {
        WindowAppearance::Dark | WindowAppearance::VibrantDark => Palet {
            latar: c(0x141518), sisi: c(0x1a1b1f), kartu: c(0x1c1e22), garis: c(0x2a2d33), teks: c(0xf2f3f5), redup: c(0xa8afbb),
            aksen: c(0x8db6ff), biru: c(0x3264cf), merah: c(0xb53834), galat: c(0xff9a94), kuning: c(0xe3b85c), hijau: c(0x6fce93), jalur: c(0x24272c), sorot: c(0x1f2227), keyboard: false,
        },
        _ => Palet {
            latar: c(0xfbfbfc), sisi: c(0xf2f3f6), kartu: c(0xffffff), garis: c(0xe6e8ec), teks: c(0x17191e), redup: c(0x545c6b),
            aksen: c(0x2455b8), biru: c(0x295cc6), merah: c(0xb93a34), galat: c(0xb3261e), kuning: c(0x774d00), hijau: c(0x146636), jalur: c(0xeceef2), sorot: c(0xf1f3f7), keyboard: false,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{Rgba, WindowAppearance, latar_status, palet_tampilan, rgb};

    fn luminansi(c: Rgba) -> f32 {
        let lin = |x: f32| if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) };
        0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
    }

    fn kontras(a: Rgba, b: Rgba) -> f32 {
        let (a, b) = (luminansi(a), luminansi(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn teks_dan_status_kontras_di_kedua_tema() {
        for tema in [WindowAppearance::Light, WindowAppearance::Dark] {
            let p = palet_tampilan(tema);
            for latar in [p.latar, p.sisi, p.kartu, p.sorot, p.jalur, p.garis] {
                for teks in [p.teks, p.redup, p.galat, p.kuning, p.hijau, p.aksen] {
                    assert!(kontras(teks, latar) >= 4.5, "{teks:?} / {latar:?}");
                }
                for teks in [p.galat, p.kuning] {
                    assert!(kontras(teks, latar.blend(latar_status(teks))) >= 4.5, "{teks:?} / {latar:?}");
                }
            }
            for tombol in [p.biru, p.merah] {
                assert!(kontras(rgb(0xffffff), tombol) >= 4.5);
            }
        }
    }
}
