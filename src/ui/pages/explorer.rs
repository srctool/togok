use super::*;
use crate::explorer::{self, Volume};

#[derive(Default)]
pub(in crate::ui) struct Explorer {
    pub(in crate::ui) volumes: Vec<Volume>,
    loading: bool,
    stack: Vec<Level>,
    stop: Option<Arc<std::sync::atomic::AtomicBool>>,
}

impl AppWindow {
    pub(in crate::ui) fn open_explorer(&mut self, cx: &mut Context<Self>) {
        match self.explorer.stack.last() {
            None => self.refresh_volumes(cx),
            Some(level) if level.listing.is_none() => self.measure_folder(cx),
            _ => {}
        }
    }

    pub(in crate::ui) fn refresh_volumes(&mut self, cx: &mut Context<Self>) {
        if self.explorer.loading {
            return;
        }
        self.explorer.loading = true;
        let task = cx.background_executor().spawn(async { explorer::volumes() });
        cx.spawn(async move |this, cx| {
            let volumes = task.await;
            let _ = this.update(cx, |s, cx| {
                s.explorer.volumes = volumes;
                s.explorer.loading = false;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(in crate::ui) fn explorer(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        if let Some(level) = self.explorer.stack.last() {
            return self.folder_view(p, level, cx);
        }
        let loading = self.explorer.loading;
        let mut list = div().flex().flex_col().gap_2().px_3().text_sm().child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .note()
                        .text_color(p.dim)
                        .child(t!("Local volumes can share space. Their capacities don’t add up.").to_string()),
                )
                .child(
                    components::button(
                        p,
                        "refresh-volumes",
                        if loading { t!("Refreshing…") } else { t!("Refresh") },
                        !loading,
                    )
                    .when(!loading, |d| d.on_click(cx.listener(|s, _, _, cx| s.refresh_volumes(cx)))),
                ),
        );
        if !loading && self.explorer.volumes.is_empty() {
            return list.child(components::empty(p, t!("No local volumes found. Connect a disk and refresh.")));
        }
        for (i, v) in self.explorer.volumes.iter().enumerate() {
            let kind = match v.internal {
                Some(true) => t!("Internal"),
                Some(false) => t!("External"),
                None => t!("Local"),
            };
            let ratio = v.used() as f32 / v.total.max(1) as f32;
            let label = if v.total == 0 {
                t!("Capacity unavailable")
            } else {
                t!("{0} used · {1} available · {2} total", size_ui(v.used()), size_ui(v.available), size_ui(v.total))
            };
            let (path, label_volume) = (v.path.clone(), v.name.clone());
            list = list.child(
                div()
                    .id(("volume", i))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_3()
                    .rounded_lg()
                    .bg(p.card)
                    .tab_index(0)
                    .cursor_pointer()
                    .on_click(cx.listener(move |s, _, _, cx| s.explore(path.clone(), label_volume.clone(), cx)))
                    .border_1()
                    .border_color(p.line)
                    .menu_path(&v.path, false, cx)
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .items_center()
                            .child(svg().path("explorer").size(px(18.)).text_color(p.accent))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(v.name.clone()),
                            )
                            .child(components::status(p.accent, kind))
                            .child(components::arrow(p, false)),
                    )
                    .child(components::track(p, ratio, if ratio > 0.9 { p.yellow } else { p.blue }))
                    .child(div().note().text_color(p.dim).child(label.to_string())),
            );
        }
        list
    }
}

struct Level {
    path: PathBuf,
    label: String,
    listing: Option<Result<explorer::Listing, String>>,
    selected: usize,
    limit: usize,
    offset: Point<Pixels>,
}

impl Explorer {
    pub(in crate::ui) fn depth(&self) -> usize {
        self.stack.len()
    }

    pub(in crate::ui) fn selected(&self) -> Option<&explorer::Entry> {
        let level = self.stack.last()?;
        level.listing.as_ref()?.as_ref().ok()?.entries.get(level.selected)
    }

    pub(in crate::ui) fn cancel(&mut self) {
        if let Some(stop) = self.stop.take() {
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }
}

impl Drop for Explorer {
    fn drop(&mut self) {
        self.cancel();
    }
}

impl AppWindow {
    fn explore(&mut self, path: PathBuf, label: String, cx: &mut Context<Self>) {
        if let Some(level) = self.explorer.stack.last_mut() {
            level.offset = self.scroll.position();
        }
        self.scroll.to_up();
        self.explorer.stack.push(Level {
            path,
            label,
            listing: None,
            selected: 0,
            limit: 100,
            offset: Point::default(),
        });
        self.measure_folder(cx);
    }

    pub(in crate::ui) fn measure_folder(&mut self, cx: &mut Context<Self>) {
        self.explorer.cancel();
        let Some(level) = self.explorer.stack.last_mut() else { return };
        level.listing = None;
        level.selected = 0;
        let path = level.path.clone();
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.explorer.stop = Some(stop.clone());
        let signal = stop.clone();
        let task = cx.background_executor().spawn(async move { explorer::inspect(&path, &signal) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |s, cx| {
                if !s.explorer.stop.as_ref().is_some_and(|current| Arc::ptr_eq(current, &stop)) {
                    return;
                }
                s.explorer.stop = None;
                if let Some(level) = s.explorer.stack.last_mut() {
                    level.listing = Some(result.map_err(|e| e.to_string()));
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(in crate::ui) fn explorer_back(&mut self, depth: usize, cx: &mut Context<Self>) {
        self.explorer.cancel();
        self.explorer.stack.truncate(depth);
        if let Some(level) = self.explorer.stack.last() {
            self.scroll.restore(level.offset);
        } else {
            self.scroll.to_up();
            self.refresh_volumes(cx);
        }
        cx.notify();
    }

    fn pick_entry(&mut self, i: usize, open: bool, cx: &mut Context<Self>) {
        let Some(level) = self.explorer.stack.last_mut() else { return };
        let Some(Ok(list)) = &level.listing else { return };
        let Some(entry) = list.entries.get(i) else { return };
        level.selected = i;
        if open && entry.directory {
            let path = entry.path.clone();
            self.explore(path.clone(), name(&path), cx);
        }
        cx.notify();
    }

    fn folder_view(&self, p: &Palette, level: &Level, cx: &mut Context<Self>) -> Div {
        let depth = self.explorer.stack.len();
        let mut crumbs = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .items_center()
            .child(
                components::button(p, "explorer-back", t!("Back"), true)
                    .debug_selector(|| "explorer-back".into())
                    .on_click(cx.listener(move |s, _, _, cx| s.explorer_back(depth - 1, cx))),
            )
            .child(
                components::link(p, "disks", t!("Disks")).on_click(cx.listener(|s, _, _, cx| s.explorer_back(0, cx))),
            );
        for (i, dir) in self.explorer.stack.iter().enumerate() {
            crumbs = crumbs.child(div().text_color(p.dim).child("›")).child(
                components::link(p, ("crumb", i), dir.label.clone())
                    .max_w(px(155.))
                    .truncate()
                    .debug_selector(|| format!("crumb-{i}"))
                    .when(i + 1 == depth, |b| b.text_color(p.text).font_weight(FontWeight::SEMIBOLD))
                    .when(i + 1 < depth, |b| b.on_click(cx.listener(move |s, _, _, cx| s.explorer_back(i + 1, cx)))),
            );
        }
        let mut page = div().flex().flex_col().px_3().text_sm().gap_2().child(crumbs);
        let Some(result) = &level.listing else {
            return page.child(self.progress(p, "measuring", t!("Measuring folders…")));
        };
        page = page.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div().flex_1().min_w_0().truncate().note().text_color(p.dim).child(self.hub.cfg.short(&level.path)),
                )
                .child(
                    components::button(p, "recount", t!("Refresh"), true)
                        .on_click(cx.listener(|s, _, _, cx| s.measure_folder(cx))),
                ),
        );
        let list = match result {
            Ok(list) => list,
            Err(error) => {
                return page.child(components::state(p, "explorer", t!("Can’t read this folder"), error.clone().into()));
            }
        };
        if list.missing > 0 {
            page = page.child(div().note().text_color(p.yellow).child(
                t!("Partial results · {0} unreadable or skipped. Sizes cover readable files on this volume only. Links aren’t followed.", item(list.missing)).to_string()));
        }
        let Some(selected) = self.explorer.selected() else {
            return page.child(components::empty(p, t!("No items found.")));
        };
        let total = list.physical as f64;
        let colors = [p.accent, p.green, p.yellow, rgb(0xa178df), rgb(0x42a3c7), rgb(0xe07c72)];
        let mut chart = div().flex().w_full().h(px(30.)).rounded_md().overflow_hidden().bg(p.line);
        for (i, e) in list.entries.iter().take(6).enumerate().filter(|(_, e)| e.bytes > e.shared) {
            let segment = div()
                .id(("segment", i))
                .h_full()
                .w(relative(((e.bytes - e.shared) as f64 / total) as f32))
                .bg(colors[i])
                .border_1()
                .border_color(p.card)
                .cursor_pointer()
                .tab_index(0)
                .debug_selector(|| format!("segment-{i}"))
                .when(i != level.selected, |d| d.opacity(0.62))
                .hover(|s| s.opacity(1.))
                .focus_ring(p, |s| s.opacity(1.))
                .on_click(cx.listener(move |s, _, _, cx| s.pick_entry(i, false, cx)));
            chart = chart.child(components::hint(segment, t!("{0} · {1}", name(&e.path), size_ui(e.bytes - e.shared))));
        }
        page = page.child(div().note().text_color(p.dim)
                .child(t!("{0} allocated to files · Gray includes shared blocks and smaller items.", size_ui(list.physical)).to_string()))
            .child(chart)
            .child(div().flex().items_center().gap_2()
                .child(div().flex_1().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(name(&selected.path)))

                .when(!selected.directory && !selected.skipped && !selected.unavailable, |d| {
                    let path = selected.path.clone();
                    d.child(components::button(p, "quick-look", t!("Preview"), true)
                        .on_click(cx.listener(move |s, _, _, cx| s.preview(path.clone(), cx))))
                })
                .when(selected.directory, |d| {
                    let index = level.selected;
                    d.child(components::button(p, "open-folder", t!("Open Folder"), true)
                        .debug_selector(|| "open-folder".into()).on_click(cx.listener(move |s, _, _, cx| s.pick_entry(index, true, cx))))
                }))
            .when(!selected.skipped && !selected.unavailable, |d| d.child(div().flex().gap_4().children([
                (t!("Logical Size"), selected.logical),
                (t!("On Disk"), selected.bytes),
                (t!("Estimated Reclaimable"), selected.reclaimable),
            ].map(|(label, bytes)| div().flex_1()
                .child(div().note().text_color(p.dim).child(label.to_string()))
                .child(div().font_weight(FontWeight::MEDIUM).child(size_ui(bytes)))))))
            .child(div().note().text_color(p.dim).child(t!("Hard links outside this item keep their blocks. APFS clones and snapshots can reduce the space freed.").to_string()));
        for (i, entry) in list.entries.iter().take(level.limit).enumerate() {
            page = page.child(
                components::row_thin(p, ("explore-item", i))
                    .menu_path(&entry.path, false, cx)
                    .when(i == level.selected, |d| d.bg(p.path_set))
                    .on_click(cx.listener(move |s, e: &ClickEvent, _, cx| s.pick_entry(i, e.click_count() > 1, cx)))
                    .child(div().size(px(9.)).rounded_sm().bg(colors.get(i).copied().unwrap_or(p.line)))
                    .child(div().flex_1().min_w_0().truncate().child(name(&entry.path)))
                    .when(entry.missing > 0, |d| {
                        d.child(components::status(
                            p.yellow,
                            if entry.unavailable {
                                t!("Can’t read")
                            } else if entry.skipped {
                                t!("Skipped")
                            } else {
                                t!("Partial")
                            },
                        ))
                    })
                    .when(!entry.unavailable && !entry.skipped, |d| d.child(components::size(entry.bytes)))
                    .child(div().w(px(16.)).when(entry.directory, |d| {
                        d.child(components::link(p, ("enter", i), "›").on_click(cx.listener(move |s, _, _, cx| {
                            cx.stop_propagation();
                            s.pick_entry(i, true, cx);
                        })))
                    })),
            );
        }
        page.when(list.entries.len() > level.limit, |d| {
            d.child(components::button(p, "more-entries", t!("Show More"), true).on_click(cx.listener(
                |s, _, _, cx| {
                    if let Some(level) = s.explorer.stack.last_mut() {
                        level.limit += 100;
                    }
                    cx.notify();
                },
            )))
        })
    }
}
