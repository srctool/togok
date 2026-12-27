

use super::*;

impl AppWindow {
    pub(in crate::ui) fn focus_ring_welcome(&self, w: &mut Window, back: bool) {
        let mut button = vec![&self.focus_ring_folder];
        if !self.folder_exists.is_empty() { button.push(&self.focus_ring_project); }
        if self.focus_ring_release.len() > 1 { button.extend(&self.focus_ring_release); }
        button.extend([&self.focus_ring_cancel, &self.focus_ring_continue]);
        let n = button.len();
        let current = button.iter().position(|t| t.is_focused(w)).unwrap_or(n - 1);
        let target = button[(current + if back { n - 1 } else { 1 }) % n];
        target.focus(w);
        if let Some(i) = self.focus_ring_release.iter().position(|t| t == target) {
            self.scroll_folder.to_row(i);
        }
    }

    pub(in crate::ui) fn image_welcome(&self, p: &Palette, base: Div, cx: &mut Context<Self>) -> Div {
        let step = [
            ("overview", p.accent, t!("Scan"), t!("Reads files without changing them. Denied folders are skipped.")),
            ("stash", p.yellow, t!("Stash"), t!("Moves what you choose to ~/{0}/stash. Frees no space yet.", crate::channel::DATA_DIR)),
            ("restore", p.green, t!("Restore"), t!("Puts stashed items back where they came from.")),
            ("trash", p.error, t!("Delete"), t!("Removes stashed items for good and frees space. Always asks first.")),
        ];
        let row = step.into_iter().map(|(icon, color, name, desc)| {
            div().flex().items_center().gap_3()
                .child(div().flex_none().size(px(32.)).rounded_lg().bg(background_status(color)).flex().items_center().justify_center()
                    .child(svg().path(icon).size(px(17.)).text_color(color)))
                .child(div().flex_1().min_w_0()
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(name.to_string()))
                    .child(div().note().text_color(p.dim).child(desc.to_string())))
        });
        base.items_center().justify_center()
            .on_action(cx.listener(|s, _: &Step, w, cx| s.done_welcome(false, w, cx)))
            .child(
                div().w(px(510.)).flex().flex_col().gap_2()
                    .child(div().flex().flex_col().items_center().gap_1().text_center()
                        .child(components::logo(34.))
                        .child(div().title_page().child(t!("Welcome to {0}", crate::channel::NAME).to_string()))
                        .child(div().text_sm().text_color(p.dim).child(t!("Nothing is moved or deleted until you choose it.").to_string())))
                    .child(div().flex().flex_col().gap_2().children(row))
                    .child(self.folder_project(p, cx))
                    .child(div().flex().items_center().justify_center().gap_3()
                        .child(components::button(p, "skip-welcome", t!("Skip"), true).debug_selector(|| "skip-welcome".into())
                            .track_focus(&self.focus_ring_cancel).on_click(cx.listener(|s, _, w, cx| s.done_welcome(false, w, cx))))
                        .child(components::button_content(p, "start-welcome", t!("Start scan"), p.blue, true).debug_selector(|| "start-welcome".into())
                            .track_focus(&self.focus_ring_continue).on_click(cx.listener(|s, _, w, cx| s.done_welcome(true, w, cx))))),
            )
    }

    
    fn done_welcome(&mut self, scan: bool, w: &mut Window, cx: &mut Context<Self>) {
        self.error_folder = None;
        self.welcome = false;
        self.focus_ring.focus(w);
        if scan {
            self.scan_again(cx);
        }
        if let Err(e) = self.hub.cfg.settings.welcome_done() {
            self.notification = Some(e.into());
        }
        cx.notify();
    }
}
