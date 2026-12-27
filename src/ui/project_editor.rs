
use super::*;
use crate::projects::{List, Mark, activity::{self, Suggestion}};
use std::path::Path;

struct Row {
    path: PathBuf,
    name: String,
    limit: Mark,
    old: Mark,
    mark: Mark,
    suggestion: Option<Suggestion>,
}

pub(super) struct Editor {
    project: Arc<List>,
    row: Vec<Row>,
    scroll: Scroll,
    error: Option<Text>,
    searching: Option<Arc<()>>,
    limited: Option<bool>,
}

impl Editor {
    fn open(project: Arc<List>) -> Result<Self, Text> {
        let mut editor = Self { project, row: vec![], scroll: Scroll::default(), error: None, searching: None, limited: None };
        let failed = |e: std::io::Error| t!("Could not list projects. {0}", e.to_string());
        let mut paths = HashSet::new();
        let mut readable = false;
        for root in &editor.project.dev_roots {
            let content = match std::fs::read_dir(root) {
                Ok(content) => content,
                Err(e) => {
                    editor.error = Some(t!("Could not open {0}. {1}", root.display().to_string(), e.to_string()));
                    continue;
                }
            };
            readable = true;
            for entry in content {
                let entry = entry.map_err(failed)?;
                if entry.file_type().map_err(failed)?.is_dir() && !entry.file_name().to_string_lossy().starts_with('.') {
                    paths.insert(entry.path());
                }
            }
            if root.join(".git").exists() { paths.insert(root.clone()); }
        }
        if !readable && let Some(e) = editor.error.take() { return Err(e); }
        
        for p in &editor.project.protected {
            if editor.project.at_inside_root(p) && p.is_dir() { paths.insert(p.clone()); }
        }
        for p in paths { editor.add(p); }
        editor.sort();
        Ok(editor)
    }

    fn add(&mut self, path: PathBuf) {
        let name = match self.project.dev_roots.as_slice() {
            [root] if path == *root => t!("Projects folder").to_string(),
            [root] => path.strip_prefix(root).unwrap_or(&path).display().to_string(),
            _ => path.display().to_string(),
        };
        let limit = self.project.limit(&path);
        let old = self.project.selection.iter().rev().find(|(p, _)| *p == path).map_or(Mark::Normal, |(_, t)| *t);
        self.row.push(Row { path, name, limit, old, mark: old, suggestion: None });
    }

    fn include(&mut self, path: &Path) {
        let path = real(path);
        if !self.project.at_inside_root(&path) || !path.is_dir() {
            self.error = Some(t!("Choose a folder inside one of your project locations."));
            return;
        }
        self.error = None;
        
        if let Some(n) = self.row.iter().position(|b| b.path == path) {
            self.row[..=n].rotate_right(1);
        } else {
            self.add(path);
            self.row.rotate_right(1);
        }
        self.scroll.to_up();
    }

    fn sort(&mut self) {
        self.row.sort_by_cached_key(|b| (b.mark != Mark::InUse, b.suggestion.is_none(), b.name.to_lowercase(), b.name.clone()));
    }

    fn outcome_suggestion(&mut self, outcome: activity::Outcome) {
        self.searching = None;
        self.limited = Some(outcome.limited);
        let mut suggestion: HashMap<_, _> = outcome.list.into_iter().collect();
        for b in &mut self.row { b.suggestion = suggestion.remove(&b.path); }
        for (path, a) in suggestion {
            self.add(path);
            self.row.last_mut().unwrap().suggestion = Some(a);
        }
        self.sort();
        self.scroll.to_up();
    }

    fn changes(&self) -> Vec<(PathBuf, Mark)> {
        self.row.iter().filter(|b| b.old != b.mark).map(|b| (b.path.clone(), b.mark)).collect()
    }

    pub(super) fn image(&self, p: &Palette, base: Div, cfg: &Config, cx: &mut Context<AppWindow>) -> Div {
        let finding = self.searching.is_some();
        let back = cx.listener(|s, _, w, cx| s.close_project(w, cx));
        let mut list = div().id("project-list").flex().flex_col().pr_4();
        if self.row.is_empty() {
            list = list.child(div().py_4().text_color(p.dim).child(t!("No project folders found. Choose a subfolder or add another location.").to_string()));
        }
        for (n, row) in self.row.iter().enumerate() {
            let active = if row.mark == Mark::InUse { t!("Pinned active") } else { t!("Pin Active") };
            let options = [("normal", Mark::Normal, t!("Default")), ("active", Mark::InUse, active), ("protected", Mark::Protected, t!("Protected"))];
            let rule = match row.limit {
                Mark::Normal => None,
                Mark::InUse => Some(t!("Active in config.toml")),
                Mark::Protected => Some(t!("Protected in config.toml")),
            };
            let suggestion = row.suggestion.filter(|_| row.mark == Mark::Normal && row.limit == Mark::Normal);
            let name = if self.project.dev_roots.len() > 1 { cfg.short(&row.path) } else { row.name.clone() };
            let location = div().id(("project-name", n)).flex_1().min_w_0().truncate().child(name)
                .children(suggestion.map(|a| {
                    let reason = match (a.git > 0, a.source > 0) {
                        (true, true) => t!("Git {0} · Source {1}", date(a.git), date(a.source)),
                        (true, _) => t!("Git commit {0}", date(a.git)),
                        _ => t!("Source changed {0}", date(a.source)),
                    };
                    div().id(("suggestion", n)).debug_selector(move || format!("suggestion-{n}")).note()
                        .text_color(p.accent).child(t!("Suggested · {0}", reason).to_string())
                }))
                .children(rule.map(|text| div().note().text_color(p.dim).child(text.to_string())));
            list = list.child(div().flex_none().flex().items_center().gap_2().py_2().border_b_1().border_color(p.line)
                .child(components::hint(location, row.path.display().to_string().into()))
                .children(options.into_iter().map(|(id, mark, name)| {
                    let chosen = mark == row.mark;
                    let allowed = mark == Mark::Normal || row.limit == Mark::Normal ||
                        (row.limit == Mark::InUse && mark == Mark::Protected);
                    let color = match mark {
                        Mark::Normal => p.text,
                        Mark::InUse => p.accent,
                        Mark::Protected => p.green,
                    };
                    let highlight = p.highlight;
                    div().id((id, n)).flex_none().rounded_md().px_2().py(px(3.)).note()
                        .debug_selector(move || format!("project-{id}-{n}").into())
                        .text_color(p.dim).border_1().border_color(transparent_black())
                        .when(chosen, |b| b.bg(background_status(color)).border_color(if mark == Mark::Normal { p.line } else { color })
                            .font_weight(FontWeight::SEMIBOLD).text_color(color))
                        .when(!allowed && !chosen, |b| b.opacity(0.45))
                        .child(name.to_string())
                        .when(allowed, |b| b.tab_index(0).cursor_pointer().hover(move |s| s.bg(highlight))
                            .focus_ring(p, move |s| s.bg(highlight)).on_click(cx.listener(move |s, _, _, cx| {
                            if let Some(editor) = &mut s.editor_project {
                                editor.row[n].mark = mark;
                                editor.error = None;
                                cx.notify();
                            }
                        })))
                })));
        }
        let save = !self.row.is_empty() && (!self.project.known || self.row.iter().any(|b| b.old != b.mark));
        let root = match self.project.dev_roots.as_slice() {
            [root] => cfg.short(root),
            list => t!("{0} project locations", list.len()).to_string(),
        };
        let change = self.row.iter().filter(|b| b.old != b.mark).count();
        let brief = match change {
            0 if !self.project.known && save => t!("Save to confirm you have no active projects."),
            0 if self.row.len() == 1 => t!("1 folder"),
            0 => t!("{0} folders", self.row.len()),
            1 => t!("1 unsaved change"),
            n => t!("{0} unsaved changes", n),
        };
        base.justify_center().on_action(cx.listener(|s, _: &Step, w, cx| s.close_project(w, cx)))
            .child(div().w(px(680.)).h_full().pt_8().pb_5().flex().flex_col().gap_3().text_sm()
                .child(div().flex().items_center().gap_3()
                    .child(div().flex_1().min_w_0().child(div().title_page().child(t!("Projects").to_string()))
                        .child(div().truncate().text_color(p.dim).child(root)))
                    .child(components::button(p, "search-active", if finding { t!("Checking…") } else { t!("Find Active") }, !finding)
                        .debug_selector(|| "search-active".into())
                        .when(!finding, |d| d.on_click(cx.listener(|s, _, _, cx| s.find_active(cx)))))
                    .child(components::button(p, "add-project", t!("Add Folder…"), true)
                        .on_click(cx.listener(|s, _, _, cx| s.add_project(cx)))))
                .child(div().text_color(p.dim)
                    .child(div().child(t!("Pin Active keeps a project active until you choose Default. Protected keeps everything.").to_string()))
                    .child(div().child(t!("Default follows parent folders and config.toml. Review active builds manually before cleanup.").to_string())))
                .child(div().note().text_color(p.dim).child(
                    if finding { t!("Checking Git commits and source files…") }
                    else if self.limited == Some(true) { t!("Some folders couldn’t be read. Suggestions may be incomplete.") }
                    else if self.limited.is_some() && !self.row.iter().any(|b| b.suggestion.is_some()) {
                        t!("No new suggestions in the last {0} days. You can still pin a project.", activity::DAYS)
                    } else { t!("Find Active suggests projects with commits or source edits in the last {0} days. You decide what to pin.", activity::DAYS) }.to_string()))
                .child(self.scroll.wrap(p, list).flex_1())
                .when_some(self.error.as_ref(), |d, e| d.child(div().note().text_color(p.error).child(e.to_string())))
                .child(div().flex().items_center().justify_end().gap_3()
                    .child(div().flex_1().note().text_color(p.dim).child(brief.to_string()))
                    .child(components::button(p, "cancel-project", t!("Cancel"), true).on_click(back))
                    .child(components::button_content(p, "save-project", t!("Save"), p.blue, save)
                        .debug_selector(|| "save-project".into())
                        .when(save, |d| d.on_click(cx.listener(|s, _, w, cx| s.save_project(w, cx)))))))
    }
}

impl AppWindow {
    pub(super) fn open_project(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.error_folder = None;
        match Editor::open(self.hub.cfg.project.current()) {
            Ok(editor) => {
                self.editor_project = Some(editor);
                self.focus_ring.focus(w);
            }
            Err(e) => self.error_folder = Some(e),
        }
        cx.notify();
    }

    fn find_active(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.editor_project else { return };
        if editor.searching.is_some() { return; }
        let list = editor.row.iter().map(|b| b.path.clone()).collect();
        let skip = editor.row.iter().filter(|b| b.mark != Mark::Normal).map(|b| b.path.clone()).collect();
        let token = Arc::new(());
        let task = Arc::downgrade(&token);
        let session = task.clone();
        editor.searching = Some(token);
        let hub = self.hub.clone();
        let work = cx.background_executor().spawn(async move {
            activity::find(&hub.cfg, list, skip, || task.strong_count() == 0)
        });
        cx.spawn(async move |this, cx| {
            let outcome = work.await;
            let _ = this.update(cx, |s, cx| {
                if session.upgrade().is_none() { return; }
                if let Some(editor) = &mut s.editor_project {
                    editor.outcome_suggestion(outcome);
                    cx.notify();
                }
            });
        }).detach();
        cx.notify();
    }

    fn add_project(&mut self, cx: &mut Context<Self>) {
        let selection = cx.prompt_for_paths(PathPromptOptions {
            files: false, directories: true, multiple: false, prompt: Some(t!("Add Folder").into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(outcome) = selection.await else { return };
            let _ = this.update(cx, |s, cx| {
                let Some(editor) = &mut s.editor_project else { return };
                match outcome {
                    Ok(Some(paths)) => if let Some(p) = paths.first() { editor.include(p); },
                    Ok(None) => return,
                    Err(e) => editor.error = Some(t!("Could not choose a folder. {0}", e.to_string())),
                }
                cx.notify();
            });
        }).detach();
    }

    fn close_project(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.editor_project = None;
        self.focus_ring_project.focus(w);
        cx.notify();
    }

    fn save_project(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.editor_project else { return };
        match self.hub.mark_project(&editor.changes()) {
            Ok(again) => {
                self.close_project(w, cx);
                self.sync(cx);
                if again { self.scan_again(cx); }
            }
            Err(e) => {
                editor.error = Some(e);
                cx.notify();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Config, Editor, Mark};
    use std::fs;

    #[test]
    fn folder_nested_shown_back_and_not_allowed_exit_from_root() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().canonicalize().unwrap();
        let dev = home.join("Projects");
        let api = dev.join("team/api");
        fs::create_dir_all(&api).unwrap();
        fs::create_dir(dev.join(".git-cache")).unwrap();
        std::os::unix::fs::symlink(&home, dev.join("outside")).unwrap();
        let cfg = Config::load_from(&home).unwrap();
        let mut e = Editor::open(cfg.project.current()).unwrap();
        assert_eq!(e.row.len(), 1);
        e.include(&dev.join("outside"));
        assert!(e.error.is_some() && e.row.len() == 1);
        e.include(&api);
        e.row[0].mark = Mark::InUse;
        e.include(&api);
        assert_eq!(e.row.len(), 2);
        assert_eq!(e.changes(), [(api.clone(), Mark::InUse)]);
        cfg.project.mark(&e.changes()).unwrap();
        let e = Editor::open(Config::load_from(&home).unwrap().project.current()).unwrap();
        assert!(e.row.iter().any(|b| b.name == "team/api" && b.mark == Mark::InUse));
        assert!(e.changes().is_empty());
    }
}
