//! Saran atas permintaan pengguna. Tidak menulis pilihan atau mengubah aturan pemindaian.
use crate::{git, rules::Config, util::{paralel, sekarang}};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

pub(crate) const HARI: i64 = 30;

#[derive(Default, Clone, Copy)]
pub(crate) struct Saran {
    pub git: i64,
    pub sumber: i64,
}

impl Saran {
    fn terbaru(self, kini: i64) -> Option<Self> {
        let valid = |t| if (kini - HARI * 86400..=kini).contains(&t) { t } else { 0 };
        let hasil = Self { git: valid(self.git), sumber: valid(self.sumber) };
        (hasil.git > 0 || hasil.sumber > 0).then_some(hasil)
    }
}

fn sumber(p: &Path) -> bool {
    let nama = p.file_name().and_then(|x| x.to_str()).unwrap_or("");
    if nama.ends_with(".g.dart") || nama.ends_with(".min.js") || nama.ends_with(".generated.swift") {
        return false;
    }
    matches!(nama, "Makefile" | "Dockerfile" | "Cargo.toml" | "package.json" |
        "pom.xml" | "go.mod" | "pubspec.yaml" | "composer.json" | "pyproject.toml" | "Gemfile") ||
    matches!(p.extension().and_then(|x| x.to_str()), Some(
        "rs" | "js" | "jsx" | "ts" | "tsx" | "mjs" | "cjs" | "vue" | "svelte" | "html" | "css" | "scss" |
        "swift" | "m" | "mm" | "h" | "c" | "cpp" | "hpp" | "cs" | "go" | "py" | "rb" | "php" | "dart" |
        "java" | "kt" | "kts" | "gradle" | "scala" | "ex" | "exs" | "sh" | "sql" | "zig" | "lua"))
}

#[derive(Default)]
pub(crate) struct Hasil {
    pub daftar: Vec<(PathBuf, Saran)>,
    pub terbatas: bool,
}

/// Akarkan file pada repo terdalam atau folder yang ditambahkan lewat Finder.
pub(crate) fn cari(cfg: &Config, daftar: HashSet<PathBuf>, lewati: HashSet<PathBuf>, batal: impl Fn() -> bool + Sync) -> Hasil {
    let proyek = cfg.proyek.kini();
    let mut antre: Vec<_> = proyek.akar_pindai().map(|r| (r.clone(), None::<PathBuf>)).collect();
    let tambahan: HashSet<_> = cfg.dev_tambahan.iter().map(|d| &d.path).collect();
    let mut aktivitas = HashMap::<PathBuf, Saran>::new();
    let mut repo = HashSet::new();
    let mut terbatas = false;
    let kini = sekarang();
    while let Some((folder, induk)) = antre.pop() {
        if batal() { return Hasil::default(); }
        if tambahan.contains(&folder) || lewati.contains(&folder) || proyek.dilindungi.contains(&folder) || cfg.kecuali.memuat(&folder) { continue; }
        let Ok(isi) = fs::read_dir(&folder) else { terbatas = true; continue };
        let mut dirs = Vec::new();
        let mut git = false;
        let mut terbaru = 0;
        let mut manifest = false;
        for entri in isi {
            let Ok(e) = entri else { terbatas = true; continue };
            let Ok(t) = e.file_type() else { terbatas = true; continue };
            if t.is_symlink() { continue; }
            let nama = e.file_name();
            let Some(n) = nama.to_str() else { continue };
            if n == ".git" { git = true; continue; }
            if n.starts_with('.') { continue; }
            if t.is_dir() {
                if cfg.lewati.iter().any(|x| x == n) || cfg.aturan.nama_artefak(n)
                    || matches!(n, "coverage" | "generated" | "DerivedData" | "__pycache__") { continue; }
                dirs.push(e.path());
            } else if t.is_file() && sumber(&e.path()) && !cfg.kecuali.memuat(&e.path()) {
                manifest |= matches!(n, "Cargo.toml" | "package.json" | "Package.swift" | "go.mod" |
                    "pom.xml" | "composer.json" | "pubspec.yaml" | "pyproject.toml");
                match e.metadata() {
                    Ok(m) if m.mtime() <= kini => terbaru = terbaru.max(m.mtime()),
                    Ok(_) => {}
                    Err(_) => terbatas = true,
                }
            }
        }
        // Dalam monorepo, manifest anak tidak memecah saran untuk repo yang sama.
        let dalam_repo = induk.as_ref().is_some_and(|p| repo.contains(p));
        let calon = daftar.contains(&folder) || (manifest && !proyek.dev_roots.contains(&folder));
        let milik = if git || (calon && !dalam_repo) { Some(folder.clone()) } else { induk };
        if git { repo.insert(folder); }
        if let Some(p) = &milik {
            let a = aktivitas.entry(p.clone()).or_default();
            a.sumber = a.sumber.max(terbaru);
        }
        antre.extend(dirs.into_iter().map(|p| (p, milik.clone())));
    }
    for (path, ts) in paralel(repo.into_iter().collect(), |p: PathBuf| {
        let ts = if batal() { 0 } else { git::commit_terakhir(&p) };
        (p, ts)
    }) {
        aktivitas.entry(path).or_default().git = ts;
    }
    let daftar = aktivitas.into_iter().filter_map(|(p, a)| Some((p, a.terbaru(kini)?))).collect();
    Hasil { daftar, terbatas }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn batas_saran_tidak_memakai_tanggal_masa_depan() {
        let kini = 2_000_000_000;
        let batas = kini - HARI * 86400;
        assert!(Saran { git: batas - 1, sumber: kini + 1 }.terbaru(kini).is_none());
        let s = Saran { git: batas, sumber: kini }.terbaru(kini).unwrap();
        assert_eq!((s.git, s.sumber), (batas, kini));
    }

    #[test]
    fn saran_dari_git_dan_sumber_mengabaikan_hasil_build_dan_folder_dilindungi() {
        let temp = tempfile::tempdir().unwrap();
        let home = temp.path().canonicalize().unwrap();
        let root = home.join("Development");
        let repo = root.join("team/api");
        fs::create_dir_all(&repo).unwrap();
        for args in [vec!["init", "-q"], vec!["commit", "--allow-empty", "-qm", "awal"]] {
            assert!(Command::new("git").current_dir(&repo)
                .envs([("GIT_CONFIG_GLOBAL", "/dev/null"), ("GIT_CONFIG_SYSTEM", "/dev/null")])
                .args(["-c", "user.name=Test", "-c", "user.email=test@example.org"])
                .args(args).status().unwrap().success());
        }
        for file in ["local/src/a.rs", "cache/node_modules/index.js", "cache/build/a.swift",
            "cache/target/generated.rs", "cache/app.min.js", "private/main.rs", "ignored/a.py"] {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "x").unwrap();
        }
        std::os::unix::fs::symlink(root.join("local"), root.join("cache/link")).unwrap();
        let cfg = Config::muat_dari(&home).unwrap();
        cfg.proyek.tandai(&[(root.join("private"), crate::projects::Tanda::Dilindungi)]).unwrap();
        cfg.kecuali.tambah(&root.join("ignored")).unwrap();
        let daftar: HashSet<_> = ["local", "cache", "team", "private", "ignored"].map(|x| root.join(x)).into();
        let hasil = cari(&cfg, daftar.clone(), HashSet::new(), || false);
        let tabel: HashMap<_, _> = hasil.daftar.into_iter().collect();
        assert_eq!(tabel.len(), 2, "{:?}", tabel.keys());
        assert!(tabel[&repo].git > 0 && tabel[&repo].sumber == 0);
        assert!(tabel[&root.join("local")].sumber > 0);
        fs::write(repo.join("main.rs"), "x").unwrap();
        let hasil = cari(&cfg, daftar, HashSet::from([root.join("local")]), || false);
        assert_eq!(hasil.daftar.len(), 1);
        let (p, a) = &hasil.daftar[0];
        assert_eq!(p, &repo);
        assert!(a.git > 0 && a.sumber > 0);
    }
}
