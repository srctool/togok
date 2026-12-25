//! Semua uji berjalan di HOME tiruan; tidak ada file asli yang disentuh.
#![allow(dead_code)]
use togok::history::{Aksi, Pencatat};
use togok::quarantine;
use togok::rules::{Config, Kategori, Level};
use togok::scan::Item;
use togok::state::Pusat;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, SystemTime};

pub const CONFIG: &str = r#"
dev_root = "~/Development"
active = ["github/kerja", "gitlab.tim"]
protected = ["worktrees"]
"#;
pub const MB: usize = 1 << 20;

pub struct Rumah {
    _t: tempfile::TempDir,
    pub home: PathBuf,
    pub dev: PathBuf,
}

pub fn tulis(p: impl AsRef<Path>, isi: impl AsRef<[u8]>) -> PathBuf {
    let p = p.as_ref();
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, isi).unwrap();
    p.to_path_buf()
}

pub fn umur(p: &Path, hari: u64) {
    let t = SystemTime::now() - Duration::from_secs(hari * 86400);
    fs::File::options().write(true).open(p).unwrap().set_modified(t).unwrap();
}

pub fn git(folder: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C").arg(folder)
        .args(["-c", "user.name=t", "-c", "user.email=t@t.test", "-c", "init.defaultBranch=main",
            "-c", "maintenance.auto=false"])  // tanpa proses latar yang masih bekerja di folder uji
        .args(args)
        .envs([("GIT_CONFIG_GLOBAL", "/dev/null"), ("GIT_CONFIG_SYSTEM", "/dev/null"),
            ("GIT_AUTHOR_DATE", "2024-01-01T00:00:00"), ("GIT_COMMITTER_DATE", "2024-01-01T00:00:00")])
        .stdout(Stdio::null()).stderr(Stdio::null())
        .status().unwrap().success();
    assert!(ok, "git {args:?}");
}

impl Rumah {
    pub fn baru() -> Self {
        let t = tempfile::tempdir().unwrap();
        let home = fs::canonicalize(t.path()).unwrap().join("home");
        let dev = home.join("Development");
        fs::create_dir_all(&dev).unwrap();
        tulis(home.join(togok::channel::DATA_DIR).join("config.toml"), CONFIG);
        Self { _t: t, home, dev }
    }

    /// Config dengan daftar aplikasi dan perintah kosong, supaya isi Mac ini tidak memengaruhi uji.
    pub fn cfg(&self) -> Config {
        let mut c = Config::muat_dari(&self.home).unwrap();
        c.folder_aplikasi = vec![self.home.join("Applications")];
        c.path_perintah = vec![self.home.join("bin")];
        c
    }

    pub fn proyek_dengan(&self, nama: &str, ignore: &str) -> PathBuf {
        let p = self.dev.join(nama);
        tulis(p.join(".gitignore"), ignore);
        tulis(p.join("package.json"), "{}");
        tulis(p.join("package-lock.json"), "{}");
        tulis(p.join("node_modules/a/index.js"), "x");
        git(&p, &["init"]);
        git(&p, &["add", "."]);
        git(&p, &["commit", "-m", "awal"]);
        p
    }

    pub fn proyek(&self, nama: &str) -> PathBuf {
        self.proyek_dengan(nama, "node_modules\nbuild\n")
    }
}

pub fn hapus(sesi: &Path, hanya: Option<&[PathBuf]>, c: &Config) -> std::io::Result<()> {
    quarantine::hapus(sesi, hanya, c, &mut Pencatat::mulai(c, Aksi::Delete)?)
}

pub fn pulihkan(sesi: &Path, hanya: Option<&[PathBuf]>, c: &Config) -> std::io::Result<(Vec<quarantine::Isi>, Vec<(PathBuf, togok::language::Teks)>)> {
    quarantine::pulihkan(sesi, hanya, c, &mut Pencatat::mulai(c, Aksi::Restore)?)
}

pub fn item(p: impl Into<PathBuf>, kategori: Kategori) -> Item {
    item_level(p, kategori, Level::Aman)
}

pub fn item_level(p: impl Into<PathBuf>, kategori: Kategori, level: Level) -> Item {
    let mut i = Item::baru(kategori, p.into(), level, "uji");
    i.ukuran = 1;
    i
}

/// Proses anak yang dihentikan saat uji selesai.
pub struct Anak(pub Child);
impl Anak {
    pub fn baru(c: &mut Command) -> Self {
        let a = Self(c.stdout(Stdio::null()).spawn().unwrap());
        std::thread::sleep(Duration::from_millis(300));
        a
    }
}
impl Drop for Anak {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub fn tunggu(p: &Pusat) {
    for _ in 0..1200 {
        if p.diam() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("tidak selesai");
}
