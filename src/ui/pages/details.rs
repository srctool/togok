
use super::*;

impl AppWindow {
    pub(in crate::ui) fn detail(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let bar = self.selection_bar(p, cx);
        let k = self.hub.view();
        let mut content: Vec<(&Id, &Item)> = k.items.iter().filter(|(id, i)| self.shown(**id, i)).collect();
        if content.is_empty() && self.screen == Screen::Big && self.filter_file.active() {
            return self.empty_filter(p);
        }
        if content.is_empty() {
            return self.without_outcome(p, &k, cx);
        }
        let part = |i: &Item| (i.level == Level::Note, i.used.is_some(), i.level, i.locked, i.ignored, i.at_risk, i.category == Category::Active);
        if self.screen == Screen::Big {
            self.filter_file.sort_file(&mut content);
        } else {
            content.sort_by_key(|(id, i)| (part(i), std::cmp::Reverse(i.size), **id));
        }
        let order: Arc<[Id]> = content.iter().filter(|(_, i)| i.can()).map(|(id, _)| **id).collect();
        let except = self.hub.cfg.except.list();
        let project = self.project_open().is_some();
        let mut d = div().flex().flex_col();
        if let Some(bar) = bar {
            d = d.child(bar);
        }
        d = d.when(project, |d| d.child(self.recap_project(p, &content)).child(self.reason_git(p, k.allowed_set_folder(), cx)).child(self.command_project(p, cx)));
        let mut level = None;
        for (id, i) in content {
            if level != Some(part(i)) {
                level = Some(part(i));
                let (title, text) = match i.level {
                    _ if i.used.is_some() => (t!("In use, quit the app first"), p.yellow),
                    _ if i.locked => (t!("Blocked by macOS"), p.yellow),
                    _ if i.ignored => (t!("Ignored, not scanned"), p.dim),
                    _ if i.at_risk => (t!("Review local work before removing these projects"), p.error),
                    Level::Safe => (t!("Safe, rebuilt automatically"), p.green),
                    Level::Review if i.category == Category::Active => (t!("In active projects, needs your review"), p.yellow),
                    Level::Review => (t!("Needs your review"), p.yellow),
                    Level::Note if i.category == Category::Active => (t!("In active projects, protected"), p.dim),
                    Level::Note if i.category == Category::Project => (t!("Protected, cannot be selected"), p.dim),
                    Level::Note => (t!("Information only, cannot be selected"), p.dim),
                };
                d = d.child(components::title_part(text, title.to_string()));
            }
            let (id, can, location, highlight) = (*id, i.can(), i.path.clone(), p.highlight);
            let allowed_except = i.level != Level::Note || except.contains(&i.path);
            let checked = if self.chosen.contains(&id) { "✓" } else { "" };
            let desc = if i.last.is_empty() || i.ignored || i.locked { i.reason.to_string() } else { format!("{} ({})", i.reason, i.last) };
            let desc = if project {
                let kind = if i.dependency { t!("Dependencies") } else { t!("Build output") };
                format!("{kind} · {} · {desc}", i.kind)
            } else { desc };
            let folder = self.screen == Screen::Big && i.folder;
            
            let impact = explain([i]).filter(|_| i.level != Level::Note && !i.at_risk && i.category != Category::Big);
            d = d.child(
                div().id(("item", id as usize)).group(ROW).flex().items_center().gap_3().px_3().py(px(6.)).rounded_lg()
                    .menu_path(&location, allowed_except, cx)
                    .when(can, |d| {
                        let order = order.clone();
                        d.cursor_pointer().tab_index(0).hover(move |s| s.bg(highlight)).focus_ring(p, move |s| s.bg(highlight)).on_click(cx.listener(move |s, ev: &ClickEvent, _, cx| {
                            selection::select(&mut s.chosen, &mut s.anchor.item, &order, &id, ev.modifiers());
                            s.selection_changed(cx);
                        }))
                    })
                    .child(div().flex_none().size(px(15.)).when(can, |d| d.child(components::box_(p, checked))))
                    .child(
                        div().flex_1().min_w_0().text_sm().text_color(p.dim)
                            .when(folder, |d| d.child(div().text_color(p.yellow).font_weight(FontWeight::SEMIBOLD).child(t!("Entire folder").to_string())))
                            .child(components::path(p, self.hub.cfg.short(&i.path)))
                            .child(div().note().when(i.at_risk, |d| d.text_color(p.error)).child(desc))
                            .children(impact.map(|(text, at_risk)| {
                                div().debug_selector(move || format!("dampak-{id}")).note().when(at_risk, |d| d.text_color(p.yellow)).child(text.to_string())
                            }))
                            .children(match (&i.used, k.held.get(&id)) {
                                (Some(s), _) => Some((p.yellow, s.clone())),
                                (None, Some(s)) => Some((p.error, t!("Not moved: {0}", s.clone()))),
                                _ => None,
                            }.map(|(color, s)| div().note().text_color(color).child(s.to_string()))),
                    )
                    .when(allowed_except, |d| {
                        d.child(Self::exclude_this(p, ("except", id as usize), self.hub.cfg.short(&i.path), vec![i.path.clone()], &except, cx))
                    })
                    .when(!i.ignored && !i.locked, |d| d.child(components::size(i.size)))
                    .when(i.locked, |d| {
                        let permission = components::button(p, ("permission", id as usize), t!("Allow…"), true);
                        d.child(components::hint(permission, t!("Open Full Disk Access in System Settings")).on_click(cx.listener(|s, _, _, cx| s.open_permission(Permission::Disk, cx))))
                    })
                    .child(components::hint(components::button(p, ("finder", id as usize), t!("Show"), true), t!("Show in Finder")).on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        cx.reveal_path(&location);
                    })),
            );
        }
        d
    }

    pub(in crate::ui) fn bar_item(&self, p: &Palette, cx: &mut Context<Self>) -> Option<Div> {
        let k = self.hub.view();
        if !k.items.iter().any(|(id, i)| self.shown(*id, i) && i.can()) {
            return None;
        }
        let (ids, size): (Vec<Id>, Vec<u64>) = k.items.iter().filter(|(id, i)| self.shown(**id, i) && i.can() && self.chosen.contains(id)).map(|(id, i)| (*id, i.size)).unzip();
        let folder = ids.iter().filter(|id| k.items[id].folder).count();
        let impact = explain(destination_main(ids.iter().map(|id| &k.items[id])));
        drop(k);
        let job = self.job();
        let can = !ids.is_empty() && job.is_none();
        let text = if ids.is_empty() { t!("Nothing selected on this page") } else { t!("{0} selected on this page, {1}", item(ids.len()), size_ui(size.iter().sum())) };
        let text = if self.screen == Screen::Big && folder > 0 {
            t!("Files: {0} · Entire folders: {1} · {2} selected", ids.len() - folder, folder, size_ui(size.iter().sum()))
        } else { text };
        
        let bar = components::bar_impact(p, text, impact);
        if job == Some(Job::Clean) {
            return Some(bar.child(self.button_running(p, "menyimpan", aliases(Job::Clean))));
        }
        Some(bar.child(components::button_stash(p, ids.len(), can).when(can, |d| {
            d.on_click(cx.listener(move |s, _, _, cx| {
                s.done = false;
                let ids = ids.clone();
                s.start(|x| x.clean(ids), cx);
            }))
        })))
    }
}
