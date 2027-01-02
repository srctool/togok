
use crate::apps;
use crate::big_files;
use crate::git::{self, Status};
use crate::language::Text;
use crate::rules::{Check, Config, Category, Level};
use crate::running::{self, matches_process, process_running, process_at};
use crate::scan::{Item, value_artifact};
use crate::t;
use crate::util::*;
use std::fs;
use crate::sys;
use std::path::{Path, PathBuf};


const SECRET: &[&str] = &[
    ".ssh", ".gnupg", ".aws", ".azure", ".kube", ".docker", ".password-store", ".Trash", ".togok", ".togok-dev", ".claude",
    ".codex", ".zsh_sessions", ".oh-my-zsh", ".cups", ".git", "Desktop", "Documents", "Downloads", "Movies", "Music",
    "Pictures", "Public", "Applications", "AppData/Roaming/Microsoft/Credentials", "AppData/Roaming/Microsoft/Protect",
    "AppData/Local/Microsoft/Credentials", "Library/Keychains", "Library/Mail", "Library/Messages",
    "Library/Mobile Documents", "Library/CloudStorage", "Library/Calendars", "Library/Contacts", "Library/Accounts",
    "Library/Cookies", "Library/Safari", "Library/Photos", "Library/Preferences", "Library/Group Containers/group.com.apple.notes",
    "Library/Application Support/AddressBook", "Library/Application Support/MobileSync",
    "Library/Application Support/com.apple.TCC", "Library/Application Support/CallHistoryDB",
];


const CACHE_AT_SECRET: &[&str] = &["Movies/CapCut/User Data/Cache", "Library/Containers/com.apple.mail/Data/Library/Mail Downloads"];


const PROJECT_APP: &[&str] = &["Movies/CapCut/User Data/Projects"];


const CONTAINER: &[&str] = &[
    "Library", "Library/Caches", "Library/Application Support", "Library/Containers", "Library/Group Containers",
    "Library/HTTPStorages", "Library/WebKit", "Library/Logs", "Library/LaunchAgents", "Library/Developer",
    "Library/Developer/Xcode", "Library/Developer/Xcode/DerivedData", "Library/Developer/Xcode/Archives",
    "Library/Developer/CoreSimulator", "Library/Android", "Library/Android/sdk", "Library/Android/sdk/system-images",
    "Library/Android/sdk/ndk", "AppData", "AppData/Local", "AppData/Roaming", "AppData/LocalLow",
    "AppData/Local/Android", "AppData/Local/Android/Sdk", "AppData/Local/Android/Sdk/system-images",
    "AppData/Local/Android/Sdk/ndk", ".config", ".local", ".local/share", ".cache", ".android", ".gradle", ".cocoapods",
    ".m2", ".cargo", ".rustup", ".nvm", ".pyenv", ".vscode", ".cursor",
];


const NOT_LEFTOVER: &[&str] = &[".pub-cache", ".dartServer"];




pub fn forbidden(home: &Path, p: &Path) -> Option<&'static str> {
    let star = |s: &str| {
        let text = s;
        #[cfg(windows)]
        let text = text.strip_prefix(r"\\?\").or_else(|| text.strip_prefix("//?/")).unwrap_or(text);
        text.contains(['*', '?', '['])
    };
    let stays: PathBuf = p.components().take_while(|c| !star(&c.as_os_str().to_string_lossy())).collect();
    let patterned = stays.components().count() < p.components().count();
    if at_inside(home, &stays) {
        return Some("the home folder or its parent");
    }
    if CACHE_AT_SECRET.iter().any(|c| at_inside(&stays, &home.join(c))) {
        return None;
    }
    let secret = |r: &&str| {
        let r = home.join(r);
        at_inside(&stays, &r) || (!patterned && at_inside(&r, &stays))
    };
    if SECRET.iter().any(secret) {
        return Some("keys, settings, or personal data");
    }
    if !patterned && CONTAINER.iter().any(|w| at_inside(&home.join(w), &stays)) {
        return Some("a shared parent folder, not its contents");
    }
    None
}


pub fn project_app(home: &Path, p: &Path) -> bool {
    PROJECT_APP.iter().any(|x| at_inside(p, &home.join(x)))
}


pub fn point_forbidden(n: &str) -> bool {
    SECRET.iter().chain(CONTAINER).chain(NOT_LEFTOVER).any(|x| x.eq_ignore_ascii_case(n))
}


pub fn reason_reject(item: &Item, cfg: &Config) -> Option<Text> {
    let p = &item.path;
    let reject = |s: &'static str| Some(Text::key(s, vec![]));
    if item.level == Level::Note {
        return reject("info only");
    }
    if !p.is_absolute() || exists_point_two(p) {
        return reject("path is not absolute");
    }
    let Ok(meta) = fs::symlink_metadata(p) else { return reject("no longer exists") };
    if meta.file_type().is_symlink() {
        return reject("symlink");
    }
    let pristine = real(p);
    if !p.parent().is_some_and(|i| at_inside(&pristine, &real(i))) {
        return reject("the path leads somewhere else");
    }
    if at_inside(&cfg.home, &pristine) {
        return reject("the home folder or its parent");
    }
    if let Some(s) = cfg.except.reason(p) {
        return Some(s);
    }
    let project = cfg.project.current();
    let at_dev = project.at_inside_root(&pristine);
    if project.loading_root(&pristine) {
        return reject("a shared parent folder, not its contents");
    }
    
    
    let bundle = item.category == Category::App && apps::bundle_valid(&pristine, cfg);
    let file = item.category == Category::Big && big_files::location_valid(&pristine, cfg);
    let system = item.category == Category::System && crate::system::location_valid(&pristine, cfg);
    let special = bundle || file || system || (item.category == Category::App && (apps::preferences_valid(p, cfg) || apps::launcher_valid(p, cfg)));
    if !at_dev && !special && let Some(s) = forbidden(&cfg.home, &pristine) {
        return reject(s);
    }
    let location_valid = match item.category {
        Category::Dev | Category::Active | Category::Project => at_dev,
        Category::Leftover => crate::leftovers::location_valid(p, cfg),
        Category::App => special || ((at_inside(&pristine, &cfg.home) || apps::program_data_valid(p, cfg)) && apps::data_valid(p, cfg)),
        Category::Big => file,
        Category::System => system || cfg.location_for(p, Category::System).is_some(),
        
        k => !at_dev && at_inside(&pristine, &cfg.home) && cfg.location_for(p, k).is_some_and(|l| l.check != Some(Check::AppInstalled) || apps::cache_valid(p, cfg)),
    };
    if !location_valid {
        return reject("outside the allowed locations");
    }
    if let Some(l) = cfg.location_for(p, item.category) {
        let days = age_days(p);
        if days < l.days {
            return Some(t!("changed {0} days ago, may still be needed", days));
        }
    }
    
    if !sys::owned_by_me(p, &meta) {
        return reject("not owned by you (needs root)");
    }
    for l in &project.protected {
        if at_inside(l, &pristine) {
            return reject("contains a protected folder");
        }
        if at_inside(&pristine, l) {
            let allowed = item.category == Category::Active
                && project.allowed_build(&pristine)
                && cfg.rule.artifact.iter().any(|a| a.active && a.matches(p))
                && git::status(p) == Status::Ignored;
            if !allowed {
                return reject("protected folder");
            }
        }
    }
    match item.category {
        Category::Dev if cfg.rule.name_artifact(&name(p)) && !from_extra(p, cfg) => {
            if value_artifact(p, cfg).is_none() {
                return reject("changed since the scan (now tracked by git, or no longer build output)");
            }
        }
        Category::Dev if !from_extra(p, cfg) => return reject("not a known build folder"),
        Category::Dev if git::status(p) == Status::Tracked => return reject("tracked by git"),
        _ => {}
    }
    if (matches!(item.category, Category::Leftover | Category::Project) || (item.category == Category::App && !special))
        && let Some(w) = worktree_protected(p, cfg)
    {
        return Some(t!("contains a worktree of a protected project: {0}", cfg.short(&w)));
    }
    
    if item.category == Category::Project
        && !item.at_risk
        && let Some(m) = git::problem(p, cfg).into_iter().next()
    {
        return Some(m);
    }
    user(item, cfg, &process_running).unwrap_or_else(Some)
}


fn user(item: &Item, cfg: &Config, running: &dyn Fn(&[String]) -> Option<String>) -> Result<Option<Text>, Text> {
    let p = &item.path;
    if !item.process.is_empty()
        && let Some(j) = running(&item.process)
    {
        return Ok(Some(t!("in use by {0}", j)));
    }
    for x in &item.process {
        if let Some(j) = running::from_bundle(x)? {
            return Ok(Some(t!("in use by {0}", j)));
        }
    }
    let folder = match item.category {
        Category::Dev | Category::Active => p.parent().unwrap_or(p).to_path_buf(),
        
        Category::Junk => folder_data(p, cfg).unwrap_or(p.clone()),
        _ => p.clone(),
    };
    let file_opened = match item.category {
        Category::Cache | Category::Leftover | Category::Junk | Category::Big | Category::System => true,
        Category::App => !apps::bundle_valid(&real(p), cfg),
        _ => false,
    };
    Ok(process_at(&folder, file_opened)?.map(|s| t!("a process is working in this folder: {0}", s)))
}



pub fn mark_used<'a>(items: impl IntoIterator<Item = &'a mut Item>, cfg: &Config) {
    running::snapshot_new();
    let running = std::cell::LazyCell::new(running::list);
    for i in items {
        let can = i.level != Level::Note;
        i.used = can.then(|| user(i, cfg, &|pattern| matches_process(&running, pattern)).ok().flatten()).flatten();
    }
}


pub fn folder_data(p: &Path, cfg: &Config) -> Option<PathBuf> {
    let parents = if cfg!(windows) {
        ["AppData/Roaming", "AppData/Local", "Library/Application Support"]
    } else {
        ["Library/Application Support", "Library/Application Support", "Library/Application Support"]
    };
    parents.into_iter().find_map(|parent| {
        let parent = cfg.home.join(parent);
        Some(parent.join(p.strip_prefix(&parent).ok()?.components().next()?))
    })
}

fn from_extra(p: &Path, cfg: &Config) -> bool {
    cfg.dev_extra.iter().any(|t| t.path == p)
}


pub fn worktree_protected(folder: &Path, cfg: &Config) -> Option<PathBuf> {
    let (base, project) = (folder.components().count(), cfg.project.current());
    let mut found = None;
    walk(folder, |root, dirs, files| {
        if found.is_some() {
            return vec![];
        }
        if files.iter().any(|f| f == ".git") {
            let protected = match fs::read(root.join(".git")) {
                Err(_) => true, 
                Ok(b) => String::from_utf8_lossy(&b).trim().strip_prefix("gitdir:").is_some_and(|t| {
                    let target = real(&root.join(t.trim()));
                    project.protected.iter().any(|l| at_inside(&target, l))
                }),
            };
            if protected {
                found = Some(root.to_path_buf());
                return vec![];
            }
        }
        if root.components().count() - base >= 6 {
            return vec![];
        }
        dirs.into_iter().filter(|d| d != ".git" && d != "node_modules").collect()
    });
    found
}
