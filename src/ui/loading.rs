
use super::*;
use std::f32::consts::TAU;


const WIDTH_NAME: [f32; 7] = [190., 140., 230., 165., 120., 205., 150.];


fn pulse(t: f32) -> f32 {
    0.35 + 0.3 * (1. - (t * TAU).cos())
}

impl AppWindow {
    
    pub(super) fn button_scan(p: &Palette, k: &State, cx: &mut Context<Self>) -> Stateful<Div> {
        let active = Self::can_scan(k);
        let text = if k.already_scan || k.scan() { t!("Scan again") } else { t!("Start scan") };
        components::button(p, "pindai", text, active).when(active, |d| d.on_click(cx.listener(|s, _, _, cx| s.scan_again(cx))))
    }

    pub(super) fn can_scan(k: &State) -> bool {
        k.job.is_none() && !k.replacing_app()
    }

    pub(super) fn scan_again(&mut self, cx: &mut Context<Self>) {
        self.done = false;
        self.check_project(cx);
        self.start(|x| x.scan(), cx);
    }

    pub(super) fn without_outcome(&self, p: &Palette, k: &State, cx: &mut Context<Self>) -> Div {
        if k.scan() { return self.list_shadow(p); }
        let (title, desc) = if k.already_scan {
            (t!("No matching items"), t!("Nothing matched this category in the folders scanned. Scan again after making changes."))
        } else if let Some((Job::Scan, outcome)) = &k.outcome {
            (t!("Scan interrupted"), outcome.failed.clone().unwrap_or_else(|| t!("Try scanning again.")))
        } else {
            (t!("Ready to scan"), t!("Scan your Mac to find items to review. Scanning leaves your files in place."))
        };
        components::state(p, "overview", title, desc).child(Self::button_scan(p, k, cx))
    }

    
    pub(super) fn repeated(&self, id: impl Into<ElementId>, old: Duration, d: Div, f: impl Fn(Div, f32) -> Div + 'static) -> AnyElement {
        if motion::allowed_animation() { d.with_animation(id, Animation::new(old).repeat(), f).into_any_element() } else { f(d, 0.25).into_any_element() }
    }

    fn track_shadow(&self, p: &Palette, id: impl Into<ElementId>, width: f32, postpone: f32) -> AnyElement {
        let track = div().flex_none().w(px(width)).h(px(7.)).rounded_full().bg(Rgba { a: 0.3, ..p.dim });
        self.repeated(id, Duration::from_millis(1300), track, move |d, t| d.opacity(pulse(t - postpone)))
    }

    
    pub(super) fn player(&self, p: &Palette, id: impl Into<ElementId>) -> AnyElement {
        let (blue, path_set) = (p.blue, p.path_set);
        self.repeated(id, Duration::from_millis(900), div().flex_none().size(px(12.)), move |d, t| d.child(components::ring(vec![(t, t + 0.3, blue, 1.5)], path_set, 1.5)))
    }

    
    pub(super) fn progress(&self, p: &Palette, id: impl Into<ElementId>, text: impl Into<SharedString>) -> Div {
        div().flex().items_center().gap_2().text_color(p.dim).child(self.player(p, id)).child(div().min_w_0().child(text.into()))
    }

    
    pub(super) fn size_followup(&self, p: &Palette, id: impl Into<ElementId>) -> Div {
        div().flex_none().w(px(62.)).flex().justify_end().child(self.track_shadow(p, id, 36., 0.))
    }

    
    pub(super) fn list_shadow(&self, p: &Palette) -> Div {
        div().flex().flex_col().children(WIDTH_NAME.iter().enumerate().map(|(n, width)| {
            let postpone = n as f32 * 0.08;
            div().flex_none().flex().items_center().gap_3().h(px(30.)).px_3()
                .child(self.track_shadow(p, ("preview-name", n), *width, postpone))
                .child(div().flex_1())
                .child(self.track_shadow(p, ("preview-size", n), 40., postpone))
        }))
    }

    
    pub(super) fn button_running(&self, p: &Palette, id: impl Into<ElementId>, process: Text) -> Div {
        self.progress(p, id, process).flex_none().px_3().py(px(3.)).rounded_md().border_1().border_color(p.line).bg(p.highlight).text_sm().text_color(p.text).whitespace_nowrap()
    }

    
    pub(super) fn loading(&self, p: &Palette, text: Text) -> Div {
        div().flex().flex_col().gap_2().child(self.progress(p, "memuat", text).px_3().note()).child(self.list_shadow(p))
    }
}
