
use super::*;
use crate::projects::rebuild::{self, Suggestion};

#[derive(Default)]
pub(super) struct Restore {
    artifact: Vec<PathBuf>,
    task: Option<Task<()>>,
    list: Vec<Suggestion>,
    copied: Option<usize>,
    all: bool,
}

impl AppWindow {
    
    
    pub(super) fn check_command(&mut self, cx: &mut Context<Self>) {
        let Some(project) = self.project_open() else { return };
        let mut artifact: Vec<_> = self
            .hub
            .view()
            .items
            .values()
            .filter(|i| i.project.as_ref() == Some(project) && !i.ignored && !i.locked)
            .map(|i| i.path.clone())
            .collect();
        artifact.sort();
        if self.restore.artifact == artifact {
            return;
        }
        self.restore = Restore::default();
        if artifact.is_empty() {
            return;
        }
        self.restore.artifact = artifact.clone();
        let hub = self.hub.clone();
        let read = cx.background_executor().spawn(async move { rebuild::find(&hub.cfg, &artifact) });
        self.restore.task = Some(cx.spawn(async move |this, cx| {
            let list = read.await;
            let _ = this.update(cx, |s, cx| {
                s.restore.list = list;
                s.restore.task = None;
                cx.notify();
            });
        }));
    }

    pub(super) fn command_project(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let restore = &self.restore;
        let list = &restore.list;
        let base = div().mx_3().mb_2().flex().flex_col().gap_1().note().text_color(p.dim);
        if restore.task.is_some() {
            return base.child(self.progress(p, "read-manifest", t!("Checking manifests and lockfiles…")));
        }
        if list.is_empty() {
            return base.child(t!("No matching dependency manifest found for these folders.").to_string());
        }
        let many = if restore.all { list.len() } else { 2 };
        base
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div().text_sm().font_weight(FontWeight::MEDIUM).text_color(p.text).child(t!("Reinstall dependencies").to_string()),
                    )
                    .when(list.len() > 2, |d| {
                        let label = if restore.all { t!("Show fewer") } else { t!("Show all {0}", list.len()) };
                        d.child(components::link(p, "all-commands", label).on_click(cx.listener(|s, _, _, cx| {
                            s.restore.all = !s.restore.all;
                            cx.notify();
                        })))
                    }),
            )
            .children(list.iter().take(many).enumerate().map(|(n, suggestion)| {
                let location = self.hub.cfg.short(&suggestion.folder);
                let copy = suggestion.copy();
                let label = if restore.copied == Some(n) { t!("Copied") } else { t!("Copy command") };
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .bg(p.highlight)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .children(suggestion.command.map(|text| div().font_family("Menlo").text_color(p.text).child(text)))
                            .child(components::hint(
                                div().id(("direktori", n)).truncate().child(t!("Working directory · {0}", &location).to_string()),
                                location.into(),
                            ))
                            .child(div().when(suggestion.command.is_none(), |d| d.text_color(p.yellow)).child(suggestion.reason.to_string()))
                            .when(suggestion.command.is_some() && copy.is_none(), |d| {
                                d.child(div().text_color(p.yellow).child(t!("This path cannot be copied safely to Terminal.").to_string()))
                            }),
                    )
                    .when_some(copy, |d, text| {
                        d.child(
                            components::button(p, ("copy-command", n), label, true)
                                .debug_selector(move || format!("salin-perintah-{n}"))
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                                    s.restore.copied = Some(n);
                                    cx.notify();
                                })),
                        )
                    })
            }))
            .when(list.iter().any(|s| s.command.is_some()), |d| {
                d.child(
                    t!("Copy includes the working directory. Review before running in Terminal. Installs can run project scripts.")
                        .to_string(),
                )
            })
    }
}
