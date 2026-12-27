use super::*;

impl AppWindow {
    pub(in crate::ui) fn history(&self, p: &Palette, cx: &mut Context<Self>) -> (Div, Option<Div>) {
        let k = self.hub.view();
        let total = k.history.len();
        if total == 0 {
            let empty = components::state(p, "history", t!("No history yet"), t!("When you stash, restore, or delete items, the details appear here."))
                .child(components::button(p, "view-stash", t!("Open Stash"), true)
                    .on_click(cx.listener(|s, _, _, cx| s.open(Screen::Quarantine, cx))));
            return (empty, None);
        }

        let filter = &self.filter_history;
        let query = &filter.input.query;
        let mut list = div().flex().flex_col().text_sm();
        let mut days = String::new();
        let mut shown = 0usize;
        for (n, entry, path) in filter.history_entries(&k.history) {
            let preview = path.map(|p| self.hub.cfg.short(p));
            shown += 1;
            let (date, hour) = (date(entry.time), time(entry.time));
            if days != date {
                list = list.child(components::title_part(p.dim, date.clone()));
                days = date;
            }
            let (text, color) = components::diff(p, entry.action, entry.size());
            let row = components::row_thin(p, ("history-entry", n))
                .debug_selector(move || format!("history-entry-{n}"))
                .on_click(cx.listener(move |s, _, _, cx| s.open(Screen::Operation(n), cx)))
                .when(preview.is_some(), |d| d.h(px(44.)))
                .child(div().flex_1().min_w_0()
                    .child(div().truncate().child(entry.title()))
                    .when_some(preview.clone(), |d, path| {
                        d.child(div().note().text_color(p.dim).truncate().child(components::path(p, path)))
                    }))
                .child(div().flex_none().note().text_color(p.dim).child(hour[hour.len().saturating_sub(5)..].to_string()))
                .child(div().flex_none().w(px(66.)).text_right().text_color(color).child(text))
                .child(components::arrow(p, false));
            list = list.child(row.when_some(preview, |d, path| components::hint(d, path.into())));
        }
        if shown == 0 {
            list = self.empty_filter(p);
        }
        let bar = if filter.active() {
            let count = if total == 1 { t!("{0} of 1 entry", shown) } else { t!("{0} of {1} entries", shown, total) };
            let summary = if !query.is_empty() && shown > 0 {
                t!("{0} · Sizes include all items in each entry.", count)
            } else { count };
            components::bar(p, summary)
        } else {
            let can = k.job.is_none();
            components::bar(p, if total == 1 { t!("1 entry") } else { t!("{0} entries", total) })
                .child(components::button(p, "delete-history", t!("Clear History…"), can)
                    .debug_selector(|| "delete-history".into())
                    .when(can, |d| d.on_click(cx.listener(|s, _, _, cx| s.open_dialog(Dialog::DeleteHistory, cx)))))
        };
        (list, Some(bar))
    }

    pub(in crate::ui) fn operation(&self, p: &Palette, n: usize, cx: &Context<Self>) -> Div {
        let k = self.hub.view();
        let Some(t) = k.history.get(n) else { return components::empty(p, t!("Nothing here.")) };
        let (text, color) = components::diff(p, t.action, t.size());
        let mut d = div().flex().flex_col().text_sm().child(
            div().px_3().pb_3().flex().gap_3().note().text_color(p.dim)
                .child(time(t.time)).child(div().text_color(color).child(text))
                .child(t!("ID {0}", &t.id).to_string()),
        );

        // Keep the whole operation visible, with matching items first in size order.
        let filter = &self.filter_history;
        let query = &filter.input.query;
        let searching = !query.is_empty() && !t.id.eq_ignore_ascii_case(query);
        let (matches, others): (Vec<_>, Vec<_>) = t.content.iter()
            .partition(|row| searching && filter.matching_path(row).is_some());
        let count = matches.len();
        if count > 0 {
            d = d.child(components::title_part(p.accent,
                t!("Matches for “{0}” · {1}", filter.input.text.trim(), item(count)).to_string()));
        }
        for (idx, b) in matches.into_iter().chain(others).enumerate() {
            if count > 0 && idx == count {
                d = d.child(components::title_part(p.dim, t!("Other items").to_string()));
            }
            let fate = if t.action.saved() {
                match crate::history::afterwards(&k.history, n, b) {
                    Some(crate::history::Follow::Restored) => Some(t!("Restored")),
                    Some(crate::history::Follow::Deleted) => Some(t!("Deleted")),
                    Some(crate::history::Follow::Unconfirmed) => Some(t!("Unconfirmed")),
                    None => k.quarantine.iter().any(|c| match (&b.session, &b.item) {
                        (Some(session), Some(item)) => c.session.file_name().and_then(|x| x.to_str()) == Some(session.as_str())
                            && c.content.quarantine == *item,
                        _ => c.content.origin == b.path,
                    }).then(|| t!("In Stash")),
                }
            } else { None };
            d = d.child(
                div().id(("history-item", idx)).tab_index(0).focus_ring(p, |s| s.bg(p.highlight))
                    .flex().items_center().gap_3().px_3().py(px(4.)).border_t_1().border_color(p.line)
                    .menu_path(&b.path, false, cx)
                    .child(div().flex_none().w(px(8.)).font_family("Menlo").text_color(color).child(t.action.mark()))
                    .child(
                        div().flex_1().min_w_0().text_color(p.dim)
                            .child(div().child(components::path(p, self.hub.cfg.short(&b.path))))
                            .when_some(b.restored_from.as_ref(), |d, from| d.child(div().note().child(t!("From {0}", self.hub.cfg.short(from)).to_string())))
                            .child(div().note().child(if b.reason.is_empty() { b.kind.clone() } else { t!("{0} · {1}", &b.kind, &b.reason).to_string() })),
                    )
                    .children(fate.map(|x| div().flex_none().note().text_color(p.dim).child(x.to_string())))
                    .child(components::size(b.size)),
            );
        }
        d
    }

    pub(in crate::ui) fn dialog_history(&self) -> ContentDialog {
        let total = self.hub.view().history.len();
        ContentDialog {
            title: if total == 1 { t!("Clear 1 history entry?") } else { t!("Clear all {0} history entries?", total) },
            desc: t!("You can’t recover these records. Files in Stash can still be restored. Saved scans stay in Scan History."),
            body: vec![],
            button: t!("Clear History"),
            cancel: Some(t!("Cancel")),
            danger: true,
        }
    }
}
