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

pub(super) struct Palet {
    pub(super) latar: Rgba,
    pub(super) sisi: Rgba,
    pub(super) kartu: Rgba,
    pub(super) garis: Rgba,
    pub(super) teks: Rgba,
    pub(super) redup: Rgba,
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
        let garis = p.biru;
        if p.keyboard { self.focus(move |s| f(s).border_1().border_color(garis)) } else { self }
    }
}

impl<E: InteractiveElement> Fokus for E {}

pub(super) fn palet(w: &Window) -> Palet {
    let c = rgb;
    match w.appearance() {
        WindowAppearance::Dark | WindowAppearance::VibrantDark => Palet {
            latar: c(0x141518), sisi: c(0x1a1b1f), kartu: c(0x1c1e22), garis: c(0x2a2d33), teks: c(0xf2f3f5), redup: c(0x9ba1ad),
            biru: c(0x3a6fe0), merah: c(0xc2453f), galat: c(0xff9a94), kuning: c(0xe3b85c), hijau: c(0x6fce93), jalur: c(0x24272c), sorot: c(0x1f2227), keyboard: false,
        },
        _ => Palet {
            latar: c(0xfbfbfc), sisi: c(0xf2f3f6), kartu: c(0xffffff), garis: c(0xe6e8ec), teks: c(0x17191e), redup: c(0x626977),
            biru: c(0x2f63d6), merah: c(0xb93a34), galat: c(0xb3261e), kuning: c(0x855a00), hijau: c(0x1d7a45), jalur: c(0xeceef2), sorot: c(0xf1f3f7), keyboard: false,
        },
    }
}
