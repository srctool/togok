
use super::*;
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    Local,
    Remote,
    Edit,
}

#[derive(Clone, Copy)]
pub(crate) enum Decision {
    Select(usize, Choice),
    Editor(usize),
    Continue,
    Cancel,
}

#[derive(Clone)]
#[derive(Debug)]
pub(crate) struct Clash {
    pub path: String,
    pub local: bool,
    pub remote: bool,
    pub selection: Option<Choice>,
    version: Option<Version>,
}

impl Clash {
    pub fn delete(&self, selection: Choice) -> bool {
        matches!(selection, Choice::Local) && !self.local || matches!(selection, Choice::Remote) && !self.remote
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Conflict {
    local: String,
    origin: String,
    index: Arc<str>,
    pub files: Vec<Clash>,
    pub error: Option<Text>,
}

fn index(repo: &Path) -> Result<String, Text> {
    read(repo, &["ls-files", "--stage", "-z"])
}

fn check_merge(repo: &Path, origin: &str) -> Result<(), Text> {
    if read(repo, &["rev-parse", "--verify", "MERGE_HEAD"])?.trim() != origin {
        return Err(t!("The merge changed. Check git status in Terminal."));
    }
    Ok(())
}


fn document(repo: &Path, path: &str) -> Result<PathBuf, Text> {
    let p = repo.join(path);
    if p.starts_with(repo) && p.canonicalize().ok().as_ref() == Some(&p) && p.is_file() {
        Ok(p)
    } else {
        Err(t!("Expected a regular file in this repository. Review it in Terminal."))
    }
}

fn marker(content: &[u8], size: usize) -> bool {
    if content.contains(&0) {
        return false;
    }
    content.split(|&b| b == b'\n').any(|row| {
        let Some(&cursor @ (b'<' | b'|' | b'=' | b'>')) = row.first() else { return false };
        let n = row.iter().take_while(|&&b| b == cursor).count();
        (n >= 7 || n == size) && row.get(n).is_none_or(u8::is_ascii_whitespace)
    })
}

fn check_content(repo: &Path, path: &str, content: &[u8]) -> Result<(), Text> {
    let attr = read(repo, &["check-attr", "-z", "conflict-marker-size", "--", path])?;
    let size = attr.split_terminator('\0').last().and_then(|s| s.parse().ok()).unwrap_or(7);
    if marker(content, size) {
        return Err(t!("Conflict markers remain. Remove them, save the file and choose Use Edited File."));
    }
    Ok(())
}

impl Conflict {
    pub(super) fn read(repo: &Path, local: &str, origin: &str) -> Result<Option<Self>, Text> {
        let index = index(repo)?;
        let mut list = BTreeMap::new();
        for row in index.split_terminator('\0') {
            let Some((meta, path)) = row.split_once('\t') else { return Err(t!("Cannot read the Git index.")) };
            if meta.ends_with(" 0") { continue; }
            if !meta.starts_with("100") {
                return Err(t!("Resolve links or submodules in Terminal before pushing."));
            }
            let f = list.entry(path.to_owned()).or_insert_with(|| Clash {
                path: path.to_owned(), local: false, remote: false, selection: None, version: version(&repo.join(path)),
            });
            f.local |= meta.ends_with(" 2");
            f.remote |= meta.ends_with(" 3");
        }
        if list.is_empty() { return Ok(None); }
        check_merge(repo, origin)?;
        Ok(Some(Self { local: local.to_owned(), origin: origin.to_owned(), index: index.into(), files: list.into_values().collect(), error: None }))
    }

    pub fn ready(&self) -> bool {
        !self.files.is_empty() && self.files.iter().all(|f| f.selection.is_some())
    }

    fn check(&self, r: &Review) -> Result<(), Text> {
        check(r, &self.local)?;
        check_merge(&r.repo, &self.origin)?;
        if index(&r.repo)? != *self.index {
            return Err(t!("Staged files changed outside Togok. Check git status and finish the merge in Terminal."));
        }
        Ok(())
    }

    pub(super) fn spawn(mut self: Box<Self>, r: &Review, action: Decision) -> Result<Outcome, Text> {
        
        if matches!(action, Decision::Cancel) {
            return self.cancel(r);
        }
        self.error = None;
        self.check(r)?;
        let repo = &r.repo;
        let outcome = match action {
            Decision::Select(i, selection) => self.select(repo, i, selection),
            Decision::Editor(i) => {
                let f = self.files.get(i).ok_or_else(|| t!("Unknown conflict."))?;
                let p = document(repo, &f.path)?;
                if Command::new("/usr/bin/open").arg("-t").arg(p).status().is_ok_and(|s| s.success()) {
                    Ok(())
                } else {
                    Err(t!("Could not open the text editor. Edit the file manually, then choose Use Edited File."))
                }
            }
            Decision::Continue => match self.verify(repo) {
                Ok(()) => {
                    return self.continue_(r).map_err(|e| t!("Local commit {0} kept. {1}", &self.local[..8], e))
                }
                Err(e) => Err(e),
            },
            
            Decision::Cancel => Ok(()),
        };
        self.error = outcome.err();
        Ok(Outcome::Conflict(self))
    }

    
    
    
    fn cancel(self, r: &Review) -> Result<Outcome, Text> {
        let repo = &r.repo;
        check_merge(repo, &self.origin)?;
        if !git(repo, &["merge", "--abort"])?.status.success() {
            return Err(t!("The merge could not be aborted. Check git status in Terminal."));
        }
        if head(repo).as_deref() != Some(self.local.as_str()) || !read(repo, &["ls-files", "-u", "-z"])?.is_empty() {
            return Err(t!("The abort could not be verified. Check git status in Terminal."));
        }
        delete_marker(repo);
        Ok(Outcome::Done(t!("Sync aborted. Your commit is kept. Nothing was pushed.")))
    }

    fn select(&mut self, repo: &Path, i: usize, selection: Choice) -> Result<(), Text> {
        let f = self.files.get_mut(i).ok_or_else(|| t!("Unknown conflict."))?;
        let path = f.path.as_str();
        let p = document(repo, path)?;
        if selection != Choice::Edit && (f.selection.is_some() || f.version.is_none() || version(&p) != f.version) {
            return Err(t!("The file changed. Review your edits before choosing Use Edited File."));
        }
        if f.delete(selection) {
            if !git(repo, &["rm", "--", path])?.status.success() {
                return Err(t!("Git could not remove this file. Check git status in Terminal."));
            }
        } else {
            if selection != Choice::Edit {
                let side = if selection == Choice::Local { "--ours" } else { "--theirs" };
                if !git(repo, &["checkout", side, "--", path])?.status.success() {
                    return Err(t!("Git could not restore this version. Check git status in Terminal."));
                }
                f.version = version(&p);
            }
            let content = fs::read(&p).map_err(|_| t!("Could not read the file. Check its permissions."))?;
            check_content(repo, path, &content)?;
            if !git(repo, &["add", "--", path])?.status.success() {
                return Err(t!("Could not stage this resolution. Check git status in Terminal."));
            }
        }
        
        let new = index(repo)?;
        let other = |s: &&str| s.split_once('\t').is_none_or(|(_, name)| name != path);
        if !self.index.split_terminator('\0').filter(other).eq(new.split_terminator('\0').filter(other)) {
            return Err(t!("Other staged files changed. Finish the merge in Terminal."));
        }
        self.index = new.into();
        f.version = version(&p);
        f.selection = Some(selection);
        Self::check_file(repo, f).inspect_err(|_| f.selection = None)
    }

    fn check_file(repo: &Path, f: &Clash) -> Result<(), Text> {
        let p = repo.join(&f.path);
        if f.selection.is_some_and(|a| f.delete(a)) {
            if !p.try_exists().unwrap_or(true) { return Ok(()); }
        } else if version(&p) == f.version && f.version.is_some() {
            let blob = git(repo, &["cat-file", "blob", &format!(":0:{}", f.path)])?;
            if blob.status.success() { return check_content(repo, &f.path, &blob.stdout); }
        }
        Err(t!("A resolved file changed. Review the file and choose Use Edited File again."))
    }

    fn verify(&mut self, repo: &Path) -> Result<(), Text> {
        if !self.ready() || !read(repo, &["ls-files", "-u", "-z"])?.is_empty() {
            return Err(t!("Resolve every conflict before continuing."));
        }
        for f in &mut self.files {
            if let Err(e) = Self::check_file(repo, f) {
                f.selection = None;
                return Err(e);
            }
        }
        if !git(repo, &["diff", "--quiet", "--"])?.status.success() {
            return Err(t!("Unstaged changes remain. Review them in Terminal before continuing."));
        }
        Ok(())
    }

    fn continue_(&self, r: &Review) -> Result<Outcome, Text> {
        let repo = &r.repo;
        self.check(r)?;
        let tree = read(repo, &["write-tree"])?;
        if !git(repo, &["commit", "--no-edit"])?.status.success() {
            return Err(t!("Merge commit failed. Check git status, signing and hooks, then finish in Terminal."));
        }
        let id = head(repo).ok_or_else(|| t!("Check the merge commit in Terminal before pushing."))?;
        let detail = read(repo, &["show", "-s", "--format=%T %P", &id])?;
        if detail.trim() != format!("{} {} {}", tree.trim(), self.local, self.origin) {
            return Err(t!("The merge differs from your reviewed changes. Check git show before pushing."));
        }
        push(r, &self.local, &id).map_err(ErrorPush::text)
    }
}
