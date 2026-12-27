//! Local summaries for completed Overview scans, independent of action History.
use crate::rules::{Category, Config};
use crate::scan::Item;
use crate::util::now;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Summary {
    pub time: i64,
    pub scope: u64,
    pub projects: BTreeMap<PathBuf, u64>,
    pub caches: BTreeMap<PathBuf, u64>,
    pub categories: BTreeMap<String, u64>,
}

pub fn scope(cfg: &Config) -> u64 {
    let mut hash = DefaultHasher::new();
    let project = cfg.project.current();
    let mut roots = project.dev_roots.clone();
    roots.sort();
    for root in roots {
        root.hash(&mut hash);
        fs::read_dir(&root).is_ok().hash(&mut hash);
    }
    project.known.hash(&mut hash);
    project.active.hash(&mut hash);
    project.protected.hash(&mut hash);
    cfg.except.list().hash(&mut hash);
    cfg.skip.hash(&mut hash);
    (cfg.min_mb, cfg.age_project_days, cfg.age_leftover_app_days, cfg.age_still_used_days, cfg.leftover_note_mb)
        .hash(&mut hash);
    format!("{:?}{:?}", cfg.rule, cfg.dev_extra).hash(&mut hash);
    hash.finish()
}

impl Summary {
    pub fn capture<'a>(scope: u64, items: impl Iterator<Item = &'a Item>) -> Self {
        let mut out = Self { time: now(), ..Self::default() };
        let mut access = DefaultHasher::new();
        scope.hash(&mut access);
        let mut blocked = Vec::new();
        let mut paths = std::collections::BTreeSet::new();
        for i in items.filter(|i| !i.ignored && !matches!(i.category, Category::Big | Category::App)) {
            if i.locked {
                blocked.push(&i.path);
                continue;
            }
            if !paths.insert((i.category, &i.path)) {
                continue;
            }
            *out.categories.entry(i.category.code().into()).or_default() += i.size;
            if matches!(i.category, Category::Dev | Category::Active) {
                if let Some(project) = &i.project {
                    *out.projects.entry(project.clone()).or_default() += i.size;
                }
            } else if matches!(i.category, Category::Cache | Category::Junk | Category::Android | Category::Xcode) {
                out.caches.insert(i.path.clone(), i.size);
            }
        }
        blocked.sort();
        blocked.hash(&mut access);
        out.scope = access.finish();
        out
    }
}

fn file(cfg: &Config) -> PathBuf {
    cfg.home.join(crate::channel::DATA_DIR).join("measurements.json")
}

pub fn read(cfg: &Config) -> io::Result<Vec<Summary>> {
    match fs::read(file(cfg)) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

pub fn clear(cfg: &Config) -> io::Result<()> {
    match fs::remove_file(file(cfg)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

pub fn store(cfg: &Config, new: Option<Summary>) -> io::Result<Vec<Summary>> {
    let keep = cfg.settings.measurement_limit();
    if keep == 0 {
        clear(cfg)?;
        return Ok(Vec::new());
    }
    let mut scans = read(cfg)?;
    scans.extend(new);
    scans.drain(..scans.len().saturating_sub(keep));
    let path = file(cfg);
    fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension(format!("{}.{}.tmp", std::process::id(), chrono::Utc::now().timestamp_micros()));
    let mut handle = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
    let result = (|| -> io::Result<()> {
        handle.write_all(&serde_json::to_vec(&scans)?)?;
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result.map(|_| scans)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn private_retention_clear_and_disabled_are_independent_of_history() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = Config::load_from(dir.path()).unwrap();
        cfg.settings.set_measurement_limit(2).unwrap();
        let history = crate::history::file(&cfg);
        fs::write(&history, "kept").unwrap();
        for time in 1..=4 {
            store(&cfg, Some(Summary { time, ..Default::default() })).unwrap();
        }
        assert_eq!(read(&cfg).unwrap().iter().map(|s| s.time).collect::<Vec<_>>(), [3, 4]);
        assert_eq!(file(&cfg).metadata().unwrap().permissions().mode() & 0o777, 0o600);
        clear(&cfg).unwrap();
        assert!(read(&cfg).unwrap().is_empty());
        cfg.settings.set_measurement_limit(0).unwrap();
        store(&cfg, Some(Summary::default())).unwrap();
        assert!(!file(&cfg).exists());
        assert_eq!(fs::read_to_string(history).unwrap(), "kept");
    }
}

pub fn comparable(scans: &[Summary], newer: usize) -> Vec<usize> {
    let Some(scan) = scans.get(newer) else { return Vec::new() };
    (0..newer).rev().filter(|&i| scans[i].scope == scan.scope).collect()
}

pub fn growth<'a, K: Ord>(old: &BTreeMap<K, u64>, new: &'a BTreeMap<K, u64>) -> Vec<(&'a K, u64, u64)> {
    let mut rows: Vec<_> = new
        .iter()
        .filter_map(|(key, &after)| {
            let before = old.get(key).copied().unwrap_or(0);
            (after > before).then_some((key, before, after))
        })
        .collect();
    rows.sort_by_key(|(_, before, after)| std::cmp::Reverse(after - before));
    rows.truncate(10);
    rows
}

#[cfg(test)]
mod comparison_tests {
    use super::*;
    use crate::rules::Level;

    #[test]
    fn comparison_filters_scope_and_aggregates_projects_and_cache_growth() {
        let dir = tempfile::tempdir().unwrap();
        let make = |category, path: &str, size| {
            let mut i = Item::new(category, dir.path().join(path), Level::Review, "");
            i.size = size;
            if category == Category::Dev {
                i.project = Some(dir.path().join("app"));
            }
            i
        };
        let old = [make(Category::Dev, "app/build", 20), make(Category::Cache, "npm", 15)];
        let new = [
            make(Category::Dev, "app/build", 21),
            make(Category::Dev, "app/out", 8),
            make(Category::Cache, "npm", 18),
            make(Category::Cache, "pip", 7),
            make(Category::Big, "movie", 900),
        ];
        let mut blocked = new.clone();
        blocked[1].locked = true;
        let scans = [
            Summary::capture(1, old.iter()),
            Summary::capture(2, old.iter()),
            Summary::capture(1, blocked.iter()),
            Summary::capture(1, new.iter()),
        ];
        assert_eq!(comparable(&scans, 3), [0]);
        let (a, b) = (&scans[0], &scans[3]);
        assert_eq!(growth(&a.projects, &b.projects), [(&dir.path().join("app"), 20, 29)]);
        assert_eq!(growth(&a.caches, &b.caches), [(&dir.path().join("pip"), 0, 7), (&dir.path().join("npm"), 15, 18)]);
        assert_eq!(growth(&a.categories, &b.categories)[0], (&"cache".to_string(), 15, 25));
        assert!(growth(&b.categories, &a.categories).is_empty());
    }
}
