
use super::*;


pub(super) struct Message {
    pub(super) text: Text,
    pub(super) undo: Option<Undo>,
}

impl From<Text> for Message {
    fn from(text: Text) -> Self {
        Self { text, undo: None }
    }
}

impl AppWindow {
    
    pub(super) fn message(&self, p: &Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.content_message(p, cx).map(|d| motion::fold("message", true, true, None, d).into_any_element())
    }

    fn content_message(&self, p: &Palette, cx: &mut Context<Self>) -> Option<Div> {
        let box_ = || div().flex_none().mx_6().mb_2().px_3().py_2().rounded_lg().bg(p.highlight).text_sm();
        if let Some(Message { text, undo }) = &self.notification {
            return Some(box_().flex().items_center().gap_3().child(div().flex_1().min_w_0().child(text.to_string())).when_some(undo.clone(), |d, u| {
                d.child(components::link(p, "urung", t!("Undo")).on_click(cx.listener(move |s, _, _, cx| s.revert(&u, cx))))
            }));
        }
        if self.screen == Screen::Main {
            if let Some(note) = self.stash_reminder() {
                return Some(box_().flex().items_center().gap_2()
                    .child(div().flex_1().child(note.to_string()))
                    .child(components::button(p, "old-stash", t!("Review Stash"), true)
                        .debug_selector(|| "review-stash".into())
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.filter_stash = Default::default();
                            s.open(Screen::Quarantine, cx);
                        }))));
            }
            let desc = t!("Build output stays unselected until you review your projects in Settings → Manage Projects.").to_string();
            return (!self.hub.cfg.project.current().known).then(|| box_().text_color(p.dim).child(desc));
        }
        let k = self.hub.view();
        let history = k.history.len();
        match (&k.job, &k.outcome) {
            (Some((job, s)), _) if *job != Job::Scan || (self.shown_item() && self.screen != Screen::Big) => Some(box_().child(self.progress(p, "kemajuan", format!("{s}…")))),
            (None, Some((job, h))) if self.place_outcome(*job) => Some(box_().flex().items_center().gap_3()
                .child(div().flex_1().min_w_0().child(title_outcome(*job, h)?).children(detail(p, h)))
                .when(history > 0 && writes_history(*job), |d| d.child(
                    components::link(p, "outcome-history", t!("History")).debug_selector(|| "outcome-history".into())
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.filter_history = Default::default();
                            s.open(Screen::History, cx);
                        }))
                ))),
            _ => None,
        }
    }

    
    fn place_outcome(&self, job: Job) -> bool {
        match job {
            Job::Scan | Job::Commit => false,
            Job::Clean => self.shown_item(),
            Job::Restore | Job::Delete => self.screen == Screen::Quarantine,
            Job::Detach => self.screen == Screen::AppEntry,
            Job::EmptyTrash => self.screen == Screen::Trash,
            Job::DeleteHistory => self.screen == Screen::History,
        }
    }
}

fn writes_history(job: Job) -> bool {
    matches!(job, Job::Clean | Job::Restore | Job::Delete | Job::Detach | Job::EmptyTrash)
}

/// Daftar item yang dilewati dan gagal, lengkap dengan alasannya.
pub(super) fn detail(p: &Palette, h: &Outcome) -> Option<Div> {
    if h.via.is_empty() && h.failed_items.is_empty() {
        return None;
    }
    Some(
        div().flex().flex_col().gap(px(1.)).note().text_color(p.dim)
            .when(!h.via.is_empty(), |d| d.child(div().text_color(p.yellow).child(t!("Skipped ({0}):", h.via.len()).to_string())))
            .children(h.via.iter().map(|(a, s)| div().child(format!("{a}: {s}"))))
            .when(!h.failed_items.is_empty(), |d| d.child(div().pt(px(2.)).text_color(p.error).child(t!("Failed ({0}):", h.failed_items.len()).to_string())))
            .children(h.failed_items.iter().map(|(a, s)| div().child(format!("{a}: {s}")))),
    )
}


pub(super) fn aliases(job: Job) -> Text {
    match job {
        Job::Scan => t!("Scanning…"),
        Job::Commit => t!("Working with Git…"),
        Job::Clean | Job::Detach => t!("Stashing…"),
        Job::Restore => t!("Restoring…"),
        Job::Delete => t!("Deleting…"),
        Job::EmptyTrash => t!("Emptying…"),
        Job::DeleteHistory => t!("Clearing…"),
    }
}


pub(super) fn title_outcome(job: Job, h: &Outcome) -> Option<String> {
    let (n, u) = (item(h.count), size_ui(h.size));
    let succeeded = match job {
        Job::Scan | Job::Commit => return None,
        Job::Clean | Job::Detach => t!("{0} stashed, {1}.", n, u),
        Job::Restore => t!("{0} restored, {1}.", n, u),
        Job::Delete | Job::EmptyTrash => t!("{0} deleted, {1}.", n, u),
        Job::DeleteHistory => t!("History cleared."),
    };
    let failed = h.failed.as_ref().map(|g| t!("Failed: {0}", g.clone()));
    let removed = matches!(job, Job::Delete | Job::EmptyTrash);
    let free = h.free.filter(|(a, b)| *a != *b || (removed && h.count > 0))
        .map(|(a, b)| t!("Free space: {0} before, {1} after.", size_ui(a), size_ui(b)));
    let part: Vec<String> = (h.count > 0).then_some(succeeded).into_iter().chain(free).chain(failed).map(|t| t.to_string()).collect();
    Some(if part.is_empty() { t!("Nothing was changed.").to_string() } else { part.join(" ") })
}

