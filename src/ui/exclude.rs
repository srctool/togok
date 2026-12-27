
use super::*;


pub(super) const ROW: &str = "baris";


pub(super) fn appears_when_highlighted(p: &Palette, link: Stateful<Div>) -> Stateful<Div> {
    let light = p.text;
    link.opacity(0.).group_hover(ROW, |s| s.opacity(1.)).focus_ring(p, move |s| s.opacity(1.).text_color(light))
}

#[derive(Clone)]
pub(super) struct Undo {
    pub(super) path: Vec<PathBuf>,
    
    pub(super) chosen: Vec<Id>,
}

impl AppWindow {
    
    pub(super) fn exclude_this(p: &Palette, id: impl Into<ElementId>, aliases: String, path: Vec<PathBuf>, list: &[PathBuf], cx: &mut Context<Self>) -> Stateful<Div> {
        let already = path.iter().all(|x| list.contains(x));
        appears_when_highlighted(p, components::link(p, id, if already { t!("Include") } else { t!("Exclude") }))
            .on_click(cx.listener(move |s, _, _, cx| {
                cx.stop_propagation();
                if already { s.include(&aliases, &path, cx) } else { s.exclude(&aliases, &path, cx) }
            }))
    }

    pub(super) fn exclude(&mut self, aliases: &str, path: &[PathBuf], cx: &mut Context<Self>) {
        let old = self.hub.cfg.except.list();
        let failed = self.hub.exclude(path);
        let enter: Vec<PathBuf> = self.hub.cfg.except.list().into_iter().filter(|x| !old.contains(x)).collect();
        let chosen = {
            let k = self.hub.view();
            self.chosen.iter().copied().filter(|id| k.items.get(id).is_some_and(|i| i.ignored)).collect()
        };
        self.notification = Some(if failed.is_empty() {
            Message { text: t!("{0} is now on your Exclude list.", aliases), undo: Some(Undo { path: enter, chosen }) }
        } else {
            Text::merge(failed, "; ").into()
        });
        self.load_again_root(cx);
    }

    pub(super) fn include(&mut self, aliases: &str, path: &[PathBuf], cx: &mut Context<Self>) {
        self.notification = Some(match self.hub.cancel_except(path) {
            Err(s) => s,
            Ok(()) if self.hub.view().needs_scan && self.shown_item() => t!("{0} is off your Exclude list. Scan again to see it here.", aliases),
            Ok(()) => t!("{0} is off your Exclude list.", aliases),
        }.into());
        self.load_again_root(cx);
    }

    pub(super) fn revert(&mut self, u: &Undo, cx: &mut Context<Self>) {
        self.notification = self.hub.cancel_except(&u.path).err().map(Message::from);
        self.chosen.extend(&u.chosen); 
        self.load_again_root(cx);
    }

    
    pub(super) fn load_again_root(&mut self, cx: &mut Context<Self>) {
        self.root_requested = self.screen == Screen::Root;
        if self.root_requested {
            self.hub.load_root();
        }
        cx.notify();
    }

    pub(super) fn select_except(&mut self, cx: &mut Context<Self>) {
        let selection = cx.prompt_for_paths(PathPromptOptions { files: true, directories: true, multiple: true, prompt: Some(t!("Exclude").into()) });
        cx.spawn(async move |this, cx| {
            let Ok(outcome) = selection.await else { return };
            let _ = this.update(cx, |s, cx| {
                s.notification = match outcome {
                    Ok(None) => return,
                    Ok(Some(d)) => {
                        s.root_requested = false;
                        let failed = s.hub.exclude(&d);
                        (!failed.is_empty()).then(|| Text::merge(failed, "; ").into())
                    }
                    Err(e) => Some(t!("Failed: {0}", e.to_string()).into()),
                };
                cx.notify();
            });
        })
        .detach();
    }
}
