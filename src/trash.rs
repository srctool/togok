





use crate::language::Text;
use crate::rules::Config;
use crate::t;
use crate::util::*;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrashItem {
    pub name: String,
    
    pub size: Option<u64>,
}

#[derive(Clone, Debug)]
pub enum Error {
    
    Forbidden,
    Other(Text),
}

impl From<Error> for Text {
    fn from(g: Error) -> Self {
        match g {
            Error::Forbidden => t!("macOS does not allow it"),
            Error::Other(s) => s,
        }
    }
}


pub trait Trash {
    
    fn content(&self) -> Result<Vec<TrashItem>, Error>;

    
    
    fn empty(&self, entry: &[TrashItem], deleted: &mut dyn FnMut(&TrashItem)) -> Result<Vec<(String, Text)>, Error>;
}

pub fn folder(cfg: &Config) -> PathBuf {
    cfg.home.join(".Trash")
}


pub fn open(cfg: &Config) -> Box<dyn Trash> {
    let direct = Direct { folder: folder(cfg) };
    if cfg.mac_pristine && direct.rejected() { Box::new(ViaFinder::new(ask_finder)) } else { Box::new(direct) }
}

fn sort(mut content: Vec<TrashItem>) -> Vec<TrashItem> {
    content.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name)));
    content
}




pub struct Direct {
    pub folder: PathBuf,
}

impl Direct {
    fn rejected(&self) -> bool {
        fs::read_dir(&self.folder).is_err_and(|e| e.kind() == io::ErrorKind::PermissionDenied)
    }

    
    fn location(&self, name: &str) -> Option<PathBuf> {
        let mut part = Path::new(name).components();
        let single = matches!((part.next(), part.next()), (Some(Component::Normal(x)), None) if x == name);
        (single && !self.folder.is_symlink()).then(|| self.folder.join(name))
    }
}

impl Trash for Direct {
    fn content(&self) -> Result<Vec<TrashItem>, Error> {
        let list = match fs::read_dir(&self.folder) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied => return Err(Error::Forbidden),
            r => r.map_err(|e| Error::Other(e.to_string().into()))?,
        };
        let name = list.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n != ".DS_Store").collect();
        Ok(sort(parallel(name, |name: String| TrashItem { size: Some(measure(&self.folder.join(&name)).0), name })))
    }

    fn empty(&self, entry: &[TrashItem], deleted: &mut dyn FnMut(&TrashItem)) -> Result<Vec<(String, Text)>, Error> {
        let mut leftover = Vec::new();
        for b in entry {
            let outcome = self.location(&b.name).ok_or(t!("not in the Trash")).and_then(|p| delete_permanent(&p).map_err(|e| e.to_string().into()));
            match outcome {
                Ok(()) => deleted(b),
                Err(s) => leftover.push((b.name.clone(), s)),
            }
        }
        Ok(leftover)
    }
}



const LIST: &str = include_str!("../assets/finder/list.applescript");
const EMPTY: &str = include_str!("../assets/finder/empty.applescript");

const BETWEEN_ENTRY: char = '\u{1e}';
const BETWEEN_PART: char = '\u{1f}';

const NOT_ALLOWED: &str = "-1743";
const CANCELLED: &str = "-128";

const CHECK_AGAIN: usize = 20;

fn ask_finder(script: &str) -> String {
    run("/usr/bin/osascript", ["-e", script], 3660).1
}


pub struct ViaFinder<F> {
    ask: F,
    pub delay: Duration,
}

impl<F: Fn(&str) -> String> ViaFinder<F> {
    pub fn new(ask: F) -> Self {
        Self { ask, delay: Duration::from_millis(500) }
    }

    fn response(&self, script: &str) -> Result<(String, String), Error> {
        let text = (self.ask)(script);
        let text = text.trim_end_matches('\n');
        match text.split_once(BETWEEN_PART) {
            Some((a, b)) => Ok((a.to_string(), b.to_string())),
            None if text == NOT_ALLOWED => Err(Error::Forbidden),
            None if text == CANCELLED => Err(Error::Other(t!("cancelled in Finder"))),
            None if text.is_empty() => Err(Error::Other(t!("Finder did not answer"))),
            None => Err(Error::Other(t!("Finder reported error {0}", text))),
        }
    }

    
    fn split(&self, entry: &[TrashItem]) -> Result<(Vec<TrashItem>, Vec<TrashItem>), Error> {
        let mut current = self.content()?;
        Ok(entry.iter().cloned().partition(|b| current.iter().position(|x| x.name == b.name).map(|n| current.swap_remove(n)).is_some()))
    }
}


fn number(s: &str) -> Option<u64> {
    s.replace(',', ".").parse::<f64>().ok().filter(|x| *x >= 0.).map(|x| x as u64)
}

impl<F: Fn(&str) -> String> Trash for ViaFinder<F> {
    fn content(&self) -> Result<Vec<TrashItem>, Error> {
        let (name, size) = self.response(LIST)?;
        if name.is_empty() {
            return Ok(vec![]);
        }
        let size = size.split(BETWEEN_ENTRY).map(number).chain(std::iter::repeat(None));
        Ok(sort(name.split(BETWEEN_ENTRY).zip(size).map(|(n, size)| TrashItem { name: n.to_string(), size }).collect()))
    }

    
    fn empty(&self, entry: &[TrashItem], deleted: &mut dyn FnMut(&TrashItem)) -> Result<Vec<(String, Text)>, Error> {
        let name = |content: &[TrashItem]| {
            let mut n: Vec<String> = content.iter().map(|b| b.name.clone()).collect();
            n.sort();
            n
        };
        if name(&self.content()?) != name(entry) {
            return Err(Error::Other(t!("the Trash has changed. Check it, then try again")));
        }
        self.response(EMPTY)?;
        let (mut leftover, mut gone) = self.split(entry)?;
        for _ in 0..CHECK_AGAIN {
            if leftover.is_empty() {
                break;
            }
            std::thread::sleep(self.delay);
            (leftover, gone) = self.split(entry)?;
        }
        gone.iter().for_each(deleted);
        Ok(leftover.into_iter().map(|b| (b.name, t!("Finder left it in the Trash"))).collect())
    }
}
