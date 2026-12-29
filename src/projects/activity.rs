
use crate::{git, rules::Config, util::{parallel, now}};
use std::collections::{HashMap, HashSet};
use std::fs;
use crate::sys;
use std::path::{Path, PathBuf};

pub(crate) const DAYS: i64 = 30;

#[derive(Default, Clone, Copy)]
pub(crate) struct Suggestion {
    pub git: i64,
    pub source: i64,
}

impl Suggestion {
    fn latest(self, current: i64) -> Option<Self> {
        let valid = |t| if (current - DAYS * 86400..=current).contains(&t) { t } else { 0 };
        let outcome = Self { git: valid(self.git), source: valid(self.source) };
        (outcome.git > 0 || outcome.source > 0).then_some(outcome)
    }
}

fn source(p: &Path) -> bool {
    let name = p.file_name().and_then(|x| x.to_str()).unwrap_or("");
    if name.ends_with(".g.dart") || name.ends_with(".min.js") || name.ends_with(".generated.swift") {
        return false;
    }
    matches!(name, "Makefile" | "Dockerfile" | "Cargo.toml" | "package.json" |
        "pom.xml" | "go.mod" | "pubspec.yaml" | "composer.json" | "pyproject.toml" | "Gemfile") ||
    matches!(p.extension().and_then(|x| x.to_str()), Some(
        "rs" | "js" | "jsx" | "ts" | "tsx" | "mjs" | "cjs" | "vue" | "svelte" | "html" | "css" | "scss" |
        "swift" | "m" | "mm" | "h" | "c" | "cpp" | "hpp" | "cs" | "go" | "py" | "rb" | "php" | "dart" |
        "java" | "kt" | "kts" | "gradle" | "scala" | "ex" | "exs" | "sh" | "sql" | "zig" | "lua"))
}

#[derive(Default)]
pub(crate) struct Outcome {
    pub list: Vec<(PathBuf, Suggestion)>,
    pub limited: bool,
}


pub(crate) fn find(cfg: &Config, list: HashSet<PathBuf>, skip: HashSet<PathBuf>, cancel: impl Fn() -> bool + Sync) -> Outcome {
    let project = cfg.project.current();
    let mut queue: Vec<_> = project.root_scan().map(|r| (r.clone(), None::<PathBuf>)).collect();
    let extra: HashSet<_> = cfg.dev_extra.iter().map(|d| &d.path).collect();
    let mut activity = HashMap::<PathBuf, Suggestion>::new();
    let mut repo = HashSet::new();
    let mut limited = false;
    let current = now();
    while let Some((folder, parent)) = queue.pop() {
        if cancel() { return Outcome::default(); }
        if extra.contains(&folder) || skip.contains(&folder) || project.protected.contains(&folder) || cfg.except.loading(&folder) { continue; }
        let Ok(content) = fs::read_dir(&folder) else { limited = true; continue };
        let mut dirs = Vec::new();
        let mut git = false;
        let mut latest = 0;
        let mut manifest = false;
        for entry in content {
            let Ok(e) = entry else { limited = true; continue };
            let Ok(t) = e.file_type() else { limited = true; continue };
            if t.is_symlink() { continue; }
            let name = e.file_name();
            let Some(n) = name.to_str() else { continue };
            if n == ".git" { git = true; continue; }
            if n.starts_with('.') { continue; }
            if t.is_dir() {
                if cfg.skip.iter().any(|x| x == n) || cfg.rule.name_artifact(n)
                    || matches!(n, "coverage" | "generated" | "DerivedData" | "__pycache__") { continue; }
                dirs.push(e.path());
            } else if t.is_file() && source(&e.path()) && !cfg.except.loading(&e.path()) {
                manifest |= matches!(n, "Cargo.toml" | "package.json" | "Package.swift" | "go.mod" |
                    "pom.xml" | "composer.json" | "pubspec.yaml" | "pyproject.toml");
                match e.metadata() {
                    Ok(m) if sys::mtime(&m) <= current => latest = latest.max(sys::mtime(&m)),
                    Ok(_) => {}
                    Err(_) => limited = true,
                }
            }
        }
        
        let inside_repo = parent.as_ref().is_some_and(|p| repo.contains(p));
        let candidate = list.contains(&folder) || (manifest && !project.dev_roots.contains(&folder));
        let owned = if git || (candidate && !inside_repo) { Some(folder.clone()) } else { parent };
        if git { repo.insert(folder); }
        if let Some(p) = &owned {
            let a = activity.entry(p.clone()).or_default();
            a.source = a.source.max(latest);
        }
        queue.extend(dirs.into_iter().map(|p| (p, owned.clone())));
    }
    for (path, ts) in parallel(repo.into_iter().collect(), |p: PathBuf| {
        let ts = if cancel() { 0 } else { git::commit_last(&p) };
        (p, ts)
    }) {
        activity.entry(path).or_default().git = ts;
    }
    let list = activity.into_iter().filter_map(|(p, a)| Some((p, a.latest(current)?))).collect();
    Outcome { list, limited }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn limit_suggestion_not_using_date_period_front() {
        let current = 2_000_000_000;
        let limit = current - DAYS * 86400;
        assert!(Suggestion { git: limit - 1, source: current + 1 }.latest(current).is_none());
        let s = Suggestion { git: limit, source: current }.latest(current).unwrap();
        assert_eq!((s.git, s.source), (limit, current));
    }

    #[test]
    fn suggestion_from_git_and_source_ignoring_outcome_build_and_folder_protected() {
        let temp = tempfile::tempdir().unwrap();
        let home = crate::util::real(temp.path());
        let root = home.join("Development");
        let repo = root.join("team/api");
        fs::create_dir_all(&repo).unwrap();
        for args in [vec!["init", "-q"], vec!["commit", "--allow-empty", "-qm", "awal"]] {
            assert!(Command::new("git").current_dir(&repo)
                .envs([("GIT_CONFIG_GLOBAL", crate::sys::null_device()), ("GIT_CONFIG_SYSTEM", crate::sys::null_device())])
                .args(["-c", "user.name=Test", "-c", "user.email=test@example.org"])
                .args(args).status().unwrap().success());
        }
        for file in ["local/src/a.rs", "cache/node_modules/index.js", "cache/build/a.swift",
            "cache/target/generated.rs", "cache/app.min.js", "private/main.rs", "ignored/a.py"] {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "x").unwrap();
        }
        crate::sys::symlink(&root.join("local"), &root.join("cache/link")).unwrap();
        let cfg = Config::load_from(&home).unwrap();
        cfg.project.mark(&[(root.join("private"), crate::projects::Mark::Protected)]).unwrap();
        cfg.except.add(&root.join("ignored")).unwrap();
        let list: HashSet<_> = ["local", "cache", "team", "private", "ignored"].map(|x| root.join(x)).into();
        let outcome = find(&cfg, list.clone(), HashSet::new(), || false);
        let table: HashMap<_, _> = outcome.list.into_iter().collect();
        assert_eq!(table.len(), 2, "{:?}", table.keys());
        assert!(table[&repo].git > 0 && table[&repo].source == 0);
        assert!(table[&root.join("local")].source > 0);
        fs::write(repo.join("main.rs"), "x").unwrap();
        let outcome = find(&cfg, list, HashSet::from([root.join("local")]), || false);
        assert_eq!(outcome.list.len(), 1);
        let (p, a) = &outcome.list[0];
        assert_eq!(p, &repo);
        assert!(a.git > 0 && a.source > 0);
    }
}
