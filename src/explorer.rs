use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Volume {
    pub name: String,
    pub path: PathBuf,
    pub internal: Option<bool>,
    pub total: u64,
    pub available: u64,
}

impl Volume {
    pub fn used(&self) -> u64 {
        self.total.saturating_sub(self.available)
    }
}

pub fn volumes() -> Vec<Volume> {
    crate::sys::volumes()
}

#[cfg(test)]
mod tests {
    #[test]
    fn mounted_system_disk_has_capacity() {
        let volumes = super::volumes();
        let system = if cfg!(windows) {
            volumes.iter().find(|v| v.internal == Some(true)).or(volumes.first()).unwrap()
        } else {
            volumes.iter().find(|v| v.path == std::path::Path::new("/")).unwrap()
        };
        assert!(!system.name.is_empty());
        assert!(system.total > 0 && system.used() + system.available == system.total);
    }
}

use std::collections::HashMap;
use std::fs;
use std::io;
use crate::sys;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Default)]
pub struct Entry {
    pub path: PathBuf,
    pub directory: bool,
    pub logical: u64,
    pub bytes: u64,
    pub reclaimable: u64,
    pub shared: u64,
    pub unavailable: bool,
    pub skipped: bool,
    pub missing: usize,
}

#[derive(Debug, Default)]
pub struct Listing {
    pub entries: Vec<Entry>,
    pub physical: u64,
    pub missing: usize,
}

// Keep only one level of results. The explicit stack avoids deep recursion and
// does not hold a directory descriptor for every ancestor.
pub fn inspect(root: &Path, stop: &AtomicBool) -> io::Result<Listing> {
    inspect_with(root, stop, |path| fs::read_dir(path))
}

fn inspect_with(
    root: &Path,
    stop: &AtomicBool,
    read: impl Fn(&Path) -> io::Result<fs::ReadDir>,
) -> io::Result<Listing> {
    let root_meta = root.symlink_metadata()?;
    if !root_meta.is_dir() {
        return Err(io::Error::from(io::ErrorKind::NotADirectory));
    }
    let mut listing = Listing::default();
    let data_device = (cfg!(target_os = "macos") && root == Path::new("/"))
        .then(|| fs::metadata("/System/Volumes/Data").ok().map(|m| sys::device(Path::new("/System/Volumes/Data"), &m)))
        .flatten();
    let mut seen = std::collections::HashSet::new();
    for child in read(root)? {
        let Ok(child) = child else {
            listing.missing += 1;
            continue;
        };
        let mut entry = Entry { path: child.path(), ..Entry::default() };
        let mut links = HashMap::new();
        let mut pending = vec![entry.path.clone()];
        while let Some(path) = pending.pop() {
            if stop.load(Ordering::Relaxed) {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let Ok(meta) = path.symlink_metadata() else {
                entry.missing += 1;
                entry.unavailable |= path == entry.path;
                continue;
            };
            if sys::device(&path, &meta) != sys::device(root, &root_meta) && Some(sys::device(&path, &meta)) != data_device
                || path == Path::new("/System/Volumes")
                || path == Path::new("/Volumes")
                || path.file_name().is_some_and(|n| n == "System Volume Information" || n == "$Recycle.Bin")
            {
                entry.missing += 1;
                entry.skipped |= path == entry.path;
                continue;
            }
            if meta.file_type().is_symlink() {
                continue;
            } else if meta.is_dir() {
                if path == entry.path {
                    entry.directory = true;
                }
                let Ok(contents) = read(&path) else {
                    entry.missing += 1;
                    entry.unavailable |= path == entry.path;
                    continue;
                };
                for nested in contents {
                    if stop.load(Ordering::Relaxed) {
                        return Err(io::ErrorKind::Interrupted.into());
                    }
                    match nested {
                        Ok(file) => pending.push(file.path()),
                        Err(_) => entry.missing += 1,
                    }
                }
            } else if meta.is_file() {
                entry.logical = entry.logical.saturating_add(meta.len());
                let bytes = sys::allocated(&path, &meta);
                if sys::nlink(&path, &meta) > 1 {
                    let key = (sys::device(&path, &meta), sys::inode(&path, &meta));
                    let count = links.entry(key).or_insert(0u64);
                    *count += 1;
                    if *count == 1 {
                        entry.bytes = entry.bytes.saturating_add(bytes);
                        entry.shared = entry.shared.saturating_add(bytes);
                        if seen.insert(key) {
                            listing.physical = listing.physical.saturating_add(bytes);
                        }
                    }
                    if *count == sys::nlink(&path, &meta) {
                        entry.reclaimable = entry.reclaimable.saturating_add(bytes);
                        entry.shared = entry.shared.saturating_sub(bytes);
                    }
                } else {
                    entry.bytes = entry.bytes.saturating_add(bytes);
                    entry.reclaimable = entry.reclaimable.saturating_add(bytes);
                    listing.physical = listing.physical.saturating_add(bytes);
                }
            }
        }
        listing.missing += entry.missing;
        listing.entries.push(entry);
    }
    listing.entries.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
    Ok(listing)
}

#[cfg(test)]
mod scan_tests {
    use super::*;
    #[test]
    fn limited_folder_marks_parent_partial_and_keeps_readable_files() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        fs::create_dir_all(root.join("a/private")).unwrap();
        fs::create_dir(root.join("private")).unwrap();
        fs::write(root.join("a/visible"), b"ok").unwrap();
        let deny = |path: &Path| {
            if path.ends_with("private") { Err(io::ErrorKind::PermissionDenied.into()) } else { fs::read_dir(path) }
        };
        let stop = AtomicBool::new(false);
        let listing = inspect_with(root, &stop, deny).unwrap();
        assert_eq!(listing.missing, 2);
        let parent = listing.entries.iter().find(|e| e.path.ends_with("a")).unwrap();
        assert_eq!((parent.logical, parent.missing, parent.unavailable), (2, 1, false));
        assert!(listing.entries.iter().any(|e| e.path.ends_with("private") && e.unavailable));
        assert_eq!(
            inspect_with(&root.join("private"), &stop, deny).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
    }

    #[test]
    fn hard_links_only_count_once_and_external_links_reduce_estimate() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        fs::create_dir(root.join("project")).unwrap();
        let original = root.join("project/a");
        fs::write(&original, vec![5; 16384]).unwrap();
        let meta = original.metadata().unwrap();
        let bytes = sys::allocated(&original, &meta);
        fs::hard_link(&original, root.join("project/b")).unwrap();
        let scan = || inspect(root, &AtomicBool::new(false)).unwrap();
        let list = scan();
        assert_eq!(list.physical, bytes);
        let entry = &list.entries[0];
        assert_eq!((entry.logical, entry.bytes, entry.reclaimable), (32768, bytes, bytes));
        fs::hard_link(&original, root.join("outside")).unwrap();
        let list = scan();
        assert_eq!(list.physical, bytes);
        assert!(list.entries.iter().all(|e| e.shared == bytes && e.reclaimable == 0));
    }

    #[test]
    fn sparse_file_logical_size_uses_length() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("sparse");
        fs::File::create(&path).unwrap().set_len(1 << 24).unwrap();
        let entry = inspect(temp.path(), &AtomicBool::new(false)).unwrap().entries.pop().unwrap();
        assert_eq!(entry.logical, 1 << 24);
        let meta = path.metadata().unwrap();
        assert_eq!(entry.bytes, sys::allocated(&path, &meta));
    }

    #[test]
    fn sorted_and_cancellable_without_following_links() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        fs::create_dir_all(root.join("deep/dir")).unwrap();
        fs::write(root.join("deep/dir/file"), vec![7; 100_000]).unwrap();
        fs::write(root.join("small"), b"x").unwrap();
        sys::symlink(root, &root.join("loop")).unwrap();
        let stop = AtomicBool::new(false);
        let list = inspect(root, &stop).unwrap();
        assert_eq!(list.entries.len(), 3);
        assert_eq!(list.entries[0].path, root.join("deep"));
        assert!(list.entries[0].directory);
        assert_eq!(list.entries[2].bytes, 0);
        assert!(!list.entries[2].directory);
        stop.store(true, Ordering::Relaxed);
        assert_eq!(inspect(root, &stop).unwrap_err().kind(), io::ErrorKind::Interrupted);
    }
}
