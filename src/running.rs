use crate::language::Text;
use crate::t;
use crate::util::*;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};


pub fn list() -> String {
    #[cfg(unix)]
    {
        run("/bin/ps", ["-axo", "pid=,command="], 30).1
    }
    #[cfg(windows)]
    {
        crate::sys::windows_processes().into_iter().zip(crate::sys::windows_process_list()).map(|((pid, path), (_, command))| {
            format!("{pid} {} {command}", path.display())
        }).collect::<Vec<_>>().join("\n")
    }
    #[cfg(not(any(unix, windows)))]
    {
        String::new()
    }
}


fn bundle(command: &str) -> Option<String> {
    let command = command.trim_start_matches('"').replace('\\', "/");
    command.split_once(".app/Contents/").map(|x| x.0.trim_start_matches('"').to_string()).filter(|p| p.starts_with('/') || Path::new(p).is_absolute())
}

fn name_app(bundle: &str) -> &str {
    bundle.rsplit(['/', '\\']).find(|x| !x.is_empty()).unwrap_or(bundle)
}

pub fn app_open() -> BTreeSet<String> {
    list().lines().filter_map(|b| b.trim().split_once(' ')).filter_map(|x| bundle(x.1)).collect()
}


pub fn process_running(pattern: &[String]) -> Option<String> {
    matches_process(&list(), pattern)
}

pub fn matches_process(list: &str, pattern: &[String]) -> Option<String> {
    let me = std::process::id().to_string();
    for row in list.lines() {
        let Some((pid, cmd)) = row.trim().split_once(' ') else { continue };
        if pid == me {
            continue;
        }
        let program = cmd.split(' ').next().unwrap_or("").rsplit(['/', '\\']).next().unwrap_or("");
        for x in pattern {
            let cmd_slash = cmd.replace('\\', "/");
            let needle = x.replace('\\', "/");
            let hit = match needle.strip_prefix('=') {
                Some(n) => program.eq_ignore_ascii_case(n) || program.eq_ignore_ascii_case(&format!("{n}.exe")),
                None => cmd_slash.contains(&needle) || cmd_slash.to_ascii_lowercase().contains(&needle.to_ascii_lowercase()),
            };
            if hit {
                let n = name_app(x.split(".app/").next().unwrap_or(x).trim_start_matches('='));
                return Some(format!("{n} (PID {pid})"));
            }
        }
    }
    None
}

type Open = Arc<Vec<(PathBuf, String)>>;

static SNAPSHOT: Mutex<Option<HashMap<bool, (Instant, Open)>>> = Mutex::new(None);


pub fn parse_lsof(k: &str, name: &HashMap<&str, &str>) -> Vec<(PathBuf, String)> {
    let me = std::process::id().to_string();
    let (mut list, mut pid, mut program) = (Vec::new(), "", "");
    for b in k.lines() {
        if let Some(x) = b.strip_prefix('p') {
            pid = x;
        } else if let Some(x) = b.strip_prefix('c') {
            program = name.get(pid).copied().unwrap_or(x);
        } else if let Some(x) = b.strip_prefix('n')
            && (x.starts_with('/') || Path::new(x).is_absolute())
            && pid != me
        {
            list.push((PathBuf::from(x), format!("{program} (PID {pid})")));
        }
    }
    list
}


fn file_open(all: bool) -> Option<Open> {
    let mut key = SNAPSHOT.lock().unwrap();
    let stored = key.get_or_insert_default();
    if let Some((time, d)) = stored.get(&all)
        && time.elapsed() < Duration::from_secs(30)
    {
        return Some(live_paths(d));
    }

    #[cfg(unix)]
    {
        let uid = unsafe { libc::getuid() }.to_string();
        let mut args = vec!["-nPw", "-a", "-u", &uid];
        if !all {
            args.extend(["-d", "cwd"]);
        }
        args.push("-Fpcn");
        let (code, k) = run("/usr/sbin/lsof", args, 60);
        if code == 127 || k.is_empty() {
            return None;
        }
        let running = list();
        let name: HashMap<&str, &str> = running.lines().filter_map(|b| b.trim().split_once(' ')).filter_map(|(pid, cmd)| Some((pid, bundle_name(cmd)?))).collect();
        let d = Arc::new(parse_lsof(&k, &name));
        stored.insert(all, (Instant::now(), d.clone()));
        Some(d)
    }
    #[cfg(windows)]
    {
        let _ = all;
        let d: Open = Arc::new(crate::sys::windows_open_paths(all));
        stored.insert(all, (Instant::now(), d.clone()));
        Some(d)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = all;
        None
    }
}


fn live_paths(list: &Open) -> Open {
    let live: std::collections::HashSet<u32> = self::list().lines().filter_map(|row| row.trim().split_once(' ')).filter_map(|(pid, _)| pid.parse().ok()).collect();
    Arc::new(list.iter().filter(|(_, label)| {
        label.rsplit_once("(PID ").and_then(|(_, rest)| rest.strip_suffix(')')).and_then(|pid| pid.parse().ok()).is_none_or(|pid| live.contains(&pid))
    }).cloned().collect())
}

pub fn snapshot_new() {
    *SNAPSHOT.lock().unwrap() = None;
}


pub fn process_at(folder: &Path, all: bool) -> Result<Option<String>, Text> {
    matches_open(file_open(all).as_deref().map(Vec::as_slice), &real(folder))
}



pub fn from_bundle(pattern: &str) -> Result<Option<String>, Text> {
    if cfg!(windows) && !pattern.contains(".app/Contents/") {
        return process_at(Path::new(pattern), true);
    }
    let Some(app) = pattern.strip_suffix(".app/Contents/").filter(|x| x.starts_with('/') || Path::new(x).is_absolute()) else { return Ok(None) };
    let s = process_at(&Path::new(pattern).join("MacOS"), true)?;
    Ok(s.and_then(|s| Some(format!("{} {}", name_app(app), &s[s.rfind("(PID")?..]))))
}


/// Ask the app to quit, then wait briefly for it to close.
pub fn quit_app(id: &str, bundle: &Path) {
    let pattern = crate::apps::pattern_process(bundle);
    if process_running(std::slice::from_ref(&pattern)).is_none() {
        return;
    }
    #[cfg(target_os = "macos")]
    if !id.is_empty() {
        let script = format!("tell application id \"{id}\" to quit");
        run("/usr/bin/osascript", ["-e", &script], 10);
    }
    #[cfg(windows)]
    {
        let _ = id;
        crate::sys::windows_quit_matching(&pattern);
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = id;
    }
    for _ in 0..20 {
        if process_running(std::slice::from_ref(&pattern)).is_none() {
            return;
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

pub fn matches_open(list: Option<&[(PathBuf, String)]>, folder: &Path) -> Result<Option<String>, Text> {
    let d = list.ok_or(t!("could not check running processes"))?;
    Ok(d.iter().find(|(p, _)| at_inside(p, folder)).map(|(_, s)| s.clone()))
}
