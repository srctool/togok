
use crate::language::Text;
use crate::t;
use crate::util::*;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};


pub fn list() -> String {
    run("/bin/ps", ["-axo", "pid=,command="], 30).1
}


fn bundle(command: &str) -> Option<&str> {
    command.split_once(".app/Contents/").map(|x| x.0).filter(|p| p.starts_with('/'))
}

fn name_app(bundle: &str) -> &str {
    bundle.rsplit('/').find(|x| !x.is_empty()).unwrap_or(bundle)
}


pub fn app_open() -> BTreeSet<String> {
    list().lines().filter_map(|b| b.trim().split_once(' ')).filter_map(|x| bundle(x.1)).map(String::from).collect()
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
        let program = cmd.split(' ').next().unwrap_or("").rsplit('/').next().unwrap_or("");
        for x in pattern {
            let hit = match x.strip_prefix('=') {
                Some(n) => program == n,
                None => cmd.contains(x.as_str()),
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
            && x.starts_with('/')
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
        return Some(d.clone());
    }
    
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
    let name: HashMap<&str, &str> = running.lines().filter_map(|b| b.trim().split_once(' ')).filter_map(|(pid, cmd)| Some((pid, name_app(bundle(cmd)?)))).collect();
    let d = Arc::new(parse_lsof(&k, &name));
    stored.insert(all, (Instant::now(), d.clone()));
    Some(d)
}


pub fn snapshot_new() {
    *SNAPSHOT.lock().unwrap() = None;
}


pub fn process_at(folder: &Path, all: bool) -> Result<Option<String>, Text> {
    matches_open(file_open(all).as_deref().map(Vec::as_slice), &real(folder))
}



pub fn from_bundle(pattern: &str) -> Result<Option<String>, Text> {
    let Some(app) = pattern.strip_suffix(".app/Contents/").filter(|x| x.starts_with('/')) else { return Ok(None) };
    let s = process_at(&Path::new(pattern).join("MacOS"), true)?;
    Ok(s.and_then(|s| Some(format!("{} {}", name_app(app), &s[s.rfind("(PID")?..]))))
}


/// Ask the app to quit, then wait briefly for it to close.
pub fn quit_app(id: &str, bundle: &Path) {
    let pattern = crate::apps::pattern_process(bundle);
    if process_running(std::slice::from_ref(&pattern)).is_none() {
        return;
    }
    if !id.is_empty() {
        let script = format!("tell application id \"{id}\" to quit");
        run("/usr/bin/osascript", ["-e", &script], 10);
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
