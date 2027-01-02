
use super::*;
use std::hash::Hash;

#[derive(Default)]
pub(super) struct Anchor {
    pub(super) item: Option<Id>,
    pub(super) leftover: Option<PathBuf>,
    pub(super) stash: Option<PathBuf>,
    pub(super) kind: Option<usize>,
}

pub(super) fn span<'a, T: Eq>(order: &'a [T], cursor: Option<&T>, end: &T) -> Option<&'a [T]> {
    let cursor = cursor?;
    let a = order.iter().position(|x| x == cursor)?;
    let b = order.iter().position(|x| x == end)?;
    Some(&order[a.min(b)..=a.max(b)])
}



pub(super) fn select<T: Eq + Hash + Clone>(
    chosen: &mut HashSet<T>, cursor: &mut Option<T>, order: &[T], end: &T, button: Modifiers,
) {
    if button.shift {
        if let Some(content) = span(order, cursor.as_ref(), end) {
            if !button.platform {
                for x in order { chosen.remove(x); }
            }
            chosen.extend(content.iter().cloned());
            return;
        }
        
        if !order.contains(end) { return; }
    } else if chosen.remove(end) {
        *cursor = None;
        return;
    }
    chosen.insert(end.clone());
    *cursor = Some(end.clone());
}

impl AppWindow {
    pub(super) fn can_select_all(&self) -> bool {
        match self.screen {
            Screen::Main => true,
            Screen::AppEntry => self.view_leftover,
            Screen::Quarantine => !self.busy() && self.hub.view().quarantine.iter().any(|c| self.filter_stash.stash(c)),
            _ => self.shown_item(),
        }
    }

    
    
    pub(super) fn select_all(&mut self, cx: &mut Context<Self>) {
        self.anchor = Default::default();
        let exists = match self.screen {
            Screen::Quarantine => {
                self.select_quarantine.extend(self.hub.view().quarantine.iter().filter(|c| self.filter_stash.stash(c)).map(|c| c.content.quarantine.clone()));
                true
            }
            Screen::AppEntry => {
                let safe = self.leftover_suggested();
                let exists = !safe.is_empty();
                self.select_leftover.extend(safe);
                exists
            }
            _ => {
                let main = self.screen == Screen::Main;
                let safe: Vec<Id> = self.hub.view().items.iter()
                    .filter(|(id, i)| i.can() && i.level == Level::Safe && if main { cluster(i).is_some() } else { self.shown(**id, i) })
                    .map(|(id, _)| *id).collect();
                let exists = !safe.is_empty();
                self.chosen.extend(safe);
                self.selection_changed(cx);
                exists
            }
        };
        self.notification = (!exists).then(|| t!("Nothing here is safe to select all at once. Review the items and select them yourself.").into());
        cx.notify();
    }

    fn on_page(&self, id: Id, i: &Item) -> bool {
        if self.screen == Screen::Main {
            cluster(i).is_some_and(|g| self.filter_junk.shows(g))
        } else {
            self.shown(id, i)
        }
    }

    fn page_ids(&self, safe_only: bool) -> Vec<Id> {
        self.hub.view().items.iter()
            .filter(|(id, i)| i.can() && (!safe_only || i.level == Level::Safe) && self.on_page(**id, i))
            .map(|(id, _)| *id)
            .collect()
    }

    pub(super) fn select_page(&mut self, cx: &mut Context<Self>) {
        self.anchor.item = None;
        let safe = self.page_ids(true);
        if safe.is_empty() {
            self.notification = Some(t!("Nothing here is safe to select all at once. Review the items and select them yourself.").into());
        } else {
            self.chosen.extend(safe);
            self.notification = None;
            self.selection_changed(cx);
        }
        cx.notify();
    }

    pub(super) fn deselect_page(&mut self, cx: &mut Context<Self>) {
        self.anchor.item = None;
        for id in self.page_ids(false) {
            self.chosen.remove(&id);
        }
        self.selection_changed(cx);
    }

    pub(super) fn selection_bar(&self, p: &Palette, cx: &mut Context<Self>) -> Option<Div> {
        if !(self.screen == Screen::Main || self.shown_item()) {
            return None;
        }
        let safe = self.page_ids(true);
        let selected = self.page_ids(false).into_iter().filter(|id| self.chosen.contains(id)).count();
        if safe.is_empty() && selected == 0 {
            return None;
        }
        let all_safe = !safe.is_empty() && safe.iter().all(|id| self.chosen.contains(id));
        let mark = if selected == 0 { "" } else if all_safe && selected == safe.len() { "✓" } else { "-" };
        let busy = self.job() == Some(Job::Clean);
        let highlight = p.highlight;
        Some(
            div().flex_none().flex().items_center().gap_2().px_3().pb_2()
                .child(
                    div().id("select-page-box").debug_selector(|| "select-page-box".into()).p_1()
                        .when(!busy, |d| d.cursor_pointer().tab_index(0).hover(move |s| s.bg(highlight)).focus_ring(p, move |s| s.bg(highlight))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                if selected > 0 { s.deselect_page(cx); } else { s.select_page(cx); }
                            })))
                        .child(components::box_(p, mark)),
                )
                .when(!safe.is_empty(), |d| {
                    d.child(components::button(p, "select-page", t!("Select all {0}", safe.len()), !busy && !all_safe)
                        .debug_selector(|| "select-page".into())
                        .when(!busy && !all_safe, |d| d.on_click(cx.listener(|s, _, _, cx| s.select_page(cx)))))
                })
                .child(components::button(p, "deselect-page", t!("Deselect all"), !busy && selected > 0)
                    .debug_selector(|| "deselect-page".into())
                    .when(!busy && selected > 0, |d| d.on_click(cx.listener(|s, _, _, cx| s.deselect_page(cx))))),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{HashSet, Modifiers, select};

    #[test]
    fn shift_following_order_new_and_keeping_selection_hidden() {
        let mut cursor = None;
        let mut content = HashSet::from([9, 5]);
        let shift = Modifiers { shift: true, ..Default::default() };
        select(&mut content, &mut cursor, &[1, 2, 3, 5], &3, Modifiers::default());
        select(&mut content, &mut cursor, &[2, 1, 3, 5], &2, shift);
        assert_eq!(content, HashSet::from([9, 2, 1, 3]));
        select(&mut content, &mut cursor, &[2, 1, 3, 5], &5, shift);
        assert_eq!(content, HashSet::from([9, 3, 5]));
        select(&mut content, &mut cursor, &[2, 5], &2, shift);
        assert_eq!(content, HashSet::from([9, 2, 3, 5]));
        assert_eq!(cursor, Some(2));
    }

    #[test]
    fn command_shift_adding_and_command_releasing_until_empty() {
        let mut cursor = Some("b");
        let mut content = HashSet::from(["a", "b"]);
        let cmd = Modifiers { platform: true, ..Default::default() };
        let order = ["a", "b", "c", "d"];
        select(&mut content, &mut cursor, &order, &"d", Modifiers { shift: true, ..cmd });
        assert_eq!(content.len(), 4);
        for x in order { select(&mut content, &mut cursor, &order, &x, cmd); }
        assert!(content.is_empty() && cursor.is_none());
    }
}
