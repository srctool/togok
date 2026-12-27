
use super::*;

impl AppWindow {
    pub(in crate::ui) fn root(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let k = self.hub.view();
        let Some(list) = &k.root else { return self.loading(p, t!("Looking for app leftovers in system folders…")) };
        if list.is_empty() {
            return components::state(p, "root", t!("No system leftovers found"), t!("Check Apps for leftover data in your home folder."))
                .child(components::button(p, "view-leftover", t!("Review removed apps"), true)
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.view_leftover = true;
                        s.open(Screen::AppEntry, cx);
                    })));
        }
        let mut d = div().flex().flex_col().text_sm()
            .child(div().px_3().pb_2().text_color(p.dim).child(t!("System leftovers from apps that are no longer on this Mac. Togok never runs sudo: copy the command, review it, then run it in Terminal.").to_string()));
        for (n, r) in list.iter().enumerate() {
            let command = leftovers::command(&r.content);
            
            let owned: Vec<PathBuf> = r.content.iter().map(|x| PathBuf::from(&x.path)).filter(|x| x.is_absolute()).collect();
            d = d.child(
                div().group(ROW).menu_cluster(None, owned.clone(), r.name.clone(), cx).flex().items_start().gap_4().px_3().py(px(8.)).border_t_1().border_color(p.line)
                    .child(
                        div().flex_1().min_w_0().flex().flex_col().gap(px(3.))
                            .child(
                                div().flex().gap_3().child(div().font_weight(FontWeight::SEMIBOLD).child(r.name.clone()))
                                    .when(r.size() > 0, |d| d.child(div().text_color(p.dim).child(size_ui(r.size())))),
                            )
                            .children(r.content.iter().map(|i| div().menu_path(std::path::Path::new(&i.path), true, cx).note().text_color(p.dim).child(format!("{}: {}", i.kind, i.path))))
                            .children(r.note.as_ref().map(|c| div().note().text_color(p.yellow).child(c.to_string()))),
                    )
                    .when(!owned.is_empty(), |d| d.child(Self::exclude_this(p, ("except-root", n), r.name.clone(), owned, &[], cx).py(px(3.))))
                    .when_some(command, |d, x| {
                        d.child(components::button_icon(p, ("copy", n), "terminal", t!("Copy command")).on_click(cx.listener(move |s, _, _, cx| s.copy_command(x.clone(), cx))))
                    }),
            );
        }
        d
    }

    pub(in crate::ui) fn copy_command(&mut self, command: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(command.clone()));
        self.waiting_root = true;
        self.open_dialog(Dialog::CommandCopied(command), cx);
    }

    pub(in crate::ui) fn box_command(&self, p: &Palette, command: &str) -> AnyElement {
        let content = div().id("perintah").px_3().py_2().rounded_lg().bg(p.highlight).font_family("Menlo").note().child(command.to_string());
        self.scroll_dialog.wrap(p, content).max_h(px(180.)).into_any_element()
    }

    
    pub(in crate::ui) fn dialog_needs_root(&self, p: &Palette, count: usize, command: &str) -> ContentDialog {
        ContentDialog {
            title: t!("Needs root: {0} in system folders", item(count)),
            desc: t!("macOS only lets an administrator move these. Copy the command, read it, then run it in Terminal. Choose Later to skip only this step. User files are handled separately."),
            body: vec![self.box_command(p, command)],
            button: t!("Copy command"),
            cancel: Some(t!("Later")),
            danger: false,
        }
    }

    pub(in crate::ui) fn dialog_command(&self, p: &Palette, command: &str) -> ContentDialog {
        ContentDialog {
            title: t!("Command copied"),
            desc: t!("Togok never runs it for you. Read it, then paste it in Terminal. Files are moved to {0}, not deleted, except broken shortcuts.", crate::channel::ROOT_DIR),
            body: vec![self.box_command(p, command)],
            button: t!("OK"),
            cancel: None,
            danger: false,
        }
    }
}
