
use super::*;
use std::ops::Range;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Default)]
pub(super) struct Input {
    pub(super) text: String,
    pub(super) query: String,
    cursor: usize,
    end: usize,
    composition: Option<Range<usize>>,
    placement: Rc<RefCell<Option<(Point<Pixels>, ShapedLine)>>>,
}

fn byte(text: &str, position: usize) -> usize {
    let mut n = 0;
    for (i, c) in text.char_indices() {
        n += c.len_utf16();
        if n > position { return i; }
    }
    text.len()
}

impl Input {
    pub(super) fn select_all(&mut self) {
        if self.composition.is_none() { (self.cursor, self.end) = (0, self.text.len()); }
    }

    fn selection(&self) -> Range<usize> {
        self.cursor.min(self.end)..self.cursor.max(self.end)
    }

    fn utf16(&self, r: Range<usize>) -> Range<usize> {
        self.text[..r.start].encode_utf16().count()..self.text[..r.end].encode_utf16().count()
    }

    fn span(&self, r: Range<usize>) -> Range<usize> {
        byte(&self.text, r.start)..byte(&self.text, r.end.max(r.start))
    }

    fn move_(&mut self, i: usize, select: bool) {
        if !select { self.cursor = i; }
        self.end = i;
    }

    fn position(&self, x: Pixels) -> usize {
        self.placement.borrow().as_ref().map_or(0, |(origin, line)| self.text.floor_char_boundary(line.closest_index_for_x(x - origin.x)))
    }

    fn replace(&mut self, r: Option<Range<usize>>, text: &str, home: &std::path::Path) -> usize {
        let r = r.map(|r| self.span(r)).or(self.composition.take()).unwrap_or_else(|| self.selection());
        let i = r.start;
        let text = text.replace(['\r', '\n'], " ");
        self.text.replace_range(r, &text);
        self.move_(i + text.len(), false);
        let q = self.text.trim();
        self.query = q.strip_prefix("~/").or_else(|| q.strip_prefix("~\\")).map_or_else(|| q.replace('\\', "/").to_lowercase(), |p| format!("{}/{p}", crate::sys::slash(home)).to_lowercase());
        i
    }
}

impl AppWindow {
    fn input(&self) -> &Input {
        if matches!(self.dialog, Some(Dialog::Commit)) { &self.commit.message } else { &self.filter().input }
    }

    fn input_mut(&mut self) -> &mut Input {
        if matches!(self.dialog, Some(Dialog::Commit)) { &mut self.commit.message } else { &mut self.filter_mut().input }
    }

    fn input_changed(&mut self, cx: &mut Context<Self>) {
        if matches!(self.dialog, Some(Dialog::Commit)) { cx.notify(); } else { self.outcome_changed(cx); }
    }

    fn type_(&mut self, ev: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        let home = self.hub.cfg.home.clone();
        let f = self.input_mut();
        if f.composition.is_some() { return; }
        let r = f.selection();
        let left = f.text[..f.end].char_indices().next_back().map_or(0, |(i, _)| i);
        let right = f.end + f.text[f.end..].chars().next().map_or(0, char::len_utf8);
        let cmd = k.modifiers.platform;
        let shift = k.modifiers.shift;
        match k.key.as_str() {
            "c" | "x" if cmd => {
                if !r.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(f.text[r].to_owned()));
                    if k.key == "x" { f.replace(None, "", &home); }
                }
            }
            "v" if cmd => {
                if let Some(text) = cx.read_from_clipboard().and_then(|x| x.text()) { f.replace(None, &text, &home); }
            }
            "left" => f.move_(if cmd { 0 } else if !shift && !r.is_empty() { r.start } else { left }, shift),
            "right" => f.move_(if cmd { f.text.len() } else if !shift && !r.is_empty() { r.end } else { right }, shift),
            "backspace" | "delete" => {
                if r.is_empty() { f.cursor = if k.key == "delete" { right } else if cmd { 0 } else { left }; }
                f.replace(None, "", &home);
            }
            "enter" if matches!(self.dialog, Some(Dialog::Commit)) => {},
            "enter" => self.focus_ring.focus(w),
            _ => return,
        }
        cx.stop_propagation();
        self.input_changed(cx);
    }

    pub(super) fn column_find(&self, p: &Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let hint = if self.screen == Screen::History {
            t!("Search by path, category, or ID")
        } else {
            t!("Search by name or path")
        };
        self.column_text(p, "search", hint, cx)
    }

    pub(super) fn column_text(&self, p: &Palette, id: &'static str, hint: Text, cx: &mut Context<Self>) -> Stateful<Div> {
        let focus_ring = self.focus_ring_find.clone();
        let (accent, dim, text) = (p.accent, p.dim, p.text);
        let entity = cx.entity();
        div().id(id).track_focus(&focus_ring).tab_index(0).cursor_text().flex_1().min_w_0().h(px(28.)).px_2()
            .rounded_md().bg(p.card).border_1().border_color(p.line).focus(move |s| s.border_color(accent))
            .on_key_down(cx.listener(Self::type_))
            .on_action(cx.listener(|s, _: &menu::SelectAll, _, cx| {
                s.input_mut().select_all(); 
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(|s, ev: &MouseDownEvent, w, cx| {
                s.focus_ring_find.focus(w);
                let f = s.input_mut();
                if ev.click_count > 1 { f.select_all(); }
                else { f.move_(f.position(ev.position.x), ev.modifiers.shift); }
                cx.notify();
            }))
            .child(div().size_full().overflow_hidden().child(canvas(|_, _, _| (), move |bounds, _, w, cx| {
                w.handle_input(&focus_ring, ElementInputHandler::new(bounds, entity.clone()), cx);
                let f = entity.read(cx).input();
                let empty = f.text.is_empty();
                let content: SharedString = if empty { hint.into() } else { f.text.clone().into() };
                let run = TextRun { len: content.len(), font: w.text_style().font(), color: if empty { dim } else { text }.into(),
                    background_color: None, underline: None, strikethrough: None };
                let line = w.text_system().shape_line(content, px(12.), &[run], None);
                let x = line.x_for_index(f.end);
                let origin = point(bounds.left() - (x + px(2.) - bounds.size.width).max(px(0.)), bounds.top());
                if focus_ring.is_focused(w) {
                    let r = f.selection();
                    let a = origin.x + line.x_for_index(r.start);
                    let b = origin.x + line.x_for_index(r.end);
                    let color = if r.is_empty() { accent } else { Rgba { a: 0.3, ..accent } };
                    w.paint_quad(fill(Bounds::new(point(a, origin.y + px(5.)), size((b-a).max(px(1.)), px(16.))), color));
                }
                let placement = f.placement.clone();
                let _ = line.paint(origin, bounds.size.height, w, cx);
                *placement.borrow_mut() = Some((origin, line));
            }).size_full()))
    }
}

impl EntityInputHandler for AppWindow {
    fn text_for_range(&mut self, r: Range<usize>, actual: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        let f = self.input();
        let r = f.span(r);
        *actual = Some(f.utf16(r.clone()));
        Some(f.text[r].to_string())
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        let f = self.input();
        Some(UTF16Selection { range: f.utf16(f.selection()), reversed: f.cursor > f.end })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let f = self.input();
        f.composition.clone().map(|r| f.utf16(r))
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.input_mut().composition = None;
    }

    fn replace_text_in_range(&mut self, r: Option<Range<usize>>, text: &str, _: &mut Window, cx: &mut Context<Self>) {
        let home = self.hub.cfg.home.clone();
        self.input_mut().replace(r, text, &home);
        self.input_changed(cx);
    }

    fn replace_and_mark_text_in_range(&mut self, r: Option<Range<usize>>, text: &str, select: Option<Range<usize>>, _: &mut Window, cx: &mut Context<Self>) {
        let home = self.hub.cfg.home.clone();
        let f = self.input_mut();
        let i = f.replace(r, text, &home);
        f.composition = (!text.is_empty()).then_some(i..f.end);
        if let Some(r) = select {
            f.cursor = i + byte(text, r.start);
            f.end = i + byte(text, r.end);
        }
        self.input_changed(cx);
    }

    fn bounds_for_range(&mut self, r: Range<usize>, bounds: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let f = self.input();
        let placement = f.placement.borrow();
        let (origin, line) = placement.as_ref()?;
        let r = f.span(r);
        Some(Bounds::from_corners(point(origin.x + line.x_for_index(r.start), bounds.top()), point(origin.x + line.x_for_index(r.end), bounds.bottom())))
    }

    fn character_index_for_point(&mut self, point: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        let f = self.input();
        Some(f.text[..f.position(point.x)].encode_utf16().count())
    }
}

#[cfg(test)]
mod tests {
    use super::Input;
    #[test]
    fn path_home_and_edit_utf16() {
        let mut f = Input::default();
        let home = std::path::Path::new("/Users/A");
        f.replace(None, "~/📦BÉTA", home);
        assert_eq!(f.query, "/users/a/📦béta");
        assert_eq!(f.utf16(f.span(2..4)), 2..4);
        f.replace(Some(2..4), "Data/", home);
        assert_eq!(f.query, "/users/a/data/béta");
    }
}
