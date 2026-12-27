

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
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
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
    fs::DirBuilder::new().recursive(true).mode(0o700).create(&new)?;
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
    move_(items, cfg, Kind::Uninstall, &vec![format!("{name} (app)"); items.len()])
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
    fs::DirBuilder::new().recursive(true).mode(0o700).create(&root)?;
    fs::DirBuilder::new().mode(0o700).create(&session)?;
    let volume = fs::metadata(&session)?.dev();
    let (mut move_, mut skipped) = (Vec::new(), Vec::new());
    for (n, i) in items.iter().enumerate() {
        if bundle_previously && !skipped.is_empty() && move_.is_empty() {
            break;
        }
        let mut reject = safety::reason_reject(i, cfg);
        if reject.is_none() && !fs::symlink_metadata(&i.path).is_ok_and(|m| m.dev() == volume) {
            reject = Some(t!("on another volume"));
        }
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
        if let Err(e) = fs::rename(&i.path, &target) {
            move_.pop();
            write_manifest(&session, &move_)?;
            fs::remove_dir(&container)?;
            let at_container = at_inside(&i.path, &cfg.home.join("Library/Containers"));
            let reason = if e.kind() == io::ErrorKind::PermissionDenied && at_container {
                t!("protected by macOS; delete it yourself in Finder")
            } else if e.kind() == io::ErrorKind::PermissionDenied && apps::bundle_valid(&i.path, cfg) {
                t!("blocked by macOS; allow {0} in System Settings > Privacy & Security > App Management, then try again", crate::channel::NAME)
            } else {
                e.to_string().into()
            };
            skipped.push((i.clone(), reason));
        } else if let Some(c) = move_.last() {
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
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let from = CString::new(from.as_os_str().as_bytes())?;
    let to = CString::new(to.as_os_str().as_bytes())?;
    // SAFETY: both strings remain valid and NUL-terminated for the call.
    let result = unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) };
    if result == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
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
        match rename_exclusive(&c.quarantine, &candidate) {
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
        discard_session(session)?;
    } else {
        write_manifest(session, &leftover)?;
    }
    recorded.map(|_| (recover, via))
}

fn discard_session(session: &Path) -> io::Result<()> {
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
