
use super::*;

impl AppWindow {
    pub(in crate::ui) fn big(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let (finding, took) = {
            let k = self.hub.view();
            (matches!(k.big, Searching::Running { .. }), k.big_took)
        };
        let exists = !self.at_big.is_empty();
        let limit = self.hub.cfg.settings.min_big_mb();
        let desc = if finding {
            self.progress(p, "searching", t!("Looking for files of {0} MB or more…", limit.to_string()))
        } else {
            let mut text = t!("Files of {0} MB or more in your home folder. Selecting a folder moves all its contents.", limit.to_string()).to_string();
            if let Some(took) = took {
                text.push_str(" · ");
                text.push_str(&t!("Search finished in {0}", duration_ui(took)).to_string());
            }
            div().child(div().id("big-duration").debug_selector(|| "big-duration".into()).child(text))
        };
        div().flex().flex_col()
            .child(
                div().flex().items_center().gap_3().px_3().pb_1().note().text_color(p.dim)
                    .child(desc.flex_1())
                    .child(components::link(p, "change-limit", t!("Change size")).on_click(cx.listener(|s, _, _, cx| s.open(Screen::Settings, cx))))
                    .when(!finding, |d| d.child(components::link(p, "search-again", t!("Refresh")).on_click(cx.listener(|s, _, _, _| s.hub.find_big())))),
            )
            .when(exists, |d| d.child(self.detail(p, cx)))
            .when(!exists, |d| d.child(if finding { self.list_shadow(p) } else { components::state(p, "bigfiles", t!("No files at this size"), t!("Choose Change size to lower the {0} MB threshold, or refresh after adding files.", limit.to_string())) }))
    }
}
