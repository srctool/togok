

use crate::apps::{self, AppEntry};
use crate::big_files;
use crate::git::commit;
use crate::history::{self, Kind, Recorder, Operation};
use crate::language::Text;
use crate::leftovers::{AppInstalled, LeftoverRoot};
use crate::quarantine::{self, Content};
use crate::measurements::{self, Summary};
use crate::removed_apps;
use crate::rules::{Config, Category, Level};
use crate::running;
use crate::safety::mark_used;
use crate::scan::{Item, discard_child, scan_all};
use crate::t;
use crate::trash::{self, TrashItem, Error};
use crate::update::Release;
use crate::util::*;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

pub type Id = u64;

pub fn item(n: usize) -> Text {
    if n == 1 { t!("1 item") } else { t!("{0} items", n) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Job {
    Scan,
    Clean,
    Restore,
    Delete,
    Detach,
    EmptyTrash,
    DeleteHistory,
    Commit,
}

#[derive(Clone, Debug, Default)]
pub struct Outcome {
    pub count: usize,
    pub size: u64,
    
    pub via: Vec<(String, Text)>,
    
    pub failed_items: Vec<(String, Text)>,
    
    pub failed: Option<Text>,
    
    pub free: Option<(u64, u64)>,
}

impl Outcome {
    fn failed(s: Text) -> Self {
        Self { failed: Some(s), ..Self::default() }
    }

    fn merge(&mut self, h: Self) {
        self.count += h.count;
        self.size += h.size;
        self.via.extend(h.via);
        self.failed_items.extend(h.failed_items);
        self.failed = self.failed.take().or(h.failed);
    }
}

#[derive(Clone, Debug)]
pub struct ContentQuarantine {
    pub session: PathBuf,
    pub content: Content,
    pub kind: Text,
}


#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Searching {
    #[default]
    Pending,
    
    Running { again: bool },
    Done,
}


#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Pending,
    Checking,
    Latest,
    Found,
    
    Downloading(u64),
    Ready,
    Memasang,
    
    Installed,
}

#[derive(Clone, Debug, Default)]
pub struct UpdateProgress {
    pub phase: Phase,
    pub release: Option<Release>,
    
    pub error: Option<Text>,
}

#[derive(Default)]
pub struct State {
    pub items: BTreeMap<Id, Item>,
    pub held: HashMap<Id, Text>,
    pub already_scan: bool,
    pub big: Searching,
    
    pub needs_scan: bool,
    
    original: HashMap<Id, Item>,
    
    new_excluded: Vec<PathBuf>,
    pub job: Option<(Job, Text)>,
    pub outcome: Option<(Job, Outcome)>,
    pub quarantine: Vec<ContentQuarantine>,
    
    pub history: Vec<Operation>,
    pub measurements: Vec<Summary>,
    pub last_scan: Option<i64>,
    pub measurement_error: Option<Text>,
    pub app: Option<Vec<AppEntry>>,
    measuring: bool,
    
    measure_again: bool,
    pub root: Option<Vec<LeftoverRoot>>,
    
    pub trash: Option<Result<Vec<TrashItem>, Error>>,
    loading_trash: bool,
    pub update_progress: UpdateProgress,
    pub disk: (u64, u64),
    
    pub version: u64,
    number: Id,
}

pub struct Hub {
    pub cfg: Config,
    state: Mutex<State>,
    
    open: Mutex<BTreeSet<String>>,
    checking_open: AtomicBool,
}


const ORDER: [&[Category]; 7] = [
    &[Category::Cache, Category::Junk],
    &[Category::Xcode],
    &[Category::Leftover],
    &[Category::Android],
    &[Category::Note],
    &[Category::Active],
    &[Category::Dev, Category::Project],
];

impl State {
    fn update_measurements(&mut self, result: std::io::Result<Vec<Summary>>) {
        match result {
            Ok(scans) => { self.measurements = scans; self.measurement_error = None; }
            Err(e) => self.measurement_error = Some(t!("Couldn’t update scan history. {0}", e.to_string())),
        }
    }

    pub fn allowed_set_folder(&self) -> bool {
        self.job.is_none() && !self.replacing_app() && !matches!(self.big, Searching::Running { .. })
    }

    pub fn scan(&self) -> bool {
        matches!(self.job, Some((Job::Scan, _)))
    }

    
    pub fn replacing_app(&self) -> bool {
        matches!(self.update_progress.phase, Phase::Memasang | Phase::Installed)
    }

    
    fn replace_items(&mut self, old: impl Fn(&Item) -> bool, new: Vec<Item>) {
        self.items.retain(|_, i| !old(i));
        self.add_items(new);
        let Self { items, held, original, .. } = self;
        held.retain(|id, _| items.contains_key(id));
        original.retain(|id, _| items.contains_key(id));
    }

    
    
    pub fn shown_big(&self) -> HashSet<Id> {
        let (big, other): (Vec<_>, Vec<_>) = self.items.iter().partition(|(_, i)| i.category == Category::Big);
        let deputy = |b: &Item| {
            let loading = other.iter().filter(|(_, w)| !w.ignored && at_inside(&b.path, &w.path));
            loading.max_by_key(|(_, w)| (w.level != Level::Note, w.path.as_os_str().len())).map(|(id, _)| **id)
        };
        big.iter().map(|(id, b)| if b.level == Level::Note && !b.ignored { deputy(b).unwrap_or(**id) } else { **id }).collect()
    }

    fn add_items(&mut self, new: Vec<Item>) {
        for i in new {
            self.number += 1;
            self.items.insert(self.number, i);
        }
    }
}

impl Hub {
    pub fn new(cfg: Config) -> Arc<Self> {
        let p = Arc::new(Self { cfg, state: Mutex::default(), open: Mutex::default(), checking_open: AtomicBool::new(false) });
        p.reload();
        p.change(|k| {
            k.update_measurements(measurements::read(&p.cfg));
            k.last_scan = k.measurements.last().map(|s| s.time);
        });
        p
    }

    pub fn view(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn change<R>(&self, f: impl FnOnce(&mut State) -> R) -> R {
        let mut k = self.view();
        k.version += 1;
        f(&mut k)
    }

    
    pub fn refresh_disk(&self) {
        let reading = disk(&self.cfg.home);
        self.change(|k| k.disk = reading);
    }

    pub fn reload(&self) {
        let content = quarantine::list(&self.cfg)
            .into_iter()
            .flat_map(|(s, d)| d.into_iter().map(move |i| (s.clone(), i)))
            .map(|(session, content)| ContentQuarantine { kind: quarantine::kind_content(&content, &self.cfg).into(), session, content })
            .collect();
        let (d, r) = (disk(&self.cfg.home), history::read(&self.cfg));
        self.change(|k| (k.quarantine, k.disk, k.history) = (content, d, r));
    }

    
    fn start(self: &Arc<Self>, job: Job, f: impl FnOnce(&Hub) -> Outcome + Send + 'static) -> bool {
        let can = self.change(|k| {
            let can = k.job.is_none() && !k.replacing_app();
            if can {
                (k.job, k.outcome) = (Some((job, t!("Starting"))), None);
            }
            can
        });
        if can {
            let p = self.clone();
            let before = disk(&self.cfg.home).1;
            std::thread::spawn(move || {
                let mut outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&p)))
                    .unwrap_or_else(|_| Outcome { failed: Some(t!("something went wrong inside the app")), ..Outcome::default() });
                outcome.free = Some((before, disk(&p.cfg.home).1));
                p.reload();
                p.change(|k| (k.job, k.outcome) = (None, Some((job, outcome))));
            });
        }
        can
    }

    
    pub(crate) fn commit(self: &Arc<Self>, r: Arc<commit::Review>, task: commit::Task)
        -> Option<futures_channel::oneshot::Receiver<Result<commit::Outcome, Text>>> {
        let (tx, rx) = futures_channel::oneshot::channel();
        self.start(Job::Commit, move |p| {
            p.message(r.method.title());
            let outcome = commit::spawn(&r, task);
            let _ = tx.send(outcome);
            Outcome::default()
        }).then_some(rx)
    }

    fn message(&self, text: Text) {
        self.change(|k| {
            if let Some(x) = &mut k.job {
                x.1 = text;
            }
        });
    }

    pub fn manage_measurements(&self, keep: Option<usize>) -> Result<(), Text> {
        self.change(|k| {
            if k.scan() { return Err(t!("Wait for the scan to finish.")); }
            let result = if let Some(limit) = keep {
                self.cfg.settings.set_measurement_limit(limit)?;
                measurements::store(&self.cfg, None)
            } else {
                measurements::clear(&self.cfg).map(|_| Vec::new())
            };
            k.update_measurements(result);
            k.measurement_error.clone().map_or(Ok(()), Err)
        })
    }

    pub fn scan(self: &Arc<Self>) -> bool {
        self.start(Job::Scan, move |p| {
            p.change(|k| {
                k.replace_items(|i| i.category != Category::Big, vec![]);
                (k.already_scan, k.needs_scan) = (false, false);
            });
            let scope = measurements::scope(&p.cfg);
            for cluster in ORDER {
                let mut new = scan_all(&p.cfg, cluster, p.cfg.min_mb, &|s| p.message(s));
                new.iter_mut().for_each(|i| _ = i.ignore(&p.cfg)); 
                p.change(|k| k.add_items(new));
            }
            let saved = if p.cfg.settings.measurement_limit() > 0 && scope == measurements::scope(&p.cfg) {
                let summary = Summary::capture(scope, p.view().items.values());
                Some(measurements::store(&p.cfg, Some(summary)))
            } else { None };
            p.change(|k| {
                if let Some(result) = saved { k.update_measurements(result); }
                k.last_scan = Some(now());
                k.already_scan = true;
                k.new_excluded.clear(); 
            });
            Outcome::default()
        })
    }

    
    pub fn find_big(self: &Arc<Self>) {
        let progress = self.change(|k| {
            let progress = matches!(k.big, Searching::Running { .. });
            k.big = Searching::Running { again: progress };
            progress
        });
        if progress {
            return;
        }
        let p = self.clone();
        std::thread::spawn(move || while p.find_big_once() {});
    }

    
    fn find_big_once(&self) -> bool {
        let mut found = big_files::find(&self.cfg);
        mark_used(&mut found, &self.cfg);
        self.change(|k| {
            found.iter_mut().for_each(|i| _ = i.ignore(&self.cfg)); 
            k.replace_items(|i| i.category == Category::Big, found);
            k.new_excluded.clear();
            let again = k.big == Searching::Running { again: true };
            k.big = if again { Searching::Running { again: false } } else { Searching::Done };
            again
        })
    }

    
    
    pub fn set_folder(&self, folder: &[&std::path::Path]) -> Result<bool, Text> {
        self.change_project(|| {
            let old = self.cfg.project.current();
            
            for p in folder {
                if !old.dev_roots.iter().any(|r| r == p) {
                    std::fs::read_dir(p).map_err(|e| t!("Could not open {0}. {1}", self.cfg.short(p), e.to_string()))?;
                }
            }
            self.cfg.project.set_folder(folder)?;
            Ok(self.cfg.project.current().dev_roots != old.dev_roots)
        })
    }

    pub(crate) fn mark_project(&self, list: &[(PathBuf, crate::projects::Mark)]) -> Result<bool, Text> {
        self.change_project(|| {
            let project = self.cfg.project.current();
            for (path, _) in list {
                if !project.at_inside_root(path) || !path.is_dir() || crate::util::real(path) != *path {
                    return Err(t!("A project folder changed. Reopen the list and try again."));
                }
            }
            if list.is_empty() && project.known { return Ok(false); }
            self.cfg.project.mark(list)?;
            Ok(true)
        })
    }

    fn change_project(&self, save: impl FnOnce() -> Result<bool, Text>) -> Result<bool, Text> {
        self.change(|k| {
            if !k.allowed_set_folder() { return Err(t!("Wait for the current task to finish.")); }
            if !save()? { return Ok(false); }
            let again = k.already_scan;
            k.replace_items(|_| true, vec![]);
            k.big = Searching::Pending;
            k.already_scan = false;
            k.needs_scan = false;
            Ok(again)
        })
    }

    
    pub fn set_min_big(self: &Arc<Self>, mb: u64) -> Result<(), Text> {
        self.cfg.settings.set_min_big(mb)?;
        let opened = self.change(|k| k.big != Searching::Pending);
        if opened {
            self.find_big();
        }
        Ok(())
    }

    pub fn clean(self: &Arc<Self>, ids: Vec<Id>) -> bool {
        self.start(Job::Clean, move |p| {
            let select = {
                let k = p.view();
                ids.iter().filter_map(|i| k.items.get(i)).filter(|i| i.level != Level::Note).cloned().collect()
            };
            let select = discard_child(select);
            p.message(t!("Stashing {0}", item(select.len())));
            let h = match quarantine::relocate(&select, &p.cfg) {
                Ok(h) => h,
                Err(e) => return Outcome { failed: Some(e.to_string().into()), ..Outcome::default() },
            };
            p.change(|k| {
                
                k.items.retain(|_, i| !h.move_.iter().any(|c| at_inside(&i.path, &c.origin)));
                k.held = k.items.iter()
                    .filter_map(|(id, i)| h.skipped.iter().find(|(j, _)| j.path == i.path).map(|(_, s)| (*id, s.clone())))
                    .collect();
            });
            Outcome {
                count: h.move_.len(),
                size: h.move_.iter().map(|c| c.size).sum(),
                via: h.skipped.iter().map(|(i, s)| (p.cfg.short(&i.path), s.clone())).collect(),
                failed: None,
                ..Outcome::default()
            }
        })
    }

    fn selection(&self, select: &[PathBuf]) -> Vec<ContentQuarantine> {
        self.view().quarantine.iter().filter(|c| select.contains(&c.content.quarantine)).cloned().collect()
    }

    pub fn restore(self: &Arc<Self>, select: Vec<PathBuf>) -> bool {
        self.restore_reviewed(self.selection(&select), quarantine::RestoreMode::Skip)
    }

    pub fn restore_reviewed(self: &Arc<Self>, list: Vec<ContentQuarantine>, mode: quarantine::RestoreMode) -> bool {
        if list.is_empty() { return false; }
        self.start(Job::Restore, move |p| {
            let mut record = match Recorder::start(&p.cfg, Kind::Restore) {
                Ok(c) => c,
                Err(e) => return Outcome { failed: Some(e.to_string().into()), ..Outcome::default() },
            };
            let mut h = Outcome::default();
            for (n, c) in list.iter().enumerate() {
                p.message(t!("Restoring {0} of {1}", n + 1, list.len()));
                match quarantine::restore_with(&c.session, Some(std::slice::from_ref(&c.content.quarantine)), &p.cfg, &mut record, &mode, Some(&c.content)) {
                    Ok((recover, via)) => {
                        h.count += recover.len();
                        h.size += recover.iter().map(|x| x.size).sum::<u64>();
                        h.via.extend(via.into_iter().map(|(a, s)| (p.cfg.short(&a), s)));
                    }
                    Err(e) => h.failed_items.push((p.cfg.short(&c.content.origin), e.to_string().into())),
                }
            }
            h
        })
    }

    
    pub fn delete(self: &Arc<Self>, select: Vec<PathBuf>) -> bool {
        self.start(Job::Delete, move |p| {
            let mut record = match Recorder::start(&p.cfg, Kind::Delete) {
                Ok(c) => c,
                Err(e) => return Outcome { failed: Some(e.to_string().into()), ..Outcome::default() },
            };
            let (list, mut h) = (p.selection(&select), Outcome::default());
            for (n, c) in list.iter().enumerate() {
                p.message(t!("Deleting {0} of {1}: {2}", n + 1, list.len(), p.cfg.short(&c.content.origin)));
                match quarantine::delete(&c.session, Some(std::slice::from_ref(&c.content.quarantine)), &p.cfg, &mut record) {
                    Ok(()) => (h.count, h.size) = (h.count + 1, h.size + c.content.size),
                    Err(e) => h.failed_items.push((p.cfg.short(&c.content.origin), e.to_string().into())),
                }
            }
            h
        })
    }

    
    pub fn load_trash(self: &Arc<Self>) {
        if self.change(|k| std::mem::replace(&mut k.loading_trash, true)) {
            return;
        }
        let p = self.clone();
        std::thread::spawn(move || {
            let content = trash::open(&p.cfg).content();
            p.change(|k| (k.trash, k.loading_trash) = (Some(content), false));
        });
    }

    
    pub fn empty_trash(self: &Arc<Self>, entry: Vec<TrashItem>) -> bool {
        let this = self.clone();
        self.start(Job::EmptyTrash, move |p| {
            p.message(t!("Emptying the Trash"));
            let mut record = match Recorder::start(&p.cfg, Kind::Empty) {
                Ok(c) => c,
                Err(e) => return Outcome::failed(e.to_string().into()),
            };
            let (folder, mut h) = (trash::folder(&p.cfg), Outcome::default());
            let outcome = trash::open(&p.cfg).empty(&entry, &mut |b| {
                let size = b.size.unwrap_or(0);
                (h.count, h.size) = (h.count + 1, h.size + size);
                if let Err(e) = record.record_path(&folder.join(&b.name), size, "Trash".into(), String::new()) {
                    h.failed = Some(t!("history could not be written: {0}", e.to_string()));
                }
            });
            match outcome {
                Ok(leftover) => h.failed_items = leftover,
                Err(g) => h.failed = Some(g.into()),
            }
            this.load_trash();
            h
        })
    }

    pub fn delete_history(self: &Arc<Self>) -> bool {
        self.start(Job::DeleteHistory, |p| match history::empty(&p.cfg) {
            Ok(()) => Outcome { count: p.view().history.len(), ..Outcome::default() },
            Err(e) => Outcome::failed(e.to_string().into()),
        })
    }

    
    
    pub fn load_app(self: &Arc<Self>, measure_again: bool) {
        let progress = self.change(|k| {
            k.measure_again = k.measuring;
            std::mem::replace(&mut k.measuring, true)
        });
        if progress {
            return;
        }
        let p = self.clone();
        std::thread::spawn(move || {
            let apps = apps::list(&p.cfg);
            p.change(|k| if k.app.is_none() { k.app = Some(apps.clone()) });
            let root = removed_apps::root(&p.cfg);
            let mut gone = removed_apps::gone(&p.cfg, &root);
            let all = p.change(|k| {
                
                let old: Vec<AppEntry> = k.app.take().unwrap_or_default();
                let mut remember = old.clone();
                remember.retain(|a| !a.path.exists() && (a.data.iter().any(|d| d.0.exists()) || a.review.iter().any(|d| d.0.exists())) && !gone.iter().any(|h| h.path == a.path));
                remember.iter().filter(|a| !a.leftover).for_each(|a| removed_apps::record(&p.cfg, &a.name, &a.id));
                remember.iter_mut().for_each(|a| (a.leftover, a.key) = (true, None));
                gone.iter_mut().for_each(|h| h.data.retain(|d| !remember.iter().any(|a| a.data.iter().any(|x| x.0 == d.0) || a.review.iter().any(|x| x.0 == d.0))));
                gone.retain(|h| !h.clean());
                let mut all: Vec<AppEntry> = apps.into_iter().chain(remember).chain(gone).collect();
                if !measure_again {
                    for a in &mut all {
                        let path_set = |a: &AppEntry| a.data.iter().map(|d| d.0.clone()).chain(a.review.iter().map(|d| d.0.clone())).collect::<BTreeSet<_>>();
                        if let Some(l) = old.iter().find(|l| l.measured && l.path == a.path && path_set(l) == path_set(a)) {
                            (a.size, a.data, a.review, a.measured, a.note) = (l.size, l.data.clone(), l.review.clone(), true, l.note.clone());
                            if a.leftover {
                                a.opened = l.opened.clone();
                            }
                        }
                    }
                }
                (k.app, k.root) = (Some(all.clone()), Some(root));
                all.retain(|a| !a.measured);
                all
            });
            parallel(all, |mut a| {
                a.measure();
                p.change(|k| {
                    if let Some(x) = k.app.iter_mut().flatten().find(|x| x.path == a.path) {
                        *x = a;
                    }
                });
            });
            let again = p.change(|k| {
                k.measuring = false;
                k.app.iter_mut().for_each(|v| v.sort_by_key(|a| std::cmp::Reverse(a.total())));
                std::mem::take(&mut k.measure_again)
            });
            if again {
                p.load_app(false);
            }
        });
    }

    
    
    pub fn check_open(self: &Arc<Self>, force: bool) {
        if self.view().job.is_some() || self.checking_open.swap(true, Ordering::AcqRel) {
            return;
        }
        let p = self.clone();
        std::thread::spawn(move || {
            let current = running::app_open();
            let changed = std::mem::replace(&mut *p.open.lock().unwrap_or_else(|e| e.into_inner()), current.clone()) != current;
            if force || changed {
                p.refresh_open();
            }
            p.checking_open.store(false, Ordering::Release);
        });
    }

    fn refresh_open(&self) {
        let mut copy = self.view().items.clone();
        mark_used(copy.values_mut(), &self.cfg);
        let same = |k: &State| k.items.iter().all(|(id, i)| copy.get(id).is_none_or(|s| s.used == i.used));
        if same(&self.view()) {
            return; 
        }
        self.change(|k| {
            for (id, i) in &mut k.items {
                
                if let Some(s) = copy.remove(id).filter(|_| i.level != Level::Note) {
                    i.used = s.used;
                }
            }
        });
    }

    
    pub fn quiet(&self) -> bool {
        let k = self.view();
        let updating = matches!(k.update_progress.phase, Phase::Checking | Phase::Downloading(_) | Phase::Memasang);
        k.job.is_none() && !self.checking_open.load(Ordering::Acquire) && !k.measuring && !k.loading_trash && !updating && !matches!(k.big, Searching::Running { .. })
    }

    pub fn seeing_trash(&self) -> bool {
        self.view().loading_trash
    }

    pub fn measuring_app(&self) -> bool {
        self.view().measuring
    }

    
    
    pub fn detach(self: &Arc<Self>, list: Vec<PathBuf>) -> bool {
        let this = self.clone();
        self.start(Job::Detach, move |_p| this.detach_list(list))
    }

    fn detach_list(self: &Arc<Self>, list: Vec<PathBuf>) -> Outcome {
        let apps = AppInstalled::new(&self.cfg.folder_app);
        let (mut outcome, mut gone) = (Outcome::default(), Vec::new());
        for path in list {
            let app = self.view().app.iter().flatten().find(|a| a.path == path).cloned();
            match app {
                None => outcome.merge(Outcome::failed(t!("the app is no longer in the list"))),
                Some(a) if path.exists() => outcome.merge(self.detach_one(&a)),
                Some(a) if apps.has(&a.name, &a.id.to_lowercase()) => outcome.merge(Outcome::failed(t!("{0} is installed again; refresh the list first", &a.name))),
                Some(a) => gone.push(a),
            }
        }
        if !gone.is_empty() {
            outcome.merge(self.save_leftover(gone));
        }
        self.load_app(false);
        outcome
    }

    /// Quit the running app (best effort), then uninstall it in one session.
    pub fn quit_and_detach(self: &Arc<Self>, id: String, path: PathBuf) -> bool {
        let this = self.clone();
        self.start(Job::Detach, move |_p| {
            running::quit_app(&id, &path);
            this.detach_list(vec![path])
        })
    }

    fn outcome_move(&self, h: &quarantine::Outcome) -> Outcome {
        self.change(|k| k.items.retain(|_, i| !h.move_.iter().any(|c| at_inside(&i.path, &c.origin))));
        Outcome {
            count: h.move_.len(),
            size: h.move_.iter().map(|c| c.size).sum(),
            via: h.skipped.iter().map(|(i, s)| (self.cfg.short(&i.path), s.clone())).collect(),
            failed: None,
            ..Outcome::default()
        }
    }

    
    fn refresh(&self, app: AppEntry) {
        self.change(|k| {
            k.root = None;
            let Some(v) = &mut k.app else { return };
            if !app.leftover || !app.clean() {
                v.iter_mut().filter(|a| a.path == app.path).for_each(|a| *a = app.clone());
            } else {
                v.retain(|a| a.path != app.path);
            }
        });
    }

    fn save_leftover(&self, apps: Vec<AppEntry>) -> Outcome {
        self.message(if apps.len() == 1 { t!("Stashing data of {0}", &apps[0].name) } else { t!("Stashing data of {0} apps", apps.len()) });
        let h = match quarantine::save_leftover(apps.iter().map(|a| (a.name.clone(), a.items())).collect(), &self.cfg) {
            Ok(h) => h,
            Err(e) => return Outcome::failed(e.to_string().into()),
        };
        for mut a in apps {
            a.data.retain(|d| d.0.exists());
            a.leftover = true;
            self.refresh(a);
        }
        self.outcome_move(&h)
    }

    fn detach_one(&self, old: &AppEntry) -> Outcome {
        let path = &old.path;
        self.message(t!("Uninstalling {0}", &old.name));
        let Some(mut app) = apps::list(&self.cfg).into_iter().find(|a| a.path == *path) else {
            return Outcome::failed(t!("the app changed; refresh the list first"));
        };
        app.measure();
        if let Some(s) = app.key {
            return Outcome::failed(s);
        }
        let h = match quarantine::detach(&app.name, &app.items(), &self.cfg) {
            Ok(h) => h,
            Err(e) => return Outcome::failed(e.to_string().into()),
        };
        let mut outcome = self.outcome_move(&h);
        app.data.retain(|d| d.0.exists());
        if !path.exists() {
            removed_apps::record(&self.cfg, &app.name, &app.id);
            app = apps::remaining(&app, &self.cfg);
            app.measure();
            app.leftover = true;
            outcome.via.extend(app.withheld.iter().map(|(p, s)| (self.cfg.short(p), s.clone())));
        }
        self.refresh(app);
        outcome
    }

    
    pub fn clean_data(self: &Arc<Self>, app: PathBuf) -> bool {
        self.start(Job::Detach, move |p| {
            let Some(mut a) = apps::list(&p.cfg).into_iter().find(|x| x.path == app) else {
                return Outcome::failed(t!("the app changed; refresh the list first"));
            };
            a.measure();
            let items = a.cache_items(&p.cfg);
            if items.is_empty() {
                return Outcome::failed(t!("no cache left for {0}", &a.name));
            }
            p.message(t!("Cleaning {0}", &a.name));
            let h = match quarantine::stash_cache(&a.name, &items, &p.cfg) {
                Ok(h) => h,
                Err(e) => return Outcome::failed(e.to_string().into()),
            };
            let outcome = p.outcome_move(&h);
            a.data.retain(|d| d.0.exists());
            p.refresh(a);
            outcome
        })
    }

    
    
    pub fn exclude(self: &Arc<Self>, list: &[PathBuf]) -> Vec<Text> {
        let (mut enter, mut failed) = (Vec::new(), Vec::new());
        for p in list {
            match self.cfg.except.add(p) {
                Ok(()) => enter.push(p.clone()),
                Err(s) => failed.push(s),
            }
        }
        self.change(|k| {
            if k.already_scan || k.big == Searching::Done {
                k.new_excluded.extend(enter);
            }
        });
        self.except_changed();
        failed
    }

    
    pub fn cancel_except(self: &Arc<Self>, list: &[PathBuf]) -> Result<(), Text> {
        let mut find_big = false;
        let outcome = list.iter().try_for_each(|p| {
            self.cfg.except.delete(p)?;
            self.change(|k| {
                let n = k.new_excluded.len();
                k.new_excluded.retain(|x| x != p);
                let pending_measured = k.new_excluded.len() == n;
                k.needs_scan |= pending_measured && k.already_scan;
                find_big |= pending_measured && k.big != Searching::Pending;
            });
            Ok(())
        });
        self.except_changed();
        if find_big {
            self.find_big();
        }
        outcome
    }

    fn except_changed(self: &Arc<Self>) {
        let apps = self.change(|k| {
            let State { items, original, .. } = k;
            items.retain(|id, i| {
                let pristine = i.clone();
                if i.ignore(&self.cfg) {
                    if !pristine.ignored {
                        original.insert(*id, pristine);
                    }
                    return true;
                }
                match original.remove(id) {
                    Some(x) => *i = x,
                    None => return !i.ignored, 
                }
                true
            });
            k.held.retain(|id, _| k.items.get(id).is_some_and(|i| !i.ignored));
            k.root = None;
            k.app.is_some()
        });
        if apps {
            self.load_app(false);
        }
    }

    
    fn step(self: &Arc<Self>, allowed: impl Fn(&State) -> bool, while_: Phase, f: impl FnOnce(&Hub) -> Result<Phase, Text> + Send + 'static) -> bool {
        if !crate::channel::PRODUCTION && self.cfg.source.app.is_none() {
            return false;
        }
        let original = self.change(|k| {
            allowed(k).then(|| {
                k.update_progress.error = None;
                std::mem::replace(&mut k.update_progress.phase, while_)
            })
        });
        let Some(original) = original else { return false };
        let p = self.clone();
        std::thread::spawn(move || {
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&p))).unwrap_or_else(|_| Err(t!("something went wrong inside the app")));
            p.change(|k| match outcome {
                Ok(t) => k.update_progress.phase = t,
                Err(g) => (k.update_progress.phase, k.update_progress.error) = (original, Some(g)),
            });
        });
        true
    }

    fn release(&self) -> Result<Release, Text> {
        self.view().update_progress.release.clone().ok_or(t!("there is no update"))
    }

    
    pub fn check_update_progress(self: &Arc<Self>) -> bool {
        self.step(|k| matches!(k.update_progress.phase, Phase::Pending | Phase::Latest | Phase::Found), Phase::Checking, |p| {
            let release = p.cfg.source.find()?;
            let phase = if release.is_some() { Phase::Found } else { Phase::Latest };
            p.change(|k| k.update_progress.release = release);
            Ok(phase)
        })
    }

    pub fn fetch_update_progress(self: &Arc<Self>) -> bool {
        self.step(|k| k.update_progress.phase == Phase::Found, Phase::Downloading(0), |p| {
            let mut last = 0;
            p.cfg.source.fetch(&p.release()?, &mut |n| {
                if n != std::mem::replace(&mut last, n) {
                    p.change(|k| k.update_progress.phase = Phase::Downloading(n));
                }
            })?;
            Ok(Phase::Ready)
        })
    }

    
    
    pub fn install_update_progress(self: &Arc<Self>) -> bool {
        let allowed = |k: &State| k.update_progress.phase == Phase::Ready && (k.job.is_none() || k.scan());
        self.step(allowed, Phase::Memasang, |p| p.cfg.source.install(&p.release()?).map(|()| Phase::Installed))
    }

    
    pub fn load_root(self: &Arc<Self>) {
        let p = self.clone();
        std::thread::spawn(move || {
            let r = removed_apps::root(&p.cfg);
            p.change(|k| k.root = Some(r));
        });
    }
}
