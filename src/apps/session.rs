use super::*;
use crate::leftovers::AppInstalled;
use rustc_hash::FxHashMap;
use std::time::Instant;

#[derive(Default)]
pub(super) struct CanonicalPathCache(FxHashMap<PathBuf, PathBuf>);

impl CanonicalPathCache {
    pub(super) fn get(&mut self, path: &Path) -> &Path {
        self.0.entry(path.to_owned()).or_insert_with(|| real(path))
    }
}

// Installed and Removed operate on the same directory listings, including
// directories configured both as ID roots and as name-based data roots.
pub(crate) struct Inputs {
    pub files: BTreeMap<PathBuf, Vec<PathBuf>>,
    pub named: Vec<(PathBuf, String)>,
    pub commands: Vec<(String, PathBuf)>,
    #[cfg(windows)]
    pub(super) shortcuts: shortcuts::Shortcuts,
    #[cfg(windows)]
    pub(crate) registry: std::sync::Arc<crate::registry::RegistrySnapshot>,
}

impl Inputs {
    #[cfg(windows)]
    fn commands(cfg: &Config) -> Vec<(String, PathBuf)> {
        // Windows DirEntry already includes the file type. System32 alone
        // contains thousands of files; resolve only aliases we actually match.
        cfg.path_command
            .iter()
            .filter_map(|p| fs::read_dir(p).ok())
            .flatten()
            .flatten()
            .filter(|e| {
                e.file_type()
                    .is_ok_and(|t| t.is_file() || (t.is_symlink() && sys::is_command(&e.path())))
            })
            .map(|e| (norm(&e.file_name().to_string_lossy()), e.path()))
            .collect()
    }

    #[cfg(not(windows))]
    fn commands(cfg: &Config) -> Vec<(String, PathBuf)> {
        crate::leftovers::command_with_location(cfg)
    }

    pub fn read(cfg: &Config, _scan: &Discovery) -> Self {
        std::thread::scope(|scope| {
            #[cfg(windows)]
            let shortcuts = scope.spawn(|| shortcuts::Shortcuts::read(cfg));
            let commands = scope.spawn(|| Self::commands(cfg));
            let mut files = BTreeMap::new();
            for folder in folder_id(cfg) {
                files.entry(folder.clone()).or_insert_with(|| content(&folder));
            }
            let named = named(cfg, &files);
            Self {
                files,
                named,
                commands: commands.join().unwrap(),
                #[cfg(windows)]
                registry: _scan.registry.clone(),
                #[cfg(windows)]
                shortcuts: shortcuts.join().unwrap(),
            }
        })
    }
}

impl Discovery {
    // Preserve an externally discarded bundle's identity, never its previous
    // file/registry claims. Those must be recomputed against this scan.
    pub(crate) fn remember(&mut self, old: &[AppEntry], cfg: &Config) {
        for a in old {
            if a.unverified
                || a.registered.is_some()
                || !matches!(a.path.try_exists(), Ok(false))
                || self
                    .installed
                    .iter()
                    .chain(&self.missing)
                    .any(|b| b.path == a.path || b.id == a.id || norm(&b.name) == norm(&a.name))
            {
                continue;
            }
            let mut aliases = a.aliases.clone();
            if aliases.is_empty() {
                // Older bundle records only carried the title and bundle ID.
                if !a.leftover || a.id.split('.').count() < 3 || a.path.file_stem() != Some(a.id.as_ref()) {
                    continue;
                }
                aliases.push(norm(&a.name));
            }
            if !a.leftover {
                crate::removed_apps::record_at(cfg, &a.name, &a.id, &a.path);
            }
            self.missing.push(AppEntry {
                name: a.name.clone(),
                path: a.path.clone(),
                aliases,
                id: a.id.clone(),
                leftover: true,
                ..Default::default()
            });
        }
    }

    pub(crate) fn enrich(
        mut self,
        cfg: &Config,
        include_removed: bool,
        supplied: Option<&[LeftoverRoot]>,
    ) -> (Vec<AppEntry>, Vec<LeftoverRoot>) {
        let start = Instant::now();
        let inputs = Inputs::read(cfg, &self);
        let mut known = AppInstalled::default();
        for app in &self.installed {
            known.add_app(app);
        }
        #[cfg(windows)]
        if include_removed {
            let mut paths: BTreeSet<_> = self.missing.iter().map(|a| crate::registry::fold(&a.path)).collect();
            let recorded = crate::removed_apps::recorded_paths(cfg);
            for path in recorded.into_iter().chain(inputs.shortcuts.missing(cfg)) {
                let id = name(&path);
                if id.len() < 3
                    || known.has(&id, &id.to_lowercase())
                    || self.registry.reserved.contains(&crate::registry::fold(&path))
                    || !path
                        .parent()
                        .is_some_and(|parent| cfg.folder_app.iter().any(|root| at_inside(parent, root)))
                    || !matches!(path.try_exists(), Ok(false))
                    || !paths.insert(crate::registry::fold(&path))
                {
                    continue;
                }
                self.missing.push(AppEntry {
                    aliases: vec![norm(&id)],
                    name: id.clone(),
                    id: id.to_lowercase(),
                    path,
                    leftover: true,
                    ..Default::default()
                });
            }
        }
        if include_removed {
            self.installed.append(&mut self.missing);
        }
        let mut all = matches(cfg, self.installed, &inputs);
        complete(&mut all);
        timing("enrichment", start, all.len());
        let mut root = vec![];
        if include_removed {
            let start = Instant::now();
            let (extra, system) = crate::removed_apps::from_inputs(cfg, supplied, &known, &inputs);
            root = system;
            all.retain(|a| !a.leftover || !a.clean());
            for mut row in extra {
                #[cfg(windows)]
                {
                    let safe = |p: &Path| !self.registry.reserved.contains(&crate::registry::fold(p));
                    row.data.retain(|d| safe(&d.0));
                    row.review.retain(|d| safe(&d.0));
                    if row.clean() {
                        continue;
                    }
                }
                if !all
                    .iter()
                    .any(|a| a.path == row.path || (a.leftover && norm(&a.name) == norm(&row.name)))
                {
                    all.push(row);
                }
            }
            timing("removed", start, all.iter().filter(|a| a.leftover).count());
        }
        (all, root)
    }
}

pub(crate) fn inventory(cfg: &Config, include_removed: bool) -> Vec<AppEntry> {
    discover(cfg).enrich(cfg, include_removed, None).0
}
