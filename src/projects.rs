




pub(crate) mod activity;
pub(crate) mod rebuild;
use crate::language::Text;
use crate::rules::open;
use crate::t;
use crate::util::*;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, RwLock};



#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Content {
    
    #[serde(skip_serializing_if = "Option::is_none")]
    dev_roots: Option<Vec<String>>,
    
    #[serde(skip_serializing_if = "Option::is_none")]
    dev_root: Option<String>,
    
    #[serde(skip_serializing_if = "Option::is_none")]
    active: Option<Vec<String>>,
    protected: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    Normal,
    
    InUse,
    
    Protected,
}


pub(crate) struct Base {
    pub(crate) exists: bool,
    pub(crate) dev_root: PathBuf,
    pub(crate) active: Vec<String>,
    pub(crate) protected: Vec<String>,
}


#[derive(Debug)]
pub struct List {
    
    pub dev_roots: Vec<PathBuf>,
    pub(crate) folder_chosen: bool,
    pub active: Vec<PathBuf>,
    
    pub protected: Vec<PathBuf>,
    
    pub has_build: Vec<PathBuf>,
    
    pub known: bool,
    
    pub(crate) selection: Vec<(PathBuf, Mark)>,
    rule: Vec<(PathBuf, Mark)>,
}

impl List {
    
    pub(crate) fn root_scan(&self) -> impl Iterator<Item = &PathBuf> {
        self.dev_roots.iter().filter(|p| !self.dev_roots.iter().any(|q| q != *p && p.starts_with(q)))
    }

    pub fn root_from(&self, p: &Path) -> Option<&Path> {
        self.dev_roots.iter().filter(|r| p.starts_with(r)).min_by_key(|r| r.components().count()).map(PathBuf::as_path)
    }

    
    pub fn at_inside_root(&self, p: &Path) -> bool {
        self.dev_roots.iter().any(|r| p.starts_with(r))
    }

    
    pub(crate) fn loading_root(&self, p: &Path) -> bool {
        self.dev_roots.iter().any(|r| at_inside(r, p))
    }

    
    pub(crate) fn limit(&self, path: &Path) -> Mark {
        self.rule.iter().filter(|(p, _)| at_inside(path, p))
            .max_by_key(|(p, _)| p.components().count()).map_or(Mark::Normal, |(_, t)| *t)
    }

    
    pub fn allowed_build(&self, p: &Path) -> bool {
        let active: Vec<_> = self.has_build.iter().filter(|a| at_inside(p, a)).collect();
        !active.is_empty() && self.protected.iter().filter(|l| at_inside(p, l)).all(|l| active.iter().any(|a| at_inside(a, l)))
    }
}

pub struct Project {
    home: PathBuf,
    file: PathBuf,
    base: Base,
    current: RwLock<Arc<List>>,
    writing: Mutex<()>,
}

impl Project {
    pub(crate) fn load(home: &Path, base: Base) -> Result<Self, String> {
        let file = home.join(crate::channel::DATA_DIR).join("projects.json");
        let current = read(&file).and_then(|i| merge(home, &base, &i).map_err(|e| format!("{}: {e}", file.display())))?;
        Ok(Self { home: home.to_path_buf(), file, base, current: RwLock::new(Arc::new(current)), writing: Mutex::default() })
    }

    
    pub fn current(&self) -> Arc<List> {
        self.current.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    
    pub fn folder_base(&self) -> &Path {
        &self.base.dev_root
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    
    pub fn set_folder(&self, folder: &[&Path]) -> Result<(), Text> {
        let mut text = Vec::new();
        for p in folder {
            let s = self.text(p)?;
            if !text.contains(&s) { text.push(s); }
        }
        self.change(|i| {
            i.dev_root = None; 
            i.dev_roots = (!text.is_empty()).then_some(text);
        })
    }

    
    pub fn mark(&self, list: &[(PathBuf, Mark)]) -> Result<(), Text> {
        let new = list.iter().map(|(p, t)| Ok((real(p), self.text(p)?, *t))).collect::<Result<Vec<_>, Text>>()?;
        self.change(|i| {
            let active = i.active.get_or_insert_default();
            for (pristine, text, mark) in new {
                for d in [&mut *active, &mut i.protected] {
                    d.retain(|s| !parse(&self.home, s).is_ok_and(|x| same(&real(&x), &pristine)));
                }
                match mark {
                    Mark::Normal => {}
                    Mark::InUse => active.push(text),
                    Mark::Protected => i.protected.push(text),
                }
            }
        })
    }

    fn text(&self, p: &Path) -> Result<String, Text> {
        let s = match p.strip_prefix(&self.home) {
            Ok(x) if !x.as_os_str().is_empty() => PathBuf::from(format!("~/{}", crate::sys::slash(x))),
            _ => p.to_path_buf(),
        };
        let s = s.to_str().ok_or_else(|| t!("the folder name cannot be saved: {0}", p.display().to_string()))?;
        parse(&self.home, s).map(|_| s.to_string())
    }

    
    
    fn change(&self, f: impl FnOnce(&mut Content)) -> Result<(), Text> {
        let _wait = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut content = read(&self.file)?;
        f(&mut content);
        let new = merge(&self.home, &self.base, &content)?;
        self.save(&content).map_err(|e| t!("could not save the projects: {0}", e.to_string()))?;
        *self.current.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(new);
        Ok(())
    }

    fn save(&self, content: &Content) -> io::Result<()> {
        fs::create_dir_all(self.file.parent().unwrap_or(&self.home))?;
        let tmp = self.file.with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(content)?)?;
        fs::rename(tmp, &self.file)
    }
}

fn read(file: &Path) -> Result<Content, String> {
    match fs::read(file) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("{}: {e}", file.display())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Content::default()),
        Err(e) => Err(format!("{}: {e}", file.display())),
    }
}

fn parse(home: &Path, s: &str) -> Result<PathBuf, Text> {
    let p = if Path::new(s).is_absolute() || s.starts_with('/') { Some(PathBuf::from(s)).filter(|p| !exists_point_two(p)) } else { open(home, s) };
    p.ok_or_else(|| t!("the path must start with ~/ or /: {0}", s))
}

fn same(a: &Path, b: &Path) -> bool {
    at_inside(a, b) && at_inside(b, a)
}


pub(crate) fn check_dev_root(home: &Path, pristine: &Path) -> Result<(), Text> {
    if [".togok", ".togok-dev"].iter().any(|d| at_inside(pristine, &real(&home.join(d)))) {
        return Err(t!("dev_root cannot be inside Togok data"));
    }
    if at_inside(home, pristine) {
        return Err(t!("dev_root cannot be the home folder or its parent"));
    }
    Ok(())
}



fn check_selection(home: &Path, pristine: &Path) -> Result<(), Text> {
    check_dev_root(home, pristine)?;
    let valid = match pristine.strip_prefix(home) {
        Ok(x) => x.components().next().is_some_and(|c| {
            let c = c.as_os_str().to_string_lossy();
            !c.starts_with('.') && !["Library", "Applications", "Movies", "Music", "Pictures"].iter().any(|x| c.eq_ignore_ascii_case(x))
        }),
        Err(_) if cfg!(windows) => {
            let drive = |p: &Path| p.components().next().and_then(|c| match c {
                Component::Prefix(prefix) => Some(prefix.as_os_str().to_string_lossy().to_ascii_uppercase()),
                _ => None,
            });
            matches!((drive(home), drive(pristine)), (Some(a), Some(b)) if a != b)
        }
        Err(_) => pristine.strip_prefix("/Volumes").is_ok_and(|x| matches!(x.components().next(), Some(Component::Normal(_)))),
    };
    if valid { Ok(()) } else { Err(t!("choose a projects folder in your home folder or on another disk, outside app data and media folders")) }
}


fn locked(a: &Path, protect: &[PathBuf], active: &[PathBuf]) -> bool {
    protect.iter().any(|l| at_inside(a, l) && !active.iter().any(|x| at_inside(a, x) && at_inside(x, l)))
}

fn merge(home: &Path, base: &Base, content: &Content) -> Result<List, Text> {
    let location = content.dev_roots.as_deref().unwrap_or(content.dev_root.as_slice());
    let mut dev_roots = Vec::new();
    for s in location {
        let p = real(&parse(home, s)?);
        
        if p != base.dev_root { check_selection(home, &p)?; }
        if !dev_roots.contains(&p) { dev_roots.push(p); }
    }
    if dev_roots.is_empty() { dev_roots.push(base.dev_root.clone()); }
    
    
    let from_config = |d: &[String]| -> Vec<PathBuf> {
        let new = dev_roots.iter().flat_map(|r| d.iter().map(|s| r.join(s))).filter(|p| p.exists());
        unique(d.iter().map(|s| base.dev_root.join(s)).chain(new).map(|p| real(&p)))
    };
    let from_app = |d: &[String]| d.iter().map(|s| parse(home, s).map(|p| real(&p))).collect::<Result<Vec<_>, _>>();
    let (c_active, c_protect) = (from_config(&base.active), from_config(&base.protected));
    let (a_active, a_protect) = (from_app(content.active.as_deref().unwrap_or_default())?, from_app(&content.protected)?);

    let has_build = c_active.iter().filter(|a| !locked(a, &a_protect, &a_active))
        .chain(a_active.iter().filter(|a| !locked(a, &c_protect, &c_active)))
        .filter(|a| dev_roots.iter().any(|r| a.starts_with(r))).cloned();
    let has_build = unique(has_build);
    let mark = |active: &[PathBuf], protect: &[PathBuf]| -> Vec<_> {
        protect.iter().cloned().map(|p| (p, Mark::Protected))
            .chain(active.iter().cloned().map(|p| (p, Mark::InUse))).collect()
    };
    let selection = mark(&a_active, &a_protect);
    let rule = mark(&c_active, &c_protect);
    let active = unique(c_active.into_iter().chain(a_active));
    Ok(List {
        selection, rule,
        
        protected: unique(c_protect.into_iter().chain(a_protect).chain(active.iter().cloned())),
        known: base.exists || content.active.is_some(),
        dev_roots,
        folder_chosen: !location.is_empty(),
        active,
        has_build,
    })
}

fn unique(d: impl Iterator<Item = PathBuf>) -> Vec<PathBuf> {
    let mut outcome: Vec<PathBuf> = Vec::new();
    for p in d {
        if !outcome.contains(&p) {
            outcome.push(p);
        }
    }
    outcome
}
