
use std::collections::{HashSet, VecDeque};
use std::fs;
use std::io::{self, Read};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, mpsc};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const MB: u64 = 1 << 20;
pub const GB: u64 = 1 << 30;


pub fn run<I, S>(program: &str, args: I, secs: u64) -> (i32, String)
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    let child = Command::new(program)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn();
    let Ok(mut child) = child else { return (127, String::new()) };
    let mut pipe = child.stdout.take().expect("stdout dipipa");
    let (send, accept) = mpsc::channel();
    std::thread::spawn(move || {
        let mut content = Vec::new();
        let _ = pipe.read_to_end(&mut content);
        let _ = send.send(content);
    });
    match accept.recv_timeout(Duration::from_secs(secs)) {
        Ok(content) => {
            let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(127);
            (code, String::from_utf8_lossy(&content).into_owned())
        }
        Err(_) => {
            let _ = child.kill();
            let _ = child.wait();
            (127, String::new())
        }
    }
}


pub fn parallel<T: Send, R: Send>(content: Vec<T>, function: impl Fn(T) -> R + Sync) -> Vec<R> {
    let n = content.len();
    let queue = Mutex::new(content.into_iter().enumerate().collect::<VecDeque<_>>());
    let outcome = Mutex::new(Vec::with_capacity(n));
    std::thread::scope(|s| {
        for _ in 0..n.min(6) {
            s.spawn(|| loop {
                let Some((i, x)) = queue.lock().unwrap().pop_front() else { break };
                let r = function(x);
                outcome.lock().unwrap().push((i, r));
            });
        }
    });
    let mut outcome = outcome.into_inner().unwrap();
    outcome.sort_by_key(|(i, _)| *i);
    outcome.into_iter().map(|(_, r)| r).collect()
}



pub fn measure(path: &Path) -> (u64, i64) {
    let Ok(cursor) = fs::symlink_metadata(path) else { return (0, 0) };
    if !cursor.is_dir() {
        return (cursor.blocks() * 512, cursor.mtime());
    }
    let (mut total, mut new) = (cursor.blocks() * 512, 0);
    let mut already = HashSet::new();
    let mut queue = vec![path.to_path_buf()];
    while let Some(folder) = queue.pop() {
        let Ok(content) = fs::read_dir(&folder) else { continue };
        for e in content.flatten() {
            let Ok(m) = e.metadata() else { continue };
            if m.dev() != cursor.dev() || (!m.is_dir() && m.nlink() > 1 && !already.insert(m.ino())) {
                continue;
            }
            total += m.blocks() * 512;
            if m.is_dir() {
                queue.push(e.path());
            } else if e.file_name() != ".DS_Store" {
                new = new.max(m.mtime());
            }
        }
    }
    (total, new)
}



pub fn walk(root: &Path, mut visit: impl FnMut(&Path, Vec<String>, &[String]) -> Vec<String>) {
    let mut queue = vec![root.to_path_buf()];
    while let Some(folder) = queue.pop() {
        let Ok(content) = fs::read_dir(&folder) else { continue };
        let (mut dirs, mut files) = (Vec::new(), Vec::new());
        for e in content.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            match e.file_type() {
                Ok(t) if t.is_dir() => dirs.push(name),
                Ok(_) => files.push(name),
                Err(_) => {}
            }
        }
        for d in visit(&folder, dirs, &files) {
            queue.push(folder.join(d));
        }
    }
}



pub fn delete_permanent(p: &Path) -> io::Result<()> {
    if !fs::symlink_metadata(p)?.is_dir() {
        return fs::remove_file(p);
    }
    if fs::remove_dir_all(p).is_ok() {
        return Ok(());
    }
    let open = |f: &Path| {
        if let Ok(m) = fs::symlink_metadata(f)
            && m.is_dir()
        {
            let _ = fs::set_permissions(f, fs::Permissions::from_mode(m.permissions().mode() | 0o700));
        }
    };
    open(p);
    walk(p, |root, dirs, _| {
        dirs.iter().for_each(|d| open(&root.join(d)));
        dirs
    });
    fs::remove_dir_all(p)
}

pub fn human(n: u64) -> String {
    let mut x = n as f64;
    for unit in ["B", "K", "M"] {
        if x < 1024.0 {
            return format!("{x:.0}{unit}");
        }
        x /= 1024.0;
    }
    format!("{x:.1}G")
}


pub fn age_days(path: &Path) -> i64 {
    (now() - measure(path).1) / 86400
}


pub fn size_ui(n: u64) -> String {
    if n >= GB {
        format!("{:.1} GB", n as f64 / GB as f64)
    } else if n >= MB {
        format!("{:.0} MB", n as f64 / MB as f64)
    } else {
        format!("{:.0} KB", n as f64 / 1024.0)
    }
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}


pub fn time(ts: i64) -> String {
    use chrono::TimeZone;
    chrono::Local.timestamp_opt(ts, 0).single().map_or(String::new(), |t| t.format("%Y-%m-%d %H:%M").to_string())
}

pub fn date(ts: i64) -> String {
    use chrono::TimeZone;
    match chrono::Local.timestamp_opt(ts, 0).single() {
        Some(t) if ts > 0 => t.format("%Y-%m-%d").to_string(),
        _ => String::new(),
    }
}

pub fn date_change(p: &Path) -> String {
    date(fs::metadata(p).map_or(0, |m| m.mtime()))
}

pub fn name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}


pub fn at_inside(child: &Path, parent: &Path) -> bool {
    let small = |p: &Path| p.to_string_lossy().to_lowercase().trim_end_matches('/').to_string();
    let (a, b) = (small(child), small(parent));
    a == b || (a.starts_with(&b) && a.as_bytes().get(b.len()) == Some(&b'/'))
}


pub fn real(p: &Path) -> PathBuf {
    if let Ok(x) = fs::canonicalize(p) {
        return x;
    }
    match (p.parent(), p.file_name()) {
        (Some(parent), Some(n)) => real(parent).join(n),
        _ => p.to_path_buf(),
    }
}

pub fn exists_point_two(p: &Path) -> bool {
    p.components().any(|c| c == Component::ParentDir)
}


pub fn disk(path: &Path) -> (u64, u64) {
    let Ok(c) = std::ffi::CString::new(path.to_string_lossy().as_bytes()) else { return (0, 0) };
    let mut s: libc::statfs = unsafe { std::mem::zeroed() };
    
    if unsafe { libc::statfs(c.as_ptr(), &mut s) } != 0 {
        return (0, 0);
    }
    (s.f_blocks * s.f_bsize as u64, s.f_bavail * s.f_bsize as u64)
}


pub fn quote(s: &str) -> String {
    let safe = |c: char| c.is_ascii_alphanumeric() || "@%+=:,./-_".contains(c);
    if !s.is_empty() && s.chars().all(safe) { s.to_string() } else { format!("'{}'", s.replace('\'', "'\"'\"'")) }
}
