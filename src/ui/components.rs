
use super::*;
use motion::{FAST, CALM, moving};
use std::f32::consts::{FRAC_PI_2, TAU};


pub(super) fn logo(big: f32) -> Div {
    static MARK: std::sync::OnceLock<Arc<Image>> = std::sync::OnceLock::new();
    let mark = MARK.get_or_init(|| {
        let png: &[u8] = if crate::channel::PRODUCTION {
            include_bytes!("../../docs/images/icon.png")
        } else {
            include_bytes!("../../docs/images/icon-dev.png")
        };
        Arc::new(Image::from_bytes(ImageFormat::Png, png.to_vec()))
    });
    div().flex_none().size(px(big)).flex().items_center().justify_center()
        .child(img(mark.clone()).flex_none().size(px(big * 1.2)))
}

pub(super) fn button(p: &Palette, id: impl Into<ElementId>, text: impl Into<SharedString>, active: bool) -> Stateful<Div> {
    let d = div().id(id).flex_none().px_2().py(px(2.)).rounded_md().bg(p.highlight).border_1().border_color(p.highlight)
        .text_size(px(11.5)).text_color(p.text).whitespace_nowrap().child(text.into());
    if active {
        let (line, focus_ring) = (p.line, p.blue);
        d.cursor_pointer().tab_index(0).hover(move |s| s.border_color(line).bg(line)).active(|s| s.opacity(0.65)).focus_ring(p, move |s| s.border_color(focus_ring))
    } else {
        d.opacity(0.45)
    }
}


struct Hint(SharedString);

impl Render for Hint {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let p = palette(window);
        div().px_2().py(px(2.)).rounded_md().bg(p.card).border_1().border_color(p.line).text_color(p.text).text_size(px(11.)).font_family(".SystemUIFont").child(self.0.clone())
    }
}

pub(super) fn hint(button: Stateful<Div>, text: Text) -> Stateful<Div> {
    let text = SharedString::from(text);
    button.tooltip(move |_, cx| cx.new(|_| Hint(text.clone())).into())
}

pub(super) fn button_icon(p: &Palette, id: impl Into<ElementId>, icon: &'static str, note: Text) -> Stateful<Div> {
    let (line, focus_ring) = (p.line, p.blue);
    let d = div().id(id).flex_none().p(px(4.)).rounded_md().bg(p.highlight).border_1().border_color(p.highlight).cursor_pointer().tab_index(0)
        .hover(move |s| s.border_color(line).bg(line)).active(|s| s.opacity(0.65)).focus_ring(p, move |s| s.border_color(focus_ring))
        .child(svg().path(icon).flex_none().size(px(ICON)).text_color(p.text));
    hint(d, note)
}

pub(super) fn button_content(p: &Palette, id: impl Into<ElementId>, text: impl Into<SharedString>, color: Rgba, active: bool) -> Stateful<Div> {
    let d = div().id(id).flex_none().px_3().py(px(3.)).rounded_md().border_1().text_sm().border_color(color).bg(color)
        .text_color(white()).font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().child(text.into());
    if active {
        let focus_ring = p.text;
        d.cursor_pointer().tab_index(0).hover(|s| s.opacity(0.88)).active(|s| s.opacity(0.75)).focus_ring(p, move |s| s.border_color(focus_ring))
    } else {
        d.opacity(0.4)
    }
}


pub(super) const AT_UP_COLOR: u32 = 0xffffff3d;


pub(super) fn button_stash(p: &Palette, n: usize, active: bool) -> Stateful<Div> {
    let button = button_content(p, "save", t!("Move to Stash"), p.blue, active);
    numeric(button, n, rgba(AT_UP_COLOR))
}


pub(super) fn numeric(button: Stateful<Div>, n: usize, background: Rgba) -> Stateful<Div> {
    let number = div().flex_none().min_w(px(16.)).px(px(4.)).rounded_full().bg(background).text_center().text_size(px(10.)).line_height(px(15.)).font_weight(FontWeight::SEMIBOLD);
    button.flex().items_center().gap(px(6.)).when(n > 0, |d| d.child(number.child(n.to_string())))
}


pub(super) fn box_(p: &Palette, content: &'static str) -> impl IntoElement {
    let (dim, color) = (p.dim, p.blue);
    moving("kotak", None, [if content.is_empty() { 0. } else { 1. }], FAST, move |[t]| {
        let big = 15. * (0.4 + 0.6 * t);
        let edge = (13. - big) / 2.; 
        div().relative().flex_none().size(px(15.)).rounded(px(4.)).border_1().border_color(if t > 0.5 { color } else { dim }).when(t > 0., |d| {
            d.child(
                div().absolute().left(px(edge)).top(px(edge)).size(px(big)).rounded(px(4.)).bg(color).opacity(t).flex().items_center().justify_center()
                    .text_size(px(11.)).text_color(white()).font_weight(FontWeight::BOLD).child(content),
            )
        })
    })
}


pub(super) fn arrow(p: &Palette, open: bool) -> impl IntoElement {
    let color = p.dim;
    moving("panah", None, [if open { 1. } else { 0. }], FAST, move |[t]| {
        svg().path("chevron").flex_none().size(px(12.)).text_color(color).with_transformation(Transformation::rotate(radians(t * FRAC_PI_2)))
    })
}


pub(super) fn link(p: &Palette, id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    let light = p.text;
    div().id(id).flex_none().text_size(px(11.)).text_color(p.dim).whitespace_nowrap().cursor_pointer().tab_index(0)
        .hover(move |s| s.text_color(light)).focus_ring(p, move |s| s.text_color(light)).child(text.into())
}


pub(super) fn path(p: &Palette, s: String) -> StyledText {
    let cut = s.rfind('/').map_or(0, |i| i + 1);
    let bold = HighlightStyle { color: Some(p.text.into()), font_weight: Some(FontWeight::MEDIUM), ..Default::default() };
    let end = s.len();
    StyledText::new(s).with_highlights([(cut..end, bold)])
}

pub(super) fn title_part(color: Rgba, text: String) -> Div {
    div().px_3().pt_3().pb_1().note().font_weight(FontWeight::SEMIBOLD).text_color(color).child(text)
}


pub(super) fn status(color: Rgba, text: Text) -> Div {
    div().flex_none().whitespace_nowrap().rounded_md().px(px(6.)).py(px(1.))
        .note().font_weight(FontWeight::MEDIUM).text_color(color)
        .bg(background_status(color)).child(text.to_string())
}

pub(super) fn size(u: u64) -> Div {
    div().flex_none().w(px(62.)).text_right().text_sm().font_weight(FontWeight::MEDIUM).child(size_ui(u))
}


pub(super) fn state(p: &Palette, icon: &'static str, title: Text, explanation: Text) -> Div {
    div().py_8().px_4().flex().flex_col().items_center().gap_2().text_center()
        .child(div().flex_none().size(px(40.)).rounded_full().bg(p.highlight).flex().items_center().justify_center()
            .child(svg().path(icon).size(px(20.)).text_color(p.dim)))
        .child(div().text_color(p.text).font_weight(FontWeight::SEMIBOLD).child(title.to_string()))
        .child(div().max_w(px(360.)).note().text_color(p.dim).child(explanation.to_string()))
}

pub(super) fn empty(p: &Palette, text: Text) -> Div {
    div().py_12().text_center().text_color(p.dim).child(text.to_string())
}

pub(super) fn track(p: &Palette, content: f32, color: Rgba) -> Div {
    let content = moving("batang", Some([0.]), [content.clamp(0., 1.)], CALM, move |[t]| div().h_full().rounded_full().bg(color).w(relative(t)));
    div().w_full().h(px(3.)).rounded_full().bg(p.path_set).child(content)
}

pub(super) fn row_thin(p: &Palette, id: impl Into<ElementId>) -> Stateful<Div> {
    let (highlight, press) = (p.highlight, p.line);
    div().id(id).flex_none().flex().items_center().gap_3().h(px(HEIGHT_ROW)).px_3().rounded_lg()
        .cursor_pointer().tab_index(0).hover(move |s| s.bg(highlight)).active(move |s| s.bg(press)).focus_ring(p, move |s| s.bg(highlight))
}



pub(super) fn ring(arc: Vec<(f32, f32, Rgba, f32)>, path_set: Rgba, bold_path_set: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let hub = b.center();
            let r = f32::from(b.size.width.min(b.size.height)) / 2. - bold_path_set;
            let mut strike = |a: f32, z: f32, color: Rgba, bold: f32| {
                let vertex = |t: f32| {
                    let s = (t - 0.25) * TAU;
                    point(hub.x + px(r * s.cos()), hub.y + px(r * s.sin()))
                };
                let step = ((z - a) * 8.).ceil().max(1.) as usize;
                let mut line = PathBuilder::stroke(px(bold));
                line.move_to(vertex(a));
                for i in 1..=step {
                    line.arc_to(point(px(r), px(r)), px(0.), false, true, vertex(a + (z - a) * i as f32 / step as f32));
                }
                if let Ok(g) = line.build() {
                    window.paint_path(g, color);
                }
            };
            strike(0., 1., path_set, bold_path_set);
            let gap: f32 = if arc.len() > 1 { 0.004 } else { 0. };
            for (a, z, color, bold) in arc {
                
                if z - a > 0.0005 {
                    strike(a + gap.min((z - a) / 4.), z - gap.min((z - a) / 4.), color, bold);
                }
            }
        },
    )
    .size_full()
}


pub(super) fn diff(p: &Palette, action: Kind, size: u64) -> (String, Rgba) {
    let color = match action {
        Kind::Stash | Kind::Uninstall | Kind::Cleanup => p.yellow,
        Kind::Restore => p.green,
        Kind::Delete | Kind::Empty => p.error,
    };
    (size_ui(size), color)
}


pub(super) fn bar(p: &Palette, text: Text) -> Div {
    bar_impact(p, text, None)
}


pub(super) fn bar_impact(p: &Palette, text: Text, impact: Option<(Text, bool)>) -> Div {
    div().flex_1().min_w_0().flex().items_center().gap_2()
        .child(div().flex_1().min_w_0()
            .child(div().truncate().text_sm().text_color(p.dim).child(text.to_string()))
            .children(impact.map(|(text, at_risk)| {
                let row = div().id("impact-choice").debug_selector(|| "impact-choice".into()).note().truncate()
                    .text_color(if at_risk { p.yellow } else { p.dim }).child(text.to_string());
                hint(row, text)
            })))
}

impl From<Text> for SharedString {
    fn from(t: Text) -> Self {
        t.to_string().into()
    }
}
