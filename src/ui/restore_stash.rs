use super::*;
use crate::quarantine::RestoreMode;

#[derive(Clone)]
pub(super) struct Review {
    pub(super) items: Vec<ContentQuarantine>,
    pub(super) mode: RestoreMode,
    conflicts: HashSet<PathBuf>,
    focus: [FocusHandle; 3],
    error: Option<Text>,
}

impl Review {
    pub(super) fn focus(&self, s: &AppWindow, w: &mut Window, back: bool) {
        let order = [&s.focus_ring_cancel, &self.focus[0], &self.focus[1], &self.focus[2], &s.focus_ring_continue];
        let index = order
            .iter()
            .position(|h| h.is_focused(w))
            .map_or(0, |i| (i + if back { order.len() - 1 } else { 1 }) % order.len());
        order[index].focus(w);
    }

    fn set_mode(&mut self, mode: RestoreMode) {
        self.mode = mode;
        self.error = None;
        self.conflicts.clear();
        let mut seen = HashSet::new();
        for c in &self.items {
            if c.content.deleted_partial {
                continue;
            }
            let path = self.mode.destination(&c.content.origin);
            if !seen.insert(path.clone()) || path.symlink_metadata().is_ok() {
                self.conflicts.insert(c.content.quarantine.clone());
            }
        }
    }
}

impl AppWindow {
    pub(super) fn review_restore(&mut self, items: Vec<ContentQuarantine>, cx: &mut Context<Self>) {
        if self.busy() || !items.iter().any(|c| !c.content.deleted_partial) {
            return;
        }
        let mut review = Review {
            items,
            mode: RestoreMode::Skip,
            conflicts: HashSet::new(),
            focus: std::array::from_fn(|_| cx.focus_handle()),
            error: None,
        };
        review.set_mode(RestoreMode::Skip);
        self.open_dialog(Dialog::RestoreStash(review), cx);
    }

    fn choose_restore_folder(&self, cx: &mut Context<Self>) {
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            directories: true,
            files: false,
            multiple: false,
            prompt: Some(t!("Choose Folder").into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(result) = prompt.await else { return };
            let _ = this.update(cx, |s, cx| {
                let Some(Dialog::RestoreStash(review)) = &mut s.dialog else { return };
                match result {
                    Ok(Some(paths)) if paths.len() == 1 => review.set_mode(RestoreMode::Folder(paths[0].clone())),
                    Err(e) => review.error = Some(t!("Couldn’t select a folder. {0}", e.to_string())),
                    _ => return,
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn dialog_restore(&self, p: &Palette, review: &Review, cx: &mut Context<Self>) -> ContentDialog {
        let ready = review.items.iter().filter(|c| !c.content.deleted_partial);
        let total = ready.clone().map(|c| c.content.size).sum();
        let folder = matches!(review.mode, RestoreMode::Folder(_));
        let detail = div().id("restore-detail").flex().flex_col().children(review.items.iter().map(|c| {
            let target = review.mode.destination(&c.content.origin);
            let notice = if c.content.deleted_partial {
                Some(t!("Partly deleted, will skip"))
            } else if review.conflicts.contains(&c.content.quarantine) {
                Some(if review.mode == RestoreMode::Skip {
                    t!("Name in use, will skip")
                } else {
                    t!("Name in use, will rename")
                })
            } else {
                None
            };
            div()
                .flex_none()
                .py_1()
                .text_sm()
                .when(folder, |d| {
                    d.child(
                        div()
                            .note()
                            .text_color(p.dim)
                            .child(t!("From {0}", self.hub.cfg.short(&c.content.origin)).to_string()),
                    )
                })
                .child(self.hub.cfg.short(&target))
                .child(div().note().text_color(p.dim).child(size_ui(c.content.size)))
                .when_some(notice, |d, note| d.child(components::status(p.yellow, note)))
        }));
        let options = [t!("Skip"), t!("Keep Both"), t!("Choose Folder…")];
        let buttons = div().flex().gap_2().children(options.into_iter().enumerate().map(|(i, text)| {
            let selected = match review.mode {
                RestoreMode::Skip => 0,
                RestoreMode::KeepBoth => 1,
                RestoreMode::Folder(_) => 2,
            };
            components::button(p, ("destination", i), text, true)
                .track_focus(&review.focus[i])
                .debug_selector(|| format!("destination-{i}"))
                .when(i == selected, |b| b.bg(p.blue).text_color(white()))
                .on_click(cx.listener(move |s, _, _, cx| {
                    let Some(Dialog::RestoreStash(r)) = &mut s.dialog else { return };
                    match i {
                        0 => r.set_mode(RestoreMode::Skip),
                        1 => r.set_mode(RestoreMode::KeepBoth),
                        _ => s.choose_restore_folder(cx),
                    }
                    cx.notify();
                }))
        }));
        let desc = match review.mode {
            RestoreMode::Skip => t!("Restore to the original locations. Skip names already in use."),
            RestoreMode::KeepBoth => t!("Restore to the original locations. Add “(restored)” to names already in use."),
            RestoreMode::Folder(_) => {
                t!("Restore all items to the chosen folder. Rename copies to keep existing files.")
            }
        };
        let mut body = vec![
            buttons.into_any_element(),
            self.scroll_dialog.wrap(p, detail.pr_3()).max_h(px(165.)).into_any_element(),
        ];
        if let Some(e) = &review.error {
            body.push(div().note().text_color(p.error).child(e.to_string()).into_any_element());
        }
        ContentDialog {
            title: t!("Restore {0}, {1}?", item(ready.count()), size_ui(total)),
            desc,
            body,
            button: t!("Restore"),
            cancel: Some(t!("Cancel")),
            danger: false,
        }
    }
}
