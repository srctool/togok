
use super::*;

#[derive(Default)]
pub(super) struct Check {
    task: Option<Task<()>>,
    pub(super) preparing: Option<Task<()>>,
    
    outcome: Option<(PathBuf, Vec<Text>)>,
}


fn repo_from(path: &std::path::Path, root: &std::path::Path) -> std::io::Result<Option<PathBuf>> {
    for p in path.ancestors().take_while(|p| p.starts_with(root)) {
        if p.join(".git").try_exists()? { return Ok(Some(p.to_path_buf())); }
    }
    Ok(None)
}

impl AppWindow {
    pub(super) fn project_open(&self) -> Option<&PathBuf> {
        match self.screen {
            Screen::Kind(j) if self.per_project => self.project_dev[j].as_ref(),
            _ => None,
        }
    }

    pub(super) fn check_project(&mut self, cx: &mut Context<Self>) {
        self.git_project = Check::default();
        self.restore = Default::default();
        self.check_command(cx);
        let Some(path) = self.project_open().cloned() else { return };
        let hub = self.hub.clone();
        let read = cx.background_executor().spawn(async move {
            let project = hub.cfg.project.current();
            let root = project.root_from(&path)?;
            match repo_from(&path, root) {
                Ok(repo) => repo.map(|r| {
                    let pending = crate::git::commit::sync_pending(&r).ok().flatten();
                    let m = crate::git::problem(&r, &hub.cfg);
                    (r, m, pending)
                }),
                Err(_) => Some((path, vec![t!("Git metadata could not be read.")], None)),
            }
        });
        self.git_project.task = Some(cx.spawn(async move |this, cx| {
            let outcome = read.await;
            let _ = this.update(cx, |s, cx| {
                if let Some((repo, m, pending)) = outcome {
                    s.git_project.outcome = Some((repo.clone(), m));
                    
                    if let Some(k) = pending
                        && s.sync_offered.as_ref() != Some(&repo)
                        && s.dialog.is_none()
                        && !s.busy()
                    {
                        s.sync_offered = Some(repo.clone());
                        s.open_conflict(repo, k, cx);
                    }
                }
                s.git_project.task = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn reason_git(&self, p: &Palette, active: bool, cx: &mut Context<Self>) -> Div {
        let base = div().mx_3().mb_3().flex().flex_col().gap_1().note().text_color(p.dim);
        if self.git_project.task.is_some() {
            return base.child(self.progress(p, "read-git", t!("Checking local Git history…")));
        }
        let (title, color, desc) = match &self.git_project.outcome {
            None => (t!("No Git repository here"), p.dim, t!("Check your backup before removing the project.")),
            Some((_, m)) if m.is_empty() => (t!("No local Git warnings"), p.text, t!("Remote availability hasn’t been verified.")),
            Some(_) => (t!("Review before removing this project"), p.yellow,
                t!("Keep a backup or mark the project Protected in Manage Projects.")),
        };
        let parent = self.git_project.outcome.as_ref().map(|h| &h.0).filter(|r| Some(*r) != self.project_open());
        base.child(div().flex().items_center().justify_between()
            .child(div().text_sm().font_weight(FontWeight::MEDIUM).text_color(color).child(title.to_string()))
            .child(div().flex().items_center().gap_3()
                .when_some(self.git_project.outcome.as_ref(), |d, (repo, _)| d.child(self.button_commit(p, repo.clone(), active, cx)))
                .child(components::link(p, "retry-git", t!("Check again")).debug_selector(|| "retry-git".into())
                    .on_click(cx.listener(|s, _, _, cx| s.check_project(cx))))))
            .when(self.git_project.preparing.is_some(), |d| d.child(self.progress(p, "check-commit", t!("Checking files…"))))
            .children(parent.map(|r| div().debug_selector(|| "repo-parent".into())
                .child(t!("Part of the repository {0}. These checks cover all of it.", self.hub.cfg.short(r)).to_string())))
            .children(self.git_project.outcome.iter().flat_map(|h| &h.1).enumerate().map(|(n, reason)| {
                div().id(("git-risk", n)).debug_selector(move || format!("risiko-git-{n}"))
                    .text_color(p.text).child(format!("• {reason}"))
            }))
            .child(desc.to_string())
    }
}
