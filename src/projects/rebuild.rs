

use crate::{
    language::Text,
    rules::Config,
    t,
    util::{quote, real},
};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Suggestion {
    pub folder: PathBuf,
    pub command: Option<&'static str>,
    pub reason: Text,
}

impl Suggestion {
    fn new(folder: &Path, command: &'static str, reason: Text) -> Self {
        Self { folder: folder.to_owned(), command: Some(command), reason }
    }

    fn doubt(folder: &Path, reason: Text) -> Self {
        Self { folder: folder.to_owned(), command: None, reason }
    }

    pub fn copy(&self) -> Option<String> {
        let path = self.folder.to_str()?;
        if !self.folder.is_absolute() || path.chars().any(char::is_control) {
            return None;
        }
        Some(format!("cd {} && {}", quote(path), self.command?))
    }
}

struct Folder<'a> {
    path: &'a Path,
    cfg: &'a Config,
}

impl Folder<'_> {
    fn exists(&self, name: &str) -> bool {
        let p = self.path.join(name);
        !self.cfg.except.loading(&p) && fs::symlink_metadata(p).is_ok_and(|m| m.is_file())
    }

    
    fn read(&self, name: &str) -> Option<String> {
        if !self.exists(name) {
            return None;
        }
        let mut content = String::new();
        fs::File::open(self.path.join(name)).ok()?.take(512 * 1024).read_to_string(&mut content).ok()?;
        Some(content)
    }

    fn parent(&self) -> impl Iterator<Item = Folder<'_>> {
        let project = self.cfg.project.current();
        let mut done = false;
        self.path
            .ancestors()
            .take_while(move |p| {
                if done || !project.at_inside_root(p) || self.cfg.except.loading(p) {
                    return false;
                }
                
                done = !matches!(fs::symlink_metadata(p.join(".git")), Err(e) if e.kind() == std::io::ErrorKind::NotFound);
                true
            })
            .map(|path| Folder { path, cfg: self.cfg })
    }

    fn normal(&self, command: &'static str, manifest: &str, key: &str) -> Suggestion {
        let reason =
            if self.exists(key) { t!("{0} and {1}", manifest, key) } else { t!("{0} without {1}. Versions may change.", manifest, key) };
        Suggestion::new(self.path, command, reason)
    }

    fn javascript(&self) -> Suggestion {
        let mut selection = None;
        for d in self.parent() {
            let package = d.exists("package.json");
            let workspace = d.exists("pnpm-workspace.yaml");
            let key: Vec<_> = [
                ("package-lock.json", "npm"),
                ("npm-shrinkwrap.json", "npm"),
                ("pnpm-lock.yaml", "pnpm"),
                ("yarn.lock", "yarn"),
                ("bun.lock", "bun"),
                ("bun.lockb", "bun"),
            ]
            .into_iter()
            .filter(|(name, _)| d.exists(name))
            .collect();
            if !package && !workspace && key.is_empty() {
                continue;
            }
            let json = d.read("package.json").and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok());
            if package && !json.as_ref().is_some_and(|v| v.is_object()) {
                return Suggestion::doubt(d.path, t!("Could not read package.json. Check the manifest before installing."));
            }
            let manager = json.as_ref().and_then(|v| v.get("packageManager")?.as_str());
            if let Some(name) = manager {
                let tool = name.split('@').next().unwrap_or_default();
                if !matches!(tool, "npm" | "pnpm" | "yarn" | "bun") {
                    return Suggestion::doubt(d.path, t!("Unknown packageManager in package.json. Check the project instructions."));
                }
                if selection.as_deref().is_some_and(|p| p != tool) {
                    return Suggestion::doubt(d.path, t!("Conflicting packageManager fields. Check the workspace setup."));
                }
                selection = Some(tool.to_owned());
            }
            if workspace && selection.as_deref().is_some_and(|a| a != "pnpm") {
                return Suggestion::doubt(d.path, t!("packageManager conflicts with pnpm-workspace.yaml."));
            }
            if let Some(&(name, tool)) = key.first() {
                if key.iter().any(|(_, a)| *a != tool) || selection.as_deref().is_some_and(|a| a != tool) || (workspace && tool != "pnpm") {
                    return Suggestion::doubt(
                        d.path,
                        t!(
                            "Conflicting package managers. Check {0} and the project configuration.",
                            key.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")
                        ),
                    );
                }
                if !(package || workspace && tool == "pnpm") {
                    return Suggestion::doubt(d.path, t!("Found {0} without a package.json here. Check the workspace root.", name));
                }
                let command = match tool {
                    "npm" => "npm ci",
                    "pnpm" => "pnpm install --frozen-lockfile",
                    "bun" => "bun install --frozen-lockfile",
                    _ if manager.is_some_and(|p| p.starts_with("yarn@1.")) => "yarn install --frozen-lockfile",
                    _ if manager.is_some() || d.exists(".yarnrc.yml") => "yarn install --immutable",
                    _ => "yarn install --frozen-lockfile",
                };
                let reason = if tool == "npm" {
                    t!("{0} · npm ci replaces existing node_modules.", name)
                } else if d.path != self.path {
                    t!("Shared workspace lockfile · {0}", name)
                } else {
                    t!("Uses {0}", name)
                };
                return Suggestion::new(d.path, command, reason);
            }
            if workspace || json.as_ref().is_some_and(|v| v.get("workspaces").is_some()) {
                return without_lockfile(d.path, selection.as_deref().unwrap_or(if workspace { "pnpm" } else { "npm" }));
            }
        }
        without_lockfile(self.path, selection.as_deref().unwrap_or("npm"))
    }

    fn python(&self, environment: &str) -> Suggestion {
        let py = self.exists("pyproject.toml");
        let (uv, poetry, pipenv) = (self.exists("uv.lock"), self.exists("poetry.lock"), self.exists("Pipfile.lock"));
        if [uv, poetry, pipenv].into_iter().filter(|x| *x).count() > 1 {
            return Suggestion::doubt(self.path, t!("Multiple Python lockfiles found. Check the intended environment manager."));
        }
        if py && uv {
            return self.normal("uv sync --locked", "pyproject.toml", "uv.lock");
        }
        if py && poetry {
            return self.normal("poetry install", "pyproject.toml", "poetry.lock");
        }
        if self.exists("Pipfile") {
            return self.normal(if pipenv { "pipenv sync" } else { "pipenv install" }, "Pipfile", "Pipfile.lock");
        }
        let point = environment == ".venv";
        let (command, evidence) = if self.exists("requirements.txt") {
            (
                if point {
                    "python3 -m venv .venv && .venv/bin/python -m pip install -r requirements.txt"
                } else {
                    "python3 -m venv venv && venv/bin/python -m pip install -r requirements.txt"
                },
                "requirements.txt",
            )
        } else if self.exists("setup.py") || (py && self.read("pyproject.toml").is_some_and(|s| s.lines().any(|l| l.trim() == "[project]"))) {
            (
                if point {
                    "python3 -m venv .venv && .venv/bin/python -m pip install ."
                } else {
                    "python3 -m venv venv && venv/bin/python -m pip install ."
                },
                if py { "pyproject.toml" } else { "setup.py" },
            )
        } else {
            return Suggestion::doubt(
                self.path,
                t!("No supported Python dependency list found. Keep the environment until you can recreate it."),
            );
        };
        Suggestion::new(self.path, command, t!("Recreate {0} using {1}. Versions may change.", environment, evidence))
    }

    fn detect(&self, name: &str) -> Option<Suggestion> {
        Some(match name {
            "venv" | ".venv" => self.python(name),
            ".tox" if self.exists("tox.ini") || self.exists("pyproject.toml") || self.exists("setup.cfg") => {
                Suggestion::new(self.path, "tox --notest", t!("Prepare tox environments without running tests."))
            }
            "vendor" if self.exists("composer.json") => self.normal("composer install", "composer.json", "composer.lock"),
            "Pods" if self.exists("Podfile") => self.normal("pod install", "Podfile", "Podfile.lock"),
            ".build" if self.exists("Package.swift") => self.normal("swift package resolve", "Package.swift", "Package.resolved"),
            "_build" if self.exists("mix.exs") => self.normal("mix deps.get", "mix.exs", "mix.lock"),
            "target" if self.exists("Cargo.toml") => {
                let d = self.parent().find(|d| d.exists("Cargo.toml") && d.exists("Cargo.lock"));
                d.as_ref().unwrap_or(self).normal(
                    if d.is_some() { "cargo build --locked" } else { "cargo build" },
                    "Cargo.toml",
                    "Cargo.lock",
                )
            }
            "target" if self.exists("pom.xml") => Suggestion::new(self.path, "mvn dependency:resolve", t!("Uses pom.xml")),
            "build" | ".dart_tool" if self.exists("pubspec.yaml") => {
                let flutter = self
                    .read("pubspec.yaml")
                    .is_some_and(|s| s.lines().any(|l| l.trim().starts_with("flutter:") || l.trim() == "sdk: flutter"));
                self.normal(if flutter { "flutter pub get" } else { "dart pub get" }, "pubspec.yaml", "pubspec.lock")
            }
            "build" | ".gradle" | ".cxx" => {
                let d = self.parent().find(|d| d.exists("settings.gradle") || d.exists("settings.gradle.kts") || d.exists("gradlew"));
                let folder = d.as_ref().unwrap_or(self);
                if d.is_none() && !self.exists("build.gradle") && !self.exists("build.gradle.kts") {
                    return None;
                }
                Suggestion::new(
                    folder.path,
                    if folder.exists("gradlew") { "./gradlew assemble" } else { "gradle assemble" },
                    t!("Build with the project’s Gradle configuration."),
                )
            }
            _ if self.exists("package.json") => self.javascript(),
            _ => return None,
        })
    }
}

fn without_lockfile(folder: &Path, tool: &str) -> Suggestion {
    let command = match tool {
        "pnpm" => "pnpm install",
        "bun" => "bun install",
        "yarn" => "yarn install",
        _ => "npm install",
    };
    Suggestion::new(folder, command, t!("No lockfile found. Check the package manager first. Versions may change."))
}


pub(crate) fn find(cfg: &Config, artifact: &[PathBuf]) -> Vec<Suggestion> {
    let project = cfg.project.current();
    let mut outcome = Vec::new();
    for p in artifact {
        let (Some(path), Some(name)) = (p.parent(), p.file_name().and_then(|n| n.to_str())) else { continue };
        if !project.at_inside_root(path) || cfg.except.loading(p) || real(path) != path {
            continue;
        }
        let Some(suggestion) = (Folder { path, cfg }).detect(name) else { continue };
        outcome.push(suggestion);
    }
    outcome.sort_by(|a, b| (&a.folder, a.command).cmp(&(&b.folder, b.command)));
    outcome.dedup_by(|a, b| a.folder == b.folder && a.command == b.command && (a.command.is_some() || a.reason == b.reason));
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prepare(files: &[(&str, &str)]) -> (tempfile::TempDir, Config, PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let home = crate::util::real(t.path());
        let root = home.join("Projects");
        for (name, content) in files {
            let path = root.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
        (t, Config::load_from(&home).unwrap(), root)
    }

    #[test]
    fn package_monorepo_using_one_command_except_exists_lockfile_more_near() {
        let (_t, cfg, root) = prepare(&[
            ("mono/package.json", r#"{"workspaces":["apps/*"]}"#),
            ("mono/yarn.lock", ""),
            ("mono/apps/web/package.json", "{}"),
            ("mono/apps/api/package.json", "{}"),
            ("mono/apps/alat/package.json", "{}"),
            ("mono/apps/alat/package-lock.json", ""),
        ]);
        let artifact = ["web/node_modules", "web/.next", "api/node_modules", "alat/node_modules"].map(|n| root.join("mono/apps").join(n));
        let s = find(&cfg, &artifact);
        assert_eq!(s.len(), 2);
        assert_eq!((&s[0].folder, s[0].command), (&root.join("mono"), Some("yarn install --frozen-lockfile")));
        assert_eq!((&s[1].folder, s[1].command), (&root.join("mono/apps/alat"), Some("npm ci")));
        assert!(s[0].reason.to_string().contains("yarn.lock"));
    }

    #[test]
    fn limit_repo_and_location_not_skipped() {
        let (_t, cfg, root) = prepare(&[
            ("package.json", "{}"),
            ("bun.lockb", ""),
            ("anak/package.json", "{}"),
            ("anak/.git", "gitdir: contoh"),
            ("lain/package.json", "{}"),
        ]);
        let artifact = [root.join("anak/node_modules"), root.join("lain/node_modules")];
        let s = find(&cfg, &artifact);
        assert_eq!(s[0].command, Some("bun install --frozen-lockfile"));
        assert_eq!(s[1].folder, root.join("anak"));
        assert_eq!(s[1].command, Some("npm install"));
        assert!(s[1].reason.to_string().contains("No lockfile"));
        cfg.project.set_folder(&[&root.join("lain")]).unwrap();
        let s = find(&cfg, &artifact);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].folder, root.join("lain"));
        assert_eq!(s[0].command, Some("npm install"));
        cfg.except.add(&root.join("lain/package.json")).unwrap();
        assert!(find(&cfg, &artifact).is_empty());
    }

    #[test]
    fn manager_package_and_conflict_not_copying_content_manifest() {
        for (manager, key, hope) in [
            ("pnpm@9", "pnpm-lock.yaml", Some("pnpm install --frozen-lockfile")),
            ("yarn@4.1.0", "yarn.lock", Some("yarn install --immutable")),
            ("bun@1", "bun.lock", Some("bun install --frozen-lockfile")),
            ("yarn@1.22", "package-lock.json", None),
            ("lain", "bun.lock", None),
        ] {
            let json = format!(r#"{{"packageManager":"{manager}","scripts":{{"install":"contoh"}}}}"#);
            let (_t, cfg, root) = prepare(&[("package.json", &json), (key, "")]);
            let folder = root.join("node_modules");
            let s = find(&cfg, std::slice::from_ref(&folder));
            assert_eq!(s[0].command, hope);
            assert!(!s[0].copy().unwrap_or_default().contains("contoh"));
            fs::write(root.join("npm-shrinkwrap.json"), "").unwrap();
            assert!(find(&cfg, &[folder])[0].copy().is_none());
        }
    }

    #[test]
    fn hint_not_complete_or_conflicting() {
        let (_t, cfg, root) = prepare(&[
            ("app/package.json", r#"{"packageManager":"pnpm@9"}"#),
            ("py/pyproject.toml", ""),
            ("py/uv.lock", ""),
            ("py/poetry.lock", ""),
            ("rusak/package.json", "{"),
            ("asing/folder", ""),
        ]);
        let s = find(&cfg, &["app/node_modules", "py/.venv", "rusak/node_modules", "asing/hasil"].map(|p| root.join(p)));
        assert_eq!(s.len(), 3);
        assert_eq!(s[0].command, Some("pnpm install"));
        assert!(s[0].reason.to_string().contains("No lockfile"));
        assert!(s[1..].iter().all(|s| s.copy().is_none()));
    }

    #[test]
    fn workspace_pnpm_without_manifest_parent_and_cargo_nested() {
        let (_t, cfg, root) = prepare(&[
            ("web/pnpm-workspace.yaml", "packages: ['apps/*']"),
            ("web/pnpm-lock.yaml", ""),
            ("web/apps/ui/package.json", "{}"),
            ("cli/Cargo.toml", "[workspace]"),
            ("cli/Cargo.lock", ""),
            ("cli/crates/api/Cargo.toml", "[package]"),
        ]);
        let s = find(&cfg, &[root.join("web/apps/ui/node_modules"), root.join("cli/crates/api/target")]);
        assert_eq!((&s[0].folder, s[0].command), (&root.join("cli"), Some("cargo build --locked")));
        assert_eq!((&s[1].folder, s[1].command), (&root.join("web"), Some("pnpm install --frozen-lockfile")));
    }

    #[test]
    fn copy_quoting_path_and_rejecting_row_new() {
        let folder = if cfg!(windows) { Path::new(r"C:\Users\Test\Tim's app $(x)") } else { Path::new("/Users/Test/Tim's app $(x)") };
        let s = Suggestion::new(folder, "npm ci", t!("package-lock.json"));
        let quoted = if cfg!(windows) { "cd 'C:\\Users\\Test\\Tim'\"'\"'s app $(x)' && npm ci" } else { "cd '/Users/Test/Tim'\"'\"'s app $(x)' && npm ci" };
        assert_eq!(s.copy().unwrap(), quoted);
        assert!(Suggestion { folder: if cfg!(windows) { "C:\\a\nb".into() } else { "/a\nb".into() }, ..s }.copy().is_none());
    }

    #[test]
    fn command_following_manifest_artifact() {
        for (name, manifest, key, command) in [
            ("target", "Cargo.toml", "Cargo.lock", "cargo build --locked"),
            ("vendor", "composer.json", "composer.lock", "composer install"),
            ("Pods", "Podfile", "Podfile.lock", "pod install"),
            (".venv", "pyproject.toml", "uv.lock", "uv sync --locked"),
            ("venv", "pyproject.toml", "poetry.lock", "poetry install"),
            (".build", "Package.swift", "Package.resolved", "swift package resolve"),
            (".gradle", "settings.gradle.kts", "gradlew", "./gradlew assemble"),
            (".dart_tool", "pubspec.yaml", "pubspec.lock", "flutter pub get"),
        ] {
            let (_t, cfg, root) = prepare(&[(manifest, "dependencies:\n  flutter:\n    sdk: flutter"), (key, "")]);
            let s = find(&cfg, &[root.join(name)]);
            assert_eq!(s[0].command, Some(command));
            assert_eq!(s[0].folder, root);
        }
        let (_t, cfg, root) = prepare(&[("requirements.txt", "")]);
        let s = find(&cfg, &[root.join(".venv")]);
        assert_eq!(s[0].command, Some("python3 -m venv .venv && .venv/bin/python -m pip install -r requirements.txt"));
    }
}
