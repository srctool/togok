
use crate::apps::{self, Owner};
use crate::git::{self, Status};
use crate::impact::Impact;
use crate::language::Text;
use crate::leftovers;
use crate::rules::*;
use crate::safety::{mark_used, forbidden, worktree_protected};
use crate::t;
use crate::util::*;
use std::cell::LazyCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use crate::sys;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Item {
    pub category: Category,
    pub path: PathBuf,
    pub level: Level,
    pub reason: Text,
    pub size: u64,
    pub last: String,
    pub process: Vec<String>,
    
    pub kind: String,
    
    pub project: Option<PathBuf>,
    pub dependency: bool,
    pub impact: Impact,
    
    pub activity: i64,
    
    pub at_risk: bool,
    
    pub ignored: bool,
    
    pub used: Option<Text>,
    
    pub locked: bool,
    
    pub folder: bool,
}

impl Item {
    pub fn new(category: Category, path: PathBuf, level: Level, reason: impl Into<Text>) -> Self {
        Self { category, folder: false, path, level, reason: reason.into(), size: 0, last: String::new(), process: vec![], kind: String::new(), project: None, dependency: false, impact: Impact::default(), activity: 0, at_risk: false, ignored: false, used: None, locked: false }
    }

    pub fn stamp(&mut self) {
        if self.last.is_empty() && self.category != Category::Project {
            self.last = date_change(&self.path);
        }
        if !self.folder {
            self.folder = self.path.is_dir();
        }
    }

    
    pub fn can(&self) -> bool {
        self.level != Level::Note && self.used.is_none()
    }

    
    pub fn ignore(&mut self, cfg: &Config) -> bool {
        let Some(s) = cfg.except.reason(&self.path) else { return false };
        (self.level, self.reason, self.size, self.at_risk, self.ignored, self.used) = (Level::Note, s, 0, false, true, None);
        true
    }

    fn typed(mut self, j: &str) -> Self {
        self.kind = j.to_string();
        self
    }
    fn impactful(mut self, d: Impact) -> Self {
        self.impact = d;
        self
    }
    fn with_process(mut self, p: &[String]) -> Self {
        self.process = p.to_vec();
        self
    }
}



fn root_project(path: &Path, cfg: &Config) -> Option<PathBuf> {
    let project = cfg.project.current();
    let parent = path.parent()?;
    let root = project.root_from(parent)?;
    let relative = parent.strip_prefix(root).ok()?;
    for p in parent.ancestors().take(relative.components().count() + 1) {
        if project.has_build.iter().any(|a| a == p) || p.join(".git").exists() {
            return Some(p.to_path_buf());
        }
    }
    if cfg.rule.artifact_for(path).is_some_and(|a| !a.marker.is_empty()) {
        return Some(parent.to_path_buf());
    }
    Some(relative.iter().next().map_or_else(|| root.to_path_buf(), |name| root.join(name)))
}

fn content_size(items: Vec<Item>, cfg: &Config) -> Vec<Item> {
    parallel(items, |mut i| {
        if matches!(i.category, Category::Dev | Category::Active) {
            i.project = root_project(&i.path, cfg);
        }
        if !i.ignore(cfg) {
            let (size, latest) = measure(&i.path);
            i.size = size;
            if i.project.is_some() { i.activity = latest; }
        }
        i
    })
}


pub fn value_artifact(folder: &Path, cfg: &Config) -> Option<(Level, Text, Impact)> {
    if !fs::symlink_metadata(folder).is_ok_and(|m| m.is_dir()) {
        return None;
    }
    let (rule, parent) = (cfg.rule.artifact_for(folder)?, folder.parent()?);
    let git = git::status(folder);
    if git == Status::Tracked {
        return None;
    }
    let mut doubt: Vec<Text> = Vec::new();
    if git == Status::PendingIgnored {
        doubt.push(t!("not in .gitignore"));
    }
    if git == Status::WithoutGit && rule.doubt_without_git {
        doubt.push(t!("project without git"));
    }
    if folder.join(".git").exists() {
        doubt.push(t!("contains its own git repository"));
    }
    
    let mut impact = rule.impact.unwrap_or_default();
    impact.data |= !doubt.is_empty();
    let project = cfg.project.current();
    if !rule.needs.is_empty() {
        let enough = parent
            .ancestors()
            .take_while(|p| project.at_inside_root(p))
            .take(if rule.needs_until_root { usize::MAX } else { 1 })
            .any(|p| exists(p, &rule.needs));
        if !enough {
            doubt.push(if rule.if_without.is_empty() { t!("no {0}", rule.needs.join("/")) } else { Text::key(rule.if_without.clone(), vec![]) });
        }
    }
    if !project.known {
        doubt.push(t!("no config yet, so active projects are unknown"));
    }
    Some(if doubt.is_empty() { (Level::Safe, t!("can be rebuilt"), impact) } else { (Level::Review, Text::merge(doubt, "; "), impact) })
}



#[derive(Default)]
struct Activity(Vec<(PathBuf, i64)>);

impl Activity {
    fn record(&mut self, folder: &Path, files: &[String]) {
        let latest = files.iter().filter(|n| !matches!(n.as_str(), ".DS_Store" | ".git"))
            .filter_map(|n| fs::symlink_metadata(folder.join(n)).ok())
            .filter(|m| m.is_file()).map(|m| sys::mtime(&m)).max();
        if let Some(ts) = latest { self.0.push((folder.to_path_buf(), ts)); }
    }

    fn absorb(&mut self, other: Activity) {
        self.0.extend(other.0);
    }

    fn merge(self, items: &mut [Item]) {
        let mut time = HashMap::<PathBuf, i64>::new();
        for i in items.iter() {
            if let Some(p) = &i.project {
                let ts = time.entry(p.clone()).or_default();
                *ts = (*ts).max(i.activity);
            }
        }
        if time.is_empty() { return; }
        for (folder, ts) in self.0 {
            for p in folder.ancestors() {
                if let Some(t) = time.get_mut(p) {
                    *t = (*t).max(ts);
                    break;
                }
            }
        }
        for i in items {
            if let Some(p) = &i.project { i.activity = time[p]; }
        }
    }
}


fn search_inside(cfg: &Config, name: &str) -> bool {
    cfg.rule.artifact.iter().any(|a| a.name == name && a.search)
}

fn collect_dev(
    cfg: &Config,
    project: &crate::projects::List,
    root: &Path,
    artifact: &mut Vec<PathBuf>,
    repo: &mut Vec<PathBuf>,
    activity: &mut Option<Activity>,
    pending_search: &mut Vec<PathBuf>,
) {
    walk(root, |root, dirs, files| {
        if project.protected.iter().any(|l| at_inside(root, l)) || cfg.except.loading(root) {
            return vec![];
        }
        if let Some(a) = activity { a.record(root, &files); }
        if dirs.iter().chain(files.iter()).any(|x| x == ".git") {
            repo.push(root.to_path_buf());
        }
        let mut continue_ = Vec::new();
        for d in dirs {
            if d == ".git" {
                continue;
            }
            if cfg.rule.name_artifact(&d) {
                let p = root.join(&d);
                if project.loading_root(&p) {
                    continue_.push(d);
                    continue;
                }
                artifact.push(p.clone());
                if search_inside(cfg, &d) {
                    pending_search.push(p);
                }
                continue;
            }
            continue_.push(d);
        }
        continue_
    });
}

fn find_dev(cfg: &Config, activity: Option<&mut Activity>) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let (mut artifact, mut repo, project) = (Vec::new(), Vec::new(), cfg.project.current());
    let mut pending_search = Vec::new();
    let mut seen_search = HashSet::new();
    let mut local = activity.as_ref().map(|_| Activity::default());
    for root in project.root_scan() {
        collect_dev(cfg, &project, root, &mut artifact, &mut repo, &mut local, &mut pending_search);
    }
    while !pending_search.is_empty() {
        let batch: Vec<PathBuf> = pending_search.drain(..).filter(|p| seen_search.insert(p.clone())).collect();
        let rejected: Vec<PathBuf> = parallel(batch, |p| value_artifact(&p, cfg).is_none().then_some(p)).into_iter().flatten().collect();
        for root in rejected {
            collect_dev(cfg, &project, &root, &mut artifact, &mut repo, &mut local, &mut pending_search);
        }
    }
    if let (Some(dst), Some(src)) = (activity, local) {
        dst.absorb(src);
    }
    (artifact, repo)
}

fn scan_dev(cfg: &Config, artifact: Vec<PathBuf>) -> Vec<Item> {
    let mut items: Vec<Item> = parallel(artifact, |a| {
        let rule = cfg.rule.artifact_for(&a)?;
        let (level, reason, impact) = value_artifact(&a, cfg)?;
        let mut i = Item::new(Category::Dev, a, level, reason).typed(&rule.kind);
        (i.dependency, i.impact) = (rule.dependency, impact);
        Some(i)
    })
    .into_iter()
    .flatten()
    .collect();
    let project = cfg.project.current();
    for t in &cfg.dev_extra {
        let p = t.path.clone();
        if project.at_inside_root(&p) && !project.loading_root(&p) && p.is_dir() && !items.iter().any(|i| i.path == p) && git::status(&p) != Status::Tracked {
            let kind = if t.kind.is_empty() { KIND_OTHER } else { &t.kind };
            items.push(Item::new(Category::Dev, p, Level::Review, Text::key(t.reason.clone(), vec![])).typed(kind).impactful(t.impact));
        }
    }
    content_size(items, cfg)
}

fn scan_active(cfg: &Config, activity: &mut Activity) -> Vec<Item> {
    let (mut items, project) = (Vec::<Item>::new(), cfg.project.current());
    
    let mut already = HashSet::new();
    for root_active in &project.has_build {
        walk(root_active, |root, dirs, files| {
            if cfg.except.loading(root) || !project.allowed_build(root) || !already.insert(root.to_path_buf()) {
                return vec![];
            }
            activity.record(root, files);
            let mut continue_ = Vec::new();
            for d in dirs {
                if d == ".git" || cfg.skip.contains(&d) {
                    continue;
                }
                let p = root.join(&d);
                match cfg.rule.artifact.iter().find(|a| (a.active || !a.search) && a.matches(&p)) {
                    Some(a) => {
                        if !project.loading_root(&p) && git::status(&p) == Status::Ignored {
                            
                            let (level, reason) = if a.active {
                                (Level::Review, Text::key(a.reason_active.clone(), vec![]))
                            } else if a.dependency {
                                (Level::Note, t!("dependencies of an active project, never removed"))
                            } else {
                                (Level::Note, t!("protected output of an active project, never removed"))
                            };
                            let mut i = Item::new(Category::Active, p, level, reason).with_process(&a.process).typed(&a.kind);
                            (i.dependency, i.impact) = (a.dependency, a.impact.unwrap_or_default());
                            items.push(i);
                        }
                    }
                    None if cfg.rule.artifact.iter().any(|a| a.name == d && !a.search) => {}
                    None => continue_.push(d),
                }
            }
            continue_
        });
    }
    content_size(items, cfg)
}

fn scan_project(cfg: &Config, repo: &[PathBuf]) -> Vec<Item> {
    let up = repo.iter().filter(|r| !repo.iter().any(|x| x != *r && at_inside(r, x))).collect();
    let limit = now() - cfg.age_project_days * 86400;
    parallel(up, |r: &PathBuf| {
        let end = git::commit_last(r);
        if end > limit {
            return None;
        }
        let mut i = Item::new(Category::Project, r.clone(), Level::Review, "");
        if i.ignore(cfg) {
            return Some(i);
        }
        let u = measure(r).0;
        if u < cfg.min_mb * MB {
            return None;
        }
        (i.size, i.last) = (u, date(end));
        
        let project = cfg.project.current();
        let content = project.protected.iter().find(|l| at_inside(l, r))
            .map(|l| t!("contains an active or protected project: {0}", cfg.short(l)))
            .or_else(|| project.loading_root(r).then(|| t!("This folder is a project location from Settings or contains one.")))
            .or_else(|| worktree_protected(r, cfg).map(|w| t!("contains a worktree of a protected project: {0}", cfg.short(&w))));
        if let Some(reason) = content {
            (i.level, i.reason) = (Level::Note, reason);
            return Some(i);
        }
        let mut m = Vec::new();
        for x in repo.iter().filter(|x| at_inside(x, r)) {
            let problem = git::problem(x, cfg);
            if problem.is_empty() { continue; }
            let reason = Text::merge(problem, " · ");
            let relative = x.strip_prefix(r).unwrap_or(x);
            m.push(if x == r { reason } else { t!("{0}: {1}", crate::sys::slash(relative), reason) });
        }
        let at_risk = !m.is_empty();
        i.reason = if at_risk {
            t!("May exist only on this Mac: {0}", Text::merge(m, "\n"))
        } else {
            t!("No local Git warnings. Check that your remote is still reachable.")
        };
        i.at_risk = at_risk;
        
        i.impact = Impact { data: at_risk, fetch: !at_risk, rebuild: false };
        Some(i)
    })
    .into_iter()
    .flatten()
    .collect()
}


fn image_avd(cfg: &Config) -> HashSet<String> {
    let mut outcome = HashSet::new();
    for this in cfg.find("~/.android/avd/*.avd/config.ini") {
        for b in fs::read_to_string(this).unwrap_or_default().lines() {
            if let Some((k, v)) = b.split_once('=')
                && k.trim() == "image.sysdir.1"
            {
                outcome.insert(v.trim().trim_matches('/').to_lowercase());
            }
        }
    }
    outcome
}


fn ndk_needed(cfg: &Config) -> HashSet<String> {
    let tail = "packages/flutter_tools/gradle/src/main/kotlin/FlutterExtension.kt";
    let mut file = cfg.find(&format!("~/fvm/versions/*/{tail}"));
    #[cfg(not(windows))]
    file.push(Path::new("/opt/homebrew/share/flutter").join(tail));
    for f in &cfg.path_command {
        if let Ok(pristine) = f.join("flutter").canonicalize().map(crate::sys::strip_verbatim)
            && let Some(sdk) = pristine.parent().and_then(Path::parent)
        {
            file.push(sdk.join(tail));
        }
    }
    for root_active in &cfg.project.current().active {
        walk(root_active, |root, dirs, files| {
            file.extend(files.iter().filter(|f| *f == "build.gradle" || *f == "build.gradle.kts").map(|f| root.join(f)));
            dirs.into_iter().filter(|d| d != ".git" && !cfg.rule.name_artifact(d) && !cfg.skip.contains(d)).collect()
        });
    }
    let pattern = regex::Regex::new(r#"ndkVersion[^\n"']*["']([\d.]+)["']"#).expect("regex tetap");
    file
        .iter()
        .filter_map(|b| fs::read(b).ok())
        .flat_map(|b| pattern.captures_iter(&String::from_utf8_lossy(&b)).map(|c| c[1].to_string()).collect::<Vec<_>>())
        .collect()
}


fn fvm_used(cfg: &Config) -> HashSet<String> {
    let json = |p: &Path| fs::read(p).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).unwrap_or_default();
    let mut project: Vec<PathBuf> = json(&cfg.at("~/fvm/projects.json"))["projects"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).map(PathBuf::from).collect();
    for root_active in &cfg.project.current().active {
        walk(root_active, |root, dirs, files| {
            if files.iter().any(|f| f == ".fvmrc") || dirs.iter().any(|d| d == ".fvm") {
                project.push(root.to_path_buf());
            }
            dirs.into_iter().filter(|d| d != ".git" && !cfg.rule.name_artifact(d) && !cfg.skip.contains(d)).collect()
        });
    }
    let default = fs::read_link(cfg.at("~/fvm/default")).ok().map(|p| name(&p));
    let called = project.iter().flat_map(|p| [(".fvmrc", "flutter"), (".fvm/fvm_config.json", "flutterSdkVersion")].map(|(f, k)| json(&p.join(f))[k].as_str().map(String::from)));
    called.flatten().chain(default).collect()
}


fn locked(category: Category, p: PathBuf) -> Item {
    Item { locked: true, ..Item::new(category, p, Level::Note, t!("macOS blocked this folder. Enable {0} in Full Disk Access to include it. Reopen {0} if prompted", crate::channel::NAME)) }
}


type AllOwner<'a> = LazyCell<Vec<Owner>, Box<dyn FnOnce() -> Vec<Owner> + 'a>>;

fn scan_location(cfg: &Config, category: Category, owner: &AllOwner) -> Vec<Item> {
    let rule: Vec<&Location> = cfg.rule.location.iter().filter(|l| l.category == category).collect();
    let needs = |c: Check| rule.iter().any(|l| l.check == Some(c));
    let avd = if needs(Check::Avd) { image_avd(cfg) } else { HashSet::new() };
    let ndk = if needs(Check::Ndk) { ndk_needed(cfg) } else { HashSet::new() };
    let fvm = if needs(Check::Fvm) { fvm_used(cfg) } else { HashSet::new() };
    let handled = LazyCell::new(|| leftovers::already_handled(cfg));
    let data_app = ["Library/Application Support", "Library/Caches"].map(|d| cfg.home.join(d));
    let not_readable = |p: &Path| fs::read_dir(p).is_err_and(|e| e.kind() == io::ErrorKind::PermissionDenied);
    let (mut items, mut already, mut collapsed) = (Vec::new(), BTreeSet::new(), BTreeSet::new());
    for l in rule {
        let (matches, not_allowed) = cfg.find_detail(&l.path);
        
        if !l.process.is_empty() {
            collapsed.extend(not_allowed);
        }
        for p in matches {
            let Ok(meta) = fs::symlink_metadata(&p) else { continue };
            let allowed = meta.is_dir() || (category == Category::System && meta.is_file());
            if meta.file_type().is_symlink() || !allowed || !already.insert(p.clone()) {
                continue;
            }
            if forbidden(&cfg.home, &p).is_some() && !crate::system::location_valid(&p, cfg) {
                continue;
            }
            if !l.process.is_empty() && not_readable(&p) {
                collapsed.insert(p);
                continue;
            }
            let (mut reason, mut impact) = (Text::key(l.reason.clone(), vec![]), l.impact);
            let owned = data_app.iter().any(|d| at_inside(&p, d)).then(|| owner.iter().find(|m| at_inside(&p, &m.data))).flatten();
            match l.check {
                Some(Check::AppInstalled) => match owned.filter(|m| m.data == p && !handled(&p)) {
                    Some(m) => reason = Text::merge(vec![(&m.name).into(), reason], ": "),
                    None => continue,
                },
                Some(Check::Avd) => {
                    let tail = p.to_string_lossy().to_lowercase();
                    let tail = tail.replace('\\', "/");
                    let tail = tail.split_once("/sdk/").map_or("", |x| x.1).to_string() + "/";
                    if avd.iter().any(|x| format!("{x}/").starts_with(&tail)) {
                        continue;
                    }
                }
                Some(Check::Chromium) if !p.with_file_name("Code Cache").is_dir() => continue,
                Some(Check::Ndk) if ndk.contains(&name(&p)) => continue,
                Some(Check::Fvm) if fvm.contains(&name(&p)) => continue,
                Some(Check::DerivedData) => {
                    let ws = plist::Value::from_file(p.join("info.plist")).ok().and_then(|v| {
                        v.as_dictionary()?.get("WorkspacePath")?.as_string().map(PathBuf::from)
                    });
                    if let Some(ws) = ws.filter(|w| !w.exists()) {
                        reason = t!("its project no longer exists: {0}", cfg.short(&ws));
                        impact = Impact::default(); 
                    }
                }
                _ => {}
            }
            
            let process = if l.process.is_empty() { owned.map(|m| apps::pattern_process(&m.app)).into_iter().collect() } else { l.process.clone() };
            let mut item = Item::new(category, p, l.level, reason).with_process(&process).typed(&l.kind).impactful(impact);
            item.folder = meta.is_dir();
            items.push((item, l.days));
        }
    }
    let measured = parallel(items, |(mut i, days)| {
        if i.ignore(cfg) {
            return Some(i);
        }
        let (size, changed) = measure(&i.path);
        i.size = size;
        (days == 0 || (now() - changed) / 86400 >= days).then_some(i)
    });
    let collapsed = collapsed.into_iter().filter(|p| forbidden(&cfg.home, p).is_none() && !cfg.except.loading(p));
    measured.into_iter().flatten().chain(collapsed.map(|p| locked(category, p))).collect()
}

fn scan_note(cfg: &Config) -> Vec<Item> {
    let exists = cfg.rule.note.iter().flat_map(|c| cfg.find(&c.path).into_iter().map(move |p| (p, c)));
    content_size(exists.map(|(p, c)| Item::new(Category::Note, p, Level::Note, Text::key(c.reason.clone(), vec![])).typed(&c.kind)).collect(), cfg)
}

pub fn scan_leftover(cfg: &Config, apps: &leftovers::AppInstalled) -> Vec<Item> {
    let candidate = leftovers::candidate(apps, cfg);
    let current = now();
    let mut items: Vec<Item> = parallel(candidate, |(p, mut reason)| {
        let mut i = Item::new(Category::Leftover, p.clone(), Level::Review, "");
        if i.ignore(cfg) {
            return Some(i);
        }
        let (u, m) = measure(&p);
        if m == 0 || u < 5 * MB {
            return None;
        }
        let (days, mut level) = ((current - m) / 86400, Level::Review);
        if days < cfg.age_still_used_days {
            if u < cfg.leftover_note_mb * MB {
                return None;
            }
            level = Level::Note;
            reason = t!("{0}, but its contents changed {1} days ago, so something still uses it", reason, days);
        } else if days < cfg.age_leftover_app_days {
            reason = t!("{0}; last changed {1} days ago, make sure it is not in use", reason, days);
        }
        if level == Level::Review
            && let Some(w) = worktree_protected(&p, cfg)
        {
            (level, reason) = (Level::Note, t!("contains a worktree of a protected project: {0}", cfg.short(&w)));
        }
        (i.level, i.reason, i.size, i.last) = (level, reason, u, date(m));
        i.impact.data = true; 
        Some(i)
    })
    .into_iter()
    .flatten()
    .collect();
    for pl in cfg.find("~/Library/LaunchAgents/*.plist") {
        if let Some(t) = leftovers::target_plist(&pl).filter(|t| t.starts_with('/') && !Path::new(t).exists()) {
            let reason = t!("runs at login, but its program no longer exists: {0}", t);
            let mut i = Item::new(Category::Leftover, pl, Level::Review, reason);
            if !i.ignore(cfg) {
                i.size = fs::metadata(&i.path).map_or(0, |m| m.len());
            }
            items.push(i);
        }
    }
    items
}


pub fn scan_all(cfg: &Config, category: &[Category], min_mb: u64, message: &dyn Fn(Text)) -> Vec<Item> {
    let mut items = Vec::new();
    let request = |k| category.contains(&k);
    let mut activity = Activity::default();
    if request(Category::Dev) || request(Category::Project) {
        message(t!("Scanning projects"));
        let (artifact, repo) = find_dev(cfg, request(Category::Dev).then_some(&mut activity));
        if request(Category::Dev) {
            items.extend(scan_dev(cfg, artifact));
        }
        if request(Category::Project) {
            items.extend(scan_project(cfg, &repo));
        }
    }
    let owner: AllOwner = LazyCell::new(Box::new(|| apps::owner_data(cfg)));
    let system_items = (request(Category::Note) || request(Category::System)).then(|| crate::system::scan(cfg));
    for k in Category::ALL {
        if !request(k) || matches!(k, Category::Dev | Category::Project) {
            continue;
        }
        message(t!("Scanning {0}", k.title()));
        items.extend(match k {
            Category::Active => scan_active(cfg, &mut activity),
            Category::Leftover => scan_leftover(cfg, &leftovers::AppInstalled::new(&cfg.folder_app)),
            Category::Note => {
                let mut notes = scan_note(cfg);
                if let Some(found) = &system_items {
                    notes.extend(found.iter().filter(|i| i.category == Category::Note).cloned());
                }
                notes
            }
            Category::System => {
                let mut system = scan_location(cfg, k, &owner);
                if let Some(found) = &system_items {
                    system.extend(found.iter().filter(|i| i.category == Category::System).cloned());
                }
                system
            }
            _ => scan_location(cfg, k, &owner),
        });
    }
    activity.merge(&mut items);
    let mut seen = HashSet::new();
    items.retain(|i| seen.insert(i.path.clone()));
    items.retain(|i| i.ignored || i.locked || i.size >= min_mb * MB || matches!(i.category, Category::Leftover | Category::System));
    items.iter_mut().for_each(Item::stamp);
    mark_used(&mut items, cfg);
    items.sort_by(|a, b| a.category.cmp(&b.category).then(b.size.cmp(&a.size)));
    items
}


pub fn discard_child(items: Vec<Item>) -> Vec<Item> {
    let all: Vec<PathBuf> = items.iter().map(|i| i.path.clone()).collect();
    items.into_iter().filter(|i| !all.iter().any(|j| *j != i.path && at_inside(&i.path, j))).collect()
}
