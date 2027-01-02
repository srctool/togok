
use super::*;

#[derive(Clone)]
pub(super) struct Summary {
    pub(super) count: usize,
    pub(super) size: u64,
    pub(super) took: Option<std::time::Duration>,
    pub(super) collapsed: Vec<String>,
    pub(super) protected: Vec<(String, bool)>,
}

impl Summary {
    pub(super) fn new(cfg: &Config, k: &State) -> Self {
        let available = destination_main(k.items.values().filter(|i| cluster(i).is_some() && i.can()));
        let mut collapsed: Vec<_> = k.items.values().filter(|i| i.locked && !i.ignored)
            .map(|i| cfg.short(&i.path)).collect();
        collapsed.sort();
        collapsed.dedup();
        let project = cfg.project.current();
        let active: HashSet<_> = project.has_build.iter().collect();
        let mut protected: Vec<_> = project.protected.iter()
            .map(|p| (cfg.short(p), active.contains(p))).collect();
        protected.sort();
        Self { count: available.len(), size: available.iter().map(|i| i.size).sum(), took: k.scan_took, collapsed, protected }
    }
}

impl AppWindow {
    pub(super) fn dialog_summary(&self, p: &Palette, r: &Summary) -> ContentDialog {
        let title = |name: Text, count: usize, color| {
            div().flex_none().flex().items_center().justify_between().font_weight(FontWeight::SEMIBOLD)
                .child(name.to_string()).child(div().text_color(color).child(count.to_string()))
        };
        let location = |id, path: &String| {
            components::hint(div().id(id).flex_1().min_w_0().truncate()
                .child(components::path(p, path.clone())), path.clone().into())
        };
        let content = div().id("scan-summary").debug_selector(|| "content-summary".into()).flex().flex_col().pr_3().gap_1().note().text_color(p.dim)
            .child(title(t!("Blocked folders"), r.collapsed.len(), if r.collapsed.is_empty() { p.dim } else { p.yellow }))
            .when(!r.collapsed.is_empty(), |d| d.child(t!("Skipped during this scan. Review access in Settings.").to_string()))
            .children(r.collapsed.iter().enumerate().map(|(n, path)| {
                div().flex_none().flex().child(location(("tertutup", n), path))
            }))
            .child(div().flex_none().mt_2().pt_2().border_t_1().border_color(p.line)
                .child(title(t!("Protected projects"), r.protected.len(), p.green)))
            .when(r.protected.is_empty(), |d| d.child(t!("Choose Manage Projects in Settings to protect a project.").to_string()))
            .when(r.protected.iter().any(|(_, a)| *a), |d| d.child(t!("Only build output is offered for active projects.").to_string()))
            .children(r.protected.iter().enumerate().map(|(n, (path, active))| {
                div().flex_none().flex().items_center().gap_2().child(location(("protected", n), path))
                    .child(div().flex_none().text_color(if *active { p.accent } else { p.green })
                        .child(if *active { t!("Active") } else { t!("Protected") }.to_string()))
            }));
        ContentDialog {
            title: t!("First scan complete"),
            desc: {
                let summary = if r.count == 0 { t!("No cleanup items are available in the folders scanned.") }
                    else { t!("{0} available for review · {1}. Nothing was moved or deleted.", item(r.count), size_ui(r.size)) };
                match r.took {
                    Some(took) => t!("{0} {1}.", summary, t!("Scan finished in {0}", duration_ui(took))),
                    None => summary,
                }
            },
            body: vec![self.scroll_dialog.wrap(p, content).max_h(px(210.)).into_any_element()],
            button: t!("Done"),
            cancel: None,
            danger: false,
        }
    }
}
