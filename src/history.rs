


use crate::quarantine::Content;
use crate::rules::Config;
use crate::util::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::hash::{BuildHasher, RandomState};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    
    #[serde(alias = "clean", alias = "quarantine")]
    Stash,
    Restore,
    Delete,
    
    Uninstall,
    
    Cleanup,
    
    Empty,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Row {
    pub id: String,
    pub time: i64,
    pub action: Kind,
    pub path: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restored_from: Option<PathBuf>,
    pub size: u64,
    pub kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
}

#[derive(Clone, Debug)]
pub struct Operation {
    pub id: String,
    pub time: i64,
    pub action: Kind,
    pub content: Vec<Row>,
}

impl Kind {
    
    pub fn mark(self) -> &'static str {
        match self {
            Kind::Stash | Kind::Uninstall | Kind::Cleanup => "~",
            Kind::Restore => "+",
            Kind::Delete | Kind::Empty => "-",
        }
    }

    
    pub fn saved(self) -> bool {
        matches!(self, Kind::Stash | Kind::Uninstall | Kind::Cleanup)
    }
}

impl Operation {
    pub fn size(&self) -> u64 {
        self.content.iter().map(|b| b.size).sum()
    }

    
    pub fn title(&self) -> String {
        let mut per: HashMap<&str, u64> = HashMap::new();
        for b in &self.content {
            *per.entry(&b.kind).or_default() += b.size;
        }
        let mut per: Vec<_> = per.into_iter().collect();
        per.sort_by_key(|(j, u)| (std::cmp::Reverse(*u), *j));
        let mut kind = per.iter().take(2).map(|x| x.0).collect::<Vec<_>>().join(", ");
        if per.len() > 2 {
            kind += &format!(" and {} more", per.len() - 2);
        }
        let job = match self.action {
            Kind::Stash => "Stash",
            Kind::Restore => "Restore",
            Kind::Delete => "Delete",
            Kind::Uninstall => {
                let app = self.content.first().map_or("", |b| b.kind.trim_end_matches(" (app)"));
                return format!("Uninstall {app}: {}", crate::state::item(self.content.len()));
            }
            Kind::Cleanup => {
                let app = self.content.first().map_or("", |b| b.kind.trim_end_matches(" (app cache)"));
                return format!("Clean {app}: {}", crate::state::item(self.content.len()));
            }
            Kind::Empty => return format!("Empty Trash: {}", crate::state::item(self.content.len())),
        };
        format!("{job} {}: {kind}", crate::state::item(self.content.len()))
    }
}

pub fn file(cfg: &Config) -> PathBuf {
    cfg.home.join(crate::channel::DATA_DIR).join("history.jsonl")
}



pub struct Recorder {
    id: String,
    time: i64,
    action: Kind,
    file: File,
}

impl Recorder {
    pub fn start(cfg: &Config, action: Kind) -> io::Result<Self> {
        let p = file(cfg);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new().create(true).append(true).mode(0o600).open(&p)
            .map_err(|e| io::Error::new(e.kind(), format!("history could not be opened: {e}")))?;
        let id = format!("{:016x}", RandomState::new().hash_one(now()))[..7].to_string();
        Ok(Self { id, time: now(), action, file })
    }

    pub fn record(&mut self, c: &Content, cfg: &Config) -> io::Result<()> {
        self.record_path(&c.origin, c.size, crate::quarantine::kind_content(c, cfg), c.reason.clone())
    }

    pub fn record_path(&mut self, path: &Path, size: u64, kind: String, reason: String) -> io::Result<()> {
        self.append(path, size, kind, reason, None)
    }

    pub(crate) fn restored(&mut self, c: &Content, target: &Path, cfg: &Config) -> io::Result<()> {
        let old = (target != c.origin).then(|| c.origin.clone());
        self.append(target, c.size, crate::quarantine::kind_content(c, cfg), c.reason.clone(), old)
    }

    fn append(&mut self, path: &Path, size: u64, kind: String, reason: String, restored_from: Option<PathBuf>) -> io::Result<()> {
        let b = Row { id: self.id.clone(), time: self.time, action: self.action, path: path.to_path_buf(), size, kind, reason, restored_from };
        self.file.write_all(format!("{}\n", serde_json::to_string(&b)?).as_bytes())
    }
}


pub fn empty(cfg: &Config) -> io::Result<()> {
    match std::fs::remove_file(file(cfg)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}


pub fn read(cfg: &Config) -> Vec<Operation> {
    let content = std::fs::read(file(cfg)).unwrap_or_default();
    let mut outcome: Vec<Operation> = Vec::new();
    for b in String::from_utf8_lossy(&content).lines().filter_map(|l| serde_json::from_str::<Row>(l).ok()) {
        match outcome.iter_mut().rev().find(|t| t.id == b.id) {
            Some(t) => t.content.push(b),
            None => outcome.push(Operation { id: b.id.clone(), time: b.time, action: b.action, content: vec![b] }),
        }
    }
    outcome.iter_mut().for_each(|t| t.content.sort_by_key(|b| std::cmp::Reverse(b.size)));
    outcome
}


pub fn afterwards(all: &[Operation], n: usize, path: &Path) -> Option<Kind> {
    let followup = all.iter().skip(n + 1).find(|t| t.content.iter().any(|b| b.restored_from.as_deref().unwrap_or(&b.path) == path))?;
    (!followup.action.saved()).then_some(followup.action)
}
