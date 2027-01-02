
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OutcomeScan {
    Pending, Running, Failed, Empty, Used, Limited, Found,
}

fn condition(k: &State) -> OutcomeScan {
    if k.scan() { return OutcomeScan::Running; }
    if !k.already_scan {
        return if matches!(&k.outcome, Some((Job::Scan, h)) if h.failed.is_some()) {
            OutcomeScan::Failed
        } else { OutcomeScan::Pending };
    }
    let mut outcome = OutcomeScan::Empty;
    for i in k.items.values().filter(|i| cluster(i).is_some() && !i.ignored) {
        if i.locked { return OutcomeScan::Limited; }
        if i.can() { outcome = OutcomeScan::Found; }
        else if i.used.is_some() && outcome == OutcomeScan::Empty { outcome = OutcomeScan::Used; }
    }
    outcome
}

impl AppWindow {
    pub(in crate::ui) fn main(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let k = self.hub.view();
        let (job, already) = (k.job.as_ref().map(|k| k.0), k.already_scan);
        let busy = job.is_some();
        let status = condition(&k);
        let outcome = k.outcome.as_ref().filter(|(j, _)| self.done && *j == Job::Clean).map(|(_, h)| h.clone());
        let row = self.row_cluster(p, &k, cx);
        let info: u64 = k.items.values().filter(|i| i.category == Category::Note).map(|i| i.size).sum();
        let limited = k.items.values().any(|i| i.locked && !i.ignored);
        let took = k.scan_took;
        drop(k);
        let ignore = self.hub.cfg.except.list().len();
        let light = p.text;
        let link = |id: &'static str, text: Text| {
            div().id(id).flex_none().px_3().py_1().rounded_lg().text_size(px(12.)).text_color(p.dim).cursor_pointer().tab_index(0)
                .hover(move |s| s.text_color(light)).focus_ring(p, move |s| s.text_color(light)).child(format!("{text}  ›"))
        };

        let below = div().flex_none().max_w(px(220.)).text_center().text_size(px(12.)).text_color(p.dim);
        let below = match outcome {
            Some(h) if !busy => {
                let text = if h.count > 0 && h.failed.is_none() && h.via.is_empty() && h.failed_items.is_empty() {
                    t!("Ready to restore or delete.").to_string()
                } else {
                    title_outcome(Job::Clean, &h).unwrap_or_default()
                };
                below.child(text).children(detail(p, &h))
            }
            _ => match status {
                OutcomeScan::Pending => below.child(t!("Choose Start scan to check your Mac. Your files stay in place.").to_string()),
                OutcomeScan::Running => below.child(t!("Results appear as folders are checked. You can review them while the scan runs.").to_string()),
                OutcomeScan::Failed => below.child(t!("Results may be incomplete. Start a new scan to try again.").to_string()),
                OutcomeScan::Empty => below.child(t!("No cleanup items found in the folders scanned.").to_string())
                    .child(components::link(p, "view-big", t!("Explore big files"))
                        .on_click(cx.listener(|s, _, _, cx| s.open(Screen::Big, cx)))),
                OutcomeScan::Used => below.child(t!("Quit the apps using these files, then scan again.").to_string()),
                OutcomeScan::Limited | OutcomeScan::Found => below.child(t!("Stash is reversible. Only deletion frees disk space.").to_string()),
            },
        };
        let below = below.when_some(took.filter(|_| !busy && (already || status == OutcomeScan::Failed)), |d, took| {
            let text = if status == OutcomeScan::Failed {
                t!("Scan stopped after {0}", duration_ui(took))
            } else {
                t!("Scan finished in {0}", duration_ui(took))
            };
            d.child(div().id("scan-duration").debug_selector(|| "scan-duration".into()).child(text.to_string()))
        });

        let os = crate::sys::os_name();
        let access = if limited {
            t!("Limited access")
        } else if crate::sys::privileged() {
            t!("Administrator")
        } else {
            t!("Standard user")
        };
        div().flex_1().min_h_0().flex().flex_col().px_6().pb_5()
            .child(div().flex_none().flex().items_center().gap_2().pb_2().note().text_color(p.dim)
                .child(t!("{0} · {1}", os, access).to_string()))
            .child(self.filter_junk_row(p, cx))
            .children(self.selection_bar(p, cx))
            .child(div().flex_1().min_h_0().flex().items_center().gap_8()
            .child(div().id("result-main").flex_none().w(px(225.)).max_h_full().overflow_y_scroll().flex().flex_col().items_center().gap_4().child(self.ring(p, status)).child(below))
            .child(
                self.scroll.wrap(p, div().id("list").flex().flex_col().gap_1()
                    .children(row)
                    .when(status == OutcomeScan::Limited, |d| {
                        d.child(div().mx_3().mt_2().pt_2().border_t_1().border_color(p.line)
                            .flex().items_center().gap_2()
                            .child(div().flex_1().min_w_0().note().text_color(p.dim)
                                .child(div().text_color(p.yellow).font_weight(FontWeight::MEDIUM).child(t!("Limited access").to_string()))
                                .child(t!("Blocked folders are skipped. {0} scans again when you return.", crate::channel::NAME).to_string()))
                            .child(components::button(p, "permission-main", t!("Full Disk Access…"), true)
                                .on_click(cx.listener(|s, _, _, cx| s.open_permission(Permission::Disk, cx)))))
                    })
                    .when(info > 0 && already, |d| {
                        d.child(link("info", t!("{0} more is managed by its own apps", size_ui(info))).mt_2().on_click(cx.listener(|s, _, _, cx| s.open(Screen::Info, cx))))
                    })
                    .when(ignore > 0, |d| {
                        let text = if ignore == 1 { t!("1 excluded") } else { t!("{0} excluded", ignore) };
                        d.child(link("abai", text).on_click(cx.listener(|s, _, _, cx| s.open(Screen::Settings, cx))))
                    })
                    .when(self.filter_junk == JunkFilter::Bloat, |d| {
                        d.child(link("bloat", t!("Open storage bloat notes")).on_click(cx.listener(|s, _, _, cx| s.open(Screen::Info, cx))))
                    })).flex_1().min_w_0().max_h_full(),
            ))
    }

    fn filter_junk_row(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let mut row = div().flex_none().flex().flex_wrap().gap_1().pb_2();
        for (n, filter) in JunkFilter::ALL.into_iter().enumerate() {
            let active = self.filter_junk == filter;
            row = row.child(
                div().id(("junk-filter", n)).px_2().py_1().rounded_md().text_size(px(12.))
                    .cursor_pointer().tab_index(0)
                    .when(active, |d| d.bg(p.highlight).font_weight(FontWeight::MEDIUM))
                    .text_color(if active { p.text } else { p.dim })
                    .hover({
                        let highlight = p.highlight;
                        move |s| s.bg(highlight)
                    })
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.filter_junk = filter;
                        cx.notify();
                    }))
                    .child(filter.title().to_string()),
            );
        }
        row
    }

    pub(in crate::ui) fn bar_main(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let k = self.hub.view();
        let job = k.job.as_ref().map(|x| x.0);
        if self.done && job.is_none() && let Some((Job::Clean, h)) = &k.outcome {
            let text = if h.count > 0 {
                t!("{0} moved to Stash · {1}", item(h.count), size_ui(h.size))
            } else {
                t!("Nothing was changed.")
            };
            return components::bar(p, text)
                .when(h.count > 0, |d| {
                    d.child(components::button(p, "history", t!("History"), true).on_click(cx.listener(|s, _, _, cx| {
                        s.filter_history = Default::default();
                        let n = s.hub.view().history.len();
                        s.open(if n > 0 { Screen::Operation(n - 1) } else { Screen::History }, cx);
                    })))
                    .child(components::button(p, "view-stash", t!("Open Stash"), true)
                        .on_click(cx.listener(|s, _, _, cx| s.open(Screen::Quarantine, cx))))
                })
                .child(components::button(p, "selesai", t!("Done"), true).on_click(cx.listener(|s, _, _, cx| {
                    s.done = false;
                    cx.notify();
                })));
        }
        drop(k);
        let n = self.count_selection;
        let (text, can) = summary_selection(n, self.selected.iter().sum(), job);
        let bar = components::bar_impact(p, text, self.impact_selection.clone());
        if job == Some(Job::Clean) {
            return bar.child(self.button_running(p, "menyimpan", aliases(Job::Clean)));
        }
        bar.child(components::button_stash(p, n, can).when(can, |d| {
            d.on_click(cx.listener(|s, _, _, cx| {
                
                let ids = {
                    let k = s.hub.view();
                    s.chosen.iter().copied().filter(|id| k.items.get(id).is_some_and(|i| cluster(i).is_some() && i.can())).collect()
                };
                (s.done, s.highlighted) = (true, None);
                s.start(|x| x.clean(ids), cx);
            }))
        }))
    }

    fn ring(&self, p: &Palette, status: OutcomeScan) -> AnyElement {
        let k = self.hub.view();
        let busy = k.job.as_ref().map(|(j, s)| (*j, s.clone()));
        let outcome = k.outcome.as_ref().filter(|(j, _)| self.done && *j == Job::Clean).map(|(_, h)| (h.count, h.size));
        let partial = k.outcome.as_ref().is_some_and(|(_, h)| !h.via.is_empty() || !h.failed_items.is_empty() || h.failed.is_some());
        let done = if partial { p.yellow } else { p.green };
        drop(k);
        let selected = self.selected;
        let highlighted = self.highlighted.filter(|&g| selected[g] > 0);
        let total: u64 = selected.iter().sum();
        
        let first = !self.position.contains_key(&Screen::Main.number());
        let (path_set, blue) = (p.path_set, p.blue);

        let image = div().absolute().inset_0();
        let image = if busy.is_some() {
            self.repeated("putar", Duration::from_millis(1400), image, move |d, t| d.child(components::ring(vec![(t, t + 0.22, blue, 8.)], path_set, 8.)))
        } else if outcome.is_some_and(|h| h.0 > 0) {
            motion::moving("selesai", Some([0.]), [1.], motion::CALM, move |[t]| image.child(components::ring(vec![(0., t, done, 8.)], path_set, 8.))).into_any_element()
        } else {
            
            let size: [f32; N + 1] = std::array::from_fn(|i| if i < N { selected[i] as f32 } else if total > 0 { 1. } else { 0. });
            let highlight: [f32; N] = std::array::from_fn(|i| if highlighted == Some(i) { 1. } else { 0. });
            motion::moving("cincin", first.then_some([0.; N + 1]), size, motion::CALM, move |size| {
                motion::moving("sorot", None, highlight, motion::FAST, move |highlight| image.child(components::ring(arc_cluster(&size, &highlight), path_set, 8.)))
            })
            .into_any_element()
        };

        let big = |s: String| div().text_size(px(25.)).line_height(px(30.)).font_weight(FontWeight::BOLD).child(s);
        
        let number = big(size_ui(total));
        let desc = |s: String| div().max_w(px(130.)).text_center().note().text_color(p.dim).child(s);
        let center = div().absolute().inset_0().flex().flex_col().items_center().justify_center().gap_1();
        let center = match (&busy, outcome) {
            (Some((Job::Scan, s)), ..) => center
                .when(total > 0, |d| d.child(number))
                .child(desc(s.to_string())),
            (Some((_, s)), ..) => center.child(desc(s.to_string())),
            (None, Some((n, u))) if n > 0 => center.child(big(size_ui(u))).child(desc(t!("{0} moved to Stash", item(n)).to_string())),
            _ if self.count_selection == 0 => {
                let title = match status {
                    OutcomeScan::Pending => t!("Ready to scan"),
                    OutcomeScan::Failed => t!("Scan interrupted"),
                    OutcomeScan::Empty => t!("No items found"),
                    OutcomeScan::Used => t!("Items in use"),
                    OutcomeScan::Limited => t!("Limited access"),
                    _ => t!("Nothing selected"),
                };
                center.child(div().text_sm().font_weight(FontWeight::MEDIUM).child(title.to_string()))
            }
            _ => {
                let center = center.child(desc(t!("Selection by size").to_string())).child(number);
                if let Some(g) = highlighted {
                    center.child(div().flex().items_center().gap_1()
                        .child(div().flex_none().size(px(7.)).rounded_full().bg(rgb(CLUSTER[g].color)))
                        .child(desc(format!("{} · {}", CLUSTER[g].title(), portion(selected[g], total)))))
                } else {
                    center.child(desc(item(self.count_selection).to_string()))
                }
            }
        };
        div().relative().flex_none().size(px(180.)).child(image).child(center).into_any_element()
    }

    pub(in crate::ui) fn row_cluster(&self, p: &Palette, k: &State, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let scan = k.scan();
        let size_selection = self.selected.iter().sum();
        let composition = k.job.is_none() && !(self.done && matches!(&k.outcome, Some((Job::Clean, h)) if h.count > 0));
        let mut outcome = Vec::new();
        for (g, cluster) in CLUSTER.iter().enumerate() {
            if !self.filter_junk.shows(g) {
                continue;
            }
            let at_cluster = || k.items.iter().filter(move |(_, i)| self::cluster(i) == Some(g));
            let content: Vec<(&Id, &Item)> = at_cluster().filter(|(_, i)| i.can()).collect();
            let used = at_cluster().filter(|(_, i)| i.used.is_some()).count();
            let total: u64 = content.iter().map(|(_, i)| i.size).sum();
            let n = content.iter().filter(|(id, _)| self.chosen.contains(id)).count();
            let locked = at_cluster().filter(|(_, i)| i.locked).count();
            let safe = content.iter().filter(|(_, i)| i.level == Level::Safe).count();
            let exists = !content.is_empty() || used > 0 || locked > 0;
            let mut desc = status_cluster(cluster, content.len(), n, safe, used, locked, k.already_scan);
            let checked: u64 = content.iter().filter(|(id, _)| self.chosen.contains(id)).map(|(_, i)| i.size).sum();
            if checked > self.selected[g] {
                desc.push_str(&t!(" · {0} included elsewhere", size_ui(checked - self.selected[g])).to_string());
            }
            let (color, highlight) = (rgb(cluster.color), p.highlight);
            let target = if g == DEVELOPER { Screen::Developer } else { Screen::Detail(g) };
            let mark = if n == 0 { "" } else if n == content.len() { "✓" } else { "-" };
            let row = div().id(("group", g)).flex_none().flex().items_center().gap_3().px_3().py(px(6.)).rounded_lg()
                .when(!exists, |d| d.opacity(0.5))
                .when(exists, |d| {
                    d.cursor_pointer().tab_index(0).hover(move |s| s.bg(highlight)).focus_ring(p, move |s| s.bg(highlight))
                        .on_hover(cx.listener(move |s, enter: &bool, _, cx| {
                            s.highlighted = if *enter { Some(g) } else { s.highlighted.filter(|x| *x != g) };
                            cx.notify();
                        }))
                        .on_click(cx.listener(move |s, _, _, cx| s.open(target, cx)))
                })
                .child(
                    div().id(("checkbox", g)).p_1()
                    .when(n > 0 || safe > 0, |d| d.child(components::box_(p, mark)))
                    .when(n == 0 && safe == 0, |d| d.child(div().size(px(15.)).flex().items_center().justify_center()
                        .child(div().size(px(7.)).rounded_full().bg(if exists { p.dim } else { p.path_set }))))
                    .when(n > 0 || safe > 0, |d| d.tab_index(0).focus_ring(p, move |s| s.bg(highlight))).when(n > 0 || safe > 0, |d| {
                        d.on_click(cx.listener(move |s, _, _, cx| {
                            cx.stop_propagation();
                            s.checkmark(|_, i| self::cluster(i) == Some(g), target, cx);
                        }))
                    }),
                )
                .child(
                    div().flex_1().min_w_0()
                        .child(div().font_weight(FontWeight::MEDIUM).child(cluster.title().to_string()))
                        .child(div().note().text_color(if locked > 0 { p.yellow } else { p.dim }).child(desc)),
                )
                .when(!exists && scan, |d| d.child(self.size_followup(p, ("group-followup", g))))
                .when(exists, |d| d.when(total > 0, |d| d.child(div().flex_none().flex().flex_col().items_end()
                    .child(div().flex().items_center().gap_1()
                        .when(composition && self.selected[g] > 0, |d| {
                            d.child(div().note().text_color(p.dim).child(portion(self.selected[g], size_selection)))
                                .child(div().size(px(7.)).rounded_full().bg(color))
                        })
                        .child(components::size(self.selected[g])))
                    .child(div().note().text_color(p.dim).child(t!("of {0}", size_ui(total)).to_string())))).child(components::arrow(p, false)));
            outcome.push(row.into_any_element());
        }
        outcome
    }
}


fn portion(size: u64, total: u64) -> String {
    if size == 0 { return "0%".into(); }
    if size == total { return "100%".into(); }
    let percent = 100. * size as f64 / total as f64;
    if percent < 1. { "<1%".into() } else if percent > 99. { ">99%".into() } else { format!("{percent:.0}%") }
}



fn arc_cluster(size: &[f32; N + 1], highlight: &[f32; N]) -> Vec<(f32, f32, Rgba, f32)> {
    let total = size[..N].iter().sum::<f32>().max(1.);
    let exists = (0..N).filter(|&i| size[i] > 0.).map(|i| highlight[i]).sum::<f32>().min(1.);
    let mut cursor = 0.;
    (0..N).filter(|i| size[*i] > 0.).map(|i| {
        let start = cursor;
        cursor += size[i] / total * size[N];
        (start, cursor, Rgba { a: 1. - 0.67 * (exists - highlight[i]).max(0.), ..rgb(CLUSTER[i].color) }, 8. + 3. * highlight[i])
    }).collect()
}

fn status_cluster(cluster: &Cluster, count: usize, n: usize, safe: usize, used: usize, locked: usize, done: bool) -> String {
    let mut part = Vec::new();
    if n > 0 {
        part.push(t!("{0} of {1} selected", n, item(count)));
    } else if safe > 0 {
        part.push(t!("0 selected · {0} safe to select", safe));
    } else if count > 0 {
        part.push(t!("Review {0}", item(count)));
    }
    if used > 0 { part.push(t!("{0} in use", used)); }
    if locked > 0 { part.push(t!("{0} blocked by macOS", locked)); }
    if part.is_empty() {
        return if done { t!("Nothing to clean") } else { Text::key(cluster.desc, vec![]) }.to_string();
    }
    Text::merge(part, " · ").to_string()
}

fn summary_selection(n: usize, size: u64, job: Option<Job>) -> (Text, bool) {
    match job {
        Some(j) if j != Job::Clean => (aliases(j), false),
        _ if n == 0 => (t!("Nothing selected"), false),
        _ => (t!("{0} selected · {1}", item(n), size_ui(size)), job.is_none()),
    }
}

#[cfg(test)]
mod tests {
    use super::{OutcomeScan, condition, State, Item, Category, Level, t, CLUSTER, Job, N, arc_cluster, portion, rgb, summary_selection, status_cluster, size_ui};

    #[test]
    fn outcome_empty_only_after_scan_done() {
        let mut k = State::default();
        assert_eq!(condition(&k), OutcomeScan::Pending);
        k.job = Some((Job::Scan, t!("Scanning…")));
        assert_eq!(condition(&k), OutcomeScan::Running);
        k.job = None;
        k.outcome = Some((Job::Scan, crate::state::Outcome { failed: Some(t!("Interrupted")), ..Default::default() }));
        assert_eq!(condition(&k), OutcomeScan::Failed);
        k.outcome = None;
        k.already_scan = true;
        assert_eq!(condition(&k), OutcomeScan::Empty);
        let mut i = Item::new(Category::Cache, "/demo/cache".into(), Level::Safe, "");
        i.used = Some(t!("In use"));
        k.items.insert(1, i.clone());
        assert_eq!(condition(&k), OutcomeScan::Used);
        i.used = None;
        k.items.insert(2, i.clone());
        assert_eq!(condition(&k), OutcomeScan::Found);
        i.locked = true;
        i.level = Level::Note;
        k.items.insert(3, i);
        assert_eq!(condition(&k), OutcomeScan::Limited);
        k.items.get_mut(&3).unwrap().ignored = true;
        assert_eq!(condition(&k), OutcomeScan::Found);
    }

    #[test]
    fn legend_and_arc_following_size_selection() {
        let mut size = [0.; N + 1];
        let mut highlight = [0.; N];
        assert!(arc_cluster(&size, &highlight).is_empty());
        size[0] = 75.;
        size[2] = 25.;
        size[N] = 1.;
        highlight[1] = 1.;
        let normal = arc_cluster(&size, &highlight);
        assert_eq!(normal.len(), 2);
        assert_eq!(normal[0], (0., 0.75, rgb(CLUSTER[0].color), 8.));
        assert_eq!(normal[1], (0.75, 1., rgb(CLUSTER[2].color), 8.));
        highlight[1] = 0.;
        highlight[2] = 1.;
        let active = arc_cluster(&size, &highlight);
        assert!(active[0].2.a < active[1].2.a);
        assert_eq!(active[1], (0.75, 1., rgb(CLUSTER[2].color), 11.));
        assert_eq!(portion(25, 100), "25%");
        assert_eq!(portion(1, 1000), "<1%");
        assert_eq!(portion(999, 1000), ">99%");
        assert_eq!(portion(1, 1), "100%");
    }

    #[test]
    fn bar_following_selection_and_work() {
        let (text, active) = summary_selection(2, 1 << 30, None);
        assert!(active);
        assert_eq!(text.to_string(), format!("2 items selected · {}", size_ui(1 << 30)));
        for job in [Job::Scan, Job::Clean] {
            assert!(!summary_selection(2, 1 << 30, Some(job)).1);
        }
        let (text, active) = summary_selection(0, 0, None);
        assert!(!active);
        assert_eq!(text.to_string(), "Nothing selected");
    }

    #[test]
    fn status_not_hiding_obstacle() {
        assert_eq!(status_cluster(&CLUSTER[0], 0, 0, 0, 0, 2, true), "2 blocked by macOS");
        let s = status_cluster(&CLUSTER[0], 2, 0, 1, 3, 1, true);
        assert!(s.contains("safe to select") && s.contains("in use") && s.contains("blocked"));
    }
}
