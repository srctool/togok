
use super::*;
use crate::history::{Operation, Row};
use std::cmp::Reverse;
use std::path::Path;

#[derive(Clone, Copy, Default, PartialEq)]
enum Status {
    #[default]
    All,
    Review,
    Limited,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Column {
    #[default]
    Size,
    Name,
    Date,
}

#[derive(Default)]
pub(super) struct Filter {
    pub(super) input: super::search::Input,
    status: Status,
    action: Option<Kind>,
    column: Column,
    up: bool,
}

impl Filter {
    fn matches(&self, review: bool, limited: bool) -> bool {
        match self.status {
            Status::All => true,
            Status::Review => review,
            Status::Limited => limited,
        }
    }

    pub(super) fn active(&self) -> bool {
        self.status != Status::All || self.action.is_some() || !self.input.query.is_empty()
    }

    fn path(&self, path: &Path) -> bool {
        crate::sys::slash(path).to_lowercase().contains(&self.input.query)
    }

    pub(super) fn stash(&self, c: &ContentQuarantine) -> bool {
        self.input.query.is_empty() || self.path(&c.content.origin) || self.path(&c.content.quarantine)
            || c.kind.to_string().to_lowercase().contains(&self.input.query)
    }

    pub(super) fn history_entries<'a>(&'a self, history: &'a [Operation])
        -> impl Iterator<Item = (usize, &'a Operation, Option<&'a Path>)>
    {
        let query = &self.input.query;
        history.iter().enumerate().rev().filter_map(move |(index, entry)| {
            if self.action.is_some_and(|action| entry.action != action) {
                return None;
            }
            let preview = if query.is_empty() || entry.id.eq_ignore_ascii_case(query) {
                None
            } else {
                Some(entry.content.iter().find_map(|row| self.matching_path(row))?)
            };
            Some((index, entry, preview))
        })
    }

    pub(super) fn matching_path<'a>(&self, row: &'a Row) -> Option<&'a Path> {
        if self.path(&row.path) {
            Some(&row.path)
        } else if let Some(from) = row.restored_from.as_deref().filter(|path| self.path(path)) {
            Some(from)
        } else {
            row.kind.to_lowercase().contains(&self.input.query).then_some(&row.path)
        }
    }

    pub(super) fn file(&self, i: &Item) -> bool {
        self.matches(i.level == Level::Review && i.can(), !i.can())
            && (self.input.query.is_empty() || self.path(&i.path))
    }

    pub(super) fn app(&self, a: &AppEntry) -> bool {
        let q = &self.input.query;
        self.matches(a.warning().next().is_some(), a.needs_root())
            && (q.is_empty() || a.name.to_lowercase().contains(q) || (!a.unverified && self.path(&a.path))
                || a.publisher.to_lowercase().contains(q) || a.version.to_lowercase().contains(q)
                || a.data.iter().any(|(p, _)| self.path(p))
                || a.review.iter().any(|(p, _, _)| self.path(p))
                || a.withheld.iter().any(|(p, _)| self.path(p))
                || a.content_root().any(|i| self.path(Path::new(&i.path))))
    }

    fn sort<T>(&self, row: &mut [T], data: impl Fn(&T) -> (&Path, &str, &str, Option<u64>)) {
        
        let key = |x: &T| {
            let (path, name, date, size) = data(x);
            let value = match self.column {
                Column::Size => size.map(Value::Number),
                Column::Name => Some(Value::Text(name.to_lowercase())),
                Column::Date => (!date.is_empty()).then(|| Value::Text(date.to_owned())),
            };
            (value, path.to_owned())
        };
        
        if self.up {
            row.sort_by_cached_key(|x| {
                let (value, path) = key(x);
                (value.is_none(), value, path)
            });
        } else {
            row.sort_by_cached_key(|x| {
                let (value, path) = key(x);
                (Reverse(value), path)
            });
        }
    }

    pub(super) fn sort_file(&self, row: &mut [(&Id, &Item)]) {
        self.sort(row, |(_, i)| (&i.path, i.path.file_name().and_then(|s| s.to_str()).unwrap_or_default(), &i.last,
            (!i.locked && !i.ignored).then_some(i.size)));
    }

    pub(super) fn sort_app(&self, row: &mut [&AppEntry]) {
        self.sort(row, |a| (&a.path, &a.name, if a.opened.is_empty() { &a.install_date } else { &a.opened }, a.display_size()));
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Value { Number(u64), Text(String) }

impl AppWindow {
    pub(super) fn has_filter(&self) -> bool {
        matches!(self.screen, Screen::Big | Screen::AppEntry | Screen::Quarantine)
            || (self.screen == Screen::History && !self.hub.view().history.is_empty())
    }

    pub(super) fn filter(&self) -> &Filter {
        match self.screen {
            Screen::Big => &self.filter_file,
            Screen::Quarantine => &self.filter_stash,
            Screen::History => &self.filter_history,
            _ => &self.filter_app,
        }
    }

    pub(super) fn filter_mut(&mut self) -> &mut Filter {
        match self.screen {
            Screen::Big => &mut self.filter_file,
            Screen::Quarantine => &mut self.filter_stash,
            Screen::History => &mut self.filter_history,
            _ => &mut self.filter_app,
        }
    }

    pub(super) fn outcome_changed(&mut self, cx: &mut Context<Self>) {
        self.scroll.to_up();
        cx.notify();
    }

    pub(super) fn empty_filter(&self, p: &Palette) -> Div {
        if self.screen == Screen::History {
            return components::state(p, "history", t!("No matching entries"), t!("Try another path, category, or ID, or reset the filters."));
        }
        components::state(p, match self.screen { Screen::Big => "bigfiles", Screen::Quarantine => "stash", _ => "apps" },
            t!("No matches"), t!("Try another name or path, or reset the filters."))
    }

    pub(super) fn coverage(&self) -> Text {
        let k = self.hub.view();
        let hidden = if self.screen == Screen::Quarantine {
            k.quarantine.iter().filter(|c| self.select_quarantine.contains(&c.content.quarantine) && !self.filter_stash.stash(c)).count()
        } else if self.screen == Screen::Big {
            self.chosen.intersection(&self.at_big).filter(|id| {
                k.items.get(id).is_some_and(|i| i.can() && !self.filter_file.file(i))
            }).count()
        } else {
            k.app.iter().flatten().filter(|a| {
                a.leftover && a.can_settled() && self.select_leftover.contains(&a.path) && !self.filter_app.app(a)
            }).count()
        };
        match hidden {
            0 => t!("Only matching results are affected. Hidden selections are kept."),
            1 => t!("1 selected item is hidden and won’t be processed."),
            n => t!("{0} selected items are hidden and won’t be processed.", n),
        }
    }

    pub(super) fn tool_filter(&self, p: &Palette, cx: &mut Context<Self>) -> Option<Div> {
        if !self.has_filter() {
            return None;
        }
        let file = self.screen == Screen::Big;
        let f = self.filter();
        let options = |id: &'static str, active: bool, text: Text| {
            let highlight = p.highlight;
            div().id(id).debug_selector(move || id.into()).tab_index(0).cursor_pointer().rounded_md().px_2().py_1().whitespace_nowrap()
                .text_color(if active { p.accent } else { p.dim })
                .when(active, |d| d.bg(highlight).font_weight(FontWeight::SEMIBOLD))
                .hover(move |s| s.bg(highlight)).focus_ring(p, move |s| s.bg(highlight)).child(text.to_string())
        };
        let status = [("all", Status::All, t!("All")), ("review", Status::Review, t!("Review")),
            ("limited", Status::Limited, if file { t!("Unavailable") } else { t!("Needs root") })];
        let date = if file || self.view_leftover { t!("Modified") } else { t!("Opened") };
        let order = [("size", Column::Size, t!("Size")), ("name", Column::Name, t!("Name")), ("date", Column::Date, date)];
        Some(div().flex_none().flex().flex_col().gap_1().px_6().pb_2().text_size(px(12.))
            .child(div().flex().items_center().gap_2()
                .child(self.column_find(p, cx))
                .when(f.active(), |d| d.child(components::link(p, "reset-filter", t!("Reset filters"))
                    .debug_selector(|| "reset-filter".into())
                    .on_click(cx.listener(|s, _, _, cx| {
                        let f = s.filter_mut();
                        f.input = Default::default();
                        f.status = Status::All;
                        f.action = None;
                        s.outcome_changed(cx);
                    })))))
            .when(self.screen == Screen::History, |d| {
                let actions = [
                    ("history-all", None, t!("All")),
                    ("history-stash", Some(Kind::Stash), t!("Stash")),
                    ("history-restore", Some(Kind::Restore), t!("Restore")),
                    ("history-delete", Some(Kind::Delete), t!("Delete")),
                    ("history-uninstall", Some(Kind::Uninstall), t!("Uninstall")),
                    ("history-cleanup", Some(Kind::Cleanup), t!("Clean Data")),
                    ("history-empty", Some(Kind::Empty), t!("Empty Trash")),
                ];
                d.child(div().flex().items_center().gap_1().children(actions.into_iter().map(|(id, action, label)| {
                    options(id, f.action == action, label).on_click(cx.listener(move |s, _, _, cx| {
                        s.filter_history.action = action;
                        s.outcome_changed(cx);
                    }))
                })))
            })
            .when(matches!(self.screen, Screen::Big | Screen::AppEntry), |d| d.child(div().flex().items_center().gap_1()
                .children(status.into_iter().map(|(id, value, text)| {
                    options(id, f.status == value, text).on_click(cx.listener(move |s, _, _, cx| {
                        s.filter_mut().status = value;
                        s.outcome_changed(cx);
                    }))
                }))
                .child(div().flex_1())
                .children(order.into_iter().map(|(id, column, text)| {
                    let active = f.column == column;
                    let label = if active { t!("{0} {1}", text, if f.up { "↑" } else { "↓" }) } else { text };
                    options(id, active, label).on_click(cx.listener(move |s, _, _, cx| {
                        let f = s.filter_mut();
                        f.up = if f.column == column { !f.up } else { column == Column::Name };
                        f.column = column;
                        s.outcome_changed(cx);
                    }))
                }))))
            .when(f.active() && (file || (self.screen == Screen::AppEntry && self.view_leftover) || self.screen == Screen::Quarantine), |d| {
                d.child(div().note().text_color(p.dim).child(self.coverage().to_string()))
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::{AppEntry, Filter, Item, Category, Column, Level, Status, t};

    #[test]
    fn searching_app_covering_data_and_status() {
        let mut f = Filter::default();
        let a = AppEntry { name: "Tést".into(), publisher: "Acme".into(), version: "1.2.3".into(), path: "/Applications/T.app".into(), data: vec![("/home/Library/Cache".into(), 3)], ..Default::default() };
        for q in ["tést", "applications/t", "library/cache", "acme", "1.2.3"] {
            f.input.query = q.into();
            assert!(f.app(&a));
        }
        f.status = Status::Limited;
        assert!(!f.app(&a));
        f.status = Status::Review;
        assert!(f.app(&AppEntry { note: Some(t!("Review")), ..a }));
    }

    #[test]
    fn estimates_are_only_used_until_measured() {
        let mut f = Filter::default();
        f.column = Column::Size;
        let mut a = AppEntry { estimated: Some(50), ..Default::default() };
        let b = AppEntry { size: 30, measured: true, ..Default::default() };
        let mut list = [&b, &a];
        f.sort_app(&mut list);
        assert_eq!(list.map(|a| a.display_size()), [Some(50), Some(30)]);
        assert_eq!(a.moving_total(), 0);
        a.measured = true;
        assert_eq!(a.display_size(), Some(0));
    }

    #[test]
    fn sort_total_name_date_and_value_empty() {
        let a = AppEntry { name: "Zulu".into(), size: 3, measured: true, opened: "2024-04-09".into(), ..Default::default() };
        let b = AppEntry { name: "alpha".into(), data: vec![("/tmp/b".into(), 6)], measured: true, opened: "2025-02-01".into(), ..Default::default() };
        let c = AppEntry { name: "Beta".into(), ..Default::default() };
        let mut list = [&c, &a, &b];
        let mut f = Filter::default();
        f.sort_app(&mut list);
        assert_eq!(list.map(|a| a.total()), [6, 3, 0]);
        f.column = Column::Name;
        f.up = true;
        f.sort_app(&mut list);
        assert_eq!(list.map(|a| a.name.as_str()), ["alpha", "Beta", "Zulu"]);
        f.column = Column::Date;
        for (up, cursor) in [(true, "Zulu"), (false, "alpha")] {
            f.up = up;
            f.sort_app(&mut list);
            assert_eq!(list[0].name, cursor);
            assert!(list[2].opened.is_empty());
        }
    }

    #[test]
    fn file_sorted_by_name_and_limited_status() {
        let a = Item::new(Category::Big, "/z/A.zip".into(), Level::Review, t!("Review"));
        let b = Item::new(Category::Big, "/a/b.zip".into(), Level::Note, t!("Info"));
        let mut list = [(&1, &b), (&2, &a)];
        let mut f = Filter { column: Column::Name, up: true, status: Status::Review, ..Default::default() };
        f.sort_file(&mut list);
        assert_eq!(*list[0].0, 2);
        assert!(f.file(&a) && !f.file(&b));
        f.status = Status::Limited;
        assert!(!f.file(&a) && f.file(&b));
        f.input.query = "/z/".into();
        assert!(!f.file(&b));
    }
}
