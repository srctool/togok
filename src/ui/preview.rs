use super::*;
#[cfg(not(test))]
use std::process::{Command, Stdio};

impl AppWindow {
    pub(super) fn quick_look(&mut self, ev: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        if ev.keystroke.key != "space"
            || ev.keystroke.modifiers.modified()
            || ev.is_held
            || self.dialog.is_some()
            || self.focus_ring_find.is_focused(w)
        {
            return;
        }
        let path = match self.screen {
            Screen::Explorer => self.explorer.selected().map(|e| e.path.clone()),
            Screen::Big => self
                .anchor
                .item
                .and_then(|id| self.hub.view().items.get(&id).filter(|i| self.shown(id, i)).map(|i| i.path.clone())),
            Screen::Quarantine => self.anchor.stash.as_ref().and_then(|path| {
                let k = self.hub.view();
                let entry =
                    k.quarantine.iter().find(|c| &c.content.quarantine == path && self.filter_stash.stash(c))?;
                let visible = self.filter_stash.active()
                    || self.open.contains(&(entry.session.clone(), entry.kind.to_string()))
                    || k.quarantine.iter().filter(|c| c.session == entry.session && c.kind == entry.kind).count() == 1;
                visible.then(|| path.clone())
            }),
            _ => None,
        };
        if let Some(path) = path {
            cx.stop_propagation();
            self.preview(path, cx);
        }
    }

    #[cfg(test)]
    pub(super) fn preview(&mut self, path: PathBuf, _: &mut Context<Self>) {
        self.previewed = Some(path);
    }

    #[cfg(not(test))]
    pub(super) fn preview(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if !path.is_absolute() || !path.symlink_metadata().is_ok_and(|m| m.is_file() || m.is_dir()) {
            self.notification = Some(t!("This item is unavailable for Quick Look.").into());
            cx.notify();
            return;
        }
        let task = cx.background_executor().spawn(async move {
            Command::new("/usr/bin/qlmanage").arg("-p").arg(path).stdout(Stdio::null()).stderr(Stdio::null()).status()
        });
        cx.spawn(async move |this, cx| {
            if !task.await.is_ok_and(|status| status.success()) {
                let _ = this.update(cx, |s, cx| {
                    s.notification = Some(t!("Quick Look couldn’t preview this item.").into());
                    cx.notify();
                });
            }
        })
        .detach();
    }
}
