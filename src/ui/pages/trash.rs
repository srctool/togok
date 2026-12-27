
use super::*;


fn brief(entry: &[TrashItem]) -> Text {
    let total: u64 = entry.iter().filter_map(|b| b.size).sum();
    let complete = entry.iter().all(|b| b.size.is_some());
    match (complete, total) {
        (true, _) => t!("{0}, {1}", item(entry.len()), size_ui(total)),
        (false, 0) => item(entry.len()),
        (false, _) => t!("{0}, more than {1}", item(entry.len()), size_ui(total)),
    }
}

impl AppWindow {
    pub(in crate::ui) fn trash(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let seeing = self.hub.seeing_trash();
        let k = self.hub.view();
        let content = match &k.trash {
            Some(Ok(content)) if !content.is_empty() => content,
            None => return self.loading(p, t!("Looking in the Trash...")),
            Some(_) if seeing => return self.loading(p, t!("Checking Finder Trash...")),
            Some(outcome) => {
                let message = match outcome {
                    Err(Error::Forbidden) => Self::trash_collapsed(p, cx),
                    Err(Error::Other(s)) => components::state(p, "trash", t!("Couldn’t open Finder Trash"), s.clone()),
                    Ok(_) => components::state(p, "trash", t!("Finder Trash is empty"), t!("Items moved to the Trash in Finder will appear here.")),
                };
                return message.child(components::button(p, "retry-trash", t!("Refresh"), true)
                    .on_click(cx.listener(|s, _, _, _| s.hub.load_trash())));
            }
        };
        div().flex().flex_col().text_sm()
            .child(
                div().flex().items_center().gap_3().px_3().pb_1().note().text_color(p.dim)
                    .child(div().flex_1().child(t!("Everything you moved to the Trash in Finder.").to_string()))
                    .child(if seeing {
                        self.player(p, "view-trash")
                    } else {
                        components::link(p, "reload-trash", t!("Refresh")).on_click(cx.listener(|s, _, _, _| s.hub.load_trash())).into_any_element()
                    }),
            )
            .children(content.iter().map(|b| {
                div().flex_none().flex().items_center().gap_3().h(px(26.)).px_3()
                    .child(div().flex_1().min_w_0().truncate().child(b.name.clone()))
                    .child(match b.size {
                        Some(u) => components::size(u),
                        None => div().flex_none().note().text_color(p.dim).child(t!("size unknown").to_string()),
                    })
            }))
    }

    
    fn trash_collapsed(p: &Palette, cx: &mut Context<Self>) -> Div {
        components::state(p, "trash", t!("Finder access required"),
            t!("To list and empty Trash, enable Finder under {0} in Privacy & Security → Automation. The list refreshes when you return.", crate::channel::NAME))
            .child(components::button(p, "permission-trash", t!("Open Settings"), true).on_click(cx.listener(|s, _, _, cx| s.open_permission(Permission::Finder, cx))))
    }

    pub(in crate::ui) fn bar_trash(&self, p: &Palette, cx: &mut Context<Self>) -> Option<Div> {
        let content = self.hub.view().trash.clone()?.ok().filter(|b| !b.is_empty())?;
        let job = self.job();
        let (bar, can) = (components::bar(p, brief(&content)), job.is_none());
        if job == Some(Job::EmptyTrash) {
            return Some(bar.child(self.button_running(p, "mengosongkan", aliases(Job::EmptyTrash))));
        }
        let button = components::button_content(p, "kosongkan", t!("Empty Trash…"), p.red, can);
        Some(bar.child(components::numeric(button, content.len(), rgba(components::AT_UP_COLOR)).when(can, |d| {
            d.on_click(cx.listener(move |s, _, _, cx| s.open_dialog(Dialog::EmptyTrash(content.clone()), cx)))
        })))
    }

    pub(in crate::ui) fn dialog_trash(&self, content: &[TrashItem]) -> ContentDialog {
        ContentDialog {
            title: t!("Empty the Trash? {0}", brief(content)),
            desc: t!("This removes the files from disk. They cannot be restored."),
            body: vec![],
            button: t!("Empty Trash…"),
            cancel: Some(t!("Cancel")),
            danger: true,
        }
    }
}
