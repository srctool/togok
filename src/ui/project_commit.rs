
use super::*;
use crate::git::commit::{self, Method, Review};

#[derive(Default)]
pub(super) struct Form {
    review: Option<Arc<Review>>,
    select: Vec<bool>,
    focus_ring: Vec<FocusHandle>,
    pub(super) message: search::Input,
    pub(super) running: bool,
    pub(super) outcome: Option<Result<Text, Text>>,
    conflict: Option<Box<commit::Conflict>>,
}

impl Form {
    fn ready(&self) -> bool {
        !self.running && self.outcome.is_none() && self.select.contains(&true) && !self.message.text.trim().is_empty()
    }

    fn ready_conflict(&self) -> bool {
        self.conflict.as_ref().is_some_and(|k| k.ready())
    }
}

impl AppWindow {
    pub(super) fn button_commit(&self, p: &Palette, repo: PathBuf, active: bool, cx: &mut Context<Self>) -> Div {
        let active = active && self.git_project.preparing.is_none();
        let direct = repo.clone();
        div()
            .flex()
            .items_center()
            .gap(px(1.))
            .child(
                components::button(p, "commit", t!("Commit…"), active)
                    .debug_selector(|| "commit".into())
                    .when(active, |d| d.on_click(cx.listener(move |s, _, _, cx| s.prepare_commit(direct.clone(), Method::Commit, cx)))),
            )
            .child(
                components::hint(
                    components::button(p, "option-commit", "▾", active).debug_selector(|| "option-commit".into()),
                    t!("Commit and push options"),
                )
                .when(active, |d| {
                    d.on_click(cx.listener(move |s, _, _, cx| {
                        let menu = [Method::Commit, Method::Push, Method::Sync].map(|c| Some((c, c.title())));
                        let selection = context_menu::show(&menu);
                        let repo = repo.clone();
                        let project = s.project_open().cloned();
                        cx.spawn(async move |this, cx| {
                            let Ok(n) = selection.await else { return };
                            let Some(Some((method, _))) = menu.get(n) else { return };
                            let _ = this.update(cx, |s, cx| {
                                if project.as_ref() == s.project_open() && s.dialog.is_none() {
                                    s.prepare_commit(repo, *method, cx);
                                }
                            });
                        })
                        .detach();
                    }))
                }),
            )
    }

    pub(super) fn prepare_commit(&mut self, repo: PathBuf, method: Method, cx: &mut Context<Self>) {
        if self.busy() || self.dialog.is_some() || self.git_project.preparing.is_some() {
            return;
        }
        self.notification = None;
        let read = cx.background_executor().spawn(async move { commit::review(&repo, method) });
        self.git_project.preparing = Some(cx.spawn(async move |this, cx| {
            let outcome = read.await;
            let _ = this.update(cx, |s, cx| {
                s.git_project.preparing = None;
                if s.dialog.is_some() || s.busy() {
                    return;
                }
                match outcome {
                    Ok(r) => {
                        s.commit = Form {
                            select: r.files.iter().map(|f| f.status != '?').collect(),
                            focus_ring: if r.staged { vec![] } else { r.files.iter().map(|_| cx.focus_handle()).collect() },
                            review: Some(Arc::new(r)),
                            ..Default::default()
                        };
                        s.open_dialog(Dialog::Commit, cx);
                    }
                    Err(e) => s.notification = Some(e.into()),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    
    pub(super) fn open_conflict(&mut self, repo: PathBuf, k: commit::Conflict, cx: &mut Context<Self>) {
        match commit::review_sync(&repo) {
            Ok(r) => {
                self.commit = Form { review: Some(Arc::new(r)), conflict: Some(Box::new(k)), ..Default::default() };
                self.open_dialog(Dialog::Commit, cx);
            }
            Err(e) => self.notification = Some(e.into()),
        }
    }

    pub(super) fn focus_ring_commit(&self, w: &mut Window, back: bool) {
        let f = &self.commit;
        if f.running {
            return;
        }
        
        if let Some(k) = &f.conflict {
            let mut button = vec![&self.focus_ring_cancel, &self.focus_ring_abort];
            if k.ready() {
                button.push(&self.focus_ring_continue);
            }
            let n = button.len();
            let target = match button.iter().position(|t| t.is_focused(w)) {
                Some(i) => button[(i + if back { n - 1 } else { 1 }) % n],
                None => &self.focus_ring_cancel,
            };
            target.focus(w);
            return;
        }
        let mut button = vec![&self.focus_ring_cancel];
        if f.outcome.is_none() {
            button.extend(&f.focus_ring);
            button.push(&self.focus_ring_find);
            if f.ready() {
                button.push(&self.focus_ring_continue);
            }
        }
        let n = button.len();
        let target = match button.iter().position(|t| t.is_focused(w)) {
            Some(i) => button[(i + if back { n - 1 } else { 1 }) % n],
            None if f.outcome.is_none() => &self.focus_ring_find,
            _ => &self.focus_ring_cancel,
        };
        target.focus(w);
        if let Some(i) = f.focus_ring.iter().position(|x| x == target) {
            self.scroll_dialog.to_row(i);
        }
    }

    fn send_commit(&mut self, cx: &mut Context<Self>) {
        let f = &mut self.commit;
        if f.running || f.outcome.is_some() {
            return;
        }
        let Some(r) = f.review.clone() else { return };
        let task = if let Some(k) = f.conflict.as_ref() {
            if !k.ready() {
                return;
            }
            commit::Task::Resolve(k.clone(), commit::Decision::Continue)
        } else if f.ready() {
            commit::Task::Create(f.select.clone(), f.message.text.clone())
        } else {
            return;
        };
        self.spawn_task(r, task, cx);
    }

    fn action_conflict(&mut self, action: commit::Decision, cx: &mut Context<Self>) {
        let f = &mut self.commit;
        if f.running || f.outcome.is_some() {
            return;
        }
        let Some(k) = f.conflict.clone() else { return };
        let Some(r) = f.review.clone() else { return };
        self.spawn_task(r, commit::Task::Resolve(k, action), cx);
    }

    fn spawn_task(&mut self, r: Arc<Review>, task: commit::Task, cx: &mut Context<Self>) {
        let Some(outcome) = self.hub.commit(r, task) else {
            self.commit.outcome = Some(Err(t!("Another task is running. Try again when it finishes.")));
            cx.notify();
            return;
        };
        self.commit.running = true;
        cx.spawn(async move |this, cx| {
            let outcome = outcome.await.unwrap_or_else(|_| Err(t!("Git was interrupted. Check git status and git log before retrying.")));
            let _ = this.update(cx, |s, cx| {
                s.commit.running = false;
                
                
                match outcome {
                    Ok(commit::Outcome::Done(x)) => {
                        s.commit.conflict = None;
                        s.commit.outcome = Some(Ok(x));
                    }
                    Ok(commit::Outcome::Conflict(k)) => {
                        s.commit.conflict = Some(k);
                        s.commit.outcome = None;
                    }
                    Err(e) => {
                        s.commit.conflict = None;
                        s.commit.outcome = Some(Err(e));
                    }
                }
                s.scroll_dialog.to_up();
                s.check_project(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn dialog_commit(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let f = &self.commit;
        let r = f.review.as_ref().expect("dialog setelah tinjauan siap");
        let location = self.hub.cfg.short(&r.repo).escape_debug().to_string();
        let title = r.method.title();
        let mut card = div()
            .occlude()
            .w(px(544.))
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .rounded_xl()
            .bg(p.card)
            .border_1()
            .border_color(p.line)
            .shadow_lg()
            .text_sm()
            .child(div().font_weight(FontWeight::SEMIBOLD).text_size(px(15.)).child(title.to_string()))
            .child(components::hint(div().id("repo-commit").truncate().child(location.clone()), location.into()));
        let close = components::button(p, "cancel-commit", if f.outcome.is_some() { t!("Done") } else { t!("Cancel") }, true)
            .debug_selector(|| "cancel-commit".into())
            .track_focus(&self.focus_ring_cancel)
            .on_click(cx.listener(|s, _, _, cx| {
                s.close_dialog(cx);
            }));
        if f.running {
            card = card.child(self.progress(p, "commit-running", t!("Working with Git…")));
        } else if let Some(k) = &f.conflict {
            
            let done = k.files.iter().filter(|b| b.selection.is_some()).count();
            let row = div().id("conflict-commit").flex().flex_col().pr_3().children(k.files.iter().enumerate().map(|(i, file)| {
                let name = file.path.escape_debug().to_string();
                let (color, desc) = match file.selection {
                    Some(commit::Choice::Local) => (p.green, t!("Kept yours")),
                    Some(commit::Choice::Remote) => (p.green, t!("Used remote")),
                    Some(commit::Choice::Edit) => (p.green, t!("Used your edit")),
                    None => (p.yellow, t!("Needs a choice")),
                };
                let action = |id: (&'static str, usize), label: Text, click: commit::Decision| {
                    components::button(p, id, label, true)
                        .debug_selector(move || format!("{}-{}", id.0, id.1))
                        .on_click(cx.listener(move |s, _, _, cx| s.action_conflict(click.clone(), cx)))
                };
                div()
                    .id(("conflict-file", i))
                    .flex_none()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .px_1()
                    .py_1()
                    .rounded_md()
                    .child(components::hint(
                        div().id(("conflict-path", i)).flex_1().min_w_0().truncate().child(name.clone()),
                        name.into(),
                    ))
                    .child(div().note().text_color(color).child(desc.to_string()))
                    .children(if file.selection.is_some() {
                        vec![action(("conflict-edit", i), t!("Use Edited File"), commit::Decision::Select(i, commit::Choice::Edit))]
                    } else {
                        vec![
                            action(("conflict-local", i), t!("Keep Mine"), commit::Decision::Select(i, commit::Choice::Local)),
                            action(("conflict-remote", i), t!("Use Remote"), commit::Decision::Select(i, commit::Choice::Remote)),
                            action(("conflict-editor", i), t!("Open in Editor"), commit::Decision::Editor(i)),
                        ]
                    })
            }));
            if let Some(e) = &k.error {
                card = card.child(div().id("error-conflict").pr_3().text_color(p.yellow).child(e.to_string()));
            }
            card = card
                .child(div().note().text_color(p.dim).child(t!("Merge stopped before pushing. Your commit is kept.").to_string()))
                .child(self.scroll_dialog.wrap(p, row).max_h(px(220.)))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().flex_1().note().text_color(p.dim).child(t!("{0} of {1} resolved", done, k.files.len()).to_string()))
                        .child(
                            components::button(p, "conflict-abort", t!("Abort Sync"), true)
                                .debug_selector(|| "conflict-abort".into())
                                .track_focus(&self.focus_ring_abort)
                                .on_click(cx.listener(|s, _, _, cx| s.action_conflict(commit::Decision::Cancel, cx))),
                        )
                        .child(close)
                        .child(
                            components::button_content(p, "conflict-continue", t!("Continue & Push"), p.blue, f.ready_conflict())
                                .debug_selector(|| "conflict-continue".into())
                                .when(f.ready_conflict(), |b| {
                                    b.track_focus(&self.focus_ring_continue).on_click(cx.listener(|s, _, _, cx| s.send_commit(cx)))
                                }),
                        ),
                );
        } else if let Some(outcome) = &f.outcome {
            let (color, message) = match outcome {
                Ok(x) => (p.green, x),
                Err(e) => (p.yellow, e),
            };
            let content = div().id("result-commit").debug_selector(|| "result-commit".into()).pr_3().text_color(color).child(message.to_string());
            card = card.child(self.scroll_dialog.wrap(p, content).max_h(px(220.))).child(div().flex().justify_end().child(close));
        } else {
            let target = match (r.method, &r.target) {
                (Method::Commit, _) => t!("Local branch · {0}", &r.branch),
                (_, Some(t)) => t!("{0} → {1}/{2} · Includes earlier unpushed commits.", &r.branch, &t.remote, &t.branch),
                (_, None) => t!("{0} · No single remote destination. Only a local commit can be made.", &r.branch),
            };
            let total = f.select.iter().filter(|x| **x).count();
            let desc = if r.staged {
                t!("Only staged changes will be committed. Other edits stay local.")
            } else {
                t!("Select files across this repository. New files start unchecked.")
            };
            let files = div().id("files-commit").flex().flex_col().pr_3().children(r.files.iter().enumerate().map(|(i, file)| {
                let name = file.path.escape_debug().to_string();
                let action = match file.status {
                    '?' => t!("New"),
                    'D' => t!("Deleted"),
                    'A' => t!("Added"),
                    _ => t!("Modified"),
                };
                let highlight = p.highlight;
                div()
                    .id(("file-commit", i))
                    .debug_selector(move || format!("file-commit-{i}"))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_1()
                    .py_1()
                    .rounded_md()
                    .when(!r.staged, |d| {
                        d.track_focus(&f.focus_ring[i])
                            .cursor_pointer()
                            .hover(move |x| x.bg(highlight))
                            .focus_ring(p, move |x| x.bg(highlight))
                            .child(components::box_(p, if f.select[i] { "✓" } else { "" }))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.commit.select[i] = !s.commit.select[i];
                                cx.notify();
                            }))
                    })
                    .child(components::hint(
                        div().id(("path-commit", i)).flex_1().min_w_0().truncate().child(name.clone()),
                        name.into(),
                    ))
                    .child(div().note().text_color(p.dim).child(action.to_string()))
            }));
            card = card
                .child(components::hint(
                    div()
                        .id("target-commit")
                        .truncate()
                        .note()
                        .text_color(if r.method != Method::Commit && r.target.is_none() { p.yellow } else { p.dim })
                        .child(target.to_string()),
                    target,
                ))
                .when(r.method == Method::Sync && r.target.is_some(), |d| {
                    d.child(div().note().child(t!("Fetch and merge before pushing. Conflicts pause the merge.").to_string()))
                })
                .child(div().note().text_color(p.dim).child(desc.to_string()))
                .child(self.scroll_dialog.wrap(p, files).max_h(px(150.)))
                .child(
                    div()
                        .flex()
                        .child(self.column_text(p, "message-commit", t!("Commit message"), cx).debug_selector(|| "message-commit".into())),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div().flex_1().note().text_color(p.dim).child(t!("{0} of {1} files", total, r.files.len()).to_string()),
                        )
                        .child(close)
                        .child(
                            components::button_content(p, "send-commit", title, p.blue, f.ready())
                                .debug_selector(|| "send-commit".into())
                                .when(f.ready(), |b| {
                                    b.track_focus(&self.focus_ring_continue).on_click(cx.listener(|s, _, _, cx| s.send_commit(cx)))
                                }),
                        ),
                );
        }
        div().absolute().inset_0().occlude().flex().items_center().justify_center().bg(hsla(0., 0., 0., 0.5)).child(card)
    }
}
