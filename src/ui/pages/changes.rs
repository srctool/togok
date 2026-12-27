use super::*;
use crate::measurements::{comparable, growth};

impl AppWindow {
    pub(in crate::ui) fn changes(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let k = self.hub.view();
        let scans = &k.measurements;
        let mut page = div().px_3().flex().flex_col().gap_2().text_sm()
            .child(div().note().text_color(p.dim)
                .child(t!("Compare completed scans with the same settings, locations, and recorded access. Sizes reflect detected items only.").to_string()));
        let newer: Vec<_> = (0..scans.len()).rev().filter(|i| !comparable(scans, *i).is_empty()).collect();
        let Some(&latest) = newer.first() else {
            return page
                .child(components::state(
                    p,
                    "history",
                    t!("No matching scans yet"),
                    t!("Save at least two scans with the same coverage. Check Scan History in Settings."),
                ))
                .child(
                    components::button(p, "manage-scans", t!("Settings"), true)
                        .on_click(cx.listener(|s, _, _, cx| s.open(Screen::Settings, cx))),
                );
        };
        let end = self.compare_end.filter(|i| newer.contains(i)).unwrap_or(latest);
        let older = comparable(scans, end);
        let start = self.compare_start.filter(|i| older.contains(i)).unwrap_or(older[0]);
        for (id, label, options, index) in [(0usize, t!("From"), older, start), (1, t!("To"), newer, end)] {
            let pos = options.iter().position(|i| *i == index).unwrap();
            let mut picker = div()
                .flex()
                .items_center()
                .gap_2()
                .child(div().w(px(50.)).text_color(p.dim).child(label.to_string()))
                .child(div().flex_1().child(t!("Scan {0} · {1}", index + 1, time(scans[index].time)).to_string()));
            for (n, (text, target)) in
                [(t!("Earlier"), options.get(pos + 1)), (t!("Later"), pos.checked_sub(1).and_then(|n| options.get(n)))]
                    .into_iter()
                    .enumerate()
            {
                picker = picker.child(
                    components::button(p, ("compare", id * 2 + n), text, target.is_some())
                        .debug_selector(|| format!("compare-{id}-{n}"))
                        .when_some(target.copied(), |d, i| {
                            d.on_click(cx.listener(move |s, _, _, cx| {
                                if id == 0 {
                                    s.compare_start = Some(i);
                                } else {
                                    s.compare_end = Some(i);
                                    s.compare_start = None;
                                }
                                cx.notify();
                            }))
                        }),
                );
            }
            page = page.child(picker);
        }
        let (a, b) = (&scans[start], &scans[end]);
        let section = |title: Text, rows: Vec<(String, u64, u64)>| {
            let max = rows.first().map_or(1, |r| r.2 - r.1);
            div()
                .flex()
                .flex_col()
                .gap_2()
                .pt_2()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title.to_string()))
                .when(rows.is_empty(), |d| {
                    d.child(div().note().text_color(p.dim).child(t!("No growth detected.").to_string()))
                })
                .children(rows.into_iter().map(|(name, before, after)| {
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().flex_1().min_w_0().child(components::path(p, name)))
                                .child(
                                    div()
                                        .note()
                                        .text_color(p.dim)
                                        .child(t!("{0} to {1}", size_ui(before), size_ui(after)).to_string()),
                                )
                                .child(
                                    div()
                                        .text_color(p.accent)
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(t!("+{0}", size_ui(after - before)).to_string()),
                                ),
                        )
                        .child(div().w_full().h(px(3.)).rounded_full().bg(p.line).child(
                            div().h_full().rounded_full().bg(p.blue).w(relative((after - before) as f32 / max as f32)),
                        ))
                }))
        };
        let path = |(path, before, after): (&PathBuf, u64, u64)| (self.hub.cfg.short(path), before, after);
        page.child(section(t!("Projects"), growth(&a.projects, &b.projects).into_iter().map(path).collect()))
            .child(section(t!("Caches"), growth(&a.caches, &b.caches).into_iter().map(path).collect()))
            .child(section(
                t!("Categories"),
                growth(&a.categories, &b.categories)
                    .into_iter()
                    .map(|(code, before, after)| {
                        (Category::from(code).map_or_else(|| code.clone(), |c| c.title().to_string()), before, after)
                    })
                    .collect(),
            ))
    }
}
