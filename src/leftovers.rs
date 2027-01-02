
use crate::channel::ROOT_DIR as CONTAINER_ROOT;
use crate::exclude::Except;
use crate::language::Text;
use crate::rules::{Check, Config};
use crate::safety;
use crate::t;
use crate::util::*;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use crate::sys;
use std::path::{Path, PathBuf};

pub const PREFIX: [&str; 22] = [
    "com", "org", "net", "io", "dev", "app", "ai", "me", "us", "co", "id", "fr", "ch", "de", "ru", "cc", "in", "jp", "tv", "xyz", "sh", "llc",
];
pub const COMMON: [&str; 14] = [
    "desktop", "client", "helper", "service", "update", "updater", "macos", "example", "mobile", "studio", "audio",
    "remote", "device", "plugin",
];

pub fn norm(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

pub fn subfolder(root: &Path) -> Vec<PathBuf> {
    let Ok(content) = fs::read_dir(root) else { return vec![] };
    let mut h: Vec<_> = content.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect();
    h.sort();
    h
}



pub fn bundle_at(root: &Path) -> Vec<PathBuf> {
    let app = |p: &Path| p.extension().is_some_and(|x| x == "app");
    let content = |p: &Path| fs::read_dir(p).map(|d| d.flatten().map(|e| e.path()).collect::<Vec<_>>()).unwrap_or_default();
    #[cfg(not(windows))]
    return content(root).into_iter().flat_map(|p| if app(&p) { vec![p] } else { content(&p).into_iter().filter(|x| app(x)).collect() }).collect();
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        content(root).into_iter().filter(|p| {
            let name = p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
            p.symlink_metadata().is_ok_and(|m| m.is_dir() && m.file_attributes() & 0x400 == 0)
                && (app(p) || !name.starts_with('.'))
                && !matches!(name.as_str(), "windowsapps" | "common files" | "common" | "internet explorer" | "windows defender" | "microsoft" | "windows nt" | "windows mail" | "windows media player" | "windows photo viewer" | "windows sidebar" | "windowspowershell" | "uninstall information" | "modifiablewindowsapps" | "temp")
        }).collect()
    }
}


pub fn info_bundle(p: &Path) -> Option<(String, Vec<String>)> {
    if (!cfg!(windows) || p.extension().is_some_and(|ext| ext == "app"))
        && let Ok(v) = plist::Value::from_file(p.join("Contents/Info.plist"))
        && let Some(d) = v.as_dictionary()
    {
        let take = |k: &str| d.get(k).and_then(|x| x.as_string()).filter(|s| !s.is_empty()).map(String::from);
        if let Some(id) = take("CFBundleIdentifier") {
            return Some((id, ["CFBundleName", "CFBundleDisplayName"].into_iter().filter_map(take).collect()));
        }
    }
    #[cfg(windows)]
    {
        let title = p.file_name()?.to_string_lossy().into_owned();
        return Some((title.to_lowercase(), vec![title]));
    }
    #[cfg(not(windows))]
    None
}

#[derive(Default)]
pub struct AppInstalled {
    id: HashSet<String>,
    name: HashSet<String>,
    word: HashSet<String>,
}

impl AppInstalled {
    pub(crate) fn add_app(&mut self, app: &crate::apps::AppEntry) {
        self.name.insert(norm(&app.name));
        self.name.extend(app.aliases.iter().cloned());
        if !app.unverified { self.add_id(&app.id); }
    }

    pub fn new(folder: &[PathBuf]) -> Self {
        let mut s = Self::default();
        for a in folder.iter().flat_map(|f| bundle_at(f)) {
            s.name.insert(norm(&a.file_stem().unwrap_or_default().to_string_lossy()));
            
            if let Some((id, _)) = info_bundle(&a) {
                s.add_id(&id);
            }
        }
        s
    }

    pub fn add_id(&mut self, id: &str) {
        let id = id.to_lowercase();
        if id.is_empty() {
            return;
        }
        self.word.extend(id.split('.').filter(|k| k.len() >= 4 && !PREFIX.contains(k) && !COMMON.contains(k)).map(norm));
        self.id.insert(id);
    }

    
    pub fn has(&self, name: &str, id: &str) -> bool {
        self.name.contains(&norm(name)) || self.id.iter().any(|i| i == id || i.starts_with(&format!("{id}.")))
    }

    
    
    pub fn similar(&self, id: &str) -> bool {
        id.split('.').skip(1).map(norm).filter(|b| b.len() >= 4 && !COMMON.contains(&b.as_str())).any(|b| {
            self.name.contains(&b) || self.word.contains(&b) || self.name.iter().any(|n| n.len() >= 5 && b.contains(n.as_str()))
        })
    }

    
    pub fn known(&self, name: &str) -> bool {
        let n = name.to_lowercase();
        if n.starts_with("com.apple.") || n.starts_with("group.com.apple.") || n == "apple" {
            return true;
        }
        if self.id.iter().any(|i| n == *i || n.starts_with(&format!("{i}.")) || i.starts_with(&format!("{n}."))) {
            return true;
        }
        let part: Vec<&str> = n.split('.').filter(|b| !b.is_empty()).collect();
        if part.len() >= 3 && PREFIX.contains(&part[0]) {
            let vendor = format!("{}.{}.", part[0], part[1]);
            return self.id.iter().any(|i| i.starts_with(&vendor)) || self.name.contains(&norm(part[part.len() - 1]));
        }
        let s = norm(name);
        self.name.contains(&s) || self.word.contains(&s) || Self::overlapping(self.name.iter().chain(&self.word), &s)
    }

    
    
    pub fn known_name(&self, name: &str) -> bool {
        Self::overlapping(self.name.iter().chain(self.word.iter().filter(|k| !["github", "gitlab"].contains(&k.as_str()))), &norm(name))
    }

    fn overlapping<'a>(mut recognized: impl Iterator<Item = &'a String>, s: &str) -> bool {
        recognized.any(|x| x.len() >= 4 && (s.contains(x.as_str()) || (s.len() >= 4 && x.contains(s))))
    }
}


fn command_installed(cfg: &Config) -> HashSet<String> {
    command_with_location(cfg).into_iter().map(|x| x.0).collect()
}


pub fn command_with_location(cfg: &Config) -> Vec<(String, PathBuf)> {
    let can = |p: &Path| sys::is_command(p);
    let content = cfg.path_command.iter().filter_map(|f| fs::read_dir(f).ok()).flat_map(|d| d.flatten());
    content.filter(|e| can(&e.path())).map(|e| (norm(&e.file_name().to_string_lossy()), real(&e.path()))).collect()
}

fn backup(n: &str) -> bool {
    let n = n.to_lowercase();
    [".bak", ".backup", ".old", ".orig"].iter().any(|x| n.ends_with(x))
}


pub fn location_valid(p: &Path, cfg: &Config) -> bool {
    let Some(parent) = p.parent() else { return false };
    if parent == cfg.home {
        let n = name(p);
        return n.starts_with('.') && !safety::point_forbidden(&n);
    }
    if parent == cfg.home.join("Library/LaunchAgents") {
        return p.extension().is_some_and(|x| x == "plist");
    }
    cfg.rule.leftover.app.iter().chain(&cfg.rule.leftover.command).any(|a| cfg.at(a) == parent)
}



pub fn already_handled(cfg: &Config) -> impl Fn(&Path) -> bool {
    let special = cfg.rule.location.iter().filter(|l| l.check != Some(Check::AppInstalled));
    let pattern = special.map(|l| &l.path).chain(cfg.rule.note.iter().map(|c| &c.path));
    
    let recognized: Vec<(PathBuf, Vec<PathBuf>)> = pattern.map(|p| (Path::new(&cfg.at(p)).iter().take_while(|x| !x.to_string_lossy().contains('*')).collect(), cfg.find(p))).collect();
    move |p| recognized.iter().any(|(base, matches)| matches.iter().any(|x| at_inside(p, x) || (at_inside(x, p) && at_inside(base, p))))
}


pub fn candidate(apps: &AppInstalled, cfg: &Config) -> Vec<(PathBuf, Text)> {
    let s = &cfg.rule.leftover;
    let mut outcome = Vec::new();
    for root in &s.app {
        outcome.extend(subfolder(&cfg.at(root)).into_iter().filter(|p| !apps.known(&name(p))).map(|p| (p, "its app was not found")));
    }
    let command = command_installed(cfg);
    let mut dot: Vec<PathBuf> = subfolder(&cfg.home).into_iter().filter(|p| name(p).starts_with('.')).collect();
    dot.extend(s.command.iter().flat_map(|a| subfolder(&cfg.at(a))));
    for p in dot {
        let full = name(&p);
        let n = full.trim_start_matches('.');
        let front = norm(n.split(['-', '_', '.', ' ']).next().unwrap_or(""));
        if backup(&full) {
            outcome.push((p, "backup copy"));
        } else if !(apps.known(n)
            || command.contains(&norm(n))
            || (front.len() >= 3 && command.contains(&front))
            || cfg.path_command.iter().any(|f| at_inside(f, &p)))
        {
            outcome.push((p, "its app or command was not found"));
        }
    }
    
    let already = already_handled(cfg);
    let installed = cfg.rule.app.iter().filter(|a| apps.has("", &a.id.to_lowercase()));
    let used: Vec<PathBuf> = installed.flat_map(|a| &a.data).flat_map(|d| cfg.find(d)).collect();
    outcome
        .into_iter()
        .filter(|(p, _)| !s.not_leftover.contains(&name(p)) && !safety::point_forbidden(&name(p)))
        .filter(|(p, _)| safety::forbidden(&cfg.home, p).is_none())
        .filter(|(p, _)| !already(p) && !used.iter().any(|x| at_inside(x, p)))
        .map(|(p, a)| (p, Text::key(a, vec![])))
        .collect()
}

pub fn target_plist(p: &Path) -> Option<String> {
    let v = plist::Value::from_file(p).ok()?;
    let d = v.as_dictionary()?;
    let program = d.get("Program").and_then(|x| x.as_string());
    program.or_else(|| d.get("ProgramArguments")?.as_array()?.first()?.as_string()).map(String::from)
}




#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    
    Not,
    Move,
    
    StopThenMove,
    
    Delete,
}

#[derive(Clone, Debug)]
pub struct ContentRoot {
    
    pub path: String,
    pub kind: Text,
    pub size: u64,
    pub method: Method,
}


#[derive(Clone, Debug, Default)]
pub struct LeftoverRoot {
    pub name: String,
    pub content: Vec<ContentRoot>,
    pub note: Option<Text>,
}

impl LeftoverRoot {
    pub fn size(&self) -> u64 {
        self.content.iter().map(|i| i.size).sum()
    }
}



pub fn command<'a>(content: impl IntoIterator<Item = &'a ContentRoot>) -> Option<String> {
    let (mut stop, mut move_, mut delete) = (Vec::new(), BTreeMap::<String, Vec<String>>::new(), Vec::new());
    for i in content {
        let p = quote(&i.path);
        match i.method {
            Method::Not => continue,
            Method::Delete => {
                delete.push(p);
                continue;
            }
            
            Method::StopThenMove => stop.push(format!("sudo launchctl bootout system {p}")),
            Method::Move => {}
        }
        let parent = Path::new(&i.path).parent().unwrap_or(Path::new("/")).to_string_lossy().into_owned();
        move_.entry(quote(&format!("{CONTAINER_ROOT}{parent}"))).or_default().push(p);
    }
    let mut step = Vec::new();
    if !move_.is_empty() {
        step.push(format!("sudo mkdir -p {}", move_.keys().cloned().collect::<Vec<_>>().join(" ")));
        step.extend(move_.iter().map(|(to, from)| format!("sudo mv -n {} {to}", from.join(" "))));
    }
    if !delete.is_empty() {
        step.push(format!("sudo rm {}", delete.join(" ")));
    }
    (!step.is_empty()).then(|| stop.into_iter().chain([step.join(" && ")]).collect::<Vec<_>>().join("; "))
}



const OWNED_OFFICE: [&str; 9] = ["paloalto", "globalprotect", "crowdstrike", "jamf", "sentinel", "zscaler", "cisco", "fortinet", "sophos"];


fn owner(label: &str) -> String {
    let b: Vec<&str> = label.split('.').collect();
    if b.len() >= 3 { b[1].to_string() } else { label.to_string() }
}

pub fn letter_big(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |a| a.to_uppercase().collect::<String>() + c.as_str())
}



pub fn scan_root(apps: &AppInstalled, gone: &[String], except: &Except) -> Vec<LeftoverRoot> {
    if cfg!(not(target_os = "macos")) {
        let _ = (apps, gone, except);
        return vec![];
    }
    let mut all: Vec<(String, LeftoverRoot)> = Vec::new();
    
    let mut found: Vec<(String, PathBuf, Text, Method)> = Vec::new();
    let content = |folder: &str, ext: &str| {
        let mut v: Vec<PathBuf> = fs::read_dir(folder)
            .map(|d| d.flatten().map(|e| e.path()).filter(|p| ext.is_empty() || p.extension().is_some_and(|x| x == ext)).collect())
            .unwrap_or_default();
        v.sort();
        v
    };
    let track = |p: &Path| p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    for (folder, method) in [("/Library/LaunchDaemons", Method::StopThenMove), ("/Library/LaunchAgents", Method::Move)] {
        for p in content(folder, "plist").into_iter().filter(|p| !apps.known(&track(p))) {
            found.push((owner(&track(&p)), p, t!("background service"), method));
        }
    }
    for p in content("/Library/PrivilegedHelperTools", "").into_iter().filter(|p| !apps.known(&name(p))) {
        found.push((owner(&name(&p)), p, t!("helper with root access"), Method::Move));
    }
    for p in subfolder(Path::new("/Library/Application Support")).into_iter().filter(|p| !apps.known(&name(p))) {
        if measure(&p).0 >= 5 * MB {
            found.push((name(&p), p, t!("system-wide app data"), Method::Move));
        }
    }
    for folder in ["/Library", "/Library/Application Support", "/Library/Preferences", "/Library/Caches", "/Library/Logs", "/Library/Frameworks", "/Users/Shared"] {
        for p in content(folder, "").into_iter().filter(|p| !p.is_symlink() && !apps.known(&track(p))) {
            let n = norm(&name(&p));
            let label = norm(&owner(&track(&p)));
            if let Some(h) = gone.iter().find(|h| n.starts_with(h.as_str()) || label == **h)
                && !found.iter().any(|t| t.1 == p)
            {
                found.push((h.clone(), p, t!("system-wide app data"), Method::Move));
            }
        }
    }
    for p in content("/Library/Audio/Plug-Ins/HAL", "driver").into_iter().filter(|p| !apps.known(&track(p))) {
        found.push((track(&p), p, t!("audio driver"), Method::Move));
    }
    for p in content("/Library/Security/SecurityAgentPlugins", "bundle").into_iter().filter(|p| !apps.known(&track(p))) {
        found.push((track(&p), p, t!("login screen plugin"), Method::Not));
    }

    found.retain(|t| except.reason(&t.1).is_none());

    let mut take = |key: String, name: String| -> usize {
        let key = norm(&key);
        all.iter().position(|(k, _)| *k == key).unwrap_or_else(|| {
            all.push((key, LeftoverRoot { name, ..Default::default() }));
            all.len() - 1
        })
    };
    let number: Vec<usize> = found.iter().map(|(k, ..)| take(k.clone(), letter_big(k))).collect();
    let pattern = regex::Regex::new(r"\t([\w.-]+) \([^)]*\)\t([^\t]+)\t\[activated enabled\]").expect("regex tetap");
    let (_, k) = run("/usr/bin/systemextensionsctl", ["list"], 20);
    let extension: Vec<(usize, String, String)> = pattern
        .captures_iter(&k)
        .filter(|c| !apps.known(&c[1]))
        .map(|c| (take(owner(&c[1]), c[2].to_string()), c[1].to_string(), c[2].to_string()))
        .collect();

    for ((_, p, kind, method), n) in found.into_iter().zip(number) {
        let s = &mut all[n].1;
        let audio = p.starts_with("/Library/Audio");
        s.content.push(ContentRoot { path: p.to_string_lossy().into_owned(), kind, size: measure(&p).0, method });
        if method == Method::Not {
            s.note = Some(t!("Do NOT move this by hand. It can lock you out of your Mac. Use the vendor's uninstaller."));
        }
        if audio {
            s.note = Some(t!("Audio drivers often have no app. Move it only if you do not use it, then restart your Mac."));
        }
    }
    for (n, id, name_extension) in extension {
        let s = &mut all[n].1;
        s.content.push(ContentRoot { path: format!("{name_extension} ({id})"), kind: t!("system extension"), size: 0, method: Method::Not });
        s.note = Some(t!("Turn it off in System Settings > General > Login Items & Extensions."));
    }
    for (key, s) in &mut all {
        if OWNED_OFFICE.iter().any(|x| key.contains(x)) {
            s.note = Some(t!("Often installed by a company (VPN or security). Ask your admin first."));
        }
    }
    let disconnect: Vec<PathBuf> = content("/usr/local/bin", "").into_iter().filter(|p| p.is_symlink() && !p.exists() && !except.loading(p)).collect();
    if !disconnect.is_empty() {
        let content = disconnect.iter().map(|p| ContentRoot { path: p.to_string_lossy().into_owned(), kind: t!("broken shortcut to a command"), size: 0, method: Method::Delete }).collect();
        all.push((String::new(), LeftoverRoot { name: "/usr/local/bin".into(), content, note: None }));
    }
    let mut outcome: Vec<LeftoverRoot> = all.into_iter().map(|x| x.1).collect();
    outcome.sort_by_key(|s| (s.content.iter().all(|i| i.method == Method::Not), std::cmp::Reverse(s.size())));
    outcome
}
