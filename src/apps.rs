




use crate::language::Text;
use crate::leftovers::{Method, ContentRoot, LeftoverRoot, COMMON, bundle_at, info_bundle, norm, command_with_location, subfolder, target_plist};
use crate::rules::{Config, Category, Level};
use crate::safety;
use crate::scan::Item;
use crate::t;
use crate::util::*;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use crate::sys;
use std::path::{Path, PathBuf};


pub(crate) const NEW_DAYS: i64 = 14;
pub(crate) const PREFERENCES: &str = "Library/Preferences";
const PER_MACHINE: &str = "Library/Preferences/ByHost";

const EXTRA: [&str; 2] = ["Library/Saved Application State", "Library/Application Scripts"];

pub(crate) const WITH_NAME: [&str; 3] = ["Library/Application Support", "Library/Caches", "Library/Logs"];

#[derive(Clone, Debug, Default)]
pub struct AppEntry {
    pub name: String,
    pub path: PathBuf,
    pub id: String,
    
    pub aliases: Vec<String>,
    pub size: u64,
    pub data: Vec<(PathBuf, u64)>,
    
    pub reasons: BTreeMap<PathBuf, Text>,
    
    pub review: Vec<(PathBuf, u64, Text)>,
    pub withheld: Vec<(PathBuf, Text)>,
    
    pub root: Vec<LeftoverRoot>,
    
    pub key: Option<Text>,
    pub note: Option<Text>,
    
    pub opened: String,
    pub measured: bool,
    
    pub leftover: bool,
    
    pub icon: Option<std::sync::Arc<Vec<u8>>>,
}

impl AppEntry {
    pub fn total(&self) -> u64 {
        self.size + self.data.iter().map(|d| d.1).sum::<u64>() + self.size_root()
    }

    pub fn size_root(&self) -> u64 {
        self.root.iter().map(LeftoverRoot::size).sum()
    }

    pub fn content_root(&self) -> impl Iterator<Item = &ContentRoot> {
        self.root.iter().flat_map(|r| &r.content)
    }

    
    pub fn needs_root(&self) -> bool {
        self.content_root().any(|i| i.method != Method::Not)
    }

    
    pub fn can_settled(&self) -> bool {
        !self.data.is_empty() || !self.review.is_empty() || self.needs_root()
    }

    
    pub fn clean(&self) -> bool {
        self.data.is_empty() && self.review.is_empty() && self.withheld.is_empty() && self.root.is_empty()
    }

    
    pub fn needs_review(&self) -> bool {
        !self.review.is_empty()
    }

    
    pub fn warning(&self) -> impl Iterator<Item = &Text> {
        self.key.iter().chain(&self.note).chain(self.root.iter().filter_map(|r| r.note.as_ref()))
    }

    
    
    
    pub fn moving_total(&self) -> u64 {
        (if self.leftover { 0 } else { self.size })
            + self.data.iter().map(|d| d.1).sum::<u64>()
            + if self.leftover { self.review.iter().map(|d| d.1).sum::<u64>() } else { 0 }
            + self.content_root().filter(|i| i.method != Method::Not).map(|i| i.size).sum::<u64>()
    }

    pub fn measure(&mut self) {
        self.size = if self.leftover { 0 } else { measure(&self.path).0 };
        
        let (readable, locked) = std::mem::take(&mut self.data).into_iter().partition(|d| !d.0.is_dir() || fs::read_dir(&d.0).is_ok());
        self.data = readable;
        self.withheld.extend(locked.into_iter().map(|d: (PathBuf, u64)| (d.0, t!("protected by macOS; remove it in Finder"))));
        let mut latest = 0;
        for d in &mut self.data {
            let (u, m) = measure(&d.0);
            (d.1, latest) = (u, latest.max(m));
        }
        for d in &mut self.review {
            let (u, m) = measure(&d.0);
            (d.1, latest) = (u, latest.max(m));
        }
        self.review.sort_by_key(|d| std::cmp::Reverse(d.1));
        if self.leftover && latest > 0 {
            self.opened = date(latest);
            let days = (now() - latest) / 86400;
            if days < NEW_DAYS {
                self.note = Some(t!("Changed {0} days ago, so something may still use it.", days));
            }
        }
        self.data.sort_by_key(|d| std::cmp::Reverse(d.1));
        self.measured = true;
    }

    
    pub fn items(&self) -> Vec<Item> {
        let exists = |p: &Path| fs::symlink_metadata(p).is_ok();
        let create = |p: &Path, size: u64, reason: Text| {
            let mut i = Item::new(Category::App, p.to_path_buf(), Level::Review, reason);
            i.size = size;
            i.process = vec![pattern_process(&self.path)];
            i
        };
        let mut v = Vec::new();
        if exists(&self.path) {
            v.push(create(&self.path, self.size, t!("the app itself")));
        }
        v.extend(self.data.iter().filter(|d| exists(&d.0)).map(|d| create(&d.0, d.1, t!("app data"))));
        
        if self.leftover {
            v.extend(self.review.iter().filter(|d| exists(&d.0)).map(|d| create(&d.0, d.1, t!("app data"))));
        }
        v
    }

    
    pub fn cache_items(&self, cfg: &Config) -> Vec<Item> {
        let root = [cfg.home.join("Library/Caches"), cfg.home.join("Library/Logs")];
        let exists = |p: &Path| fs::symlink_metadata(p).is_ok();
        self.data
            .iter()
            .filter(|(p, _)| root.iter().any(|c| at_inside(p, c)) && exists(p))
            .map(|(p, u)| {
                let mut i = Item::new(Category::App, p.clone(), Level::Review, t!("app cache"));
                i.size = *u;
                i.process = vec![pattern_process(&self.path)];
                i
            })
            .collect()
    }
}


pub fn pattern_process(bundle: &Path) -> String {
    if cfg!(windows) && bundle.extension().is_none_or(|x| x != "app") {
        bundle.display().to_string()
    } else {
        format!("{}/Contents/", crate::sys::slash(bundle))
    }
}


pub fn kind(p: &Path, cfg: &Config) -> Text {
    let at = |d: &str| p.starts_with(cfg.home.join(d));
    if at("Library/Caches") {
        t!("Caches")
    } else if at("Library/Logs") {
        t!("Logs")
    } else if at("Library/Preferences") {
        t!("Preferences")
    } else if at("Library/Application Support") {
        t!("Application Support")
    } else if at("Library/Containers") {
        t!("Containers")
    } else if at("Library/Group Containers") {
        t!("Group Containers")
    } else if at("Library/LaunchAgents") {
        t!("Launch Agents")
    } else if at("Library/Saved Application State") {
        t!("Saved Application State")
    } else if at("Library/Application Scripts") {
        t!("Application Scripts")
    } else if at("Library/WebKit") || at("Library/HTTPStorages") {
        t!("Web data")
    } else if p.parent() == Some(&cfg.home) {
        
        Text::from(name(p).trim_start_matches('.'))
    } else {
        Text::from(name(p.parent().unwrap_or(p)))
    }
}


pub fn bundle_valid(p: &Path, cfg: &Config) -> bool {
    let at = |x: Option<&Path>| x.is_some_and(|x| cfg.folder_app.iter().any(|f| real(f) == x));
    if p.extension().is_some_and(|x| x == "app") {
        return !p.starts_with("/System")
            && (at(p.parent()) || at(p.parent().and_then(Path::parent)))
            && info_bundle(p).is_some_and(|i| !id_protected(&i.0));
    }
    cfg!(windows)
        && p.is_dir()
        && (at(p.parent()) || at(p.parent().and_then(Path::parent)))
        && info_bundle(p).is_some_and(|i| !id_protected(&i.0))
}


pub fn preferences_valid(p: &Path, cfg: &Config) -> bool {
    let n = name(p).to_lowercase();
    [PREFERENCES, PER_MACHINE].iter().any(|d| p.parent() == Some(&cfg.home.join(d)))
        && n.ends_with(".plist")
        && n.split('.').count() >= 4
        && !id_protected(&n)
        && fs::symlink_metadata(p).is_ok_and(|m| m.is_file())
}


pub(crate) fn held(p: &Path, cfg: &Config) -> Option<Text> {
    cfg.except.reason(p).or_else(|| {
        let s = safety::forbidden(&cfg.home, p).filter(|_| !preferences_valid(p, cfg))?;
        Some(Text::key(s, vec![]))
    })
}


pub fn data_valid(p: &Path, cfg: &Config) -> bool {
    let grandparent = p.parent().and_then(Path::parent);
    
    (crate::leftovers::location_valid(p, cfg) && (p.parent() != Some(&cfg.home) || p.is_dir()))
        || EXTRA.iter().any(|t| p.parent() == Some(&cfg.home.join(t)))
        || WITH_NAME.iter().any(|d| grandparent == Some(&cfg.home.join(d)))
        || cfg.rule.app.iter().flat_map(|a| &a.data).any(|d| cfg.find(d).iter().any(|x| x == p))
}

pub(crate) fn id_protected(id: &str) -> bool {
    let id = id.to_lowercase();
    id.starts_with("com.apple.") || id.starts_with("group.com.apple.")
        || id == crate::channel::PROD_ID || id.strip_prefix(crate::channel::PROD_ID).is_some_and(|s| s.starts_with('.'))
}


pub(crate) fn matches_id(n: &str, id: &str) -> bool {
    let n = n.to_lowercase();
    let part = id.split('.').count();
    part >= 2 && (n == id || (part >= 3 && n.strip_prefix(id).is_some_and(|x| x.starts_with('.'))))
}



fn matches_vendor(n: &str, a: &AppEntry) -> bool {
    let n = n.to_lowercase();
    let (mut data, mut id) = (n.split('.'), a.id.split('.'));
    let vendor = (data.next(), data.next());
    vendor == (id.next(), id.next())
        && !matches!(vendor.1, None | Some("github" | "gitlab"))
        && id.next().is_some()
        && data.next().is_some_and(|x| a.aliases.contains(&norm(x)))
}


pub(crate) fn without_prefix_cluster(n: &str) -> &str {
    let team = |a: &str| a.len() == 10 && a.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
    match n.split_once('.') {
        Some((a, b)) if a == "group" || team(a) => b,
        _ => n,
    }
}

pub(crate) fn content(folder: &Path) -> Vec<PathBuf> {
    let Ok(d) = fs::read_dir(folder) else { return vec![] };
    d.flatten().filter(|e| e.file_type().is_ok_and(|t| !t.is_symlink())).map(|e| e.path()).collect()
}


pub fn list(cfg: &Config) -> Vec<AppEntry> {
    let mut outcome = matches(cfg, bundle(cfg));
    outcome.sort_by_key(|a| a.name.to_lowercase());
    outcome.iter_mut().for_each(|a| a.icon = icon(&a.path).map(Into::into));
    complete(&mut outcome);
    outcome
}


pub struct Owner {
    pub data: PathBuf,
    pub name: String,
    pub app: PathBuf,
}


pub fn owner_data(cfg: &Config) -> Vec<Owner> {
    let apps = matches(cfg, bundle(cfg));
    let owned = |a: &AppEntry, data: PathBuf| Owner { data, name: a.name.clone(), app: a.path.clone() };
    let mut outcome: Vec<Owner> = apps.iter().flat_map(|a| a.data.iter().map(|d| owned(a, d.0.clone()))).collect();
    
    let already: BTreeSet<&PathBuf> = apps.iter().flat_map(|a| a.data.iter().map(|d| &d.0).chain(a.withheld.iter().map(|d| &d.0))).collect();
    for p in subfolder(&cfg.home.join("Library/Caches")).into_iter().filter(|p| !already.contains(p)) {
        let n = norm(&name(&p));
        let mut matches = apps.iter().filter(|a| n.len() >= 4 && !COMMON.contains(&n.as_str()) && a.id.rsplit('.').next().is_some_and(|x| norm(x) == n));
        if let (Some(a), None) = (matches.next(), matches.next()) {
            outcome.push(owned(a, p));
        }
    }
    outcome
}


pub fn cache_valid(p: &Path, cfg: &Config) -> bool {
    !p.components().any(|c| id_protected(&c.as_os_str().to_string_lossy())) && owner_data(cfg).iter().any(|m| m.data == p)
}


pub fn remaining(a: &AppEntry, cfg: &Config) -> AppEntry {
    let mut all = bundle(cfg);
    all.retain(|x| x.path != a.path);
    all.push(AppEntry { data: vec![], withheld: vec![], review: vec![], reasons: BTreeMap::new(), ..a.clone() });
    matches(cfg, all).pop().unwrap_or_default()
}




pub(crate) fn holds_documents(p: &Path) -> bool {
    p.is_dir() && ["Documents", "Data/Documents", "Desktop", "Downloads"].iter().any(|d| p.join(d).is_dir())
}

fn bundle(cfg: &Config) -> Vec<AppEntry> {
    let mut apps = Vec::new();
    
    let program = std::env::current_exe().map(|p| real(&p)).unwrap_or_default();
    for p in cfg.folder_app.iter().filter(|f| !f.starts_with("/System")).flat_map(|f| bundle_at(f)) {
        let Ok(meta) = fs::symlink_metadata(&p) else { continue };
        let Some((id, mut name_other)) = info_bundle(&p) else { continue };
        
        let hidden = p.parent().is_some_and(|i| name(i).starts_with('.'));
        if meta.is_symlink() || hidden || id_protected(&id) || at_inside(&program, &real(&p)) {
            continue;
        }
        let title = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        name_other.push(title.clone());
        let key = if cfg.except.reason(&p).is_some() {
            Some(t!("Ignored, on your Exclude list. Remove it from the list in Settings to uninstall this app."))
        } else {
            (!sys::owned_by_me(&p, &meta)).then(|| t!("Only {0} can remove this one. Move it to the Trash there, then come back here to stash its data.", sys::file_manager_name()))
        };
        let aliases = name_other.iter().map(|n| norm(n)).filter(|n| n.len() >= 3).collect();
        apps.push(AppEntry { name: title, path: p, id: id.to_lowercase(), aliases, key, ..Default::default() });
    }
    apps
}



pub(crate) fn named(cfg: &Config) -> Vec<(PathBuf, String)> {
    let mut outcome = Vec::new();
    for d in WITH_NAME {
        for p in content(&cfg.home.join(d)) {
            let n = name(&p);
            
            let plain = n.strip_suffix(".log").or(n.strip_suffix("-updater")).unwrap_or(&n);
            outcome.push((p.clone(), norm(plain)));
        }
    }
    for d in ["Library/Logs/DiagnosticReports", "Library/Application Support/CrashReporter"] {
        for p in content(&cfg.home.join(d)) {
            if let Some(process) = process_crash(&name(&p)) {
                outcome.push((p, process));
            }
        }
    }
    outcome
}


fn process_crash(n: &str) -> Option<String> {
    let date = |i: &usize| *i > 0 && matches!(n.as_bytes()[i - 1], b'-' | b'_') && n.as_bytes().get(i + 2..i + 5).is_some_and(|x| x[0].is_ascii_digit() && x[1].is_ascii_digit() && x[2] == b'-');
    let front = match n.match_indices("20").map(|x| x.0).find(date) {
        Some(i) => &n[..i - 1],
        None => n.strip_suffix(".plist")?.rsplit_once('_')?.0,
    };
    Some(norm(front.split(" Helper").next().unwrap_or(front)))
}


fn matches(cfg: &Config, mut apps: Vec<AppEntry>) -> Vec<AppEntry> {

    
    let mut claims: BTreeMap<PathBuf, Vec<(usize, Text, bool)>> = BTreeMap::new();
    let mut claim = |p: PathBuf, n: usize, reason: Text, strong: bool| {
        let v = claims.entry(p).or_default();
        if !v.iter().any(|(x, _, _)| *x == n) {
            v.push((n, reason, strong));
        }
    };
    
    for folder in folder_id(cfg) {
        let cluster = folder.ends_with("Group Containers");
        for p in content(&folder) {
            let full = name(&p);
            let n = if cluster { without_prefix_cluster(&full) } else { &full };
            for (x, a) in apps.iter().enumerate() {
                if matches_id(n, &a.id) {
                    claim(p.clone(), x, t!("named after the bundle ID"), true);
                } else if matches_vendor(n, a) {
                    claim(p.clone(), x, t!("same vendor, named after the app"), !cluster);
                }
            }
        }
    }
    for (p, n) in named(cfg) {
        apps.iter().enumerate().filter(|(_, a)| a.aliases.contains(&n)).for_each(|(x, _)| claim(p.clone(), x, t!("named after the app"), false));
    }
    
    for vendor in WITH_NAME.iter().flat_map(|d| subfolder(&cfg.home.join(d))) {
        for (x, a) in apps.iter().enumerate() {
            let mut b = a.id.splitn(3, '.').skip(1);
            if let (Some(v), Some(product)) = (b.next(), b.next())
                && name(&vendor).to_lowercase() == v
            {
                subfolder(&vendor).into_iter().filter(|p| norm(&name(p)) == norm(product)).for_each(|p| claim(p, x, t!("under the vendor's folder"), false));
            }
        }
    }
    for p in cfg.find("~/Library/LaunchAgents/*.plist") {
        let target = target_plist(&p).map(PathBuf::from);
        for (x, a) in apps.iter().enumerate() {
            if matches_id(&name(&p), &a.id) {
                claim(p.clone(), x, t!("named after the bundle ID"), true);
            } else if target.as_ref().is_some_and(|t| at_inside(t, &a.path)) {
                claim(p.clone(), x, t!("starts this app"), true);
            }
        }
    }
    for (x, a) in apps.iter().enumerate() {
        for d in cfg.rule.app.iter().filter(|d| d.id.eq_ignore_ascii_case(&a.id)).flat_map(|d| &d.data) {
            cfg.find(d).into_iter().for_each(|p| claim(p, x, t!("listed in config.toml"), true));
        }
    }
    
    let command = command_with_location(cfg);
    let mut dot: Vec<PathBuf> = subfolder(&cfg.home).into_iter().filter(|p| name(p).starts_with('.')).collect();
    dot.extend(cfg.rule.leftover.command.iter().flat_map(|a| subfolder(&cfg.at(a))));
    let mut withheld: Vec<(usize, PathBuf, Text)> = Vec::new();
    for p in dot {
        let n = norm(&name(&p));
        for (x, _) in apps.iter().enumerate().filter(|(_, a)| a.aliases.contains(&n)) {
            
            let other = command.iter().any(|(k, pristine)| *k == n && !at_inside(pristine, &real(&apps[x].path)));
            if other {
                withheld.push((x, p.clone(), t!("also used by the {0} command", name(&p).trim_start_matches('.'))));
            } else {
                claim(p.clone(), x, t!("named after the app"), false);
            }
        }
    }

    let title: Vec<String> = apps.iter().map(|a| a.name.clone()).collect();
    let prohibition = |p: &Path| held(p, cfg);
    let join: Vec<&PathBuf> = claims.iter().filter(|(p, v)| v.len() == 1 && prohibition(p).is_none()).map(|x| x.0).collect();
    for (p, owner) in &claims {
        for (x, reason, strong) in owner {
            let shared: Vec<&str> = owner.iter().filter(|(y, _, _)| y != x).map(|(y, _, _)| title[*y].as_str()).collect();
            if !shared.is_empty() {
                withheld.push((*x, p.clone(), t!("also used by {0}", shared.join(", "))));
            } else if let Some(s) = prohibition(p) {
                withheld.push((*x, p.clone(), s));
            } else if !join.iter().any(|q| *q != p && at_inside(p, q)) {
                
                let reason = if holds_documents(p) { t!("may hold your documents") } else { reason.clone() };
                
                let canonical = WITH_NAME.iter().any(|d| p.starts_with(cfg.home.join(d)));
                if !holds_documents(p) && (*strong || canonical) {
                    apps[*x].data.push((p.clone(), 0));
                    apps[*x].reasons.insert(p.clone(), reason);
                } else {
                    apps[*x].review.push((p.clone(), 0, reason));
                }
            }
        }
    }
    for (x, p, s) in withheld {
        apps[x].withheld.push((p, s));
    }
    apps
}


fn complete(apps: &mut [AppEntry]) {
    if apps.is_empty() {
        return;
    }
    #[cfg(target_os = "macos")]
    {
        let mut args: Vec<&std::ffi::OsStr> = ["-raw", "-name", "kMDItemLastUsedDate"].map(std::ffi::OsStr::new).to_vec();
        args.extend(apps.iter().map(|a| a.path.as_os_str()));
        let (code, k) = run("/usr/bin/mdls", args, 20);
        let date: Vec<String> = k.split('\0').map(|s| s.chars().take(10).collect()).collect();
        if code == 0 && date.len() == apps.len() {
            for (a, t) in apps.iter_mut().zip(date) {
                a.opened = if t.starts_with("20") { t } else { String::new() };
            }
        }
        for cask in ["/opt/homebrew/Caskroom/*/*/*.app", "/usr/local/Caskroom/*/*/*.app"].iter().flat_map(|p| glob::glob(p).into_iter().flatten().flatten()) {
            let token = cask.ancestors().nth(2).map(name).unwrap_or_default();
            for a in apps.iter_mut().filter(|a| real(&cask) == real(&a.path)) {
                a.note = Some(t!("Installed with Homebrew. Then also run: brew uninstall --cask {0}", &token));
            }
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = apps;
    }
}


pub(crate) fn folder_id(cfg: &Config) -> Vec<PathBuf> {
    cfg.rule.leftover.app.iter().map(|a| cfg.at(a)).chain(EXTRA.into_iter().chain([PREFERENCES, PER_MACHINE]).map(|a| cfg.home.join(a))).collect()
}


fn icon(bundle: &Path) -> Option<Vec<u8>> {
    use std::io::{Read, Seek, SeekFrom};
    
    const ORDER: [&[u8; 4]; 10] = [b"ic12", b"icp6", b"ic07", b"ic13", b"ic08", b"ic14", b"ic09", b"ic10", b"ic11", b"icp5"];
    let info = plist::Value::from_file(bundle.join("Contents/Info.plist")).ok()?;
    let n = info.as_dictionary()?.get("CFBundleIconFile")?.as_string()?.trim_end_matches(".icns").to_string();
    let mut f = fs::File::open(bundle.join("Contents/Resources").join(format!("{n}.icns"))).ok()?;
    let long = f.metadata().ok()?.len();
    let (mut at, mut exists) = (8, Vec::new());
    
    while at + 16 <= long {
        let mut k = [0; 16];
        f.seek(SeekFrom::Start(at)).ok()?;
        f.read_exact(&mut k).ok()?;
        let big = u64::from(u32::from_be_bytes([k[4], k[5], k[6], k[7]]));
        if big < 16 || at + big > long {
            break;
        }
        if k[8..].starts_with(b"\x89PNG") {
            exists.push(([k[0], k[1], k[2], k[3]], at + 8, big - 8));
        }
        at += big;
    }
    let (_, at, big) = ORDER.iter().find_map(|u| exists.iter().find(|a| a.0 == **u))?;
    let mut content = vec![0; *big as usize];
    f.seek(SeekFrom::Start(*at)).ok()?;
    f.read_exact(&mut content).ok()?;
    Some(content)
}
