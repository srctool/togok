
use super::*;
use crate::settings::SELECTION_MB;

impl AppWindow {
    pub(in crate::ui) fn settings(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        div().flex().flex_col().gap_5().child(self.folder_project(p, cx)).child(self.settings_permission(p, cx)).child(self.settings_update_progress(p, cx)).child(self.settings_big(p, cx)).child(self.settings_except(p, cx))
    }

    fn settings_big(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let current = self.hub.cfg.settings.min_big_mb();
        
        let mut selection = SELECTION_MB.to_vec();
        if !selection.contains(&current) {
            selection.push(current);
            selection.sort();
        }
        div().flex().items_center().gap_3().px_3().text_sm()
            .child(
                div().flex_1().min_w_0()
                    .child(div().font_weight(FontWeight::MEDIUM).child(t!("Big files").to_string()))
                    .child(div().note().text_color(p.dim).child(t!("Smallest file to list, in MB.").to_string())),
            )
            .child(div().flex_none().flex().gap_1().children(selection.into_iter().map(|mb| {
                components::button(p, ("batas", mb as usize), mb.to_string(), true).when(mb == current, |d| d.bg(p.blue).border_color(p.blue).text_color(white()))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.notification = s.hub.set_min_big(mb).err().map(Message::from);
                        cx.notify();
                    }))
            })))
    }

    fn settings_except(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let list = self.hub.cfg.except.list();
        let needs = self.hub.view().needs_scan && !self.busy();
        let mut d = div().flex().flex_col().text_sm().child(
            div().flex().items_center().gap_3().px_3().pb_2()
                .child(
                    div().flex_1().min_w_0()
                        .child(div().font_weight(FontWeight::MEDIUM).child(t!("Exclude").to_string()))
                        .child(div().note().text_color(p.dim).child(t!("Never scanned, stashed, or uninstalled. In the dialog, press Cmd+Shift+. to see hidden items.").to_string())),
                )
                .child(components::button(p, "add-except", t!("Add..."), true).on_click(cx.listener(|s, _, _, cx| s.select_except(cx)))),
        );
        if list.is_empty() {
            d = d.child(div().px_3().py_2().border_t_1().border_color(p.line).text_color(p.dim).child(t!("Nothing is excluded. Add a folder or file here, or point at an item in any list and choose Exclude.").to_string()));
        }
        for (n, x) in list.into_iter().enumerate() {
            let (exists, view) = (x.exists(), x.clone());
            d = d.child(
                div().flex().items_center().gap_3().px_3().py(px(6.)).border_t_1().border_color(p.line)
                    .menu_path(&x, true, cx)
                    .child(div().flex_1().min_w_0().truncate().text_color(p.dim).child(components::path(p, self.hub.cfg.short(&x))))
                    .child(if exists {
                        components::hint(components::button(p, ("view-except", n), t!("Show"), true), t!("Show in Finder")).on_click(move |_, _, cx| cx.reveal_path(&view)).into_any_element()
                    } else {
                        components::status(p.yellow, t!("Not found")).into_any_element()
                    })
                    .child(components::button(p, ("delete-except", n), t!("Remove"), true).on_click(cx.listener(move |s, _, _, cx| {
                        s.root_requested = false;
                        s.notification = s.hub.cancel_except(std::slice::from_ref(&x)).err().map(Message::from);
                        cx.notify();
                    }))),
            );
        }
        d.when(needs, |d| {
            d.child(
                div().flex().items_center().gap_3().px_3().pt_3().note().text_color(p.dim)
                    .child(div().flex_1().child(t!("Scan again to include what you removed from this list.").to_string()))
                    .child(components::button(p, "scan-again", t!("Scan again"), true).on_click(cx.listener(|s, _, _, cx| s.scan_again(cx)))),
            )
        })
    }
}
