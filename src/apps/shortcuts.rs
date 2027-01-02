use super::*;
use crate::registry::{fold, local_path};
use std::collections::HashMap;
use std::sync::Arc;

struct ShortcutMeta {
    path: PathBuf,
    target: Option<PathBuf>,
    workdir: Option<PathBuf>,
}

#[derive(Default)]
pub(super) struct Shortcuts {
    links: Arc<Vec<ShortcutMeta>>,
    // None means incomplete, mixed contents or unreadable: never claim the directory.
    folders: HashMap<PathBuf, Option<Vec<usize>>>,
}

impl Shortcuts {
    pub(super) fn read(cfg: &Config) -> Self {
        let start = std::time::Instant::now();
        let result = Self::collect(cfg, sys::shortcut_info);
        timing("shortcut parsing", start, result.links.len());
        result
    }

    fn collect(cfg: &Config, read: impl Fn(&Path) -> (Option<PathBuf>, Option<PathBuf>) + Sync) -> Self {
        let mut result = Self::default();
        let mut links = Vec::new();
        let mut seen = BTreeSet::new();
        for root in launcher_roots(cfg) {
            let menu = name(&root).eq_ignore_ascii_case("Start Menu");
            let mut stack = vec![(root.clone(), 0)];
            while let Some((dir, depth)) = stack.pop() {
                if !seen.insert(fold(&dir)) {
                    continue;
                }
                let mut invalidate = false;
                if let Ok(entries) = fs::read_dir(&dir) {
                    for entry in entries {
                        let Ok(entry) = entry else {
                            invalidate = true;
                            continue;
                        };
                        let path = entry.path();
                        let Ok(kind) = entry.file_type() else {
                            invalidate = true;
                            continue;
                        };
                        if kind.is_dir()
                            && depth < 8
                            && entry.metadata().is_ok_and(|m| {
                                use std::os::windows::fs::MetadataExt;
                                m.file_attributes() & 0x400 == 0
                            })
                        {
                            stack.push((path, depth + 1));
                        } else if kind.is_file() && path.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) {
                            if menu {
                                for parent in dir.ancestors().take_while(|p| *p != root) {
                                    if let Some(children) =
                                        result.folders.entry(parent.to_owned()).or_insert_with(|| Some(vec![]))
                                    {
                                        children.push(links.len());
                                    }
                                }
                            }
                            links.push(ShortcutMeta {
                                path,
                                target: None,
                                workdir: None,
                            });
                        } else if !kind.is_file() || !entry.file_name().eq_ignore_ascii_case("desktop.ini") {
                            invalidate = true;
                        }
                    }
                } else {
                    invalidate = true;
                }
                if menu && invalidate {
                    for parent in dir.ancestors().take_while(|p| *p != root) {
                        result.folders.insert(parent.to_owned(), None);
                    }
                }
            }
        }
        // Folder membership is indexed before parsing. Each worker owns a
        // disjoint slice and creates its own COM apartment; no COM object crosses threads.
        let chunk = links.len().div_ceil(4).max(32);
        std::thread::scope(|scope| {
            for batch in links.chunks_mut(chunk) {
                let read = &read;
                scope.spawn(move || {
                    let _com = sys::ComScope::enter();
                    for link in batch {
                        (link.target, link.workdir) = read(&link.path);
                    }
                });
            }
        });
        result.links = Arc::new(links);
        result
    }

    pub(super) fn missing(&self, cfg: &Config) -> Vec<PathBuf> {
        let roots: BTreeSet<_> = cfg.folder_app.iter().map(|p| fold(p)).collect();
        self.links
            .iter()
            .filter_map(|link| {
                let folder = link.workdir.as_deref().or_else(|| link.target.as_deref()?.parent())?;
                (local_path(folder) && roots.contains(&fold(folder.parent()?)) && matches!(folder.try_exists(), Ok(false)))
                    .then(|| folder.to_owned())
            })
            .collect()
    }

    pub(super) fn claim(
        &self,
        apps: &[AppEntry],
        paths: &mut CanonicalPathCache,
        claim: &mut impl FnMut(PathBuf, usize, Text, bool),
    ) {
        let mut owners = HashMap::new();
        let mut aliases = HashMap::<&str, Vec<usize>>::new();
        for (i, app) in apps.iter().enumerate().filter(|(_, a)| !a.unverified) {
            owners.insert(fold(paths.get(&app.path)), i);
            for alias in &app.aliases {
                aliases.entry(alias).or_default().push(i);
            }
        }
        let mut owner_of = |path: &Path| {
            if !local_path(path) {
                return None;
            }
            // Most Recent links are documents outside any install. Only hit disk
            // to verify a candidate and reject links crossing a junction.
            let owner = path.ancestors().find_map(|p| owners.get(&fold(p)).copied())?;
            paths
                .get(path)
                .ancestors()
                .any(|p| owners.get(&fold(p)) == Some(&owner))
                .then_some(owner)
        };
        let mut matched = Vec::with_capacity(self.links.len());
        for link in self.links.iter() {
            let target = link.target.as_deref().and_then(&mut owner_of);
            let workdir = link.workdir.as_deref().and_then(&mut owner_of);
            let owner = match (target, workdir) {
                (Some(a), Some(b)) if a != b => None,
                _ => target.or(workdir),
            };
            matched.push(owner);
            if let Some(i) = owner {
                claim(link.path.clone(), i, t!("opens this app"), true);
            } else if link.target.is_none() {
                let stem = norm(&link.path.file_stem().unwrap_or_default().to_string_lossy());
                for &i in aliases.get(stem.as_str()).into_iter().flatten() {
                    claim(link.path.clone(), i, t!("named after the app"), false);
                }
            }
        }
        for (dir, children) in &self.folders {
            let Some(children) = children else { continue };
            let Some(i) = children.first().and_then(|&index| matched[index]) else {
                continue;
            };
            if apps[i].aliases.contains(&norm(&name(dir))) && children.iter().all(|&index| matched[index] == Some(i)) {
                claim(dir.clone(), i, t!("opens this app"), true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_link_is_parsed_once_even_with_multiple_apps_and_missing_targets() {
        let temp = tempfile::tempdir().unwrap();
        let home = real(temp.path());
        let cfg = Config::load_from(&home).unwrap();
        let menu = home.join("AppData/Roaming/Microsoft/Windows/Start Menu/Programs/Example");
        fs::create_dir_all(&menu).unwrap();
        fs::write(menu.join("Example.lnk"), "fake").unwrap();
        let app = home.join("Applications/Example");
        let reads = std::sync::atomic::AtomicUsize::new(0);
        let links = Shortcuts::collect(&cfg, |_| {
            reads.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            (Some(app.join("example.exe")), Some(app.clone()))
        });
        assert_eq!(links.missing(&cfg), [app.clone()]);
        let entries = [
            AppEntry {
                path: app,
                aliases: vec!["example".into()],
                ..Default::default()
            },
            AppEntry {
                path: home.join("Applications/Other"),
                ..Default::default()
            },
        ];
        let mut found = vec![];
        links.claim(&entries, &mut CanonicalPathCache::default(), &mut |path, owner, _, _| {
            found.push((path, owner))
        });
        assert_eq!(reads.into_inner(), 1);
        assert!(found.contains(&(menu, 0)));
        assert!(found.iter().all(|(_, owner)| *owner == 0));
    }
}
