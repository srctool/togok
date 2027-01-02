
use std::collections::{HashSet, VecDeque};
use std::fs::{self, Metadata};
use std::io::{self, Read};
use crate::sys;
use std::path::{Component, Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, mpsc};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const MB: u64 = 1 << 20;
pub const GB: u64 = 1 << 30;


pub fn run<I, S>(program: &str, args: I, secs: u64) -> (i32, String)
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    let child = sys::command(program)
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



const SMALL_WINDOWS: u64 = 10 * 1024 * 1024;

fn raise_mtime(slot: &AtomicI64, ts: i64) {
    let mut current = slot.load(Ordering::Relaxed);
    while ts > current {
        match slot.compare_exchange_weak(current, ts, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => break,
            Err(next) => current = next,
        }
    }
}

fn windows_small_file(meta: &Metadata) -> bool {
    cfg!(windows) && meta.is_file() && !meta.file_type().is_symlink() && meta.len() < SMALL_WINDOWS
}

fn count_entry(
    child: &Path,
    name: &std::ffi::OsStr,
    meta: &Metadata,
    root_device: u64,
    total: &AtomicU64,
    newest: &AtomicI64,
    links: &Mutex<HashSet<u64>>,
) -> Option<PathBuf> {
    if windows_small_file(meta) {
        total.fetch_add(meta.len(), Ordering::Relaxed);
        if name != ".DS_Store" {
            raise_mtime(newest, sys::mtime(meta));
        }
        return None;
    }
    if sys::device(child, meta) != root_device {
        return None;
    }
    if !meta.is_dir() && sys::nlink(child, meta) > 1 && !links.lock().unwrap().insert(sys::inode(child, meta)) {
        return None;
    }
    total.fetch_add(sys::allocated(child, meta), Ordering::Relaxed);
    if meta.file_type().is_symlink() {
        None
    } else if meta.is_dir() {
        Some(child.to_path_buf())
    } else {
        if name != ".DS_Store" {
            raise_mtime(newest, sys::mtime(meta));
        }
        None
    }
}

fn read_folder(
    folder: &Path,
    root_device: u64,
    total: &AtomicU64,
    newest: &AtomicI64,
    links: &Mutex<HashSet<u64>>,
) -> Vec<PathBuf> {
    let Ok(content) = fs::read_dir(folder) else { return vec![] };
    let mut next = Vec::new();
    for e in content.flatten() {
        let Ok(meta) = e.metadata() else { continue };
        #[cfg(windows)]
        if std::os::windows::fs::MetadataExt::file_attributes(&meta) & 0x400 != 0 && meta.is_dir() {
            continue;
        }
        if let Some(dir) = count_entry(&e.path(), &e.file_name(), &meta, root_device, total, newest, links) {
            next.push(dir);
        }
    }
    next
}

pub fn measure(path: &Path) -> (u64, i64) {
    measure_tree(path, true)
}

// Apps already run in a bounded pool. Keep DirEntry's cached Windows metadata
// and the same device / hard-link accounting without spawning a nested pool.
pub(crate) fn measure_app(path: &Path) -> (u64, i64) {
    measure_tree(path, false)
}

fn measure_tree(path: &Path, parallel: bool) -> (u64, i64) {
    let Ok(cursor) = fs::symlink_metadata(path) else { return (0, 0) };
    #[cfg(windows)]
    if cursor.is_dir() && std::os::windows::fs::MetadataExt::file_attributes(&cursor) & 0x400 != 0 {
        return (0, 0);
    }
    if !cursor.is_dir() {
        return (sys::allocated(path, &cursor), sys::mtime(&cursor));
    }
    let root_device = sys::device(path, &cursor);
    let total = AtomicU64::new(sys::allocated(path, &cursor));
    let newest = AtomicI64::new(0);
    let links = Mutex::new(HashSet::new());
    let mut first = read_folder(path, root_device, &total, &newest, &links);
    if !parallel {
        while let Some(dir) = first.pop() {
            first.extend(read_folder(&dir, root_device, &total, &newest, &links));
        }
    }
    if first.is_empty() {
        return (total.load(Ordering::Relaxed), newest.load(Ordering::Relaxed));
    }
    let workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 8);
    let pending = first.len();
    let work = Mutex::new((VecDeque::from(first), pending));
    let ready = Condvar::new();
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let folder = {
                    let mut guard = work.lock().unwrap();
                    loop {
                        if let Some(folder) = guard.0.pop_front() {
                            break Some(folder);
                        }
                        if guard.1 == 0 {
                            break None;
                        }
                        guard = ready.wait(guard).unwrap();
                    }
                };
                let Some(folder) = folder else { break };
                let next = read_folder(&folder, root_device, &total, &newest, &links);
                let mut guard = work.lock().unwrap();
                guard.1 = guard.1 + next.len() - 1;
                guard.0.extend(next);
                ready.notify_all();
            });
        }
    });
    (total.load(Ordering::Relaxed), newest.load(Ordering::Relaxed))
}



pub fn walk(root: &Path, mut visit: impl FnMut(&Path, Vec<String>, &[String]) -> Vec<String>) {
    let mut queue = vec![root.to_path_buf()];
    while let Some(folder) = queue.pop() {
        let Ok(content) = fs::read_dir(&folder) else { continue };
        let (mut dirs, mut files) = (Vec::new(), Vec::new());
        for e in content.flatten() {
            match e.file_type() {
                Ok(t) if t.is_symlink() => files.push(e.file_name().to_string_lossy().into_owned()),
                Ok(t) if t.is_dir() => dirs.push(e.file_name().to_string_lossy().into_owned()),
                Ok(_) => files.push(e.file_name().to_string_lossy().into_owned()),
                Err(_) => {}
            }
        }
        for d in visit(&folder, dirs, &files) {
            queue.push(folder.join(d));
        }
    }
}



pub fn delete_permanent(p: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(p)?;
    if meta.file_type().is_symlink() {
        return fs::remove_file(p).or_else(|_| fs::remove_dir(p));
    }
    if !meta.is_dir() {
        return fs::remove_file(p);
    }
    if fs::remove_dir_all(p).is_ok() {
        return Ok(());
    }
    sys::make_tree_writable(p);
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


pub fn duration_ui(d: Duration) -> String {
    let ms = d.as_millis();
    if ms < 1000 {
        return format!("{ms} ms");
    }
    let secs = d.as_secs();
    if secs < 60 {
        let tenths = ms / 100;
        return format!("{}.{} s", tenths / 10, tenths % 10);
    }
    let mins = secs / 60;
    let rem = secs % 60;
    if mins < 60 {
        return if rem == 0 { format!("{mins} min") } else { format!("{mins} min {rem} s") };
    }
    let hrs = mins / 60;
    let left = mins % 60;
    if left == 0 { format!("{hrs} hr") } else { format!("{hrs} hr {left} min") }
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
    date(fs::metadata(p).map_or(0, |m| sys::mtime(&m)))
}

pub fn name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duration_ui_follows_scan_length() {
        assert_eq!(duration_ui(Duration::from_millis(0)), "0 ms");
        assert_eq!(duration_ui(Duration::from_millis(840)), "840 ms");
        assert_eq!(duration_ui(Duration::from_millis(1234)), "1.2 s");
        assert_eq!(duration_ui(Duration::from_secs(12)), "12.0 s");
        assert_eq!(duration_ui(Duration::from_secs(60)), "1 min");
        assert_eq!(duration_ui(Duration::from_secs(75)), "1 min 15 s");
        assert_eq!(duration_ui(Duration::from_secs(3600)), "1 hr");
        assert_eq!(duration_ui(Duration::from_secs(3720)), "1 hr 2 min");
    }

    #[test]
    fn measure_sums_nested_files_without_following_symlinks() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("tree");
        fs::create_dir_all(folder.join("a/b")).unwrap();
        fs::write(folder.join("a/one"), vec![1; 32]).unwrap();
        fs::write(folder.join("a/b/two"), vec![2; 48]).unwrap();
        let outside = root.path().join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("skip"), vec![3; 4096]).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, folder.join("link")).unwrap();
        #[cfg(windows)]
        let _ = std::os::windows::fs::symlink_dir(&outside, folder.join("link"));
        let (size, _) = measure(&folder);
        assert!(size >= 80, "{size}");
        assert!(size < 80 + 65536, "{size}");
    }
}


pub fn at_inside(child: &Path, parent: &Path) -> bool {
    let small = |p: &Path| sys::strip_verbatim(p.to_path_buf()).to_string_lossy().replace('\\', "/").to_lowercase().trim_end_matches('/').to_string();
    let (a, b) = (small(child), small(parent));
    a == b || (a.starts_with(&b) && a.as_bytes().get(b.len()) == Some(&b'/'))
}


pub fn real(p: &Path) -> PathBuf {
    if let Ok(x) = fs::canonicalize(p) {
        return sys::strip_verbatim(x);
    }
    match (p.parent(), p.file_name()) {
        (Some(parent), Some(n)) => real(parent).join(n),
        _ => sys::strip_verbatim(p.to_path_buf()),
    }
}

pub fn exists_point_two(p: &Path) -> bool {
    p.components().any(|c| c == Component::ParentDir)
}


pub fn disk(path: &Path) -> (u64, u64) {
    sys::disk(path)
}


pub fn quote(s: &str) -> String {
    let safe = |c: char| c.is_ascii_alphanumeric() || "@%+=:,./-_".contains(c);
    if !s.is_empty() && s.chars().all(safe) { s.to_string() } else { format!("'{}'", s.replace('\'', "'\"'\"'")) }
}
