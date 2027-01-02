
use super::*;


fn fold(path: &std::path::Path) -> ElementId {
    ElementId::Path(path.into())
}


/// Homebrew cask token, when the app was installed with Homebrew.
fn brew_cask(note: Option<&Text>) -> Option<String> {
    let s = note?.to_string();
    Some(s.split_once("brew uninstall --cask ")?.1.trim().to_string())
}

fn for_finder(a: &AppEntry) -> Option<PathBuf> {
    if a.unverified { return None; }
    if !a.leftover {
        return Some(a.path.clone());
    }
    let data = a.data.iter().max_by_key(|d| d.1).map(|d| d.0.clone());
    data.or_else(|| a.content_root().map(|i| PathBuf::from(&i.path)).find(|x| x.is_absolute()))
}

impl AppWindow {
    
    pub(in crate::ui) fn app(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let job = self.job();
        let busy = job.is_some();
        let measuring = self.hub.measuring_app();
        let k = self.hub.view();
        let Some(all) = &k.app else { return self.loading(p, t!("Looking for apps…")) };
        let (light, highlight) = (p.text, p.highlight);
        let tab = |id: &'static str, title: Text, leftover: bool| {
            let active = self.view_leftover == leftover;
            let n = all.iter().filter(|a| a.leftover == leftover).count();
            div().id(id).flex().gap(px(6.)).px_2().py(px(2.)).rounded_md().text_size(px(12.)).text_color(if active { p.text } else { p.dim }).cursor_pointer().tab_index(0)
                .when(active, |d| d.bg(highlight).font_weight(FontWeight::MEDIUM)).hover(move |s| s.text_color(light)).focus_ring(p, move |s| s.text_color(light).bg(highlight))
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.anchor.leftover = None;
                    (s.view_leftover, s.app_open) = (leftover, None);
                    s.outcome_changed(cx);
                }))
                .child(title.to_string())
                .child(div().text_color(p.dim).font_weight(FontWeight::NORMAL).child(n.to_string()))
        };
        let mut list: Vec<&AppEntry> = all.iter().filter(|a| a.leftover == self.view_leftover && self.filter_app.app(a)).collect();
        self.filter_app.sort_app(&mut list);
        let order: Arc<[PathBuf]> = list.iter().filter(|a| a.leftover && a.measured && a.can_settled()).map(|a| a.path.clone()).collect();
        let except = self.hub.cfg.except.list();
        let total = size_ui(list.iter().map(|a| a.total()).sum());
        let brief = if measuring {
            self.progress(p, "mengukur", t!("Measuring…"))
        } else if self.filter_app.active() {
            div().child(t!("{0} matching apps · {1}", list.len(), total).to_string())
        } else if !self.view_leftover && cfg!(windows) {
            div().child(t!("{0} measured, excluding estimates.", total).to_string())
        } else if self.view_leftover {
            div().child(t!("{0} left behind by apps that are no longer on this Mac. Nothing is selected for you.", total).to_string())
        } else {
            div().child(t!("{0} with their data. Apple apps are not listed.", total).to_string())
        };
        let d = div().flex().flex_col().text_sm()
            .child(
                div().flex().items_center().gap_1().px_1()
                    .child(tab("terpasang", t!("Installed"), false))
                    .child(tab("leftover", t!("Removed"), true))
                    .child(div().flex_1())
                    .when(!measuring && !busy, |d| {
                        d.child(
                            div().id("reload").px_2().note().text_color(p.dim).cursor_pointer().tab_index(0)
                                .hover(move |s| s.text_color(light)).focus_ring(p, move |s| s.text_color(light))
                                .child(t!("Refresh").to_string())
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.hub.load_app(true);
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .child(brief.px_3().pt_2().pb_1().note().text_color(p.dim));
        if list.is_empty() {
            if self.filter_app.active() && !measuring { return d.child(self.empty_filter(p)); }
            if measuring { return d.child(self.list_shadow(p)); }
            return d.child(if self.view_leftover {
                components::state(p, "apps", t!("No leftover data found"), t!("Check Installed to review apps that are still on your Mac."))
            } else {
                components::state(p, "apps", t!("No apps found"), t!("Refresh after installing an app in Applications. Apple apps are excluded."))
            });
        }
        let mut content = div().flex().flex_col();
        let mut rows = Vec::with_capacity(list.len());
        for (n, a) in list.into_iter().enumerate() {
            rows.push(Some(crate::ui::app_icons::IconRequest::new(a)));
            let open = self.app_open.as_ref() == Some(&a.path);
            let moving = self.collapsed.contains_key(&fold(&a.path));
            let (path, checkmark) = (a.path.clone(), a.path.clone());
            let when = match (a.opened.is_empty(), a.leftover) {
                (true, _) => None,
                (_, true) => Some(t!("changed {0}", &a.opened)),
                (_, false) => Some(t!("opened {0}", &a.opened)),
            };
            let image = match self.icon.get(k.app_generation, &a.path) {
                Some(g) => img(g.clone()).size(px(18.)).into_any_element(),
                None => svg().path("apps").size(px(ICON)).text_color(p.dim).into_any_element(),
            };
            let mark = if self.select_leftover.contains(&a.path) { "✓" } else { "" };
            
            let (owned, aliases) = if a.unverified {
                (vec![], a.name.clone())
            } else if !a.leftover {
                (vec![a.path.clone()], a.name.clone())
            } else {
                let system = a.content_root().map(|i| PathBuf::from(&i.path)).filter(|x| x.is_absolute());
                let mut owned: Vec<PathBuf> = a.data.iter().map(|d| d.0.clone()).chain(system).collect();
                if owned.is_empty() {
                    owned = a.withheld.iter().map(|d| d.0.clone()).filter(|x| except.contains(x)).collect();
                }
                (owned, t!("Data of {0}", &a.name).to_string())
            };
            let can = a.leftover && a.measured && a.can_settled();
            let row = order.clone();
            let moved = job == Some(Job::Detach) && self.detached.contains(&a.path);
            content = content.child(
                components::row_thin(p, motion::row_from(&fold(&a.path))).group(ROW)
                    .menu_cluster(for_finder(a).or_else(|| owned.first().cloned()), owned.clone(), aliases.clone(), cx)
                    .on_click(cx.listener(move |s, ev: &ClickEvent, _, cx| {
                        let button = ev.modifiers();
                        if can && (button.shift || button.platform) {
                            selection::select(&mut s.select_leftover, &mut s.anchor.leftover, &row, &path, button);
                            cx.notify();
                        } else {
                            s.open_app(&path, cx);
                        }
                    }))
                    .when(a.leftover, |d| {
                        let order = order.clone();
                        d.child(div().id(("checkbox-app", n)).when(can, |d| d.tab_index(0).focus_ring(p, move |s| s.bg(highlight))).flex_none().p_1().when(!can, |d| d.opacity(0.3)).child(components::box_(p, mark)).when(can, |d| {
                            d.on_click(cx.listener(move |s, ev: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                selection::select(&mut s.select_leftover, &mut s.anchor.leftover, &order, &checkmark, ev.modifiers());
                                cx.notify();
                            }))
                        }))
                    })
                    .child(div().flex_none().size(px(18.)).flex().items_center().justify_center().child(image))
                    .child(div().flex_1().min_w_0().truncate().font_weight(FontWeight::MEDIUM).child(a.name.clone()))
                    .when(!a.version.is_empty(), |d| d.child(div().truncate().max_w(px(110.)).note().text_color(p.dim).child(a.version.clone())))
                    .when(!a.publisher.is_empty(), |d| d.child(div().truncate().max_w(px(145.)).note().text_color(p.dim).child(a.publisher.clone())))
                    .when(!owned.is_empty(), |d| d.child(Self::exclude_this(p, ("except-app", n), aliases, owned, &except, cx)))
                    .when(a.warning().next().is_some(), |d| d.child(components::status(p.yellow, t!("Review"))))
                    .when(!a.warning().next().is_some() && a.needs_review(), |d| d.child(components::status(p.yellow, t!("Review"))))
                    .when(a.needs_root(), |d| d.child(components::status(p.yellow, t!("Needs root"))))
                    .children(when.map(|t| div().flex_none().note().text_color(p.dim).child(t.to_string())))
                    .child(if a.measured { components::size(a.total()).into_any_element() }
                        else if let Some(size) = a.estimated { div().note().text_color(p.dim).child(format!("≈ {}", size_ui(size))).into_any_element() }
                        else if a.unverified { div().text_color(p.dim).child("—").into_any_element() }
                        else { self.size_followup(p, ("app-followup", n)).into_any_element() })
                    .child(if moved { self.player(p, ("dipindah", n)) } else { components::arrow(p, open).into_any_element() }),
            );
            if open || moving {
                rows.push(None);
                let inside = self.content_app(p, n, a, (busy, moved), &except, cx);
                content = content.child(motion::fold(fold(&a.path), open, moving, Some(self.scroll.clone()), inside));
            }
        }
        
        let content = self.prioritize_apps(k.app_generation, rows, cx, content);
        let target = if self.view_leftover { 1. } else { 0. };
        d.child(motion::moving("tab", None, [target], motion::FAST, move |[t]| content.relative().left(px(24. * (target - t))).opacity(1. - (target - t).abs())))
    }

    
    fn open_app(&mut self, path: &PathBuf, cx: &mut Context<Self>) {
        let old = self.app_open.take();
        if old.as_ref() != Some(path) {
            self.app_open = Some(path.clone());
            self.fold(fold(path), cx);
        }
        if let Some(x) = old {
            self.fold(fold(&x), cx);
        }
    }

    pub(in crate::ui) fn content_app(&self, p: &Palette, n: usize, a: &AppEntry, (busy, moved): (bool, bool), except: &[PathBuf], cx: &mut Context<Self>) -> Div {
        let exists = !a.leftover;
        let mut number = 0usize;
        let mut row = |path: &PathBuf, left: String, right: String, reason: Option<&Text>, can: bool| {
            number += 1;
            div().group(ROW).flex().gap_3().menu_path(path, can, cx)
                .child(div().flex_1().min_w_0().truncate().child(left))
                .when(path.is_absolute(), |d| {
                    let view = path.clone();
                    let link = components::hint(components::link(p, ("view-data", number), t!("Show")), t!("Show in Finder"));
                    d.child(appears_when_highlighted(p, link).on_click(move |_, _, cx| cx.reveal_path(&view)))
                })
                .when(can, |d| d.child(Self::exclude_this(p, ("except-data", number), self.hub.cfg.short(path), vec![path.clone()], except, cx)))
                .children(reason.map(|s| div().flex_none().note().child(s.to_string())))
                .child(div().flex_none().child(right))
        };
        let short = |x: &PathBuf| self.hub.cfg.short(x);
        let mut list = Vec::new();
        if !a.install_date.is_empty() {
            list.push(div().child(t!("Installed: {0}", &a.install_date).to_string()));
        }
        if exists && !a.unverified {
            let size = if a.measured { size_ui(a.size) } else { a.estimated.map(|n| format!("≈ {}", size_ui(n))).unwrap_or_else(|| "…".into()) };
            list.push(row(&a.path, short(&a.path), size, Some(&t!("the app itself")), true));
        }
        
        let mut group: Vec<(Text, Vec<&(PathBuf, u64)>)> = Vec::new();
        for d in &a.data {
            let k = crate::apps::kind(&d.0, &self.hub.cfg);
            if let Some((_, content)) = group.iter_mut().find(|(x, _)| x == &k) {
                content.push(d);
            } else {
                group.push((k, vec![d]));
            }
        }
        for (k, content) in &group {
            list.push(div().pt(px(3.)).font_weight(FontWeight::MEDIUM).child(k.to_string()));
            list.extend(content.iter().map(|(x, u)| row(x, short(x), size_ui(*u), a.reasons.get(x), true)));
        }
        if !a.registry.is_empty() {
            list.push(div().pt(px(3.)).font_weight(FontWeight::MEDIUM).child(t!("Registry").to_string()));
            list.extend(a.registry.iter().map(|key| {
                let path = PathBuf::from(key);
                row(&path, key.clone(), String::new(), Some(&t!("uninstall entry")), false)
            }));
        }
        if !a.review.is_empty() {
            let size: u64 = a.review.iter().map(|d| d.1).sum();
            list.push(div().pt(px(3.)).font_weight(FontWeight::MEDIUM).text_color(p.yellow).child(t!("Needs review · {0}", size_ui(size)).to_string()));
            list.extend(a.review.iter().map(|(x, u, s)| {
                let yellow = ["may hold your documents", "shared group container"].iter().any(|k| s.to_string().contains(k));
                row(x, short(x), size_ui(*u), Some(s), true).when(yellow, |d| d.text_color(p.yellow))
            }));
        }
        list.extend(a.content_root().map(|i| {
            let x = PathBuf::from(&i.path);
            
            let desc = if i.method == Method::Not { i.kind.clone() } else { t!("needs root") };
            let right = if i.size > 0 { t!("{0}, {1}", desc, size_ui(i.size)) } else { desc };
            row(&x, i.path.clone(), right.to_string(), None, x.is_absolute())
        }));
        list.extend(a.withheld.iter().map(|(x, s)| {
            row(x, t!("Kept: {0} ({1})", short(x), s.clone()).to_string(), String::new(), None, except.contains(x)).opacity(0.75)
        }));
        let detach = a.path.clone();
        
        let can = !busy && !a.unverified && a.measured && if exists { a.key.is_none() || a.owner_locked } else { a.can_settled() };
        let many = if exists { 1 } else { 0 } + a.data.len() + a.registry.len() + a.content_root().filter(|i| i.method != Method::Not).count() + if a.leftover { a.review.len() } else { 0 };
        let total = t!("Total {0} · {1} items", size_ui(a.moving_total()), many);
        div().flex().flex_col().gap(px(2.)).ml_3().mr_3().mb_2().pl_3().py_1().border_l_1().border_color(p.line).note().text_color(p.dim)
            .children(list)
            .children(a.warning().map(|s| div().text_color(p.yellow).child(s.to_string())))
            .when(!a.unverified, |d| d.child(
                div().flex().items_center().gap_2().pt_1()
                    .child(div().flex_1().min_w_0().child(if exists { if a.review.is_empty() { t!("Everything above moves to the stash, except what is kept.") } else { t!("Needs review is not selected for you. Check it, then move it yourself.") } } else { t!("The app is gone. Its data was found by the name {0}.", &a.id) }.to_string()))
                    .children(for_finder(a).map(|x| components::button(p, ("view-app", n), t!("Show in Finder"), true).on_click(move |_, _, cx| cx.reveal_path(&x))))
                    .when(a.measured, |d| d.child(div().flex_none().text_color(p.dim).child(total.to_string())))
                    .child(if moved {
                        let label = if !exists { aliases(Job::Detach) } else if self.cleaning { t!("Cleaning…") } else { t!("Uninstalling…") };
                        self.button_running(p, ("menyalin", n), label).note().into_any_element()
                    } else {
                        let app = a.path.clone();
                        let exists_cache = exists && a.measured && !a.cache_items(&self.hub.cfg).is_empty();
                        div().flex().items_center().gap_2()
                            .when(exists_cache && !busy, |d| d.child(
                                components::button(p, ("clean-app", n), t!("Clean data"), true)
                                    .on_click(cx.listener(move |s, _, _, cx| s.clean_data_app(app.clone(), cx)))
                            ))
                            .child(
                                components::button(p, ("copot", n), if exists { t!("Uninstall") } else { if a.data.is_empty() && a.review.is_empty() { t!("Review command…") } else { t!("Stash {0} data", &a.name) } }, can)
                                    .when(can, |d| d.on_click(cx.listener(move |s, _, _, cx| s.tidy_app(vec![detach.clone()], cx))))
                            )
                            .into_any_element()
                    }),
            ))
    }

    
    fn clean_data_app(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        (self.root_requested, self.detached, self.cleaning) = (false, vec![path.clone()], true);
        self.start(|p| p.clean_data(path), cx);
    }

    
    pub(in crate::ui) fn tidy_app(&mut self, hit: Vec<PathBuf>, cx: &mut Context<Self>) {
        let (direct, leftover, count, command, running) = {
            let k = self.hub.view();
            let apps: Vec<&AppEntry> = k.app.iter().flatten().filter(|a| !a.unverified && a.measured && hit.contains(&a.path)).collect();
            let root = || apps.iter().flat_map(|a| a.content_root()).filter(|i| i.method != Method::Not);
            let direct: Vec<PathBuf> = apps.iter().filter(|a| !a.leftover).map(|a| a.path.clone()).collect();
            let leftover: Vec<PathBuf> = apps.iter().filter(|a| a.leftover && a.can_settled()).map(|a| a.path.clone()).collect();
            let running = apps.iter()
                .find(|a| !a.leftover && crate::running::process_running(&[crate::apps::pattern_process(&a.path)]).is_some())
                .map(|a| (a.name.clone(), a.id.clone(), a.path.clone(), brew_cask(a.note.as_ref())));
            (direct, leftover, root().count(), leftovers::command(root()), running)
        };
        if let Some((name, id, path, brew)) = running {
            let root = command.map(|x| (count, x));
            self.open_dialog(Dialog::AppRunning(name, id, path, brew, root), cx);
            return;
        }
        if let Some((name, path)) = {
            let k = self.hub.view();
            k.app.iter().flatten().find(|a| (direct.contains(&a.path) || leftover.contains(&a.path)) && (a.owner_locked || crate::sys::uninstall_needs_privilege(&a.path))).map(|a| (a.name.clone(), a.path.clone()))
        } {
            self.open_dialog(Dialog::NeedsPrivilege(name, path), cx);
            return;
        }
        if !direct.is_empty() {
            (self.root_requested, self.detached, self.cleaning) = (false, direct.clone(), false);
            self.start(|p| p.detach(direct), cx);
        }
        if !leftover.is_empty() {
            self.open_dialog(Dialog::StashLeftover(leftover), cx);
        } else if let Some(x) = command {
            self.open_dialog(Dialog::NeedsRoot(count, x), cx);
        }
    }

    
    pub(in crate::ui) fn tidy_leftover(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let (count, command) = {
            let k = self.hub.view();
            let apps: Vec<&AppEntry> = k.app.iter().flatten().filter(|a| a.leftover && paths.contains(&a.path)).collect();
            let root = || apps.iter().flat_map(|a| a.content_root()).filter(|i| i.method != Method::Not);
            (root().count(), leftovers::command(root()))
        };
        (self.root_requested, self.detached, self.cleaning) = (false, paths.clone(), false);
        self.start(|p| p.detach(paths), cx);
        if let Some(x) = command {
            self.open_dialog(Dialog::NeedsRoot(count, x), cx);
        }
    }

    pub(in crate::ui) fn dialog_leftover(&self, p: &Palette, paths: &[PathBuf]) -> ContentDialog {
        let k = self.hub.view();
        let apps: Vec<&AppEntry> = k.app.iter().flatten().filter(|a| a.leftover && paths.contains(&a.path)).collect();
        let total: u64 = apps.iter().map(|a| a.moving_total()).sum();
        let many: usize = apps.iter().map(|a| a.data.len() + a.review.len() + a.registry.len() + a.content_root().filter(|i| i.method != Method::Not).count()).sum();
        let title = match apps.len() {
            1 => t!("Move {0} leftovers to Stash?", &apps[0].name),
            n => t!("Move leftovers of {0} apps to Stash?", n),
        };
        let desc = t!("{0}, {1} items. Items marked Kept stay where they are.", size_ui(total), many);
        let row = |left: String, right: String, reason: Option<&Text>, yellow: bool| -> AnyElement {
            div().flex_none().py(px(2.)).flex().items_baseline().gap_2()
                .child(div().flex_1().min_w_0().truncate().when(yellow, |d| d.text_color(p.yellow)).child(left))
                .children(reason.map(|s| div().note().flex_none().text_color(p.dim).child(s.to_string())))
                .child(div().flex_none().text_color(p.dim).child(right))
                .into_any_element()
        };
        let detail = div().id("leftover-detail").flex().flex_col().text_sm().children(apps.iter().flat_map(|a| {
            let short = |x: &PathBuf| self.hub.cfg.short(x);
            let mut rows = vec![div().pt_1().font_weight(FontWeight::MEDIUM).child(a.name.clone()).into_any_element()];
            rows.extend(a.data.iter().map(|(x, u)| row(short(x), size_ui(*u), None, false)));
            rows.extend(a.registry.iter().map(|key| row(key.clone(), t!("uninstall entry").to_string(), None, false)));
            rows.extend(a.review.iter().map(|(x, u, s)| row(short(x), t!("Needs review · {0}", size_ui(*u)).to_string(), Some(s), true)));
            rows.extend(a.content_root().filter(|i| i.method != Method::Not).map(|i| {
                let right = if i.size > 0 { t!("needs root · {0}", size_ui(i.size)).to_string() } else { t!("needs root").to_string() };
                row(i.path.clone(), right, Some(&i.kind), false)
            }));
            rows.extend(a.withheld.iter().map(|(x, s)| row(short(x), t!("Kept").to_string(), Some(s), false)));
            rows
        }));
        ContentDialog {
            title,
            desc,
            body: vec![self.scroll_dialog.wrap(p, detail.pr_3()).max_h(px(220.)).into_any_element()],
            button: t!("Move to Stash"),
            cancel: Some(t!("Cancel")),
            danger: false,
        }
    }

    pub(in crate::ui) fn dialog_needs_privilege(&self, _p: &Palette, name: &str, _path: &PathBuf) -> ContentDialog {
        if cfg!(windows) {
            ContentDialog {
                title: t!("{0} needs administrator rights", name),
                desc: t!("Windows needs administrator rights to remove this app. {0} will ask for permission and keep this window open.", crate::channel::NAME),
                body: vec![],
                button: t!("Continue as Administrator"),
                cancel: Some(t!("Cancel")),
                danger: false,
            }
        } else if cfg!(target_os = "macos") {
            ContentDialog {
                title: t!("{0} can only be moved in Finder", name),
                desc: t!("This app is owned by another user. Move it to the Trash in Finder, then come back here to stash its data."),
                body: vec![],
                button: t!("Show in Finder"),
                cancel: Some(t!("Later")),
                danger: false,
            }
        } else {
            ContentDialog {
                title: t!("{0} needs administrator rights", name),
                desc: t!("Togok does not run as root. Remove this app with your package manager, or move it in Files, then come back here to stash its data."),
                body: vec![],
                button: t!("Show in Files"),
                cancel: Some(t!("Later")),
                danger: false,
            }
        }
    }

    pub(in crate::ui) fn dialog_needs_privilege_stash(&self, _p: &Palette, restore: bool) -> ContentDialog {
        ContentDialog {
            title: if restore { t!("Restore needs administrator rights") } else { t!("Delete needs administrator rights") },
            desc: if restore {
                t!("Windows needs administrator rights to put these stashed files back. {0} will ask for permission and keep this window open.", crate::channel::NAME)
            } else {
                t!("Windows needs administrator rights to remove these stashed files. {0} will ask for permission and keep this window open.", crate::channel::NAME)
            },
            body: vec![],
            button: t!("Continue as Administrator"),
            cancel: Some(t!("Cancel")),
            danger: !restore,
        }
    }

    pub(in crate::ui) fn approve_privilege(&mut self, body: serde_json::Value, cx: &mut Context<Self>) {
        if cfg!(windows) {
            let home = self.hub.cfg.home.clone();
            let paths = body.get("paths").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|v| v.as_str().map(PathBuf::from)).collect();
            (self.root_requested, self.detached, self.cleaning) = (false, paths, false);
            let task = cx.background_executor().spawn(async move {
                let job = crate::sys::elevate_job_path(&home);
                if let Some(dir) = job.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                }
                std::fs::write(&job, serde_json::to_vec(&body).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
                crate::sys::run_elevated_job()
            });
            cx.spawn(async move |this, cx| {
                let result = task.await;
                let _ = this.update(cx, |s, cx| {
                    match result {
                        Ok(()) => {
                            s.hub.load_app(true);
                            s.hub.reload();
                        }
                        Err(e) => {
                            s.notification = Some(Text::from(e).into());
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
            return;
        }
        if let Some(path) = body.get("paths").and_then(|v| v.as_array()).and_then(|v| v.first()).and_then(|v| v.as_str()) {
            cx.reveal_path(std::path::Path::new(path));
        }
    }

    pub(in crate::ui) fn dialog_app_running(&self, p: &Palette, name: &str, brew: Option<&str>) -> ContentDialog {
        match brew {
            Some(token) => ContentDialog {
                title: t!("{0} is running", name),
                desc: t!("Quit {0}, then try again. Homebrew has the official uninstaller, and Stash cannot undo what it removes.", name),
                body: vec![self.box_command(p, &format!("brew uninstall --cask {token}"))],
                button: t!("Quit {0}", name),
                cancel: Some(t!("Cancel")),
                danger: false,
            },
            None => ContentDialog {
                title: t!("{0} is running", name),
                desc: t!("Quit {0}, then try again. Moving an app while it is open can leave files behind.", name),
                body: vec![],
                button: t!("Quit {0}", name),
                cancel: Some(t!("Cancel")),
                danger: false,
            },
        }
    }

    
    pub(in crate::ui) fn leftover_suggested(&self) -> HashSet<PathBuf> {
        let k = self.hub.view();
        let shown = k.app.iter().flatten().filter(|a| a.leftover && a.measured && a.can_settled() && self.filter_app.app(a));
        shown.filter(|a| a.warning().next().is_none() && !a.needs_review()).map(|a| a.path.clone()).collect()
    }

    
    pub(in crate::ui) fn bar_app(&self, p: &Palette, cx: &mut Context<Self>) -> Option<Div> {
        let safe = self.leftover_suggested();
        let k = self.hub.view();
        let all: Vec<&AppEntry> = k.app.iter().flatten().filter(|a| self.view_leftover && a.leftover && a.measured && a.can_settled() && self.filter_app.app(a)).collect();
        if all.is_empty() {
            return None;
        }
        let hit: Vec<PathBuf> = all.iter().map(|a| a.path.clone()).filter(|p| self.select_leftover.contains(p)).collect();
        let delete = hit.clone();
        let count = |f: fn(&AppEntry) -> u64| all.iter().filter(|a| self.select_leftover.contains(&a.path)).map(|a| f(a)).sum::<u64>();
        let only_system = !hit.is_empty() && all.iter().filter(|a| self.select_leftover.contains(&a.path)).all(|a| a.data.is_empty() && a.review.is_empty());
        let (u, root) = (count(AppEntry::total), count(AppEntry::size_root));
        drop(k);
        let text = match hit.len() {
            0 => t!("Nothing selected"),
            1 => t!("1 app selected, {0}", size_ui(u)),
            n => t!("{0} apps selected, {1}", n, size_ui(u)),
        };
        let text = if root > 0 { t!("{0} ({1} needs root)", text, size_ui(root)) } else { text };
        let job = self.job();
        let (empty, can) = (!hit.is_empty(), !hit.is_empty() && job.is_none());
        let can_select = empty || !safe.is_empty();
        let bar = components::bar(p, text);
        if job == Some(Job::Detach) {
            return Some(bar.child(self.button_running(p, "leftover-running", aliases(Job::Detach))));
        }
        let label = if only_system { t!("Review command…") } else { t!("Stash") };
        let save = components::numeric(components::button_content(p, "save-leftover", label, p.blue, can), hit.len(), rgba(components::AT_UP_COLOR));
        Some(
            bar
                .child(components::button(p, "select-all", if empty { t!("Select none") } else { t!("Select recommended ({0})", safe.len()) }, can_select).when(can_select, |d| {
                    d.on_click(cx.listener(move |s, _, _, cx| {
                        s.anchor.leftover = None;
                        if empty {
                            for path in &delete { s.select_leftover.remove(path); }
                        } else {
                            s.select_leftover.extend(safe.iter().cloned());
                        }
                        cx.notify();
                    }))
                }))
                .child(save.when(can, |d| d.on_click(cx.listener(move |s, _, _, cx| s.tidy_app(hit.clone(), cx))))),
        )
    }
}

#[cfg(test)]
mod test {
    use super::{AppEntry, for_finder, brew_cask};
    use crate::language::Text;
    use crate::leftovers::{Method, ContentRoot, LeftoverRoot};
    use std::path::PathBuf;

    #[test]
    fn brew_cask_read_from_note() {
        let note: Text = "Installed with Homebrew. Then also run: brew uninstall --cask kopi".to_string().into();
        assert_eq!(brew_cask(Some(&note)).as_deref(), Some("kopi"));
        assert_eq!(brew_cask(None), None);
    }

    #[test]
    fn finder_showing_which_still_exists() {
        let at = |a: &AppEntry| for_finder(a).map(|x| x.display().to_string());
        let data = |x: &str, u| (PathBuf::from(x), u);
        let app = if cfg!(windows) { r"C:\Applications\A.app" } else { "/Applications/A.app" };
        let small = if cfg!(windows) { r"C:\h\kecil" } else { "/h/kecil" };
        let big = if cfg!(windows) { r"C:\h\besar" } else { "/h/besar" };
        let leftover = if cfg!(windows) { r"C:\Library\A" } else { "/Library/A" };
        let mut a = AppEntry { path: app.into(), data: vec![data(small, 1), data(big, 9)], ..Default::default() };
        assert_eq!(at(&a).as_deref(), Some(app));
        a.leftover = true;
        assert_eq!(at(&a).as_deref(), Some(big));
        
        let content = |x: &str| ContentRoot { path: x.into(), kind: "x".to_string().into(), size: 0, method: Method::Move };
        a.data.clear();
        a.root = vec![LeftoverRoot { content: vec![content("com.a (ID)"), content(leftover)], ..Default::default() }];
        assert_eq!(at(&a).as_deref(), Some(leftover));
        a.root.clear();
        assert_eq!(at(&a), None);
    }
}
