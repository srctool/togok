
use super::*;

impl AppWindow {
    
    pub(in crate::ui) fn quarantine(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let busy = self.busy();
        let k = self.hub.view();
        if k.quarantine.is_empty() {
            return components::state(p, "stash", t!("Stash is empty"), t!("Items you move here can be restored until you delete them."))
                .child(components::button(p, "view-main", t!("Go to Overview"), true)
                    .on_click(cx.listener(|s, _, _, cx| s.open(Screen::Main, cx))));
        }
        let total: u64 = k.quarantine.iter().map(|c| c.content.size).sum();
        let mut d = div().flex().flex_col().text_sm()
            .child(div().px_3().text_color(p.dim).child(t!("{0} · {1} still on disk. Delete to free space.", item(k.quarantine.len()), size_ui(total)).to_string()));
        let mut session: Vec<&PathBuf> = k.quarantine.iter().map(|c| &c.session).collect();
        session.dedup();
        let list_session: Vec<_> = session.into_iter().rev().map(|s| {
            (s, per_kind(k.quarantine.iter().filter(|c| c.session == *s)))
        }).collect();
        
        let mut order = Vec::new();
        for (s, group) in &list_session {
            for (kind, content) in group {
                if content.len() == 1 || self.open.contains(&((*s).clone(), kind.clone())) {
                    order.extend(content.iter().map(|c| c.content.quarantine.clone()));
                }
            }
        }
        let order: Arc<[PathBuf]> = order.into();
        let (mut number, mut group) = (0usize, 0usize);
        for (s, cluster) in list_session {
            d = d.child(components::title_part(p.dim, title_session(&name(s))));
            for (kind, content) in cluster {
                let single = content.len() == 1;
                let key = (s.clone(), kind.clone());
                let open = single || self.open.contains(&key);
                let fold = ElementId::from(SharedString::from(format!("{}/{kind}", s.display())));
                let moving = self.collapsed.contains_key(&fold);
                if !single {
                    group += 1;
                    let all: Vec<PathBuf> = content.iter().map(|c| c.content.quarantine.clone()).collect();
                    let n = all.iter().filter(|x| self.select_quarantine.contains(*x)).count();
                    let mark = if n == 0 { "" } else if n == all.len() { "✓" } else { "–" };
                    let focus_ring = p.highlight;
                    let risk = content.iter().filter(|c| c.content.at_risk).count();
                    let this = fold.clone();
                    d = d.child(
                        components::row_thin(p, motion::row_from(&fold))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                if !s.open.remove(&key) {
                                    s.open.insert(key.clone());
                                }
                                s.fold(this.clone(), cx);
                            }))
                            .child(div().id(("select-group", group)).tab_index(0).focus_ring(p, move |s| s.bg(focus_ring)).child(components::box_(p, mark)).on_click(cx.listener(move |s, _, _, cx| {
                                cx.stop_propagation();
                                s.anchor.stash = None;
                                let exists = all.iter().any(|x| s.select_quarantine.contains(x));
                                for x in &all {
                                    if exists { s.select_quarantine.remove(x) } else { s.select_quarantine.insert(x.clone()) };
                                }
                                cx.notify();
                            })))
                            .child(div().flex_1().min_w_0().truncate().font_weight(FontWeight::MEDIUM).child(kind.clone()))
                            .when(risk > 0, |d| d.child(components::status(p.error, t!("{0} local-only", risk))))
                            .child(div().flex_none().note().text_color(p.dim).child(item(content.len()).to_string()))
                            .child(components::size(content.iter().map(|c| c.content.size).sum()))
                            .child(div().flex_none().w(px(46.)).flex().justify_end().child(components::arrow(p, open))),
                    );
                }
                let mut list = div().flex().flex_col();
                for c in content.into_iter().filter(|_| open || moving) {
                    number += 1;
                    let (a, b, light) = (c.content.quarantine.clone(), c.content.quarantine.clone(), p.text);
                    let order = order.clone();
                    let locked = busy || c.content.deleted_partial;
                    let checked = if self.select_quarantine.contains(&a) { "✓" } else { "" };
                    list = list.child(
                        components::hint(components::row_thin(p, ElementId::Path(a.as_path().into())), {
                            let origin = self.hub.cfg.short(&c.content.origin);
                            if c.content.at_risk && !c.content.reason.is_empty() { t!("{0}\n{1}", origin, &c.content.reason) } else { origin.into() }
                        }).when(!single, |d| d.pl(px(34.)))
                            .menu_path(&a, false, cx)
                            .on_click(cx.listener(move |s, ev: &ClickEvent, _, cx| {
                                if !open { return; }
                                selection::select(&mut s.select_quarantine, &mut s.anchor.stash, &order, &a, ev.modifiers());
                                cx.notify();
                            }))
                            .child(components::box_(p, checked))
                            .child(div().flex_1().min_w_0().truncate().text_color(p.dim).child(components::path(p, path_set_brief(&self.hub.cfg.short(&c.content.origin)))))
                            .when(c.content.at_risk, |d| d.child(components::status(p.error, t!("Local-only work"))))
                            .when(c.content.deleted_partial, |d| d.child(components::status(p.error, t!("Partly deleted"))))
                            .child(components::size(c.content.size))
                            .child(
                                div().id(("pulih", number)).flex_none().w(px(46.)).text_right().note().text_color(p.dim).child(t!("Restore").to_string())
                                    .when(locked, |d| d.opacity(0.45))
                                    .when(!locked, |d| {
                                        d.cursor_pointer().tab_index(0).hover(move |s| s.text_color(light)).focus_ring(p, move |s| s.text_color(light))
                                            .on_click(cx.listener(move |s, _, _, cx| {
                                                cx.stop_propagation();
                                                let x = b.clone();
                                                s.start(|p| p.restore(vec![x]), cx);
                                            }))
                                    }),
                            ),
                    );
                }
                if open || moving {
                    d = d.child(motion::fold(fold, open, moving, Some(self.scroll.clone()), list));
                }
            }
        }
        d
    }

    pub(in crate::ui) fn bar_quarantine(&self, p: &Palette, cx: &mut Context<Self>) -> Option<Div> {
        let k = self.hub.view();
        if k.quarantine.is_empty() {
            return None;
        }
        let all: Vec<_> = k.quarantine.iter().map(|c| c.content.quarantine.clone()).collect();
        let target = destination(&all, &self.select_quarantine);
        let n = target.len();
        let full = n == all.len();
        let hit = k.quarantine.iter().filter(|c| self.select_quarantine.contains(&c.content.quarantine));
        let recover_can = !hit.clone().any(|c| c.content.deleted_partial);
        let (u, risk) = hit.fold((0, 0usize), |(u, r), c| (u + c.content.size, r + usize::from(c.content.at_risk)));
        drop(k);
        let job = self.job();
        let can = job.is_none() && n > 0;
        let text = if n == 0 { t!("Nothing selected") } else if risk > 0 {
            t!("{0} selected · {1} · {2} local-only", n, size_ui(u), risk)
        } else { t!("{0} selected · {1}", item(n), size_ui(u)) };
        let bar = components::bar(p, text);
        if let Some(j @ (Job::Restore | Job::Delete)) = job {
            return Some(bar.child(self.button_running(p, "stash-running", aliases(j))));
        }
        let select = components::button(p, "all-stash", if full { t!("Deselect all") } else { t!("Select all {0}", all.len()) }, job.is_none())
            .when(job.is_none(), |d| d.on_click(cx.listener(move |s, _, _, cx| {
                s.anchor.stash = None;
                s.select_quarantine.clear();
                if !full { s.select_quarantine.extend(all.iter().cloned()); }
                cx.notify();
            })));
        let recover = target.clone();
        let restore = components::numeric(components::button(p, "pulihkan", t!("Restore"), can && recover_can), n, p.line).when(can && recover_can, |d| {
            d.on_click(cx.listener(move |s, _, _, cx| {
                let x = recover.clone();
                s.start(|p| p.restore(x), cx);
            }))
        });
        let delete = components::numeric(components::button(p, "delete", t!("Delete…"), can).text_color(p.error), n, p.line).when(can, |d| {
            d.on_click(cx.listener(move |s, _, _, cx| {
                let x = target.clone();
                s.open_dialog(Dialog::DeleteStash(x), cx);
            }))
        });
        Some(bar.child(select).child(restore).child(delete))
    }

    pub(in crate::ui) fn dialog_quarantine(&self, p: &Palette, destination: &[PathBuf]) -> ContentDialog {
        let k = self.hub.view();
        let hit: Vec<_> = k.quarantine.iter().filter(|c| destination.contains(&c.content.quarantine)).collect();
        let total: u64 = hit.iter().map(|c| c.content.size).sum();
        let risk = hit.iter().filter(|c| c.content.at_risk).count();
        let warning = (risk > 0).then(|| div().text_sm().text_color(p.error)
            .child(t!("Projects that may contain local-only work: {0}", risk).to_string()).into_any_element());
        let detail = div().id("delete-detail").flex().flex_col().children(hit.iter().map(|c| {
            div().flex_none().py_1().text_sm()
                .child(div().text_color(if c.content.at_risk { p.error } else { p.text }).child(self.hub.cfg.short(&c.content.origin)))
                .child(div().text_color(p.dim).note().child(format!("{} · {}", title_session(&name(&c.session)), size_ui(c.content.size))))
                .when(c.content.at_risk, |d| {
                    let reason = if c.content.reason.is_empty() { t!("Local-only work").to_string() } else { c.content.reason.clone() };
                    d.child(div().note().text_color(p.error).child(reason))
                })
        }));
        ContentDialog {
            title: t!("Delete {0}, {1}?", item(hit.len()), size_ui(total)),
            desc: t!("This removes the files from disk. They cannot be restored."),
            body: warning.into_iter().chain([self.scroll_dialog.wrap(p, detail.pr_3()).max_h(px(220.)).into_any_element()]).collect(),
            button: t!("Delete permanently"),
            cancel: Some(t!("Cancel")),
            danger: true,
        }
    }
}


pub(in crate::ui) fn per_kind<'a>(content: impl Iterator<Item = &'a ContentQuarantine>) -> Vec<(String, Vec<&'a ContentQuarantine>)> {
    let mut per: HashMap<String, Vec<&ContentQuarantine>> = HashMap::new();
    for c in content {
        per.entry(c.kind.to_string()).or_default().push(c);
    }
    let mut per: Vec<_> = per.into_iter().collect();
    per.iter_mut().for_each(|(_, v)| v.sort_by_key(|c| std::cmp::Reverse(c.content.size)));
    per.sort_by_key(|(j, v)| (std::cmp::Reverse(v.iter().map(|c| c.content.size).sum::<u64>()), j.clone()));
    per
}


pub(in crate::ui) fn title_session(n: &str) -> String {
    match (n.get(0..4), n.get(4..6), n.get(6..8), n.get(9..11), n.get(11..13)) {
        (Some(t), Some(b), Some(h), Some(j), Some(m)) => t!("Moved {0} at {1}", format!("{t}-{b}-{h}"), format!("{j}:{m}")).to_string(),
        _ => n.to_string(),
    }
}

fn path_set_brief(path: &str) -> String {
    let mut part = path.rsplitn(3, '/');
    match (part.next(), part.next(), part.next()) {
        (Some(name), Some(parent), Some(_)) if path.chars().count() > 44 => format!("…/{parent}/{name}"),
        _ => path.to_owned(),
    }
}

fn destination(all: &[PathBuf], selection: &HashSet<PathBuf>) -> Vec<PathBuf> {
    all.iter().filter(|x| selection.contains(*x)).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::{destination, PathBuf, HashSet};
    #[test]
    fn releasing_last_not_choosing_all() {
        let all = vec![PathBuf::from("a"), PathBuf::from("b")];
        let mut selection = HashSet::from([all[0].clone()]);
        assert_eq!(destination(&all, &selection), all[..1]);
        selection.clear();
        assert!(destination(&all, &selection).is_empty());
        selection.extend(all.clone());
        assert_eq!(destination(&all, &selection), all);
    }
}
