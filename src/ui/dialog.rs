
use super::*;

#[derive(Clone)]
pub(super) enum Dialog {
    Commit,
    RestoreStash(restore_stash::Review),
    DeleteStash(Vec<PathBuf>),
    EmptyTrash(Vec<TrashItem>),
    DeleteHistory,
    TrimMeasurements(Option<usize>),
    
    ScanFirst(first_scan::Summary),
    CommandCopied(String),
    
    NeedsRoot(usize, String),
    
    AppRunning(String, String, PathBuf, Option<String>, Option<(usize, String)>),
    
    NeedsPrivilege(String, PathBuf),
    NeedsPrivilegeStash(Vec<PathBuf>, bool),
    
    StashLeftover(Vec<PathBuf>),
}


pub(super) struct ContentDialog {
    pub(super) title: Text,
    pub(super) desc: Text,
    pub(super) body: Vec<AnyElement>,
    pub(super) button: Text,
    
    pub(super) cancel: Option<Text>,
    
    pub(super) danger: bool,
}

impl AppWindow {
    
    pub(super) fn focus_ring_dialog(&self, w: &mut Window, back: bool) {
        if let Some(Dialog::RestoreStash(review)) = &self.dialog {
            return review.focus(self, w, back);
        }
        if matches!(self.dialog, Some(Dialog::Commit)) {
            self.focus_ring_commit(w, back);
            return;
        }
        if matches!(self.dialog, Some(Dialog::CommandCopied(_) | Dialog::ScanFirst(_))) || self.focus_ring_cancel.is_focused(w) {
            self.focus_ring_continue.focus(w);
        } else {
            self.focus_ring_cancel.focus(w);
        }
    }

    pub(super) fn open_dialog(&mut self, d: Dialog, cx: &mut Context<Self>) {
        self.scroll_dialog.to_up();
        self.dialog = Some(d);
        cx.notify();
    }

    
    pub(super) fn close_dialog(&mut self, cx: &mut Context<Self>) -> Option<Dialog> {
        if matches!(self.dialog, Some(Dialog::Commit)) {
            if self.commit.running { return Some(Dialog::Commit); }
            self.commit = Default::default();
            cx.notify();
            return self.dialog.take();
        }
        let d = self.dialog.take()?;
        if matches!(d, Dialog::ScanFirst(_)) {
            if let Err(e) = self.hub.cfg.settings.summary_done() {
                self.notification = Some(e.into());
            }
        }
        if !motion::allowed_animation() || self.keyboard {
            self.dialog_fade = None;
            cx.notify();
            return Some(d);
        }
        self.dialog_fade = Some(d.clone());
        Self::after_animation(cx, |s| s.dialog_fade = None);
        Some(d)
    }

    
    fn approve(&mut self, d: Dialog, cx: &mut Context<Self>) {
        match d {
            Dialog::Commit => {} 
            Dialog::RestoreStash(review) => {
                let paths: Vec<_> = review.items.iter().map(|c| c.content.quarantine.clone()).collect();
                if review.items.iter().any(|c| crate::sys::stash_needs_privilege(&c.content.quarantine) || crate::sys::uninstall_needs_privilege(&c.content.origin)) {
                    self.open_dialog(Dialog::NeedsPrivilegeStash(paths, true), cx);
                } else {
                    self.start(|p| p.restore_reviewed(review.items, review.mode), cx);
                }
            }
            Dialog::DeleteStash(x) => {
                if x.iter().any(|path| crate::sys::stash_needs_privilege(path)) {
                    self.open_dialog(Dialog::NeedsPrivilegeStash(x, false), cx);
                } else {
                    self.start(|p| p.delete(x), cx);
                }
            }
            Dialog::EmptyTrash(x) => self.start(|p| p.empty_trash(x), cx),
            Dialog::TrimMeasurements(limit) => {
                self.notification = self.hub.manage_measurements(limit).err().map(Message::from);
                cx.notify();
            }
            Dialog::DeleteHistory => self.start(|p| p.delete_history(), cx),
            Dialog::CommandCopied(_) | Dialog::ScanFirst(_) => cx.notify(),
            Dialog::NeedsRoot(_, x) => self.copy_command(x, cx),
            Dialog::AppRunning(_, id, path, _, root) => {
                if crate::sys::uninstall_needs_privilege(&path) {
                    crate::running::quit_app(&id, &path);
                    let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                    self.open_dialog(Dialog::NeedsPrivilege(name, path), cx);
                } else {
                    self.start(|p| p.quit_and_detach(id, path), cx);
                    if let Some((count, command)) = root {
                        self.open_dialog(Dialog::NeedsRoot(count, command), cx);
                    }
                }
            }
            Dialog::NeedsPrivilege(_, path) => self.approve_privilege(serde_json::json!({ "paths": [path] }), cx),
            Dialog::NeedsPrivilegeStash(paths, restore) => self.approve_privilege(serde_json::json!({ "action": if restore { "restore" } else { "delete" }, "paths": paths }), cx),
            Dialog::StashLeftover(paths) => self.tidy_leftover(paths, cx),
        }
    }

    pub(super) fn image_dialog(&self, p: &Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        let open = self.dialog.is_some();
        let content = match self.dialog.as_ref().or(self.dialog_fade.as_ref())? {
            Dialog::Commit => return Some(self.dialog_commit(p, cx).into_any_element()),
            Dialog::RestoreStash(items) => self.dialog_restore(p, items, cx),
            Dialog::DeleteStash(x) => self.dialog_quarantine(p, x),
            Dialog::EmptyTrash(x) => self.dialog_trash(x),
            Dialog::DeleteHistory => self.dialog_history(),
            Dialog::TrimMeasurements(keep) => ContentDialog {
                title: match keep {
                    Some(0) => t!("Turn off scan history and clear saved scans?"),
                    Some(n) => t!("Keep only the last {0} scans?", *n),
                    None => t!("Clear saved scans?"),
                },
                desc: t!("Removed measurements cannot be recovered. History and Stash stay unchanged."),
                body: vec![], button: if keep.is_some() { t!("Apply") } else { t!("Clear") },
                cancel: Some(t!("Cancel")), danger: true,
            },
            Dialog::ScanFirst(r) => self.dialog_summary(p, r),
            Dialog::CommandCopied(x) => self.dialog_command(p, x),
            Dialog::NeedsRoot(n, x) => self.dialog_needs_root(p, *n, x),
            Dialog::AppRunning(name, _, _, brew, _) => self.dialog_app_running(p, name, brew.as_deref()),
            Dialog::NeedsPrivilege(name, path) => self.dialog_needs_privilege(p, name, path),
            Dialog::NeedsPrivilegeStash(_, restore) => self.dialog_needs_privilege_stash(p, *restore),
            Dialog::StashLeftover(paths) => self.dialog_leftover(p, paths),
        };
        let card = div().when(open, |d| d.occlude()).w(px(380.)).flex().flex_col().gap_3().p_4().rounded_xl().bg(p.card).border_1().border_color(p.line).shadow_lg()
            .child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(content.title.to_string()))
            .child(div().text_sm().text_color(p.dim).child(content.desc.to_string()))
            .children(content.body)
            .child(
                div().flex().items_center().justify_end().gap_3()
                    .when_some(content.cancel, |d, text| {
                        d.child(components::button(p, "cancel", text, open).debug_selector(|| "cancel".into()).when(open, |b| b.track_focus(&self.focus_ring_cancel).on_click(cx.listener(|s, _, _, cx| {
                            s.close_dialog(cx);
                        }))))
                    })
                    .child(components::button_content(p, "lanjut", content.button, if content.danger { p.red } else { p.blue }, open).debug_selector(|| "lanjut".into()).when(open, |b| b.track_focus(&self.focus_ring_continue).on_click(cx.listener(|s, _, _, cx| {
                        if let Some(d) = s.close_dialog(cx) {
                            s.approve(d, cx);
                        }
                    })))),
            );
        let curtain = div().absolute().inset_0().when(open, |d| d.occlude()).flex().items_center().justify_center().bg(hsla(0., 0., 0., 0.5));
        let image = motion::moving("dialog", Some([0.]), [if open { 1. } else { 0. }], motion::FAST, move |[t]| {
            curtain.opacity(t).child(card.relative().top(px(14. * (1. - t))))
        });
        Some(image.into_any_element())
    }
}
