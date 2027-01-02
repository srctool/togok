//! Read-only index. A registry record is not authority to move an arbitrary folder.
use super::{Entry, command_path, fold};
use crate::leftovers::norm;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default)]
pub(crate) struct Registration {
    pub keys: Vec<Entry>,
    pub display: String,
    pub publisher: String,
    pub version: String,
    pub date: String,
    pub estimated: Option<u64>,
    pub location: Option<PathBuf>,
    pub icon: Option<PathBuf>,
    pub uninstall: String,
    pub quiet: String,
    pub system: bool,
    pub release: String,
    pub parent: bool,
    pub shared: bool,
}

impl Registration {
    fn visible(&self) -> bool {
        !self.system
            && !self.parent
            && !self.display.trim().is_empty()
            && !(self.uninstall.trim().is_empty() && self.quiet.trim().is_empty())
            && !matches!(
                self.release.trim().to_ascii_lowercase().as_str(),
                "update" | "hotfix" | "security update"
            )
    }
}

#[derive(Default)]
pub(crate) struct RegistrySnapshot {
    pub apps: Vec<Registration>,
    pub locations: HashMap<String, usize>,
    pub products: HashMap<(String, String), Vec<usize>>,
    // Also reserve paths of hidden components and unverified installations:
    // the portable fallback must not turn them into removable parent folders.
    pub reserved: HashSet<String>,
    pub registered_names: HashSet<String>,
    pub related: HashMap<String, Vec<Entry>>,
}

pub(crate) fn local_path(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    path.is_absolute()
        && matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_)))
        && !crate::util::exists_point_two(path)
        && !path.to_string_lossy()[2..].contains(':')
}

impl RegistrySnapshot {
    pub fn build(rows: Vec<Registration>, associations: Vec<(Entry, PathBuf)>) -> Self {
        let mut result = Self::default();
        let mut commands = HashMap::<String, usize>::new();
        let mut hidden = HashSet::new();
        let mut parents = HashSet::new();
        for mut row in rows {
            let location = row.location.as_deref().map(fold);
            let visible = row.visible();
            result.registered_names.insert(norm(&row.display));
            if let Some(dir) = row.location.as_deref() {
                for parent in dir.ancestors().skip(1) {
                    parents.insert(fold(parent));
                }
                result.reserved.insert(fold(dir));
                if !visible {
                    hidden.insert(fold(dir));
                }
            }
            for file in row
                .icon
                .iter()
                .cloned()
                .chain([&row.uninstall, &row.quiet].into_iter().filter_map(|s| command_path(s)))
            {
                if local_path(&file) {
                    result.reserved.extend(file.ancestors().skip(1).map(fold));
                }
            }
            if !visible {
                continue;
            }
            let command = if row.uninstall.trim().is_empty() {
                &row.quiet
            } else {
                &row.uninstall
            };
            let command = command.trim().to_lowercase();
            let product = (norm(&row.display), norm(&row.publisher));
            let by_location = location.as_ref().and_then(|p| result.locations.get(p)).copied();
            // Distinct products sharing a directory are not duplicate installations.
            let duplicate = commands
                .get(&command)
                .copied()
                .or_else(|| by_location.filter(|i| result.products.get(&product).is_some_and(|ids| ids.contains(i))));
            if let Some(i) = duplicate {
                let old = &mut result.apps[i];
                if old.location.is_some() && location.is_some() && old.location.as_deref().map(fold) != location {
                    old.shared = true;
                    hidden.extend(location.iter().cloned());
                }
                if old.location.is_none() {
                    old.location = row.location.take();
                    if let Some(path) = location {
                        if let Some(other) = result.locations.insert(path, i) {
                            old.shared = true;
                            if other != i {
                                hidden.insert(fold(old.location.as_ref().unwrap()));
                            }
                        }
                    }
                }
                old.estimated = old.estimated.or(row.estimated);
                old.icon = old.icon.take().or(row.icon);
                for key in row.keys {
                    if !old.keys.contains(&key) {
                        old.keys.push(key);
                    }
                }
                commands.insert(command, i);
                continue;
            }
            let i = result.apps.len();
            if let Some(path) = location {
                if let Some(other) = result.locations.insert(path, i) {
                    result.apps[other].shared = true;
                    row.shared = true;
                }
            }
            commands.insert(command, i);
            result.products.entry(product).or_default().push(i);
            result.apps.push(row);
        }
        result.reserved.extend(parents.iter().cloned());
        for row in &mut result.apps {
            row.shared |= row.location.as_deref().is_none_or(|dir| {
                let path = fold(dir);
                dir.parent().is_none() || hidden.contains(&path) || parents.contains(&path)
            });
        }
        for (entry, target) in associations {
            if !local_path(&target) {
                continue;
            }
            for parent in target.ancestors().skip(1) {
                result.related.entry(fold(parent)).or_default().push(entry.clone());
            }
        }
        result
    }

    pub fn keys(&self, path: &Path) -> Vec<Entry> {
        let path = fold(path);
        let mut keys = vec![];
        if let Some(&i) = self.locations.get(&path) {
            let registration = &self.apps[i];
            if registration.shared {
                return keys;
            }
            keys.extend_from_slice(&registration.keys);
        } else if self.reserved.contains(&path) {
            return keys;
        }
        if let Some(extra) = self.related.get(&path) {
            keys.extend_from_slice(extra);
        }
        keys
    }

    pub fn owns_location(&self, path: &Path) -> bool {
        let path = fold(path);
        self.locations.get(&path).is_some_and(|&i| {
            let registration = &self.apps[i];
            !registration.shared && registration.location.as_deref().is_some_and(|dir| fold(dir) == path)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(name: &str, path: &str) -> Registration {
        Registration {
            display: name.into(),
            location: Some(path.into()),
            uninstall: format!("uninstall {name}"),
            keys: vec![Entry {
                hive: "HKCU".into(),
                path: name.into(),
                view: 64,
                value: String::new(),
            }],
            ..Default::default()
        }
    }

    #[test]
    fn ignores_hidden_components_and_merges_duplicate_products() {
        let mut rows = vec![row("Viewer", r"C:\Tools\Viewer")];
        let mut duplicate = row("Viewer", r"c:\Tools\Viewer\");
        duplicate.keys[0].hive = "HKLM".into();
        duplicate.uninstall = "remove.exe".into();
        rows.push(duplicate);
        for kind in ["Update", "hotfix", "Security Update"] {
            rows.push(Registration {
                release: kind.into(),
                ..row(kind, r"C:\Patches")
            });
        }
        rows.push(Registration {
            parent: true,
            ..row("child", r"C:\Parent")
        });
        rows.push(Registration {
            system: true,
            ..row("system", r"C:\System")
        });
        rows.push(Registration {
            uninstall: String::new(),
            ..row("no command", r"C:\Other")
        });
        rows.push(Registration {
            uninstall: String::new(),
            quiet: "remove /s".into(),
            ..row("quiet", r"C:\Quiet")
        });
        let index = RegistrySnapshot::build(rows, vec![]);
        assert_eq!(index.apps.len(), 2);
        assert_eq!(index.keys(Path::new(r"C:\TOOLS\viewer")).len(), 2);
    }

    #[test]
    fn ambiguous_and_parent_paths_are_never_owned() {
        let index = RegistrySnapshot::build(
            vec![
                row("Vendor", r"C:\Tools"),
                row("One", r"C:\Tools\App"),
                row("Two", r"C:\Tools\App"),
                Registration {
                    location: None,
                    ..row("MSI", "")
                },
                row("Root", r"D:\"),
            ],
            vec![],
        );
        assert_eq!(index.apps.len(), 5);
        assert!(index.apps.iter().all(|r| r.shared));
        assert!(index.keys(Path::new(r"C:\Tools\App")).is_empty());
    }
}
