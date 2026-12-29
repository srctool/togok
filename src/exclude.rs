



use crate::language::Text;
use crate::t;
use crate::util::*;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{PoisonError, RwLock};

struct Content {
    
    path: PathBuf,
    
    pristine: PathBuf,
}

pub struct Except {
    home: PathBuf,
    file: PathBuf,
    content: RwLock<Vec<Content>>,
}

impl Except {
    pub fn load(home: &Path) -> Result<Self, String> {
        let k = Self { home: home.to_path_buf(), file: home.join(crate::channel::DATA_DIR).join("exclude"), content: RwLock::default() };
        k.read_again()?;
        Ok(k)
    }

    fn text(&self) -> Result<String, String> {
        match fs::read_to_string(&self.file) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
            r => r.map_err(|e| format!("{}: {e}", self.file.display())),
        }
    }

    
    fn parse(&self, row: &str) -> Option<Result<PathBuf, String>> {
        if row.trim().is_empty() || row.starts_with('#') {
            return None;
        }
        let p = row.strip_prefix("~/").or_else(|| row.strip_prefix("~\\")).map_or_else(|| PathBuf::from(row), |x| self.home.join(x));
        let valid = p.is_absolute() && !exists_point_two(&p);
        Some(if valid { Ok(p) } else { Err(t!("{0}: the path must start with ~/ or /: {1}", self.file.display().to_string(), row).to_string()) })
    }

    
    pub fn read_again(&self) -> Result<(), String> {
        let new = self.text()?.lines().filter_map(|b| self.parse(b)).collect::<Result<Vec<_>, _>>()?;
        *self.content.write().unwrap_or_else(PoisonError::into_inner) = new.into_iter().map(|path| Content { pristine: real(&path), path }).collect();
        Ok(())
    }

    fn write(&self, text: &str) -> Result<(), Text> {
        let save = || {
            fs::create_dir_all(self.file.parent().unwrap_or(&self.home))?;
            let tmp = self.file.with_extension("tmp");
            fs::write(&tmp, text)?;
            fs::rename(tmp, &self.file)
        };
        save().map_err(|e: io::Error| t!("could not save the list: {0}", e.to_string()))?;
        self.read_again().map_err(Text::from)
    }

    pub fn list(&self) -> Vec<PathBuf> {
        self.content.read().unwrap_or_else(PoisonError::into_inner).iter().map(|i| i.path.clone()).collect()
    }

    pub fn add(&self, p: &Path) -> Result<(), Text> {
        let entry = match p.strip_prefix(&self.home) {
            Ok(x) => PathBuf::from(format!("~/{}", crate::sys::slash(x))),
            Err(_) => p.to_path_buf(),
        };
        let Some(entry) = entry.to_str().filter(|s| !s.contains(['\n', '\r']) && p.is_absolute() && !exists_point_two(p)) else {
            return Err(t!("{0} cannot be excluded: its name is not supported", p.display().to_string()));
        };
        if at_inside(&self.home, &real(p)) {
            return Err(t!("{0} cannot be excluded: nothing would be left to scan", p.display().to_string()));
        }
        let mut text = self.text()?;
        if text.lines().filter_map(|b| self.parse(b)).flatten().any(|x| real(&x) == real(p)) {
            return Err(t!("{0} is already on the list", entry));
        }
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        self.write(&format!("{text}{entry}\n"))
    }

    pub fn delete(&self, p: &Path) -> Result<(), Text> {
        let leftover: String = self.text()?.lines().filter(|b| !matches!(self.parse(b), Some(Ok(x)) if x == p)).flat_map(|b| [b, "\n"]).collect();
        self.write(&leftover)
    }

    
    pub fn loading(&self, p: &Path) -> bool {
        self.content.read().unwrap_or_else(PoisonError::into_inner).iter().any(|i| at_inside(p, &i.path) || at_inside(p, &i.pristine))
    }

    
    pub fn reason(&self, p: &Path) -> Option<Text> {
        let pristine = real(p);
        if self.loading(p) || self.loading(&pristine) {
            return Some(t!("ignored, on your Exclude list"));
        }
        let content = self.content.read().unwrap_or_else(PoisonError::into_inner);
        let at_here = content.iter().find(|i| (at_inside(&i.path, p) || at_inside(&i.pristine, &pristine)) && fs::symlink_metadata(&i.path).is_ok())?;
        let n = at_here.path.strip_prefix(&self.home).map_or_else(|_| crate::sys::slash(&at_here.path), |x| format!("~/{}", crate::sys::slash(x)));
        Some(t!("contains an ignored folder: {0}", n))
    }
}
