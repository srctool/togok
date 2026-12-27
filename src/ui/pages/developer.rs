
use super::*;

#[derive(Hash, PartialEq, Eq)]
enum Group<'a> {
    Technology(&'a str),
    Project(Option<&'a std::path::Path>),
}

impl<'a> Group<'a> {
    fn from(i: &'a Item, project: bool) -> Self {
        if project { Self::Project(i.project.as_deref()) } else { Self::Technology(&i.kind) }
    }
}

fn column() -> Div {
    div().flex_none().w(px(88.)).text_right().whitespace_nowrap()
}

fn number(size: u64, available: bool) -> Div {
    let text = if available { size_ui(size) } else { "—".into() };
    column().font_family("Menlo").text_size(px(12.)).child(text)
}

fn selection(content: &[(&Id, &Item)], chosen: &HashSet<Id>) -> (usize, u64) {
    content.iter().filter(|(id, _)| chosen.contains(id))
        .fold((0, 0), |(n, total), (_, i)| (n + 1, total + i.size))
}



#[derive(Default)]
struct BriefProject {
    build: u64,
    dependency: u64,
    activity: i64,
    protected: usize,
}

impl BriefProject {
    fn from(content: &[(&Id, &Item)]) -> Self {
        let mut r = Self::default();
        let measured = content.iter().map(|(_, i)| *i).filter(|i| !i.ignored && !i.locked);
        for i in destination_main(measured) {
            if i.dependency { r.dependency += i.size; } else { r.build += i.size; }
            r.activity = r.activity.max(i.activity);
            r.protected += usize::from(i.level == Level::Note);
        }
        r
    }

    fn date(&self) -> Text {
        if self.activity > 0 { t!("Last change {0}", date(self.activity)) }
        else { t!("Last change unknown") }
    }

    fn total(&self) -> u64 { self.build + self.dependency }
}

impl AppWindow {
    pub(super) fn recap_project(&self, p: &Palette, content: &[(&Id, &Item)]) -> Stateful<Div> {
        let r = BriefProject::from(content);
        let number = |name: Text, value| div().flex_1().min_w_0()
            .child(div().note().text_color(p.dim).child(name.to_string()))
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(size_ui(value)));
        div().id("project-recap").debug_selector(|| "project-recap".into()).mx_3().mb_3().p_3().rounded_lg().bg(p.highlight)
            .child(div().flex().items_center().gap_3()
                .child(number(t!("Scanned folders"), r.total()))
                .child(number(t!("Build output"), r.build))
                .child(number(t!("Dependencies"), r.dependency)))
            .child(div().mt_2().note().text_color(p.dim)
                .child(r.date().to_string())
                .when(content.iter().any(|(_, i)| !i.can() && !i.ignored && !i.locked), |d| {
                    d.child(t!(" · Includes folders unavailable for cleanup.").to_string())
                }))
    }

    pub(in crate::ui) fn mode_developer(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let (highlight, text) = (p.highlight, p.text);
        let tab = |id: &'static str, title: Text, project: bool| {
            let active = self.per_project == project;
            div().id(id).debug_selector(move || id.into()).px_3().py_1().rounded_md().text_size(px(12.))
                .text_color(p.dim).cursor_pointer().tab_index(0)
                .when(active, |d| d.bg(p.card).shadow_sm().text_color(text).font_weight(FontWeight::MEDIUM))
                .hover(move |s| s.text_color(text)).focus_ring(p, move |s| s.text_color(text).bg(highlight))
                .on_click(cx.listener(move |s, _, _, cx| {
                    if s.per_project != project {
                        s.per_project = project;
                        s.anchor.kind = None;
                        s.outcome_changed(cx);
                    }
                }))
                .child(title.to_string())
        };
        div().flex_none().flex().p(px(2.)).rounded_lg().bg(highlight)
            .child(tab("by-project", t!("By Project"), true))
            .child(tab("by-technology", t!("By Technology"), false))
    }

    pub(in crate::ui) fn name_group(&self, j: usize) -> String {
        if !self.per_project { return self.kind[j].clone(); }
        let project = self.hub.cfg.project.current();
        match &self.project_dev[j] {
            None => t!("Shared caches & SDKs").to_string(),
            Some(p) if project.dev_roots.len() > 1 => self.hub.cfg.short(p),
            Some(p) if p == &project.dev_roots[0] => name(p),
            Some(p) => p.strip_prefix(&project.dev_roots[0]).unwrap_or(p).display().to_string(),
        }
    }

    fn group_dev(&self, j: usize) -> Group<'_> {
        if self.per_project { Group::Project(self.project_dev[j].as_deref()) }
        else { Group::Technology(&self.kind[j]) }
    }

    pub(in crate::ui) fn inside_group(&self, j: usize, i: &Item) -> bool {
        cluster(i) == Some(DEVELOPER) && Group::from(i, self.per_project) == self.group_dev(j)
    }

    fn select_kind(&mut self, order: &[usize], j: usize, button: Modifiers, cx: &mut Context<Self>) {
        if !button.shift {
            self.anchor.kind = Some(j);
            self.checkmark(|s, i| s.inside_group(j, i), Screen::Kind(j), cx);
            return;
        }
        let row = selection::span(order, self.anchor.kind.as_ref(), &j);
        let target = row.unwrap_or(std::slice::from_ref(&j));
        if row.is_none() { self.anchor.kind = Some(j); }
        let k = self.hub.view();
        let group: HashSet<_> = target.iter().map(|&j| self.group_dev(j)).collect();
        let mut safe = Vec::new();
        let mut release = Vec::new();
        for (id, i) in &k.items {
            if cluster(i) != Some(DEVELOPER) || !i.can() || i.level != Level::Safe { continue; }
            if group.contains(&Group::from(i, self.per_project)) {
                safe.push(*id);
            } else if !button.platform && row.is_some() {
                release.push(*id);
            }
        }
        drop(k);
        for id in release { self.chosen.remove(&id); }
        self.chosen.extend(safe);
        self.selection_changed(cx);
    }

    pub(in crate::ui) fn developer(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let k = self.hub.view();
        let n = if self.per_project { self.project_dev.len() } else { self.kind.len() };
        let index: HashMap<_, _> = (0..n).map(|j| (self.group_dev(j), j)).collect();
        let mut group = std::collections::BTreeMap::<usize, Vec<_>>::new();
        for (id, i) in &k.items {
            if cluster(i) != Some(DEVELOPER) { continue; }
            if i.level == Level::Note && !(self.per_project && i.category == Category::Active && !i.ignored) { continue; }
            if let Some(&j) = index.get(&Group::from(i, self.per_project)) {
                group.entry(j).or_default().push((id, i));
            }
        }
        let mut row = Vec::new();
        for (j, mut content) in group {
            let brief = (self.per_project && j != 0).then(|| BriefProject::from(&content));
            let used = content.iter().filter(|(_, i)| i.used.is_some()).count();
            content.retain(|(_, i)| i.can());
            row.push((j, content.iter().map(|x| x.1.size).sum::<u64>(), content, used, brief));
        }
        if row.is_empty() {
            
            return self.without_outcome(p, &k, cx);
        }
        row.sort_by_key(|b| (self.per_project && b.0 == 0, std::cmp::Reverse(b.1)));
        let (highlight, press) = (p.highlight, p.line);
        let total = size_ui(row.iter().map(|b| b.1).sum());
        let row_base = || div().flex_none().flex().items_center().gap_3().px_3();
        let mut d = div().flex().flex_col().gap_1()
            .child(div().px_3().pb_1().note().text_color(p.dim)
                .child(t!("{0} available. Build folders of active projects are never selected for you.", total).to_string()))
            .child(row_base().py_1().border_b_1().border_color(p.line)
                .note().font_weight(FontWeight::MEDIUM).text_color(p.dim)
                .child(div().flex_1().child(if self.per_project { t!("Project") } else { t!("Technology") }.to_string()))
                .child(column().child(t!("Selected").to_string()))
                .child(column().child(t!("Available").to_string()))
                .child(div().flex_none().w(px(12.)))); 
        let order: Arc<[usize]> = row.iter().map(|b| b.0).collect();
        for (j, u, content, used, brief) in row {
            let name = self.name_group(j);
            let list = order.clone();
            let box_ = order.clone();
            let (n, select) = selection(&content, &self.chosen);
            let checkmark = n > 0 || content.iter().any(|(_, i)| i.level == Level::Safe);
            let mark = if n == 0 { "" } else if n == content.len() { "✓" } else { "–" };
            let count = |f: fn(&Item) -> bool| content.iter().filter(|(_, i)| f(i)).count();
            let (dev, active) = (count(|i| i.category == Category::Dev), count(|i| i.category == Category::Active));
            let deps = count(|i| i.category == Category::Dev && i.dependency);
            let part = [
                (dev - deps, t!("1 build folder"), t!("{0} build folders", dev - deps)),
                (deps, t!("1 dependency folder"), t!("{0} dependency folders", deps)),
                (active, t!("1 in an active project"), t!("{0} in active projects", active)),
                (content.len() - dev - active, t!("1 cache or SDK"), t!("{0} caches and SDKs", content.len() - dev - active)),
                (used, t!("1 in use"), t!("{0} in use", used)),
            ];
            let desc = Text::merge(part.into_iter().filter(|b| b.0 > 0).map(|(n, one, many)| if n == 1 { one } else { many }).collect(), ", ");
            d = d.child(
                row_base().when(self.per_project && j == 0, |d| d.mt_2().border_t_1().border_color(p.line)).id(("group", j)).debug_selector(|| format!("group:{name}")).py(px(6.)).rounded_lg()
                    .cursor_pointer().tab_index(0).hover(move |s| s.bg(highlight)).active(move |s| s.bg(press)).focus_ring(p, move |s| s.bg(highlight))
                    .on_click(cx.listener(move |s, ev: &ClickEvent, _, cx| {
                        let button = ev.modifiers();
                        if checkmark && (button.shift || button.platform) {
                            s.select_kind(&list, j, button, cx);
                        } else {
                            s.open(Screen::Kind(j), cx);
                        }
                    }))
                    .child(div().id(("checkbox-kind", j)).p_1().when(!checkmark, |d| d.child(div().size(px(15.)))).when(checkmark, |d| d.tab_index(0).focus_ring(p, move |s| s.bg(highlight)).child(components::box_(p, mark)).on_click(cx.listener(move |s, ev: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        s.select_kind(&box_, j, ev.modifiers(), cx);
                    }))))
                    .child(
                        div().flex_1().min_w_0()
                            .child(components::hint(div().id(("group-name", j)).truncate().font_weight(FontWeight::MEDIUM).child(name.clone()), name.into()))
                            .child(div().note().text_color(p.dim).map(|d| match brief {
                                None => d.truncate().child(desc.to_string()),
                                Some(r) => d.child(t!("{0} scanned · {1}", size_ui(r.total()), r.date()).to_string())
                                    .when(r.protected > 0, |d| d.child(t!(" · {0} protected", r.protected).to_string()))
                                    .when(used > 0, |d| d.child(t!(" · {0} in use", used).to_string())),
                            })),
                    )
                    .child(number(select, !content.is_empty()).text_color(if n > 0 { p.text } else { p.dim }))
                    .child(number(u, !content.is_empty()).text_color(p.dim))
                    .child(components::arrow(p, false)),
            );
        }
        d
    }
}

#[cfg(test)]
mod tests {
    use super::{HashSet, Item, Category, Level, BriefProject, selection};

    #[test]
    fn recap_counting_parent_once_and_separating_dependency() {
        let mut build = Item::new(Category::Dev, "/app/build".into(), Level::Safe, "");
        build.size = 100;
        let mut child = build.clone();
        child.path = build.path.join("out");
        child.size = 40;
        let mut dep = Item::new(Category::Active, "/app/node_modules".into(), Level::Note, "");
        dep.dependency = true;
        dep.size = 64;
        dep.activity = 100;
        let mut ignore = build.clone();
        ignore.path = "/app/ignored".into();
        ignore.ignored = true;
        ignore.activity = 200;
        let r = BriefProject::from(&[(&1, &build), (&2, &child), (&3, &dep), (&4, &ignore)]);
        assert_eq!((r.build, r.dependency, r.total()), (100, 64, 164));
        assert_eq!((r.protected, r.activity), (1, 100));
    }

    #[test]
    fn size_selection_only_following_row_active() {
        let mut a = Item::new(Category::Dev, "/demo/build".into(), Level::Safe, "");
        a.size = 42;
        let mut b = a.clone();
        b.size = 17;
        let content = [(&1, &a), (&2, &b)];
        assert_eq!(selection(&content, &HashSet::from([3])), (0, 0));
        assert_eq!(selection(&content, &HashSet::from([2, 3])), (1, 17));
        assert_eq!(selection(&content, &HashSet::from([1, 2])), (2, 59));
        assert_eq!(selection(&[], &HashSet::from([1])), (0, 0));
    }
}
