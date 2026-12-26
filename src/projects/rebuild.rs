//! Saran untuk hasil pindai yang sedang dibuka. Hanya perintah tetap yang bisa disalin.
//! Jangan menjalankan package manager atau memasukkan skrip dari manifest ke shell.
use crate::{
    language::Teks,
    rules::Config,
    t,
    util::{kutip, nyata},
};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Saran {
    pub folder: PathBuf,
    pub perintah: Option<&'static str>,
    pub alasan: Teks,
}

impl Saran {
    fn baru(folder: &Path, perintah: &'static str, alasan: Teks) -> Self {
        Self { folder: folder.to_owned(), perintah: Some(perintah), alasan }
    }

    fn ragu(folder: &Path, alasan: Teks) -> Self {
        Self { folder: folder.to_owned(), perintah: None, alasan }
    }

    pub fn salinan(&self) -> Option<String> {
        let path = self.folder.to_str()?;
        if !self.folder.is_absolute() || path.chars().any(char::is_control) {
            return None;
        }
        Some(format!("cd {} && {}", kutip(path), self.perintah?))
    }
}

struct Folder<'a> {
    path: &'a Path,
    cfg: &'a Config,
}

impl Folder<'_> {
    fn ada(&self, nama: &str) -> bool {
        let p = self.path.join(nama);
        !self.cfg.kecuali.memuat(&p) && fs::symlink_metadata(p).is_ok_and(|m| m.is_file())
    }

    // Hanya perlu membaca manifest kecil. Isi lockfile dan skrip tidak diperlukan.
    fn baca(&self, nama: &str) -> Option<String> {
        if !self.ada(nama) {
            return None;
        }
        let mut isi = String::new();
        fs::File::open(self.path.join(nama)).ok()?.take(512 * 1024).read_to_string(&mut isi).ok()?;
        Some(isi)
    }

    fn induk(&self) -> impl Iterator<Item = Folder<'_>> {
        let proyek = self.cfg.proyek.kini();
        let mut selesai = false;
        self.path
            .ancestors()
            .take_while(move |p| {
                if selesai || !proyek.di_dalam_akar(p) || self.cfg.kecuali.memuat(p) {
                    return false;
                }
                // Termasuk worktree (.git berupa file). Jangan memakai lockfile repo di luarnya.
                selesai = !matches!(fs::symlink_metadata(p.join(".git")), Err(e) if e.kind() == std::io::ErrorKind::NotFound);
                true
            })
            .map(|path| Folder { path, cfg: self.cfg })
    }

    fn biasa(&self, perintah: &'static str, manifest: &str, kunci: &str) -> Saran {
        let alasan =
            if self.ada(kunci) { t!("{0} and {1}", manifest, kunci) } else { t!("{0} without {1}. Versions may change.", manifest, kunci) };
        Saran::baru(self.path, perintah, alasan)
    }

    fn javascript(&self) -> Saran {
        let mut pilihan = None;
        for d in self.induk() {
            let paket = d.ada("package.json");
            let workspace = d.ada("pnpm-workspace.yaml");
            let kunci: Vec<_> = [
                ("package-lock.json", "npm"),
                ("npm-shrinkwrap.json", "npm"),
                ("pnpm-lock.yaml", "pnpm"),
                ("yarn.lock", "yarn"),
                ("bun.lock", "bun"),
                ("bun.lockb", "bun"),
            ]
            .into_iter()
            .filter(|(nama, _)| d.ada(nama))
            .collect();
            if !paket && !workspace && kunci.is_empty() {
                continue;
            }
            let json = d.baca("package.json").and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok());
            if paket && !json.as_ref().is_some_and(|v| v.is_object()) {
                return Saran::ragu(d.path, t!("Could not read package.json. Check the manifest before installing."));
            }
            let pengelola = json.as_ref().and_then(|v| v.get("packageManager")?.as_str());
            if let Some(nama) = pengelola {
                let alat = nama.split('@').next().unwrap_or_default();
                if !matches!(alat, "npm" | "pnpm" | "yarn" | "bun") {
                    return Saran::ragu(d.path, t!("Unknown packageManager in package.json. Check the project instructions."));
                }
                if pilihan.as_deref().is_some_and(|p| p != alat) {
                    return Saran::ragu(d.path, t!("Conflicting packageManager fields. Check the workspace setup."));
                }
                pilihan = Some(alat.to_owned());
            }
            if workspace && pilihan.as_deref().is_some_and(|a| a != "pnpm") {
                return Saran::ragu(d.path, t!("packageManager conflicts with pnpm-workspace.yaml."));
            }
            if let Some(&(nama, alat)) = kunci.first() {
                if kunci.iter().any(|(_, a)| *a != alat) || pilihan.as_deref().is_some_and(|a| a != alat) || (workspace && alat != "pnpm") {
                    return Saran::ragu(
                        d.path,
                        t!(
                            "Conflicting package managers. Check {0} and the project configuration.",
                            kunci.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")
                        ),
                    );
                }
                if !(paket || workspace && alat == "pnpm") {
                    return Saran::ragu(d.path, t!("Found {0} without a package.json here. Check the workspace root.", nama));
                }
                let perintah = match alat {
                    "npm" => "npm ci",
                    "pnpm" => "pnpm install --frozen-lockfile",
                    "bun" => "bun install --frozen-lockfile",
                    _ if pengelola.is_some_and(|p| p.starts_with("yarn@1.")) => "yarn install --frozen-lockfile",
                    _ if pengelola.is_some() || d.ada(".yarnrc.yml") => "yarn install --immutable",
                    _ => "yarn install --frozen-lockfile",
                };
                let alasan = if alat == "npm" {
                    t!("{0} · npm ci replaces existing node_modules.", nama)
                } else if d.path != self.path {
                    t!("Shared workspace lockfile · {0}", nama)
                } else {
                    t!("Uses {0}", nama)
                };
                return Saran::baru(d.path, perintah, alasan);
            }
            if workspace || json.as_ref().is_some_and(|v| v.get("workspaces").is_some()) {
                return tanpa_lockfile(d.path, pilihan.as_deref().unwrap_or(if workspace { "pnpm" } else { "npm" }));
            }
        }
        tanpa_lockfile(self.path, pilihan.as_deref().unwrap_or("npm"))
    }

    fn python(&self, lingkungan: &str) -> Saran {
        let py = self.ada("pyproject.toml");
        let (uv, poetry, pipenv) = (self.ada("uv.lock"), self.ada("poetry.lock"), self.ada("Pipfile.lock"));
        if [uv, poetry, pipenv].into_iter().filter(|x| *x).count() > 1 {
            return Saran::ragu(self.path, t!("Multiple Python lockfiles found. Check the intended environment manager."));
        }
        if py && uv {
            return self.biasa("uv sync --locked", "pyproject.toml", "uv.lock");
        }
        if py && poetry {
            return self.biasa("poetry install", "pyproject.toml", "poetry.lock");
        }
        if self.ada("Pipfile") {
            return self.biasa(if pipenv { "pipenv sync" } else { "pipenv install" }, "Pipfile", "Pipfile.lock");
        }
        let titik = lingkungan == ".venv";
        let (perintah, bukti) = if self.ada("requirements.txt") {
            (
                if titik {
                    "python3 -m venv .venv && .venv/bin/python -m pip install -r requirements.txt"
                } else {
                    "python3 -m venv venv && venv/bin/python -m pip install -r requirements.txt"
                },
                "requirements.txt",
            )
        } else if self.ada("setup.py") || (py && self.baca("pyproject.toml").is_some_and(|s| s.lines().any(|l| l.trim() == "[project]"))) {
            (
                if titik {
                    "python3 -m venv .venv && .venv/bin/python -m pip install ."
                } else {
                    "python3 -m venv venv && venv/bin/python -m pip install ."
                },
                if py { "pyproject.toml" } else { "setup.py" },
            )
        } else {
            return Saran::ragu(
                self.path,
                t!("No supported Python dependency list found. Keep the environment until you can recreate it."),
            );
        };
        Saran::baru(self.path, perintah, t!("Recreate {0} using {1}. Versions may change.", lingkungan, bukti))
    }

    fn deteksi(&self, nama: &str) -> Option<Saran> {
        Some(match nama {
            "venv" | ".venv" => self.python(nama),
            ".tox" if self.ada("tox.ini") || self.ada("pyproject.toml") || self.ada("setup.cfg") => {
                Saran::baru(self.path, "tox --notest", t!("Prepare tox environments without running tests."))
            }
            "vendor" if self.ada("composer.json") => self.biasa("composer install", "composer.json", "composer.lock"),
            "Pods" if self.ada("Podfile") => self.biasa("pod install", "Podfile", "Podfile.lock"),
            ".build" if self.ada("Package.swift") => self.biasa("swift package resolve", "Package.swift", "Package.resolved"),
            "_build" if self.ada("mix.exs") => self.biasa("mix deps.get", "mix.exs", "mix.lock"),
            "target" if self.ada("Cargo.toml") => {
                let d = self.induk().find(|d| d.ada("Cargo.toml") && d.ada("Cargo.lock"));
                d.as_ref().unwrap_or(self).biasa(
                    if d.is_some() { "cargo build --locked" } else { "cargo build" },
                    "Cargo.toml",
                    "Cargo.lock",
                )
            }
            "target" if self.ada("pom.xml") => Saran::baru(self.path, "mvn dependency:resolve", t!("Uses pom.xml")),
            "build" | ".dart_tool" if self.ada("pubspec.yaml") => {
                let flutter = self
                    .baca("pubspec.yaml")
                    .is_some_and(|s| s.lines().any(|l| l.trim().starts_with("flutter:") || l.trim() == "sdk: flutter"));
                self.biasa(if flutter { "flutter pub get" } else { "dart pub get" }, "pubspec.yaml", "pubspec.lock")
            }
            "build" | ".gradle" | ".cxx" => {
                let d = self.induk().find(|d| d.ada("settings.gradle") || d.ada("settings.gradle.kts") || d.ada("gradlew"));
                let folder = d.as_ref().unwrap_or(self);
                if d.is_none() && !self.ada("build.gradle") && !self.ada("build.gradle.kts") {
                    return None;
                }
                Saran::baru(
                    folder.path,
                    if folder.ada("gradlew") { "./gradlew assemble" } else { "gradle assemble" },
                    t!("Build with the project’s Gradle configuration."),
                )
            }
            _ if self.ada("package.json") => self.javascript(),
            _ => return None,
        })
    }
}

fn tanpa_lockfile(folder: &Path, alat: &str) -> Saran {
    let perintah = match alat {
        "pnpm" => "pnpm install",
        "bun" => "bun install",
        "yarn" => "yarn install",
        _ => "npm install",
    };
    Saran::baru(folder, perintah, t!("No lockfile found. Check the package manager first. Versions may change."))
}

/// Beberapa artefak dan paket satu workspace cukup menghasilkan satu perintah.
pub(crate) fn cari(cfg: &Config, artefak: &[PathBuf]) -> Vec<Saran> {
    let proyek = cfg.proyek.kini();
    let mut hasil = Vec::new();
    for p in artefak {
        let (Some(path), Some(nama)) = (p.parent(), p.file_name().and_then(|n| n.to_str())) else { continue };
        if !proyek.di_dalam_akar(path) || cfg.kecuali.memuat(p) || nyata(path) != path {
            continue;
        }
        let Some(saran) = (Folder { path, cfg }).deteksi(nama) else { continue };
        hasil.push(saran);
    }
    hasil.sort_by(|a, b| (&a.folder, a.perintah).cmp(&(&b.folder, b.perintah)));
    hasil.dedup_by(|a, b| a.folder == b.folder && a.perintah == b.perintah && (a.perintah.is_some() || a.alasan == b.alasan));
    hasil
}

#[cfg(test)]
mod tests {
    use super::*;

    fn siapkan(files: &[(&str, &str)]) -> (tempfile::TempDir, Config, PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().canonicalize().unwrap();
        let root = home.join("Projects");
        for (nama, isi) in files {
            let path = root.join(nama);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, isi).unwrap();
        }
        (t, Config::muat_dari(&home).unwrap(), root)
    }

    #[test]
    fn paket_monorepo_memakai_satu_perintah_kecuali_ada_lockfile_lebih_dekat() {
        let (_t, cfg, root) = siapkan(&[
            ("mono/package.json", r#"{"workspaces":["apps/*"]}"#),
            ("mono/yarn.lock", ""),
            ("mono/apps/web/package.json", "{}"),
            ("mono/apps/api/package.json", "{}"),
            ("mono/apps/alat/package.json", "{}"),
            ("mono/apps/alat/package-lock.json", ""),
        ]);
        let artefak = ["web/node_modules", "web/.next", "api/node_modules", "alat/node_modules"].map(|n| root.join("mono/apps").join(n));
        let s = cari(&cfg, &artefak);
        assert_eq!(s.len(), 2);
        assert_eq!((&s[0].folder, s[0].perintah), (&root.join("mono"), Some("yarn install --frozen-lockfile")));
        assert_eq!((&s[1].folder, s[1].perintah), (&root.join("mono/apps/alat"), Some("npm ci")));
        assert!(s[0].alasan.to_string().contains("yarn.lock"));
    }

    #[test]
    fn batas_repo_dan_lokasi_tidak_dilewati() {
        let (_t, cfg, root) = siapkan(&[
            ("package.json", "{}"),
            ("bun.lockb", ""),
            ("anak/package.json", "{}"),
            ("anak/.git", "gitdir: contoh"),
            ("lain/package.json", "{}"),
        ]);
        let artefak = [root.join("anak/node_modules"), root.join("lain/node_modules")];
        let s = cari(&cfg, &artefak);
        assert_eq!(s[0].perintah, Some("bun install --frozen-lockfile"));
        assert_eq!(s[1].folder, root.join("anak"));
        assert_eq!(s[1].perintah, Some("npm install"));
        assert!(s[1].alasan.to_string().contains("No lockfile"));
        cfg.proyek.atur_folder(&[&root.join("lain")]).unwrap();
        let s = cari(&cfg, &artefak);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].folder, root.join("lain"));
        assert_eq!(s[0].perintah, Some("npm install"));
        cfg.kecuali.tambah(&root.join("lain/package.json")).unwrap();
        assert!(cari(&cfg, &artefak).is_empty());
    }

    #[test]
    fn pengelola_paket_dan_konflik_tidak_menyalin_isi_manifest() {
        for (manager, kunci, harap) in [
            ("pnpm@9", "pnpm-lock.yaml", Some("pnpm install --frozen-lockfile")),
            ("yarn@4.1.0", "yarn.lock", Some("yarn install --immutable")),
            ("bun@1", "bun.lock", Some("bun install --frozen-lockfile")),
            ("yarn@1.22", "package-lock.json", None),
            ("lain", "bun.lock", None),
        ] {
            let json = format!(r#"{{"packageManager":"{manager}","scripts":{{"install":"contoh"}}}}"#);
            let (_t, cfg, root) = siapkan(&[("package.json", &json), (kunci, "")]);
            let folder = root.join("node_modules");
            let s = cari(&cfg, std::slice::from_ref(&folder));
            assert_eq!(s[0].perintah, harap);
            assert!(!s[0].salinan().unwrap_or_default().contains("contoh"));
            fs::write(root.join("npm-shrinkwrap.json"), "").unwrap();
            assert!(cari(&cfg, &[folder])[0].salinan().is_none());
        }
    }

    #[test]
    fn petunjuk_tidak_lengkap_atau_bertentangan() {
        let (_t, cfg, root) = siapkan(&[
            ("app/package.json", r#"{"packageManager":"pnpm@9"}"#),
            ("py/pyproject.toml", ""),
            ("py/uv.lock", ""),
            ("py/poetry.lock", ""),
            ("rusak/package.json", "{"),
            ("asing/folder", ""),
        ]);
        let s = cari(&cfg, &["app/node_modules", "py/.venv", "rusak/node_modules", "asing/hasil"].map(|p| root.join(p)));
        assert_eq!(s.len(), 3);
        assert_eq!(s[0].perintah, Some("pnpm install"));
        assert!(s[0].alasan.to_string().contains("No lockfile"));
        assert!(s[1..].iter().all(|s| s.salinan().is_none()));
    }

    #[test]
    fn workspace_pnpm_tanpa_manifest_induk_dan_cargo_bertingkat() {
        let (_t, cfg, root) = siapkan(&[
            ("web/pnpm-workspace.yaml", "packages: ['apps/*']"),
            ("web/pnpm-lock.yaml", ""),
            ("web/apps/ui/package.json", "{}"),
            ("cli/Cargo.toml", "[workspace]"),
            ("cli/Cargo.lock", ""),
            ("cli/crates/api/Cargo.toml", "[package]"),
        ]);
        let s = cari(&cfg, &[root.join("web/apps/ui/node_modules"), root.join("cli/crates/api/target")]);
        assert_eq!((&s[0].folder, s[0].perintah), (&root.join("cli"), Some("cargo build --locked")));
        assert_eq!((&s[1].folder, s[1].perintah), (&root.join("web"), Some("pnpm install --frozen-lockfile")));
    }

    #[test]
    fn salinan_mengutip_path_dan_menolak_baris_baru() {
        let s = Saran::baru(Path::new("/Users/Test/Tim's app $(x)"), "npm ci", t!("package-lock.json"));
        assert_eq!(s.salinan().unwrap(), "cd '/Users/Test/Tim'\"'\"'s app $(x)' && npm ci");
        assert!(Saran { folder: "/a\nb".into(), ..s }.salinan().is_none());
    }

    #[test]
    fn perintah_mengikuti_manifest_artefak() {
        for (nama, manifest, kunci, perintah) in [
            ("target", "Cargo.toml", "Cargo.lock", "cargo build --locked"),
            ("vendor", "composer.json", "composer.lock", "composer install"),
            ("Pods", "Podfile", "Podfile.lock", "pod install"),
            (".venv", "pyproject.toml", "uv.lock", "uv sync --locked"),
            ("venv", "pyproject.toml", "poetry.lock", "poetry install"),
            (".build", "Package.swift", "Package.resolved", "swift package resolve"),
            (".gradle", "settings.gradle.kts", "gradlew", "./gradlew assemble"),
            (".dart_tool", "pubspec.yaml", "pubspec.lock", "flutter pub get"),
        ] {
            let (_t, cfg, root) = siapkan(&[(manifest, "dependencies:\n  flutter:\n    sdk: flutter"), (kunci, "")]);
            let s = cari(&cfg, &[root.join(nama)]);
            assert_eq!(s[0].perintah, Some(perintah));
            assert_eq!(s[0].folder, root);
        }
        let (_t, cfg, root) = siapkan(&[("requirements.txt", "")]);
        let s = cari(&cfg, &[root.join(".venv")]);
        assert_eq!(s[0].perintah, Some("python3 -m venv .venv && .venv/bin/python -m pip install -r requirements.txt"));
    }
}
