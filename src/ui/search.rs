//! Kolom teks satu baris untuk pencarian dan pesan commit. GPUI memakai offset UTF-16, Rust memakai byte.
use super::*;
use std::ops::Range;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Default)]
pub(super) struct Input {
    pub(super) teks: String,
    pub(super) query: String,
    awal: usize,
    akhir: usize,
    komposisi: Option<Range<usize>>,
    letak: Rc<RefCell<Option<(Point<Pixels>, ShapedLine)>>>,
}

fn byte(teks: &str, posisi: usize) -> usize {
    let mut n = 0;
    for (i, c) in teks.char_indices() {
        n += c.len_utf16();
        if n > posisi { return i; }
    }
    teks.len()
}

impl Input {
    pub(super) fn pilih_semua(&mut self) {
        if self.komposisi.is_none() { (self.awal, self.akhir) = (0, self.teks.len()); }
    }

    fn pilihan(&self) -> Range<usize> {
        self.awal.min(self.akhir)..self.awal.max(self.akhir)
    }

    fn utf16(&self, r: Range<usize>) -> Range<usize> {
        self.teks[..r.start].encode_utf16().count()..self.teks[..r.end].encode_utf16().count()
    }

    fn rentang(&self, r: Range<usize>) -> Range<usize> {
        byte(&self.teks, r.start)..byte(&self.teks, r.end.max(r.start))
    }

    fn pindah(&mut self, i: usize, pilih: bool) {
        if !pilih { self.awal = i; }
        self.akhir = i;
    }

    fn posisi(&self, x: Pixels) -> usize {
        self.letak.borrow().as_ref().map_or(0, |(asal, garis)| self.teks.floor_char_boundary(garis.closest_index_for_x(x - asal.x)))
    }

    fn ganti(&mut self, r: Option<Range<usize>>, teks: &str, home: &std::path::Path) -> usize {
        let r = r.map(|r| self.rentang(r)).or(self.komposisi.take()).unwrap_or_else(|| self.pilihan());
        let i = r.start;
        let teks = teks.replace(['\r', '\n'], " ");
        self.teks.replace_range(r, &teks);
        self.pindah(i + teks.len(), false);
        let q = self.teks.trim();
        self.query = q.strip_prefix("~/").map_or_else(|| q.to_lowercase(), |p| format!("{}/{p}", home.display()).to_lowercase());
        i
    }
}

impl Jendela {
    fn input(&self) -> &Input {
        if matches!(self.dialog, Some(Dialog::Commit)) { &self.commit.pesan } else { &self.filter().input }
    }

    fn input_mut(&mut self) -> &mut Input {
        if matches!(self.dialog, Some(Dialog::Commit)) { &mut self.commit.pesan } else { &mut self.filter_mut().input }
    }

    fn input_berubah(&mut self, cx: &mut Context<Self>) {
        if matches!(self.dialog, Some(Dialog::Commit)) { cx.notify(); } else { self.hasil_berubah(cx); }
    }

    fn ketik(&mut self, ev: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        let home = self.pusat.cfg.home.clone();
        let f = self.input_mut();
        if f.komposisi.is_some() { return; }
        let r = f.pilihan();
        let kiri = f.teks[..f.akhir].char_indices().next_back().map_or(0, |(i, _)| i);
        let kanan = f.akhir + f.teks[f.akhir..].chars().next().map_or(0, char::len_utf8);
        let cmd = k.modifiers.platform;
        let shift = k.modifiers.shift;
        match k.key.as_str() {
            "c" | "x" if cmd => {
                if !r.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(f.teks[r].to_owned()));
                    if k.key == "x" { f.ganti(None, "", &home); }
                }
            }
            "v" if cmd => {
                if let Some(teks) = cx.read_from_clipboard().and_then(|x| x.text()) { f.ganti(None, &teks, &home); }
            }
            "left" => f.pindah(if cmd { 0 } else if !shift && !r.is_empty() { r.start } else { kiri }, shift),
            "right" => f.pindah(if cmd { f.teks.len() } else if !shift && !r.is_empty() { r.end } else { kanan }, shift),
            "backspace" | "delete" => {
                if r.is_empty() { f.awal = if k.key == "delete" { kanan } else if cmd { 0 } else { kiri }; }
                f.ganti(None, "", &home);
            }
            "enter" if matches!(self.dialog, Some(Dialog::Commit)) => {},
            "enter" => self.fokus.focus(w),
            _ => return,
        }
        cx.stop_propagation();
        self.input_berubah(cx);
    }

    pub(super) fn kolom_cari(&self, p: &Palet, cx: &mut Context<Self>) -> Stateful<Div> {
        self.kolom_teks(p, "search", t!("Search by name or path"), cx)
    }

    pub(super) fn kolom_teks(&self, p: &Palet, id: &'static str, petunjuk: Teks, cx: &mut Context<Self>) -> Stateful<Div> {
        let fokus = self.fokus_cari.clone();
        let (aksen, redup, teks) = (p.aksen, p.redup, p.teks);
        let entity = cx.entity();
        div().id(id).track_focus(&fokus).tab_index(0).cursor_text().flex_1().min_w_0().h(px(28.)).px_2()
            .rounded_md().bg(p.kartu).border_1().border_color(p.garis).focus(move |s| s.border_color(aksen))
            .on_key_down(cx.listener(Self::ketik))
            .on_action(cx.listener(|s, _: &menu::PilihSemua, _, cx| {
                s.input_mut().pilih_semua(); // teksnya, bukan daftar di bawahnya
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(|s, ev: &MouseDownEvent, w, cx| {
                s.fokus_cari.focus(w);
                let f = s.input_mut();
                if ev.click_count > 1 { f.pilih_semua(); }
                else { f.pindah(f.posisi(ev.position.x), ev.modifiers.shift); }
                cx.notify();
            }))
            .child(div().size_full().overflow_hidden().child(canvas(|_, _, _| (), move |bounds, _, w, cx| {
                w.handle_input(&fokus, ElementInputHandler::new(bounds, entity.clone()), cx);
                let f = entity.read(cx).input();
                let kosong = f.teks.is_empty();
                let isi: SharedString = if kosong { petunjuk.into() } else { f.teks.clone().into() };
                let run = TextRun { len: isi.len(), font: w.text_style().font(), color: if kosong { redup } else { teks }.into(),
                    background_color: None, underline: None, strikethrough: None };
                let line = w.text_system().shape_line(isi, px(12.), &[run], None);
                let x = line.x_for_index(f.akhir);
                let asal = point(bounds.left() - (x + px(2.) - bounds.size.width).max(px(0.)), bounds.top());
                if fokus.is_focused(w) {
                    let r = f.pilihan();
                    let a = asal.x + line.x_for_index(r.start);
                    let b = asal.x + line.x_for_index(r.end);
                    let warna = if r.is_empty() { aksen } else { Rgba { a: 0.3, ..aksen } };
                    w.paint_quad(fill(Bounds::new(point(a, asal.y + px(5.)), size((b-a).max(px(1.)), px(16.))), warna));
                }
                let letak = f.letak.clone();
                let _ = line.paint(asal, bounds.size.height, w, cx);
                *letak.borrow_mut() = Some((asal, line));
            }).size_full()))
    }
}

impl EntityInputHandler for Jendela {
    fn text_for_range(&mut self, r: Range<usize>, aktual: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        let f = self.input();
        let r = f.rentang(r);
        *aktual = Some(f.utf16(r.clone()));
        Some(f.teks[r].to_string())
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        let f = self.input();
        Some(UTF16Selection { range: f.utf16(f.pilihan()), reversed: f.awal > f.akhir })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let f = self.input();
        f.komposisi.clone().map(|r| f.utf16(r))
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.input_mut().komposisi = None;
    }

    fn replace_text_in_range(&mut self, r: Option<Range<usize>>, teks: &str, _: &mut Window, cx: &mut Context<Self>) {
        let home = self.pusat.cfg.home.clone();
        self.input_mut().ganti(r, teks, &home);
        self.input_berubah(cx);
    }

    fn replace_and_mark_text_in_range(&mut self, r: Option<Range<usize>>, teks: &str, pilih: Option<Range<usize>>, _: &mut Window, cx: &mut Context<Self>) {
        let home = self.pusat.cfg.home.clone();
        let f = self.input_mut();
        let i = f.ganti(r, teks, &home);
        f.komposisi = (!teks.is_empty()).then_some(i..f.akhir);
        if let Some(r) = pilih {
            f.awal = i + byte(teks, r.start);
            f.akhir = i + byte(teks, r.end);
        }
        self.input_berubah(cx);
    }

    fn bounds_for_range(&mut self, r: Range<usize>, bounds: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let f = self.input();
        let letak = f.letak.borrow();
        let (asal, line) = letak.as_ref()?;
        let r = f.rentang(r);
        Some(Bounds::from_corners(point(asal.x + line.x_for_index(r.start), bounds.top()), point(asal.x + line.x_for_index(r.end), bounds.bottom())))
    }

    fn character_index_for_point(&mut self, titik: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        let f = self.input();
        Some(f.teks[..f.posisi(titik.x)].encode_utf16().count())
    }
}

#[cfg(test)]
mod tests {
    use super::Input;
    #[test]
    fn path_home_dan_edit_utf16() {
        let mut f = Input::default();
        let home = std::path::Path::new("/Users/A");
        f.ganti(None, "~/📦BÉTA", home);
        assert_eq!(f.query, "/users/a/📦béta");
        assert_eq!(f.utf16(f.rentang(2..4)), 2..4);
        f.ganti(Some(2..4), "Data/", home);
        assert_eq!(f.query, "/users/a/data/béta");
    }
}
