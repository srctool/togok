




use crate::git::{self, Status};
use crate::language::Text;
use crate::rules::{Config, Category, Level};
use crate::safety;
use crate::scan::Item;
use crate::t;
use crate::util::*;
use std::fs;
use crate::sys;
use std::path::{Path, PathBuf};


const HAS_PAGE: [&str; 3] = [".Trash", ".togok", ".togok-dev"];

const SEED: usize = 200;


pub fn find(cfg: &Config) -> Vec<Item> {
    let found = search(cfg, cfg.settings.min_big_mb() * MB);
    parallel(found, |(path, size)| {
        let (level, reason) = match only_seen(&path, cfg) {
            Some(s) => (Level::Note, s),
            None => (Level::Review, kind(&path, cfg)),
        };
        let mut i = Item::new(Category::Big, path, level, reason);
        i.size = size;
        i.impact.data = true;
        i.ignore(cfg);
        i.stamp();
        i
    })
}


pub fn location_valid(p: &Path, cfg: &Config) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_file() || (m.is_dir() && ends(p, &cfg.rule.file.whole))) && !at_inside_package(p, cfg) && only_seen(p, cfg).is_none()
}


fn only_seen(p: &Path, cfg: &Config) -> Option<Text> {
    let Some(first) = p.strip_prefix(&cfg.home).ok().and_then(|x| x.components().next()) else {
        return Some(t!("outside your home folder"));
    };
    let first = first.as_os_str().to_string_lossy();
    if first.starts_with('.') || ["Library", "Applications"].iter().any(|x| first.eq_ignore_ascii_case(x)) {
        return Some(t!("app data; remove it from the app itself"));
    }
    if safety::project_app(&cfg.home, p) {
        return Some(t!("part of an app project; remove it in the app itself"));
    }
    if cfg.project.current().protected.iter().any(|l| at_inside(p, l)) {
        return Some(t!("in an active or protected project"));
    }
    if p.components().any(|c| c.as_os_str() == ".git") || git::status(p) == Status::Tracked {
        return Some(t!("tracked by git"));
    }
    None
}

fn ends(p: &Path, list: &[String]) -> bool {
    p.extension().is_some_and(|x| list.iter().any(|a| x.eq_ignore_ascii_case(a)))
}

fn at_inside_package(p: &Path, cfg: &Config) -> bool {
    p.ancestors().skip(1).take_while(|a| *a != cfg.home).any(|a| ends(a, &cfg.rule.file.package) || ends(a, &cfg.rule.file.whole))
}

fn kind(p: &Path, cfg: &Config) -> Text {
    cfg.rule.file.kind.iter().find(|j| ends(p, &j.suffix)).map_or(t!("File"), |j| j.name.clone().into())
}


fn search(cfg: &Config, min: u64) -> Vec<(PathBuf, u64)> {
    let Ok(meta) = fs::metadata(&cfg.home) else { return vec![] };
    let volume = sys::device(&cfg.home, &meta);
    let mut found = Vec::new();
    let mut queue = vec![cfg.home.clone()];
    while !queue.is_empty() && queue.len() < SEED {
        queue = queue.iter().flat_map(|f| content_folder(f, cfg, volume, min, &mut found)).collect();
    }
    found.extend(parallel(queue, |root| {
        let (mut found, mut queue) = (Vec::new(), vec![root]);
        while let Some(f) = queue.pop() {
            queue.extend(content_folder(&f, cfg, volume, min, &mut found));
        }
        found
    }).into_iter().flatten());
    found
}


fn content_folder(folder: &Path, cfg: &Config, volume: u64, min: u64, found: &mut Vec<(PathBuf, u64)>) -> Vec<PathBuf> {
    let Ok(content) = fs::read_dir(folder) else { return vec![] };
    let mut inside = Vec::new();
    for e in content.flatten() {
        let Ok(m) = e.metadata() else { continue };
        let p = e.path();
        if sys::device(&p, &m) != volume {
            continue;
        }
        if m.is_dir() {
            if !needs_entered(&p, cfg) {
                continue;
            }
            if !ends(&p, &cfg.rule.file.whole) {
                inside.push(p);
                continue;
            }
            let size = measure(&p).0;
            if size >= min {
                found.push((p, size));
            }
        } else if m.is_file() && sys::allocated(&p, &m) >= min {
            found.push((p, sys::allocated(&e.path(), &m)));
        }
    }
    inside
}

fn needs_entered(p: &Path, cfg: &Config) -> bool {
    let n = name(p);
    let has_page = p.parent() == Some(&cfg.home) && HAS_PAGE.contains(&n.as_str());
    
    let outcome_build = cfg.rule.name_artifact(&n) && cfg.project.current().at_inside_root(p);
    !has_page && !outcome_build && n != ".git" && !ends(p, &cfg.rule.file.package) && !cfg.except.loading(p)
}
