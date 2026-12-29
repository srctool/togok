
#![allow(dead_code)]
use togok::history::{Kind, Recorder};
use togok::quarantine;
use togok::rules::{Config, Category, Level};
use togok::scan::Item;
use togok::state::Hub;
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

pub struct Home {
    _t: tempfile::TempDir,
    pub home: PathBuf,
    pub dev: PathBuf,
}

pub fn write(p: impl AsRef<Path>, content: impl AsRef<[u8]>) -> PathBuf {
    let p = p.as_ref();
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, content).unwrap();
    p.to_path_buf()
}

pub fn symlink(src: impl AsRef<Path>, dst: impl AsRef<Path>) {
    let src = src.as_ref();
    let dst = dst.as_ref();
    if togok::sys::symlink(src, dst).is_ok() {
        return;
    }
    panic!("could not link {} -> {}", src.display(), dst.display());
}

#[cfg(test)]
#[test]
#[ignore]
fn sleep_until_killed() {
    if let Ok(path) = std::env::var("TOGOK_HOLD") {
        let _file = fs::File::open(path).unwrap();
        std::thread::sleep(Duration::from_secs(120));
        return;
    }
    std::thread::sleep(Duration::from_secs(120));
}

pub fn sleeper(arg: &str) -> Command {
    #[cfg(unix)]
    {
        let mut command = Command::new("/bin/sleep");
        command.arg(arg);
        command
    }
    #[cfg(windows)]
    {
        let dir = std::env::temp_dir().join(format!("togok-sleep-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let exe = dir.join("sleep.exe");
        let _ = fs::copy(std::env::current_exe().unwrap(), &exe);
        let mut command = Command::new(exe);
        command.args(["--ignored", "--exact", "common::sleep_until_killed", arg]);
        command
    }
}

pub fn hold_file(path: impl AsRef<Path>) -> Command {
    #[cfg(unix)]
    {
        let mut command = Command::new("/usr/bin/tail");
        command.args(["-f", &path.as_ref().to_string_lossy()]);
        command
    }
    #[cfg(windows)]
    {
        let mut command = sleeper("hold");
        command.env("TOGOK_HOLD", path.as_ref());
        command.arg(path.as_ref());
        command
    }
}

pub fn install_sleeper(dst: impl AsRef<Path>) {
    #[cfg(unix)]
    fs::copy("/bin/sleep", dst.as_ref()).unwrap();
    #[cfg(windows)]
    {
        let exe = dst.as_ref();
        let target = if exe.extension().is_some() { exe.to_path_buf() } else { exe.with_extension("exe") };
        fs::copy(std::env::current_exe().unwrap(), &target).unwrap();
        if target != exe {
            let _ = fs::copy(&target, exe);
        }
    }
}

pub fn chmod(p: impl AsRef<Path>, mode: u32) {
    let p = p.as_ref();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(p, fs::Permissions::from_mode(mode)).unwrap();
    }
    #[cfg(not(unix))]
    {
        let mut permissions = fs::metadata(p).unwrap().permissions();
        permissions.set_readonly(mode & 0o222 == 0);
        fs::set_permissions(p, permissions).unwrap();
    }
}

pub fn age(p: &Path, days: u64) {
    let t = SystemTime::now() - Duration::from_secs(days * 86400);
    fs::File::options().write(true).open(p).unwrap().set_modified(t).unwrap();
}

pub fn git(folder: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C").arg(folder)
        .args(["-c", "user.name=t", "-c", "user.email=t@t.test", "-c", "init.defaultBranch=main",
            "-c", "maintenance.auto=false"])  
        .args(args)
        .envs([("GIT_CONFIG_GLOBAL", togok::sys::null_device()), ("GIT_CONFIG_SYSTEM", togok::sys::null_device()),
            ("GIT_AUTHOR_DATE", "2024-01-01T00:00:00"), ("GIT_COMMITTER_DATE", "2024-01-01T00:00:00")])
        .stdout(Stdio::null()).stderr(Stdio::null())
        .status().unwrap().success();
    assert!(ok, "git {args:?}");
}

impl Home {
    pub fn new() -> Self {
        let t = tempfile::tempdir().unwrap();
        let home = togok::util::real(t.path()).join("home");
        let dev = home.join("Development");
        fs::create_dir_all(&dev).unwrap();
        write(home.join(togok::channel::DATA_DIR).join("config.toml"), CONFIG);
        Self { _t: t, home, dev }
    }

    
    pub fn cfg(&self) -> Config {
        let mut c = Config::load_from(&self.home).unwrap();
        c.folder_app = vec![self.home.join("Applications")];
        c.path_command = vec![self.home.join("bin")];
        c
    }

    pub fn project_with(&self, name: &str, ignore: &str) -> PathBuf {
        let p = self.dev.join(name);
        write(p.join(".gitignore"), ignore);
        write(p.join("package.json"), "{}");
        write(p.join("package-lock.json"), "{}");
        write(p.join("node_modules/a/index.js"), "x");
        git(&p, &["init"]);
        git(&p, &["add", "."]);
        git(&p, &["commit", "-m", "awal"]);
        p
    }

    pub fn project(&self, name: &str) -> PathBuf {
        self.project_with(name, "node_modules\nbuild\n")
    }
}

pub fn delete(session: &Path, only: Option<&[PathBuf]>, c: &Config) -> std::io::Result<()> {
    quarantine::delete(session, only, c, &mut Recorder::start(c, Kind::Delete)?)
}

pub fn restore(session: &Path, only: Option<&[PathBuf]>, c: &Config) -> std::io::Result<(Vec<quarantine::Content>, Vec<(PathBuf, togok::language::Text)>)> {
    quarantine::restore(session, only, c, &mut Recorder::start(c, Kind::Restore)?)
}

pub fn item(p: impl Into<PathBuf>, category: Category) -> Item {
    item_level(p, category, Level::Safe)
}

pub fn item_level(p: impl Into<PathBuf>, category: Category, level: Level) -> Item {
    let mut i = Item::new(category, p.into(), level, "uji");
    i.size = 1;
    i
}


pub struct Proc(pub Child);
impl Proc {
    pub fn new(c: &mut Command) -> Self {
        let a = Self(c.stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap());
        std::thread::sleep(Duration::from_millis(if cfg!(windows) { 800 } else { 300 }));
        a
    }
}
impl Drop for Proc {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub fn wait(p: &Hub) {
    for _ in 0..1200 {
        if p.quiet() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("tidak selesai");
}
