use super::*;
#[cfg(windows)]
use std::sync::Arc;
use std::time::Instant;

pub(crate) struct Discovery {
    pub installed: Vec<AppEntry>,
    pub missing: Vec<AppEntry>,
    #[cfg(windows)]
    pub registry: Arc<crate::registry::RegistrySnapshot>,
}

trait AppDiscoveryProvider {
    fn discover(cfg: &Config) -> Discovery;
}

struct Native;

pub(crate) fn discover(cfg: &Config) -> Discovery {
    let mut scan = Native::discover(cfg);
    scan.installed.sort_by_cached_key(|a| a.name.to_lowercase());
    scan
}

pub(crate) fn timing(phase: &str, start: Instant, count: usize) {
    if std::env::var_os("TOGOK_APPS_TIMING").is_some() {
        let profile = if cfg!(debug_assertions) { "debug" } else { "release" };
        eprintln!("apps [{profile}] {phase}: {:?} ({count})", start.elapsed());
    }
}

#[cfg(not(windows))]
impl AppDiscoveryProvider for Native {
    fn discover(cfg: &Config) -> Discovery {
        #[cfg(target_os = "linux")]
        if cfg.mac_pristine {
            return Discovery {
                installed: desktop_entries(cfg),
                missing: vec![],
            };
        }
        // macOS bundles, and isolated HOME fixtures on every platform.
        Discovery {
            installed: bundle(cfg, |_| true),
            missing: vec![],
        }
    }
}

#[cfg(target_os = "linux")]
fn desktop_entries(cfg: &Config) -> Vec<AppEntry> {
    use std::env;
    let home = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| cfg.home.join(".local/share"));
    let dirs = env::var_os("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let mut seen = BTreeSet::new();
    let mut installed = vec![];
    for root in std::iter::once(home)
        .chain(env::split_paths(&dirs))
        .filter(|p| p.is_absolute())
    {
        for path in content(&root.join("applications")) {
            if !path.extension().is_some_and(|x| x == "desktop") || !seen.insert(name(&path)) {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else { continue };
            let fields: std::collections::HashMap<_, _> = text
                .lines()
                .skip_while(|l| l.trim() != "[Desktop Entry]")
                .skip(1)
                .take_while(|l| !l.starts_with('['))
                .filter_map(|l| l.split_once('='))
                .collect();
            if fields.get("Type") != Some(&"Application")
                || ["Hidden", "NoDisplay"].iter().any(|k| fields.get(k) == Some(&"true"))
            {
                continue;
            }
            let Some(&title) = fields.get("Name").filter(|s| !s.is_empty()) else {
                continue;
            };
            let display_icon = fields
                .get("Icon")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png")));
            installed.push(AppEntry {
                name: title.into(),
                id: name(&path),
                path,
                display_icon,
                unverified: true,
                key: Some(t!("Use your package manager to remove this app.")),
                ..Default::default()
            });
        }
    }
    installed
}

#[cfg(windows)]
impl AppDiscoveryProvider for Native {
    fn discover(cfg: &Config) -> Discovery {
        crate::registry::refresh_snapshot();
        from_registry(cfg, Arc::new(crate::registry::snapshot()))
    }
}

#[cfg(windows)]
fn container(path: &Path) -> bool {
    matches!(
        name(path).to_ascii_lowercase().as_str(),
        "program files"
            | "program files (x86)"
            | "common files"
            | "windowsapps"
            | "adobe"
            | "jetbrains"
            | "steam"
            | "steamapps"
            | "steamlibrary"
    )
}

#[cfg(windows)]
fn from_registry(cfg: &Config, registry: Arc<crate::registry::RegistrySnapshot>) -> Discovery {
    use crate::registry::fold;
    let mut installed = vec![];
    let mut missing = vec![];
    let program = std::env::current_exe().map(|p| real(&p)).unwrap_or_default();
    let mut roots: BTreeSet<_> = cfg.folder_app.iter().flat_map(|p| p.ancestors().map(fold)).collect();
    for key in ["ProgramData", "APPDATA", "LOCALAPPDATA", "PUBLIC", "SystemRoot"] {
        if let Some(path) = std::env::var_os(key) {
            roots.extend(Path::new(&path).ancestors().map(fold));
        }
    }
    let mut claimed = BTreeSet::new();
    for r in &registry.apps {
        let location = r.location.as_deref();
        // A temporary HOME must never acquire real user or machine registrations by name.
        if !cfg.mac_pristine && !location.is_some_and(|p| cfg.folder_app.iter().any(|root| p.starts_with(root))) {
            continue;
        }
        let mut unverified = r.shared
            || location.is_none_or(|p| {
                roots.contains(&fold(p))
                    || at_inside(&program, p)
                    || at_inside(&cfg.home, p)
                    || container(p)
                    || std::env::var_os("SystemRoot").is_some_and(|root| at_inside(p, Path::new(&root)))
            });
        let mut gone = false;
        if let Some(dir) = location.filter(|_| !unverified) {
            match fs::symlink_metadata(dir) {
                Ok(meta) => {
                    use std::os::windows::fs::MetadataExt;
                    unverified = !meta.is_dir() || meta.file_attributes() & 0x400 != 0 || fold(&real(dir)) != fold(dir);
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    gone = true
                }
                Err(_) => unverified = true,
            }
        }
        let key = &r.keys[0];
        let identity = format!("{}:{}:{}", key.hive, key.view, key.path);
        // Relative, non-filesystem identity. Never use a shared directory as a UI action key.
        let path = if unverified {
            PathBuf::from(&identity)
        } else {
            location.unwrap().to_owned()
        };
        let id = if unverified {
            identity.to_lowercase()
        } else {
            name(&path).to_lowercase()
        };
        let aliases = if unverified {
            vec![]
        } else {
            [norm(&id), norm(&r.display)].into_iter().filter(|s| s.len() >= 3).collect()
        };
        let mut app = AppEntry {
            name: r.display.clone(),
            version: r.version.clone(),
            publisher: r.publisher.clone(),
            install_date: r.date.clone(),
            estimated: r.estimated,
            display_icon: r.icon.clone(),
            registered: Some(identity),
            id,
            aliases,
            path,
            leftover: gone,
            unverified,
            ..Default::default()
        };
        if unverified {
            app.key = Some(t!(
                "Shared or unverified install location. Use Windows Settings to uninstall this app."
            ));
        } else {
            if cfg.except.reason(&app.path).is_some() {
                app.key = Some(t!(
                    "Ignored, on your Exclude list. Remove it from the list in Settings to uninstall this app."
                ));
            } else if !gone && !bundle_valid(&app.path, cfg) {
                app.key = Some(t!(
                    "Outside the allowed install folders. Use Windows Settings to uninstall this app."
                ));
            }
            claimed.insert(fold(&app.path));
            app.registry = registry.keys(&app.path).iter().map(crate::registry::Entry::label).collect();
        }
        if gone {
            missing.push(app);
        } else {
            installed.push(app);
        }
    }
    // Only direct children with a primary executable are portable candidates.
    // Do not reintroduce a vendor container, filtered component or duplicate.
    for mut app in bundle(cfg, |p| !container(p) && !registry.reserved.contains(&fold(p))) {
        let path = fold(&app.path);
        if !claimed.insert(path) {
            continue;
        }
        if !app.path.extension().is_some_and(|x| x == "app") {
            if cfg.mac_pristine && registry.registered_names.contains(&norm(&app.name)) {
                continue;
            }
            let Some(exe) = portable_exe(&app.path) else { continue };
            app.display_icon = Some(exe);
            app.registry = registry.keys(&app.path).iter().map(crate::registry::Entry::label).collect();
        }
        installed.push(app);
    }
    Discovery {
        installed,
        missing,
        registry,
    }
}

#[cfg(windows)]
fn portable_exe(dir: &Path) -> Option<PathBuf> {
    let mut candidates = fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|entry| {
            let path = entry.path();
            path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
                && entry.file_type().is_ok_and(|kind| kind.is_file())
                && !["unins", "setup", "update", "helper", "crash"]
                    .iter()
                    .any(|prefix| name(&path).to_lowercase().starts_with(prefix))
        })
        .map(|entry| entry.path());
    let first = candidates.next()?;
    let Some(second) = candidates.next() else { return Some(first) };
    let title = norm(&name(dir));
    [first, second]
        .into_iter()
        .chain(candidates)
        .find(|p| p.file_stem().is_some_and(|stem| norm(&stem.to_string_lossy()) == title))
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::registry::{Entry, Registration, RegistrySnapshot};

    #[test]
    fn registry_precedes_vendor_and_unsafe_locations_are_read_only() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().join("home");
        let root = home.join("Applications");
        let cpu = root.join("CPUID/CPU-Z");
        let shared = root.join("Vendor");
        for dir in [&cpu, &shared, &root.join("Portable")] {
            fs::create_dir_all(dir).unwrap();
            fs::write(dir.join("app.exe"), "x").unwrap();
        }
        fs::write(root.join("CPUID/setup-vendor.exe"), "x").unwrap();
        let row = |title: &str, dir: &Path| Registration {
            display: title.into(),
            location: Some(dir.into()),
            uninstall: format!("remove {title}"),
            keys: vec![Entry {
                hive: "HKCU".into(),
                view: 64,
                path: title.into(),
                value: String::new(),
            }],
            estimated: Some(1024),
            ..Default::default()
        };
        let index = RegistrySnapshot::build(
            vec![
                row("CPU-Z", &cpu),
                row("One", &shared),
                row("Two", &shared),
                row("Root", &root),
            ],
            vec![],
        );
        let cfg = Config::load_from(&home).unwrap();
        let scan = from_registry(&cfg, Arc::new(index));
        assert_eq!(scan.installed.len(), 5);
        assert!(
            scan.installed
                .iter()
                .any(|a| a.name == "CPU-Z" && a.path == cpu && a.estimated == Some(1024))
        );
        assert!(scan.installed.iter().any(|a| a.name == "Portable"));
        assert_eq!(
            scan.installed
                .iter()
                .filter(|a| a.unverified && a.key.is_some() && a.items().is_empty())
                .count(),
            3
        );
    }
}
