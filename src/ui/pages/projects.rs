
use super::*;

fn options_folder() -> PathPromptOptions {
    PathPromptOptions { files: false, directories: true, multiple: true, prompt: Some(t!("Add Folders").into()) }
}

impl AppWindow {
    pub(in crate::ui) fn folder_project(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let cfg = &self.hub.cfg;
        let project = cfg.project.current();
        let root = &project.dev_roots;
        let active = self.hub.view().allowed_set_folder();
        let button = components::button(p, "select-folder", t!("Add Folders…"), active)
            .debug_selector(|| "select-folder".into())
            .when(self.welcome, |d| d.track_focus(&self.focus_ring_folder))
            .when(active, |d| d.on_click(cx.listener(|s, _, _, cx| s.select_folder(cx))));
        let list = div().id("project-location").flex().flex_col()
            .when(self.welcome, |d| d.pr_3())
            .children(root.iter().enumerate().map(|(n, folder)| {
                let path = cfg.short(folder);
                let location = div().id(("lokasi", n)).flex_1().min_w_0().note().text_color(p.dim)
                    .truncate().child(components::path(p, path.clone()));
                div().flex_none().flex().items_center().gap_2().min_h(px(24.))
                    .child(components::hint(location, path.into()))
                    .when(!self.folder_exists.contains(folder), |d| d.child(components::status(p.yellow, t!("Not found"))))
                    .when(root.len() > 1, |d| {
                        let release = components::button(p, ("detach-folder", n), t!("Remove"), active)
                            .debug_selector(move || format!("lepas-folder-{n}"))
                            .when_some(self.focus_ring_release.get(n).filter(|_| self.welcome), |d, f| d.track_focus(f))
                            .when(active, |d| d.on_click(cx.listener(move |s, _, w, cx| {
                                let project = s.hub.cfg.project.current();
                                let mut folder: Vec<_> = project.dev_roots.iter().map(PathBuf::as_path).collect();
                                folder.remove(n);
                                s.set_folder(&folder, cx);
                                if s.welcome { s.focus_ring_folder.focus(w); }
                            })));
                        d.child(components::hint(release, t!("Remove from this list. Files stay in place.")))
                    })
            }));
        div().flex().flex_col().gap_1().px_3()
            .when(self.welcome, |d| d.py_2().rounded_lg().bg(p.highlight))
            .child(div().flex().items_center().gap_2()
                .child(div().flex_1().text_sm().font_weight(FontWeight::MEDIUM).child(t!("Project locations").to_string()))
                .when(!self.welcome && project.folder_chosen, |d| {
                    let base = cfg.short(cfg.project.folder_base());
                    let reset = components::button(p, "source-folder", t!("Reset"), active)
                        .debug_selector(|| "source-folder".into())
                        .when(active, |d| d.on_click(cx.listener(|s, _, _, cx| s.set_folder(&[], cx))));
                    d.child(components::hint(reset, t!("Use only {0}", base)))
                })
                .child(button)
                .when(!self.folder_exists.is_empty(), |d| {
                    d.child(components::button(p, "set-project", t!("Manage Projects…"), active)
                        .track_focus(&self.focus_ring_project).debug_selector(|| "set-project".into())
                        .when(active, |b| b.on_click(cx.listener(|s, _, w, cx| s.open_project(w, cx)))))
                }))
            .child(if self.welcome { self.scroll_folder.wrap(p, list).max_h(px(48.)) } else { div().child(list) })
            .when_some(self.error_folder.as_ref(), |d, e| {
                let message = div().id("error-folder").note().text_color(p.error).truncate().child(e.to_string());
                d.child(components::hint(message, e.clone()))
            })
            .when(!active, |d| d.child(div().note().text_color(p.dim).child(t!("Wait for the current task to finish before changing folders.").to_string())))
    }

    fn select_folder(&mut self, cx: &mut Context<Self>) {
        let selection = cx.prompt_for_paths(options_folder());
        cx.spawn(async move |this, cx| {
            let Ok(outcome) = selection.await else { return };
            let _ = this.update(cx, |s, cx| match outcome {
                Ok(Some(paths)) => s.add_folder(&paths, cx),
                Ok(None) => {}
                Err(e) => {
                    s.error_folder = Some(t!("Could not choose folders. {0}", e.to_string()));
                    cx.notify();
                }
            });
        }).detach();
    }

    pub(in crate::ui) fn add_folder(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        if paths.is_empty() { return; }
        let cfg = &self.hub.cfg;
        let project = cfg.project.current();
        let mut all: Vec<_> = project.dev_roots.iter().map(PathBuf::as_path).collect();
        
        if !project.folder_chosen && !cfg.file_config.exists() && self.folder_exists.is_empty() {
            all.clear();
        }
        all.extend(paths.iter().map(PathBuf::as_path));
        self.set_folder(&all, cx);
    }

    pub(in crate::ui) fn set_folder(&mut self, folder: &[&std::path::Path], cx: &mut Context<Self>) {
        self.error_folder = None;
        match self.hub.set_folder(folder) {
            Ok(again) => {
                let project = self.hub.cfg.project.current();
                self.folder_exists = project.dev_roots.iter().filter(|p| p.is_dir()).cloned().collect();
                self.focus_ring_release = project.dev_roots.iter().map(|_| cx.focus_handle()).collect();
                self.sync(cx);
                if again { self.scan_again(cx); }
            }
            Err(e) => self.error_folder = Some(e),
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn finder_choosing_some_folder() {
        let options = super::options_folder();
        assert!(options.directories && !options.files && options.multiple);
    }
}
