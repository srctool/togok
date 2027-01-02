

use crate::apps;
use crate::history::{Kind, Recorder};
use crate::language::Text;
use crate::rules::{Config, Category};
use crate::running;
use crate::safety;
use crate::scan::Item;
use crate::t;
use crate::util::*;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use crate::sys;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Content {
    #[serde(rename = "origin", alias = "asal")]
    pub origin: PathBuf,
    #[serde(rename = "stashed", alias = "karantina")]
    pub quarantine: PathBuf,
    #[serde(rename = "size", alias = "ukuran")]
    pub size: u64,
    
    #[serde(rename = "partly_deleted", alias = "terhapus_sebagian", default, skip_serializing_if = "std::ops::Not::not")]
    pub deleted_partial: bool,
    
    #[serde(rename = "kind", alias = "jenis", default, skip_serializing_if = "String::is_empty")]
    pub kind: String,
    #[serde(rename = "reason", alias = "alasan", default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
    
    #[serde(rename = "at_risk", alias = "berisiko", default, skip_serializing_if = "std::ops::Not::not")]
    pub at_risk: bool,
}


const FOLDER_OLD: &str = "karantina";

pub struct Outcome {
    pub session: Option<PathBuf>,
    pub move_: Vec<Content>,
    pub skipped: Vec<(Item, Text)>,
}

fn write_manifest(session: &Path, data: &[Content]) -> io::Result<()> {
    let tmp = session.join("manifest.json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(data)?)?;
    fs::rename(tmp, session.join("manifest.json"))
}

fn read_manifest(session: &Path) -> io::Result<Vec<Content>> {
    let mut data: Vec<Content> = serde_json::from_slice(&fs::read(session.join("manifest.json"))?)?;
    
    if let (Some(name), Some(togok)) = (session.file_name(), session.parent().and_then(Path::parent)) {
        let old = togok.join(FOLDER_OLD).join(name);
        for c in &mut data {
            if let Ok(tail) = c.quarantine.strip_prefix(&old) {
                c.quarantine = session.join(tail);
            }
        }
    }
    Ok(data)
}



pub fn relocate_folder_old(cfg: &Config) -> io::Result<()> {
    let new = cfg.quarantine();
    let old = new.with_file_name(FOLDER_OLD);
    if !fs::symlink_metadata(&old).is_ok_and(|m| m.is_dir()) {
        return Ok(());
    }
    sys::create_private_dir(&new, true)?;
    for session in crate::leftovers::subfolder(&old) {
        let target = new.join(name(&session));
        if fs::symlink_metadata(&target).is_err() {
            fs::rename(&session, &target)?;
        }
    }
    let _ = fs::remove_file(old.join(".DS_Store"));
    let _ = fs::remove_dir(&old); 
    Ok(())
}

pub fn relocate(items: &[Item], cfg: &Config) -> io::Result<Outcome> {
    move_(items, cfg, Kind::Stash, &[])
}



pub fn detach(name: &str, items: &[Item], cfg: &Config) -> io::Result<Outcome> {
    #[cfg(windows)]
    let app = items.iter().find(|i| apps::bundle_valid(&i.path, cfg)).map(|i| i.path.clone());
    #[cfg(windows)]
    let verified = if let Some(path) = &app {
        Some(apps::discover(cfg).installed.into_iter()
            .find(|a| &a.path == path && !a.unverified && a.key.is_none() && a.name == name)
            .ok_or_else(|| io::Error::other("The installation changed. Refresh the app list."))?)
    } else { None };
    let outcome = move_(items, cfg, Kind::Uninstall, &vec![format!("{name} (app)"); items.len()])?;
    #[cfg(windows)]
    let mut outcome = outcome;
    #[cfg(windows)]
    if let Some(entry) = verified
        && outcome.move_.iter().any(|m| m.origin == entry.path)
    {
        stash_registry(cfg, &mut outcome, &[entry]);
    }
    Ok(outcome)
}

#[cfg(not(windows))]
pub fn stash_registry(_: &Config, _: &mut Outcome, _: &[apps::AppEntry]) {}

#[cfg(windows)]
pub fn stash_registry(cfg: &Config, outcome: &mut Outcome, apps: &[apps::AppEntry]) {
    let snapshot = crate::registry::snapshot();
    let mut keys = Vec::new();
    for app in apps.iter().filter(|a| !a.unverified && a.key.is_none() && matches!(a.path.try_exists(), Ok(false))) {
        for key in snapshot.keys(&app.path) {
            if app.registry.contains(&key.label()) && !keys.contains(&key) {
                keys.push(key);
            }
        }
    }
    if keys.is_empty() {
        return;
    }
    if outcome.session.is_none() {
        let root = cfg.quarantine();
        let session = root.join(chrono::Local::now().format("%Y%m%d-%H%M%S-%6f").to_string());
        if sys::create_private_dir(&root, true).is_err() || sys::create_private_dir(&session, false).is_err() {
            outcome.skipped.extend(keys.iter().map(|k| (registry_item(k), t!("Windows could not save this registry entry"))));
            return;
        }
        let _ = write_manifest(&session, &[]);
        outcome.session = Some(session);
    }
    let Some(session) = outcome.session.clone() else { return };
    for (label, reason) in crate::registry::stash(&session, &keys) {
        outcome.skipped.push((Item::new(Category::App, PathBuf::from(label), crate::rules::Level::Review, reason.clone()), reason));
    }
}

#[cfg(windows)]
fn registry_item(key: &crate::registry::Entry) -> Item {
    Item::new(Category::App, PathBuf::from(key.label()), crate::rules::Level::Review, t!("uninstall entry"))
}


pub fn stash_cache(name: &str, items: &[Item], cfg: &Config) -> io::Result<Outcome> {
    move_(items, cfg, Kind::Cleanup, &vec![format!("{name} (app cache)"); items.len()])
}


pub fn save_leftover(content: Vec<(String, Vec<Item>)>, cfg: &Config) -> io::Result<Outcome> {
    let (label, items): (Vec<String>, Vec<Item>) = content.into_iter().flat_map(|(name, d)| d.into_iter().map(move |i| (format!("{name} (app data)"), i))).unzip();
    move_(&items, cfg, Kind::Stash, &label)
}


fn move_(items: &[Item], cfg: &Config, action: Kind, label: &[String]) -> io::Result<Outcome> {
    let bundle_previously = action == Kind::Uninstall && items.first().is_some_and(|i| apps::bundle_valid(&i.path, cfg));
    cfg.except.read_again().map_err(io::Error::other)?;
    let mut history = Recorder::start(cfg, action)?;
    running::snapshot_new();
    let root = cfg.quarantine();
    let session = root.join(chrono::Local::now().format("%Y%m%d-%H%M%S-%6f").to_string());
    sys::create_private_dir(&root, true)?;
    sys::create_private_dir(&session, false)?;
    let (mut move_, mut skipped) = (Vec::new(), Vec::new());
    for (n, i) in items.iter().enumerate() {
        if bundle_previously && !skipped.is_empty() && move_.is_empty() {
            break;
        }
        let reject = safety::reason_reject(i, cfg);
        if let Some(s) = reject {
            skipped.push((i.clone(), s));
            continue;
        }
        let container = session.join((n + 1).to_string());
        fs::create_dir(&container)?;
        let target = container.join(name(&i.path));
        move_.push(Content {
            origin: i.path.clone(),
            quarantine: target.clone(),
            size: i.size,
            deleted_partial: false,
            kind: match label.get(n) {
                Some(l) => l.clone(),
                None if i.category == Category::Project => t!("Whole project").to_string(),
                None if i.category == Category::Big => t!("Big file").to_string(),
                None => kind(&i.path, cfg).to_string(),
            },
            reason: i.reason.to_string(),
            at_risk: i.at_risk,
        });
        write_manifest(&session, &move_)?; 
        if let Err(e) = move_path(&i.path, &target) {
            move_.pop();
            write_manifest(&session, &move_)?;
            fs::remove_dir(&container)?;
            let at_container = at_inside(&i.path, &cfg.home.join("Library/Containers"));
            let reason = if e.kind() == io::ErrorKind::PermissionDenied && at_container {
                sys::protected_app_data()
            } else if e.kind() == io::ErrorKind::PermissionDenied && apps::bundle_valid(&i.path, cfg) {
                sys::app_move_blocked()
            } else {
                e.to_string().into()
            };
            skipped.push((i.clone(), reason));
        } else if let Some(c) = move_.last() {
            sys::adopt_stash(&c.quarantine);
            history.record(c, cfg)?;
        }
    }
    let empty = move_.is_empty();
    if empty {
        fs::remove_file(session.join("manifest.json")).or_else(ignore_not_exists)?;
        fs::remove_dir(&session)?; 
    }
    Ok(Outcome { session: (!empty).then_some(session), move_, skipped })
}

fn ignore_not_exists(e: io::Error) -> io::Result<()> {
    if e.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(e) }
}

fn cross_volume(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::CrossesDevices || matches!(error.raw_os_error(), Some(17 | 18))
}

fn move_path(from: &Path, to: &Path) -> io::Result<()> {
    match fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(error) if cross_volume(&error) => {
            copy_tree(from, to)?;
            if let Err(error) = remove_tree(from) {
                let _ = remove_tree(to);
                return Err(error);
            }
            Ok(())
        }
        Err(error) => Err(error),
    }
}

fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(from)?;
    if meta.file_type().is_symlink() {
        return Err(io::Error::other("symlink"));
    }
    if meta.is_dir() {
        fs::create_dir(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy_tree(&entry.path(), &to.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        fs::copy(from, to).map(|_| ())
    }
}

fn remove_tree(path: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if meta.is_dir() && !meta.file_type().is_symlink() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}


pub fn list(cfg: &Config) -> Vec<(PathBuf, Vec<Content>)> {
    let session = crate::leftovers::subfolder(&cfg.quarantine());
    session.into_iter().filter_map(|s| read_manifest(&s).ok().map(|d| (s, d))).collect()
}



fn check(session: &Path, data: &[Content], cfg: &Config) -> io::Result<()> {
    let wrong = |s: Text| io::Error::new(io::ErrorKind::InvalidInput, s.to_string());
    if session.parent() != Some(&cfg.quarantine()) || session.is_symlink() || exists_point_two(session) {
        return Err(wrong(t!("not a stash session")));
    }
    // Each move owns one container. Deletion removes the whole container, and
    // restore must never resolve the same stored item to two different origins.
    let mut containers = std::collections::HashSet::new();
    for c in data {
        let valid = c.quarantine.parent().is_some_and(|container| {
            container.parent() == Some(session) && !exists_point_two(&c.quarantine)
                && !container.is_symlink() && containers.insert(container)
        });
        if !valid {
            return Err(wrong(t!("the stash record looks tampered with")));
        }
    }
    Ok(())
}



#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum RestoreMode {
    #[default]
    Skip,
    KeepBoth,
    Folder(PathBuf),
}

impl RestoreMode {
    pub fn destination(&self, origin: &Path) -> PathBuf {
        match self {
            Self::Folder(dir) => dir.join(origin.file_name().unwrap_or_default()),
            _ => origin.to_owned(),
        }
    }
}

// The existence check in the review dialog is only advisory. Never replace a
// destination created between review and the actual move, even an empty folder.
fn rename_exclusive(from: &Path, to: &Path) -> io::Result<()> {
    sys::rename_exclusive(from, to)
}

fn restore_move(from: &Path, to: &Path) -> io::Result<()> {
    match rename_exclusive(from, to) {
        Ok(()) => Ok(()),
        Err(error) if cross_volume(&error) => {
            if to.exists() {
                return Err(io::Error::new(io::ErrorKind::AlreadyExists, "destination exists"));
            }
            copy_tree(from, to)?;
            if let Err(error) = remove_tree(from) {
                let _ = remove_tree(to);
                return Err(error);
            }
            Ok(())
        }
        Err(error) => Err(error),
    }
}

fn move_back(c: &Content, mode: &RestoreMode, cfg: &Config) -> io::Result<PathBuf> {
    let target = mode.destination(&c.origin);
    let invalid = || io::Error::new(io::ErrorKind::InvalidInput, t!("Invalid restore destination.").to_string());
    if !c.origin.is_absolute() || exists_point_two(&c.origin) || c.origin.file_name().is_none()
        || !target.is_absolute() || exists_point_two(&target) {
        return Err(invalid());
    }
    let parent = target.parent().ok_or_else(invalid)?;
    let resolved = real(parent);
    if [".togok", ".togok-dev"].iter().any(|dir| at_inside(&resolved, &real(&cfg.home.join(dir)))) {
        return Err(invalid());
    }
    if matches!(mode, RestoreMode::Folder(_)) {
        if !parent.is_dir() { return Err(invalid()); }
    } else {
        fs::create_dir_all(parent)?;
    }
    let mut candidate = target.clone();
    for n in 1..=10000 {
        match restore_move(&c.quarantine, &candidate) {
            Ok(()) => return Ok(candidate),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && *mode != RestoreMode::Skip => {
                let mut file = target.file_stem().ok_or_else(invalid)?.to_owned();
                file.push(if n == 1 { " (restored)".to_owned() } else { format!(" (restored {n})") });
                if let Some(ext) = target.extension() {
                    file.push(".");
                    file.push(ext);
                }
                candidate = target.with_file_name(file);
            }
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, t!("No unused name was found.").to_string()))
}

pub fn restore(session: &Path, only: Option<&[PathBuf]>, cfg: &Config, history: &mut Recorder) -> io::Result<(Vec<Content>, Vec<(PathBuf, Text)>)> {
    restore_with(session, only, cfg, history, &RestoreMode::Skip, None)
}

pub(crate) fn restore_with(session: &Path, only: Option<&[PathBuf]>, cfg: &Config, history: &mut Recorder, mode: &RestoreMode, reviewed: Option<&Content>) -> io::Result<(Vec<Content>, Vec<(PathBuf, Text)>)> {
    let data = read_manifest(session)?;
    check(session, &data, cfg)?;
    if let Some(entry) = reviewed && !data.contains(entry) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, t!("The Stash record changed. Review it again.").to_string()));
    }
    let (mut leftover, mut recover, mut via) = (Vec::new(), Vec::new(), Vec::new());
    let mut recorded = Ok(());
    for c in data {
        if only.is_some_and(|h| !h.contains(&c.quarantine)) {
            leftover.push(c);
            continue;
        }
        if let Err(e) = fs::symlink_metadata(&c.quarantine) {
            if e.kind() != io::ErrorKind::NotFound { return Err(e); }
            via.push((c.origin, t!("no longer in the stash")));
            continue;
        }
        let reason = if c.deleted_partial {
            t!("part of it was already deleted")
        } else {
            match move_back(&c, mode, cfg) {
                Ok(path) => {
                    let _ = fs::remove_dir(c.quarantine.parent().unwrap_or(session));
                    recorded = recorded.and(history.restored(&c, &path, cfg));
                    recover.push(c);
                    continue;
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists && *mode == RestoreMode::Skip =>
                    t!("An item already exists at the original location."),
                Err(e) if reviewed.is_some() => return Err(e),
                Err(e) => e.to_string().into(),
            }
        };
        via.push((c.origin.clone(), reason));
        leftover.push(c);
    }
    if leftover.is_empty() {
        #[cfg(windows)]
        if crate::registry::folder(session).is_dir()
            && let Err(e) = crate::registry::restore(session)
        {
            via.push((crate::registry::folder(session), e.to_string().into()));
            write_manifest(session, &leftover)?;
            return recorded.map(|_| (recover, via));
        }
        discard_session(session)?;
    } else {
        #[cfg(windows)]
        if recover.iter().any(|c| c.reason == t!("the app itself").to_string() || apps::bundle_valid(&c.origin, cfg))
            && let Err(e) = crate::registry::restore(session)
        {
            via.push((crate::registry::folder(session), e.to_string().into()));
        }
        write_manifest(session, &leftover)?;
    }
    recorded.map(|_| (recover, via))
}

fn discard_session(session: &Path) -> io::Result<()> {
    let registry = crate::registry::folder(session);
    if registry.is_dir() {
        fs::remove_dir_all(&registry)?;
    }
    for container in crate::leftovers::subfolder(session) {
        fs::remove_dir(container)?;
    }
    fs::remove_file(session.join("manifest.json")).or_else(ignore_not_exists)?;
    let _ = fs::remove_file(session.join(".DS_Store"));
    fs::remove_dir(session)
}


pub fn delete(session: &Path, only: Option<&[PathBuf]>, cfg: &Config, history: &mut Recorder) -> io::Result<()> {
    let data = read_manifest(session)?;
    check(session, &data, cfg)?;
    let mut leftover = data;
    for k in leftover.iter().map(|c| c.quarantine.clone()).filter(|k| only.is_none_or(|h| h.contains(k))).collect::<Vec<_>>() {
        for c in leftover.iter_mut().filter(|c| c.quarantine == k) {
            c.deleted_partial = true;
        }
        write_manifest(session, &leftover)?;
        if let Some(container) = k.parent().filter(|w| w.exists()) {
            delete_permanent(container)?;
        }
        let gone: Vec<Content> = leftover.extract_if(.., |c| c.quarantine == k).collect();
        write_manifest(session, &leftover)?;
        gone.iter().try_for_each(|c| history.record(c, cfg))?;
    }
    if leftover.is_empty() { discard_session(session) } else { Ok(()) }
}

// Identity of a stashed item: session folder name and path inside it. None when the item is not in Stash.
pub(crate) fn session_item(c: &Content, cfg: &Config) -> (Option<String>, Option<PathBuf>) {
    match c.quarantine.strip_prefix(&cfg.quarantine()) {
        Ok(rest) => (rest.components().next().map(|x| x.as_os_str().to_string_lossy().into_owned()), Some(c.quarantine.clone())),
        _ => (None, None),
    }
}

pub fn kind_content(c: &Content, cfg: &Config) -> String {
    if c.kind.is_empty() { kind(&c.origin, cfg).to_string() } else { c.kind.clone() }
}


pub fn kind(origin: &Path, cfg: &Config) -> Text {
    let (n, xcode) = (name(origin), cfg.home.join("Library/Developer/Xcode"));
    if cfg.project.current().at_inside_root(origin) {
        return if cfg.rule.name_artifact(&n) { t!("{0} (project)", n) } else { t!("Other in the projects folder") };
    }
    if let Some(x) = origin.strip_prefix(&xcode).ok().and_then(|r| r.components().next()) {
        return format!("Xcode {}", x.as_os_str().to_string_lossy()).into();
    }
    if at_inside(origin, &cfg.home.join("Library/Android")) {
        return "Android SDK".into();
    }
    if at_inside(origin, &cfg.home.join(".gradle")) {
        return "Gradle".into();
    }
    if cfg.matching_location(origin, Category::Junk)
        && let Some(f) = safety::folder_data(origin, cfg)
    {
        return t!("{0} logs and cache", name(&f));
    }
    if crate::rules::Category::ALL.iter().any(|k| cfg.matching_location(origin, *k)) {
        return t!("{0} cache", n);
    }
    t!("App leftovers")
}
