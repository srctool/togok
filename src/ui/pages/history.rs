
use super::*;

impl AppWindow {
    
    pub(in crate::ui) fn history(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let k = self.hub.view();
        if k.history.is_empty() {
            return components::state(p, "history", t!("No history yet"), t!("When you stash, restore, or delete items, the details appear here."))
                .child(components::button(p, "view-stash", t!("Open Stash"), true)
                    .on_click(cx.listener(|s, _, _, cx| s.open(Screen::Quarantine, cx))));
        }
        let mut d = div().flex().flex_col().text_sm();
        let mut days = String::new();
        for (n, t) in k.history.iter().enumerate().rev() {
            let (date, hour) = (date(t.time), time(t.time));
            if days != date {
                d = d.child(components::title_part(p.dim, date.clone()));
                days = date;
            }
            let (text, color) = components::diff(p, t.action, t.size());
            d = d.child(
                components::row_thin(p, ("tindakan", n)).on_click(cx.listener(move |s, _, _, cx| s.open(Screen::Operation(n), cx)))
                    .child(div().flex_1().min_w_0().truncate().child(t.title()))
                    .child(div().flex_none().note().text_color(p.dim).child(hour[hour.len().saturating_sub(5)..].to_string()))
                    .child(div().flex_none().w(px(66.)).text_right().text_color(color).child(text))
                    .child(components::arrow(p, false)),
            );
        }
        d
    }

    
    pub(in crate::ui) fn operation(&self, p: &Palette, n: usize, cx: &Context<Self>) -> Div {
        let k = self.hub.view();
        let Some(t) = k.history.get(n) else { return components::empty(p, t!("Nothing here.")) };
        let (text, color) = components::diff(p, t.action, t.size());
        let mut d = div().flex().flex_col().text_sm().child(
            div().px_3().pb_3().flex().flex_col().gap(px(2.))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(t.title()))
                .child(div().flex().gap_3().note().text_color(p.dim).child(time(t.time)).child(div().text_color(color).child(text))),
        );
        for b in &t.content {
            let fate = match crate::history::afterwards(&k.history, n, &b.path) {
                _ if !t.action.saved() => None,
                Some(Kind::Restore) => Some(t!("restored")),
                Some(_) => Some(t!("deleted")),
                None => k.quarantine.iter().any(|c| c.content.origin == b.path).then(|| t!("in the stash")),
            };
            d = d.child(
                div().flex().items_center().gap_3().px_3().py(px(4.)).border_t_1().border_color(p.line)
                    .menu_path(&b.path, false, cx)
                    .child(div().flex_none().w(px(8.)).font_family("Menlo").text_color(color).child(t.action.mark()))
                    .child(
                        div().flex_1().min_w_0().text_color(p.dim)
                            .child(div().truncate().child(components::path(p, self.hub.cfg.short(&b.path))))
                            .when_some(b.restored_from.as_ref(), |d, from| d.child(div().note().child(t!("From {0}", self.hub.cfg.short(from)).to_string())))
                            .child(div().note().truncate().child(if b.reason.is_empty() { b.kind.clone() } else { format!("{}: {}", b.kind, b.reason) })),
                    )
                    .children(fate.map(|x| div().flex_none().note().text_color(p.dim).child(x.to_string())))
                    .child(components::size(b.size)),
            );
        }
        d
    }

    pub(in crate::ui) fn bar_history(&self, p: &Palette, cx: &mut Context<Self>) -> Option<Div> {
        let n = self.hub.view().history.len();
        let can = !self.busy();
        (n > 0).then(|| {
            components::bar(p, if n == 1 { t!("1 entry") } else { t!("{0} entries", n) })
                .child(components::button(p, "delete-history", t!("Clear"), can).when(can, |d| {
                    d.on_click(cx.listener(|s, _, _, cx| s.open_dialog(Dialog::DeleteHistory, cx)))
                }))
        })
    }

    pub(in crate::ui) fn dialog_history(&self) -> ContentDialog {
        ContentDialog {
            title: t!("Clear the history?"),
            desc: t!("Only the records are removed, and they cannot be brought back. Everything in the stash stays there and can still be restored."),
            body: vec![],
            button: t!("Clear"),
            cancel: Some(t!("Cancel")),
            danger: true,
        }
    }
}
