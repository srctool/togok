

mod app_icons;
mod components;
mod context_menu;
use context_menu::MenuPath;
mod dialog;
mod exclude;
mod filter;
mod search;
mod preview;
mod status;
mod restore_stash;
mod selection;
mod frame;
mod first_scan;
mod loading;
mod menu;
mod messages;
mod motion;
mod navigation;
mod pages;
mod permissions;
use permissions::Permission;
mod project_editor;
mod project_git;
mod project_commit;
mod project_rebuild;
mod scroll;
mod theme;
mod updates;
mod window_state;
#[cfg(test)]
mod window_tests;

use crate::apps::AppEntry;
use crate::history::Kind;
use crate::impact::explain;
use crate::language::Text;
use crate::leftovers::{self, Method};
use crate::rules::{Config, Category, Level};
use crate::scan::Item;
use crate::state::{Outcome, Id, ContentQuarantine, State, Job, Searching, Hub, Phase, item};
use crate::t;
use crate::trash::{TrashItem, Error};
use crate::util::*;
use gpui::{prelude::*, *};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use dialog::*;
use scroll::Scroll;
use exclude::*;
use navigation::*;
use messages::*;
use theme::*;


const DELAY_CHECK: Duration = Duration::from_secs(24 * 3600);

const DELAY_OPEN: Duration = Duration::from_secs(5);

actions!(togok, [Exit, Step, Next, Previous]);

struct AppWindow {
    hub: Arc<Hub>,
    screen: Screen,
    
    welcome: bool,
    summary_first: bool,
    folder_exists: HashSet<PathBuf>,
    focus_ring_release: Vec<FocusHandle>,
    scroll_folder: Scroll,
    error_folder: Option<Text>,
    focus_ring_folder: FocusHandle,
    focus_ring_project: FocusHandle,
    editor_project: Option<project_editor::Editor>,
    
    recognized: HashSet<Id>,
    anchor: selection::Anchor,
    chosen: HashSet<Id>,
    select_quarantine: HashSet<PathBuf>,
    
    open: HashSet<(PathBuf, String)>,
    stash_focus: Option<PathBuf>,
    
    collapsed: HashMap<ElementId, Instant>,
    
    kind: Vec<String>,
    per_project: bool,
    git_project: project_git::Check,
    commit: project_commit::Form,
    restore: project_rebuild::Restore,
    
    project_dev: Vec<Option<PathBuf>>,
    dialog: Option<Dialog>,
    dialog_fade: Option<Dialog>,
    notification: Option<Message>,
    
    done: bool,
    root_requested: bool,
    app_open: Option<PathBuf>,
    
    view_leftover: bool,
    select_leftover: HashSet<PathBuf>,
    
    
    cleaning: bool,
    detached: Vec<PathBuf>,
    
    waiting_root: bool,
    
    opened_again: bool,
    
    at_front: bool,
    waiting_permission: Option<Permission>,
    again_permission: Option<Permission>,
    icon: app_icons::AppIcons,
    version: u64,
    
    at_big: HashSet<Id>,
    filter_file: filter::Filter,
    filter_stash: filter::Filter,
    filter_history: filter::Filter,
    explorer: pages::explorer::Explorer,
    status: status::Status,
    compare_start: Option<usize>,
    compare_end: Option<usize>,
    #[cfg(test)]
    previewed: Option<PathBuf>,
    filter_app: filter::Filter,
    filter_junk: JunkFilter,
    focus_ring_find: FocusHandle,
    
    selected: [u64; N],
    count_selection: usize,
    impact_selection: Option<(Text, bool)>,
    highlighted: Option<usize>,
    
    direction: (f32, f32),
    keyboard: bool,
    scroll: Scroll,
    
    position: HashMap<usize, Point<Pixels>>,
    scroll_dialog: Scroll,
    focus_ring: FocusHandle,
    focus_ring_cancel: FocusHandle,
    focus_ring_continue: FocusHandle,
    focus_ring_abort: FocusHandle,
    
    sync_offered: Option<PathBuf>,
    focus_ring_before_dialog: Option<FocusHandle>,
    placement: window_state::Note,
}

impl AppWindow {
    fn new(hub: Arc<Hub>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        motion::refresh_animation();
        cx.observe_window_appearance(window, |_, _, cx| cx.notify()).detach();
        
        Self::remember_placement(window, cx);
        cx.on_focus_lost(window, |s, w, _| s.focus_ring.focus(w)).detach();
        cx.observe_window_activation(window, |s, window, cx| {
            let back = window.is_window_active() && !s.at_front;
            s.at_front = window.is_window_active();
            if back {
                s.back_permission(cx);
                s.hub.check_open(true); 
            }
            if s.at_front && std::mem::take(&mut s.waiting_root) {
                s.hub.load_app(true);
                cx.notify();
            }
        })
        .detach();
        
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(100)).await;
                if this.update(cx, |s: &mut Self, cx| s.sync(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(DELAY_OPEN).await;
                let check = |s: &mut Self, _: &mut Context<Self>| if s.at_front { s.hub.check_open(false) };
                if this.update(cx, check).is_err() {
                    break;
                }
            }
        })
        .detach();
        if crate::channel::PRODUCTION && hub.cfg.mac_pristine {
            hub.cfg.source.tidy(); 
            let p = hub.clone();
            cx.spawn(async move |_, cx| {
                loop {
                    if p.cfg.settings.check_automatic() {
                        p.check_update_progress();
                    }
                    cx.background_executor().timer(DELAY_CHECK).await;
                }
            })
            .detach();
        }
        let welcome = hub.cfg.settings.needs_welcome();
        if !welcome {
            hub.scan();
        }
        window.set_rem_size(px(14.)); 
        let (focus_ring, focus_ring_continue) = (cx.focus_handle(), cx.focus_handle());
        if welcome { &focus_ring_continue } else { &focus_ring }.focus(window);
        Self {
            kind: hub.cfg.kind(),
            per_project: false,
            git_project: Default::default(),
            commit: Default::default(),
            restore: Default::default(),
            project_dev: vec![None],
            folder_exists: hub.cfg.project.current().dev_roots.iter().filter(|p| p.is_dir()).cloned().collect(),
            focus_ring_release: hub.cfg.project.current().dev_roots.iter().map(|_| cx.focus_handle()).collect(),
            scroll_folder: Scroll::default(),
            error_folder: None,
            focus_ring_folder: cx.focus_handle(),
            focus_ring_project: cx.focus_handle().tab_stop(true),
            editor_project: None,
            summary_first: hub.cfg.settings.needs_summary(),
            hub,
            screen: Screen::Main,
            welcome,
            recognized: HashSet::new(),
            anchor: Default::default(),
            chosen: HashSet::new(),
            select_quarantine: HashSet::new(),
            open: HashSet::new(),
            stash_focus: None,
            collapsed: HashMap::new(),
            dialog: None,
            dialog_fade: None,
            notification: None,
            done: false,
            root_requested: false,
            app_open: None,
            view_leftover: false,
            select_leftover: HashSet::new(),
            cleaning: false,
            detached: vec![],
            waiting_root: false,
            opened_again: false,
            at_front: true,
            waiting_permission: None,
            again_permission: None,
            icon: Default::default(),
            version: 0,
            at_big: HashSet::new(),
            filter_file: Default::default(),
            filter_stash: Default::default(),
            filter_history: Default::default(),
            explorer: Default::default(),
            status: Default::default(),
            compare_start: None,
            compare_end: None,
            #[cfg(test)]
            previewed: None,
            filter_app: Default::default(),
            filter_junk: Default::default(),
            focus_ring_find: cx.focus_handle().tab_index(0),
            selected: [0; N],
            count_selection: 0,
            impact_selection: None,
            highlighted: None,
            direction: (0., 0.),
            keyboard: false,
            scroll: Scroll::default(),
            position: HashMap::new(),
            scroll_dialog: Scroll::default(),
            focus_ring,
            focus_ring_cancel: cx.focus_handle(),
            focus_ring_continue,
            focus_ring_abort: cx.focus_handle(),
            sync_offered: None,
            focus_ring_before_dialog: None,
            placement: Default::default(),
        }
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        self.sync_status(cx);
        self.check_permission(cx);
        if motion::refresh_animation() {
            self.collapsed.clear();
            self.dialog_fade = None;
            cx.notify();
        }
        let hub = self.hub.clone();
        let k = hub.view();
        if self.summary_first && k.already_scan && k.job.is_none() && !self.welcome
            && self.dialog.is_none() && self.editor_project.is_none() {
            self.summary_first = false;
            self.open_dialog(Dialog::ScanFirst(first_scan::Summary::new(&hub.cfg, &k)), cx);
        }
        if k.version == self.version {
            return;
        }
        self.version = k.version;
        let mut recognized: HashSet<_> = self.project_dev.iter().flatten().collect();
        let new: Vec<_> = k.items.values().filter_map(|i| i.project.as_ref())
            .filter(|p| recognized.insert(p)).cloned().map(Some).collect();
        self.project_dev.extend(new);
        self.chosen.retain(|i| k.items.get(i).is_some_and(|x| x.level != Level::Note));
        self.recognized.retain(|i| k.items.contains_key(i));
        for (id, i) in &k.items {
            if i.used.is_some() {
                
                if self.chosen.remove(id) {
                    self.recognized.remove(id);
                }
            } else if self.recognized.insert(*id) && i.level == Level::Safe {
                self.chosen.insert(*id);
            }
        }
        self.select_quarantine.retain(|p| k.quarantine.iter().any(|c| c.content.quarantine == *p));
        let apps = k.app.as_deref().unwrap_or_default();
        self.select_leftover.retain(|p| apps.iter().any(|a| a.leftover && a.path == *p && a.can_settled()));
        self.anchor.item = self.anchor.item.filter(|id| self.chosen.contains(id));
        self.anchor.leftover = self.anchor.leftover.take().filter(|x| self.select_leftover.contains(x));
        self.anchor.stash = self.anchor.stash.take().filter(|x| self.select_quarantine.contains(x));
        self.at_big = k.shown_big();
        self.count(&k);
        let installed = k.update_progress.phase == Phase::Installed;
        drop(k);
        self.check_command(cx);
        cx.notify();
        if installed && !std::mem::replace(&mut self.opened_again, true) {
            cx.restart();
        }
    }

    
    fn count(&mut self, k: &State) {
        let selection = self.chosen.iter().filter_map(|id| k.items.get(id))
            .filter(|i| cluster(i).is_some() && i.can());
        let mut new = [0; N];
        self.count_selection = 0;
        let destination = destination_main(selection);
        self.impact_selection = explain(destination.iter().copied());
        for i in destination {
            if let Some(g) = cluster(i) {
                new[g] += i.size;
                self.count_selection += 1;
            }
        }
        self.selected = new;
    }

    fn selection_changed(&mut self, cx: &mut Context<Self>) {
        self.done = false;
        let hub = self.hub.clone();
        self.count(&hub.view());
        cx.notify();
    }

    
    fn job(&self) -> Option<Job> {
        self.hub.view().job.as_ref().map(|k| k.0)
    }

    fn busy(&self) -> bool {
        self.job().is_some()
    }

    fn start(&mut self, f: impl FnOnce(&Arc<Hub>) -> bool, cx: &mut Context<Self>) {
        self.notification = None;
        if !f(&self.hub) {
            self.notification = Some(t!("Something is still running.").into());
        }
        cx.notify();
    }

    fn open(&mut self, l: Screen, cx: &mut Context<Self>) {
        self.anchor = Default::default();
        self.direction = motion::direction(self.screen, l);
        self.position.insert(self.screen.number(), self.scroll.position());
        
        match self.position.get(&l.number()).filter(|_| l != self.screen && self.screen.parent() == l) {
            Some(x) => self.scroll.restore(*x),
            None => self.scroll.to_up(),
        }
        (self.screen, self.highlighted, self.notification) = (l, None, None);
        if l != Screen::Quarantine {
            self.stash_focus = None;
        }
        self.check_project(cx);
        if l == Screen::AppEntry && self.hub.view().app.is_none() {
            self.hub.load_app(false);
        }
        if l == Screen::Root && !self.root_requested {
            self.root_requested = true;
            self.hub.load_root();
        }
        if l == Screen::Big && self.hub.view().big == Searching::Pending {
            self.hub.find_big();
        }
        if l == Screen::Changes { (self.compare_start, self.compare_end) = (None, None); }
        if l == Screen::Explorer { self.open_explorer(cx); } else { self.explorer.cancel(); }
        if l == Screen::Trash {
            self.hub.load_trash(); 
        }
        cx.notify();
    }

    
    fn checkmark(&mut self, matches: impl Fn(&Self, &Item) -> bool, target: Screen, cx: &mut Context<Self>) {
        let (all, safe) = {
            let k = self.hub.view();
            let content = |safe: bool| -> Vec<Id> { k.items.iter().filter(|(_, i)| i.can() && matches(self, i) && (!safe || i.level == Level::Safe)).map(|(id, _)| *id).collect() };
            (content(false), content(true))
        };
        if all.iter().any(|i| self.chosen.contains(i)) {
            all.iter().for_each(|i| {
                self.chosen.remove(i);
            });
        } else if safe.is_empty() {
            return self.open(target, cx);
        } else {
            self.chosen.extend(safe);
        }
        self.selection_changed(cx);
    }

    
    fn shown(&self, id: Id, i: &Item) -> bool {
        match self.screen {
            Screen::Detail(g) => cluster(i) == Some(g),
            Screen::Developer => cluster(i) == Some(DEVELOPER),
            Screen::Kind(j) => self.inside_group(j, i),
            Screen::Info => i.category == Category::Note,
            Screen::Big => self.at_big.contains(&id) && self.filter_file.file(i),
            _ => false,
        }
    }

    
    fn pending_contains(&self) -> bool {
        let k = self.hub.view();
        match self.screen {
            Screen::AppEntry => k.app.is_none(),
            Screen::Root => k.root.is_none(),
            Screen::Trash => k.trash.is_none(),
            Screen::Big => self.at_big.is_empty(),
            _ => self.shown_item() && !k.items.iter().any(|(id, i)| self.shown(*id, i)),
        }
    }

    fn shown_item(&self) -> bool {
        matches!(self.screen, Screen::Developer | Screen::Kind(_) | Screen::Detail(_) | Screen::Big)
    }
}



fn destination_main<'a>(select: impl Iterator<Item = &'a Item>) -> Vec<&'a Item> {
    let list: Vec<_> = select.map(|i| (i, PathBuf::from(i.path.to_string_lossy().to_lowercase()))).collect();
    let path_set: HashSet<_> = list.iter().map(|(_, path)| path.as_path()).collect();
    list.iter().filter(|(_, path)| !path.ancestors().skip(1).any(|p| path_set.contains(p)))
        .map(|(i, _)| *i).collect()
}

#[cfg(test)]
mod test_selection {
    use super::{Item, Category, Level, destination_main};
    #[test]
    fn count_and_size_matching_execute() {
        let mut items = Vec::new();
        for (name, size) in [("/demo/Project", 100), ("/demo/project/build", 20), ("/demo/project-b", 7)] {
            let mut i = Item::new(Category::Project, name.into(), Level::Review, "");
            i.size = size;
            items.push(i);
        }
        let select = destination_main(items.iter());
        assert_eq!(select.len(), 2);
        assert_eq!(select.iter().map(|i| i.size).sum::<u64>(), 107);
        assert_eq!(select.len(), crate::scan::discard_child(items.clone()).len());
    }
}

impl Render for AppWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.dialog.is_some() && self.focus_ring_before_dialog.is_none() {
            self.focus_ring_before_dialog = Some(window.focused(cx).unwrap_or_else(|| self.focus_ring.clone()));
            self.focus_ring_dialog(window, false);
        } else if matches!(self.dialog, Some(Dialog::Commit)) && self.commit.outcome.is_some() && !self.focus_ring_cancel.is_focused(window) {
            self.focus_ring_cancel.focus(window);
        } else if self.dialog.is_none() {
            if let Some(before) = self.focus_ring_before_dialog.take() {
                before.focus(window);
            }
        }
        let title = if self.editor_project.is_some() { t!("Projects") } else if self.welcome { t!("Welcome") } else { self.title_page() };
        let name = format!("{} · {title}", crate::channel::NAME);
        if window.window_title() != name {
            window.set_window_title(&name);
        }
        let p = Palette { keyboard: self.keyboard, ..palette(window) };
        let base = div().size_full().relative().flex().bg(p.background).text_color(p.text).font_family(".SystemUIFont").track_focus(&self.focus_ring)
            .on_action(cx.listener(|s, _: &Next, w, cx| {
                s.keyboard = true;
                if s.welcome && s.editor_project.is_none() { s.focus_ring_welcome(w, false); } else if s.dialog.is_some() { s.focus_ring_dialog(w, false); } else { w.focus_next(); }
                cx.notify();
            }))
            .on_action(cx.listener(|s, _: &Previous, w, cx| {
                s.keyboard = true;
                if s.welcome && s.editor_project.is_none() { s.focus_ring_welcome(w, true); } else if s.dialog.is_some() { s.focus_ring_dialog(w, true); } else { w.focus_prev(); }
                cx.notify();
            }))
            .capture_any_mouse_down(cx.listener(|s, _, _, cx| {
                if std::mem::take(&mut s.keyboard) {
                    cx.notify();
                }
            }));
        if let Some(editor) = &self.editor_project {
            return with_caption(window, &p, editor.image(&p, base, &self.hub.cfg, cx));
        }
        if self.welcome {
            return with_caption(window, &p, self.image_welcome(&p, base, cx));
        }
        let scroll = |d: Div| self.scroll.wrap(&p, div().id(("content", self.screen.number())).px(px(12.)).pb_4().child(d)).size_full();
        let (content, bar) = match self.screen {
            Screen::Main => (self.main(&p, cx).size_full(), Some(self.bar_main(&p, cx))),
            Screen::Developer => (scroll(self.developer(&p, cx)), self.bar_item(&p, cx)),
            Screen::Kind(_) | Screen::Detail(_) => (scroll(self.detail(&p, cx)), self.bar_item(&p, cx)),
            Screen::Info => (scroll(self.detail(&p, cx)), None),
            Screen::Quarantine => (scroll(self.quarantine(&p, cx)), self.bar_quarantine(&p, cx)),
            Screen::About => (scroll(self.about(&p)), None),
            Screen::Changes => (scroll(self.changes(&p, cx)), None),
            Screen::Explorer => (scroll(self.explorer(&p, cx)), None),
            Screen::Big => (scroll(self.big(&p, cx)), self.bar_item(&p, cx)),
            Screen::Trash => (scroll(self.trash(&p, cx)), self.bar_trash(&p, cx)),
            Screen::Root => (scroll(self.root(&p, cx)), None),
            Screen::History => {
                let (list, bar) = self.history(&p, cx);
                (scroll(list), bar)
            }
            Screen::AppEntry => (scroll(self.app(&p, cx)), self.bar_app(&p, cx)),
            Screen::Settings => (scroll(self.settings(&p, cx)), None),
            Screen::Operation(n) => (scroll(self.operation(&p, n, cx)), None),
        };
        let view = self.serve_menu(base, window, cx)
            .on_key_down(cx.listener(Self::quick_look))
            .on_action(cx.listener(|s, _: &Step, w, cx| {
                if s.focus_ring_find.is_focused(w) && s.dialog.is_none() {
                    s.filter_mut().input = Default::default();
                    s.focus_ring.focus(w);
                    s.outcome_changed(cx);
                    return;
                }
                if s.close_dialog(cx).is_none() {
                    if s.screen == Screen::Explorer && s.explorer.depth() > 0 {
                        s.explorer_back(s.explorer.depth() - 1, cx);
                    } else {
                        s.open(s.screen.parent(), cx);
                    }
                }
                cx.notify();
            }))
            .child(self.sidebar(&p, cx))
            .child(
                div().flex_1().min_w_0().h_full().flex().flex_col()
                    .child(self.head(&p, title, cx))
                    .children(self.tool_filter(&p, cx))
                    .children(self.message(&p, cx))
                    .child(div().flex_1().min_h_0().overflow_hidden().child(motion::enter((if self.pending_contains() { "bayangan" } else { "layar" }, self.screen.number()), self.direction, content)))
                    .child(self.footer(&p, bar)),
            )
            .children(self.image_dialog(&p, cx));
        with_caption(window, &p, view)
    }
}

struct Mistake(SharedString);

impl Render for Mistake {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let p = palette(window);
        with_caption(window, &p, div().size_full().flex().flex_col().gap_3().p_8().pt(px(48.)).bg(p.background).text_color(p.text).font_family(".SystemUIFont")
            .child(div().title_page().child(t!("The togok config could not be read").to_string()))
            .child(div().text_sm().child(self.0.clone()))
            .child(div().text_sm().text_color(p.dim).child(t!("Fix that file, then open the app again. Nothing was changed.").to_string())))
    }
}

fn with_caption(window: &Window, p: &Palette, body: Div) -> Div {
    match frame::caption_bar(window, p) {
        Some(bar) => div().size_full().flex().flex_col().child(bar).child(body.flex_1().min_h_0()),
        None => body,
    }
}

fn options(cx: &App, width: f32, height: f32) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(width), px(height)), cx))),
        window_min_size: Some(size(px(window_state::SMALLEST.0), px(window_state::SMALLEST.1))),
        titlebar: Some(TitlebarOptions { title: Some(crate::channel::NAME.into()), appears_transparent: true, traffic_light_position: None }),
        app_id: Some(crate::channel::BUNDLE_ID.into()),
        ..Default::default()
    }
}


fn dont_disconnect(p: &Hub) -> bool {
    let k = p.view();
    k.update_progress.phase == Phase::Memasang || matches!(k.job, Some((k, _)) if k != Job::Scan)
}

fn common(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-q", Exit, None),
        KeyBinding::new("cmd-w", Exit, None),
        KeyBinding::new("ctrl-q", Exit, None),
        KeyBinding::new("ctrl-w", Exit, None),
        KeyBinding::new("escape", Step, None),
        KeyBinding::new("tab", Next, None),
        KeyBinding::new("shift-tab", Previous, None),
    ]);
    menu::install(cx);
    cx.on_window_closed(|cx| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
    cx.activate(true);
}

pub fn spawn(cfg: Config) -> i32 {
    crate::sys::hide_console();
    let hub = Hub::new(cfg);
    Application::new().with_assets(Icon).run(move |cx| {
        crate::sys::show_app_icon();
        let p = hub.clone();
        cx.on_action(move |_: &Exit, cx| {
            if !dont_disconnect(&p) {
                cx.quit();
            }
        });
        common(cx);
        let o = window_state::options_cursor(&hub.cfg, cx);
        let outcome = cx.open_window(o, |window, cx| {
            let p = hub.clone();
            window.on_window_should_close(cx, move |_, _| !dont_disconnect(&p));
            cx.new(|cx| AppWindow::new(hub, window, cx))
        });
        if let Err(e) = outcome {
            eprintln!("togok: jendela tidak bisa dibuka: {e}");
            cx.quit();
        }
    });
    0
}

pub fn show_mistake(message: String) -> i32 {
    crate::sys::hide_console();
    eprintln!("togok: {message}");
    Application::new().run(move |cx| {
        crate::sys::show_app_icon();
        cx.on_action(|_: &Exit, cx| cx.quit());
        common(cx);
        let o = options(cx, 800., 480.);
        if cx.open_window(o, |_, cx| cx.new(|_| Mistake(message.into()))).is_err() {
            cx.quit();
        }
    });
    1
}
