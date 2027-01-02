
use super::*;

pub(super) struct Icon;

impl AssetSource for Icon {
    fn load(&self, path: &str) -> Result<Option<std::borrow::Cow<'static, [u8]>>> {
        let content: &[u8] = match path {
            "overview" => include_bytes!("../../assets/menu/overview.svg"),
            "developer" => include_bytes!("../../assets/menu/developer.svg"),
            "explorer" => include_bytes!("../../assets/menu/explorer.svg"),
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
            "window-minimize" => include_bytes!("../../assets/window/minimize.svg"),
            "window-maximize" => include_bytes!("../../assets/window/maximize.svg"),
            "window-restore" => include_bytes!("../../assets/window/restore.svg"),
            "window-close" => include_bytes!("../../assets/window/close.svg"),
            _ => return Ok(None),
        };
        Ok(Some(content.into()))
    }

    fn list(&self, _: &str) -> Result<Vec<SharedString>> {
        Ok(MENU.iter().map(|m| m.1.into()).collect())
    }
}


pub(super) const ICON: f32 = 15.;
pub(super) const HEIGHT_ROW: f32 = 28.;

pub(super) fn background_status(color: Rgba) -> Rgba {
    Rgba { a: 0.08, ..color }
}

pub(super) trait Typography: Styled + Sized {
    fn title_page(self) -> Self {
        self.text_size(px(18.)).line_height(px(24.)).font_weight(FontWeight::SEMIBOLD)
    }

    fn note(self) -> Self {
        self.text_size(px(11.5)).line_height(px(16.))
    }
}

impl<E: Styled> Typography for E {}

pub(super) struct Palette {
    pub(super) background: Rgba,
    pub(super) side: Rgba,
    pub(super) card: Rgba,
    pub(super) line: Rgba,
    pub(super) text: Rgba,
    pub(super) dim: Rgba,
    pub(super) accent: Rgba,
    pub(super) blue: Rgba,
    pub(super) red: Rgba,
    pub(super) error: Rgba,
    pub(super) yellow: Rgba,
    pub(super) green: Rgba,
    pub(super) path_set: Rgba,
    pub(super) highlight: Rgba,
    
    pub(super) keyboard: bool,
}

pub(super) trait Highlight: InteractiveElement {
    fn focus_ring(self, p: &Palette, f: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        let line = p.accent;
        if !p.keyboard {
            return self;
        }
        
        self.focus(move |s| f(s).shadow(vec![BoxShadow {
            color: line.into(), offset: point(px(0.), px(0.)), blur_radius: px(0.), spread_radius: px(2.),
        }]))
    }
}

impl<E: InteractiveElement> Highlight for E {}

pub(super) fn palette(w: &Window) -> Palette {
    palette_display(w.appearance())
}

fn palette_display(display: WindowAppearance) -> Palette {
    let c = rgb;
    match display {
        WindowAppearance::Dark | WindowAppearance::VibrantDark => Palette {
            background: c(0x141518), side: c(0x1a1b1f), card: c(0x1c1e22), line: c(0x2a2d33), text: c(0xf2f3f5), dim: c(0xa8afbb),
            accent: c(0x8db6ff), blue: c(0x3264cf), red: c(0xb53834), error: c(0xff9a94), yellow: c(0xe3b85c), green: c(0x6fce93), path_set: c(0x24272c), highlight: c(0x1f2227), keyboard: false,
        },
        _ => Palette {
            background: c(0xfbfbfc), side: c(0xf2f3f6), card: c(0xffffff), line: c(0xe6e8ec), text: c(0x17191e), dim: c(0x545c6b),
            accent: c(0x2455b8), blue: c(0x295cc6), red: c(0xb93a34), error: c(0xb3261e), yellow: c(0x774d00), green: c(0x146636), path_set: c(0xeceef2), highlight: c(0xf1f3f7), keyboard: false,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{Rgba, WindowAppearance, background_status, palette_display, rgb};

    fn luminance(c: Rgba) -> f32 {
        let lin = |x: f32| if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) };
        0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
    }

    fn contrast(a: Rgba, b: Rgba) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn text_and_status_contrast_at_second_theme() {
        for theme in [WindowAppearance::Light, WindowAppearance::Dark] {
            let p = palette_display(theme);
            for background in [p.background, p.side, p.card, p.highlight, p.path_set, p.line] {
                for text in [p.text, p.dim, p.error, p.yellow, p.green, p.accent] {
                    assert!(contrast(text, background) >= 4.5, "{text:?} / {background:?}");
                }
                for text in [p.error, p.yellow] {
                    assert!(contrast(text, background.blend(background_status(text))) >= 4.5, "{text:?} / {background:?}");
                }
            }
            for button in [p.blue, p.red] {
                assert!(contrast(rgb(0xffffff), button) >= 4.5);
            }
        }
    }
}
