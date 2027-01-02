//! Cross-platform system and app junk that the location rules cannot express alone.

use crate::language::Text;
use crate::rules::{Config, Category, Level};
use crate::scan::Item;
use crate::sys;
use crate::t;
use crate::util::*;
use std::fs;
use std::path::{Path, PathBuf};

const DAY: i64 = 86400;
const TEMP_AGE: i64 = DAY;
const DOWNLOAD_AGE: i64 = 30 * DAY;
const BLOAT: u64 = 2 * GB;

pub fn expand(home: &Path, pattern: &str) -> Option<PathBuf> {
    let (prefix, tail) = split_prefix(pattern)?;
    let root = root(home, prefix, home_is_real(home))?;
    if tail.is_empty() {
        return Some(root);
    }
    if tail.starts_with(['/', '\\']) || exists_point_two(Path::new(tail)) {
        return None;
    }
    Some(root.join(tail))
}

pub fn rule_path(home: &Path, path: &Path) -> bool {
    allowed_roots(home, home_is_real(home)).iter().any(|root| at_inside(path, root) || path.starts_with(root))
}

pub fn location_valid(path: &Path, cfg: &Config) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else { return false };
    if meta.file_type().is_symlink() {
        return false;
    }
    if !(meta.is_file() || meta.is_dir()) {
        return false;
    }
    let pristine = real(path);
    allowed_roots(&cfg.home, cfg.mac_pristine).iter().any(|root| at_inside(&pristine, &real(root)) && pristine != real(root))
        && !blocked_name(&pristine)
}

pub fn scan(cfg: &Config) -> Vec<Item> {
    let mut items = Vec::new();
    scan_temp(cfg, &mut items);
    scan_named_files(cfg, &mut items);
    scan_downloads(cfg, &mut items);
    scan_trash(cfg, &mut items);
    scan_bloat(cfg, &mut items);
    scan_audit(cfg, &mut items);
    scan_package_cache(cfg, &mut items);
    items
}

fn scan_temp(cfg: &Config, items: &mut Vec<Item>) {
    for root in temp_roots(&cfg.home, cfg.mac_pristine) {
        collect_old_children(cfg, items, &root, Level::Safe, t!("temporary file older than a day"), &["*"], TEMP_AGE, false);
    }
}

fn scan_named_files(cfg: &Config, items: &mut Vec<Item>) {
    #[cfg(windows)]
    {
        collect_old_children(cfg, items, &cfg.home.join("AppData/Local/CrashDumps"), Level::Safe, t!("crash dump"), &["*.dmp"], 0, false);
        if cfg.mac_pristine {
            if let Some(windows) = windows_dir() {
                collect_old_children(cfg, items, &windows.join("Minidump"), Level::Review, t!("Windows crash dump"), &["*.dmp"], 0, false);
            }
        }
        let explorer = cfg.home.join("AppData/Local/Microsoft/Windows/Explorer");
        if let Ok(dir) = fs::read_dir(&explorer) {
            for entry in dir.flatten() {
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if name.starts_with("thumbcache_") && name.ends_with(".db") {
                    push_item(cfg, items, entry.path(), Level::Safe, t!("thumbnail cache, rebuilt by Windows"), false);
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        collect_old_children(cfg, items, &cfg.home.join("Library/Logs"), Level::Review, t!("app or system log"), &["*"], 0, false);
        if cfg.mac_pristine {
            collect_old_children(cfg, items, Path::new("/Library/Logs"), Level::Review, t!("system log"), &["*"], 0, false);
        }
    }
    #[cfg(target_os = "linux")]
    {
        collect_old_children(cfg, items, &cfg.home.join(".cache/thumbnails"), Level::Safe, t!("thumbnail cache"), &["*"], 0, false);
    }
}

fn scan_downloads(cfg: &Config, items: &mut Vec<Item>) {
    let downloads = cfg.home.join("Downloads");
    let Ok(dir) = fs::read_dir(&downloads) else { return };
    for entry in dir.flatten() {
        let path = entry.path();
        let Ok(meta) = entry.path().symlink_metadata() else { continue };
        if meta.file_type().is_symlink() || !meta.is_file() || !installer(&path) {
            continue;
        }
        if now() - sys::atime(&meta) < DOWNLOAD_AGE && now() - sys::mtime(&meta) < DOWNLOAD_AGE {
            continue;
        }
        push_item(cfg, items, path, Level::Review, t!("old installer or archive in Downloads"), false);
    }
}

fn scan_trash(cfg: &Config, items: &mut Vec<Item>) {
    for path in trash_roots(&cfg.home) {
        if path.exists() {
            push_item(cfg, items, path, Level::Note, t!("already in Trash. Empty Trash to free the space"), false);
        }
    }
}

fn scan_bloat(cfg: &Config, items: &mut Vec<Item>) {
    for root in bloat_roots(&cfg.home, cfg.mac_pristine) {
        let Ok(dir) = fs::read_dir(&root) else { continue };
        for entry in dir.flatten() {
            let path = entry.path();
            let Ok(meta) = path.symlink_metadata() else { continue };
            if meta.file_type().is_symlink() || !meta.is_dir() {
                continue;
            }
            let (size, _) = measure(&path);
            if size >= BLOAT {
                let mut item = Item::new(Category::Note, path, Level::Note, t!("larger than 2 GB. Review it in the app that owns it"));
                item.size = size;
                items.push(item);
            }
        }
    }
}

fn scan_audit(cfg: &Config, items: &mut Vec<Item>) {
    for (path, reason) in audit_files(cfg) {
        if path.exists() {
            push_item(cfg, items, path, Level::Note, reason, true);
        }
    }
}

fn scan_package_cache(cfg: &Config, items: &mut Vec<Item>) {
    for (path, reason, command) in package_caches(cfg) {
        if !path.exists() {
            continue;
        }
        if fs::read_dir(&path).is_ok() {
            push_item(cfg, items, path, Level::Review, t!("{0}. Suggested command: {1}", reason, command), false);
        } else {
            push_item(cfg, items, path, Level::Note, t!("{0}. Needs permission to clean. Suggested command: {1}", reason, command), false);
        }
    }
}

fn collect_old_children(cfg: &Config, items: &mut Vec<Item>, root: &Path, level: Level, reason: Text, _names: &[&str], min_age: i64, audit: bool) {
    let Ok(dir) = fs::read_dir(root) else {
        if root.exists() && fs::read_dir(root).is_err() {
            items.push(locked(root.to_path_buf()));
        }
        return;
    };
    for entry in dir.flatten() {
        let path = entry.path();
        let Ok(meta) = path.symlink_metadata() else { continue };
        if meta.file_type().is_symlink() {
            continue;
        }
        if min_age > 0 && now() - sys::mtime(&meta) < min_age {
            continue;
        }
        if blocked_name(&path) {
            continue;
        }
        let level = if audit { Level::Note } else { level };
        push_item(cfg, items, path, level, reason.clone(), audit);
    }
}

fn push_item(cfg: &Config, items: &mut Vec<Item>, path: PathBuf, level: Level, reason: Text, _audit: bool) {
    if items.iter().any(|i| i.path == path) {
        return;
    }
    let mut item = Item::new(if level == Level::Note { Category::Note } else { Category::System }, path, level, reason);
    if item.ignore(cfg) {
        items.push(item);
        return;
    }
    let (size, _) = measure(&item.path);
    if size == 0 {
        return;
    }
    item.size = size;
    items.push(item);
}

fn locked(path: PathBuf) -> Item {
    Item { locked: true, ..Item::new(Category::System, path, Level::Note, t!("blocked by the system. Grant access, then scan again")) }
}

fn blocked_name(path: &Path) -> bool {
    let name = name(path).to_ascii_lowercase();
    matches!(name.as_str(), "cookies" | "login data" | "bookmarks" | "cookies-journal" | "login data-journal")
}

fn installer(path: &Path) -> bool {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
    matches!(ext.as_str(), "exe" | "msi" | "iso" | "zip" | "dmg" | "pkg" | "deb" | "rpm" | "appimage" | "gz" | "xz" | "zst")
        || name.ends_with(".tar.gz")
        || name.ends_with(".tar.xz")
}

fn split_prefix(pattern: &str) -> Option<(&str, &str)> {
    for prefix in ["$TEMP", "$WINDOWS", "$PROGRAMDATA", "$SYSTEM"] {
        if let Some(rest) = pattern.strip_prefix(prefix) {
            return Some((prefix, rest.trim_start_matches(['/', '\\'])));
        }
    }
    None
}

fn root(home: &Path, prefix: &str, pristine: bool) -> Option<PathBuf> {
    match prefix {
        "$TEMP" => Some(user_temp(home, pristine || home_is_real(home))),
        "$WINDOWS" => windows_dir().or_else(|| Some(home.join("Windows"))),
        "$PROGRAMDATA" => program_data(home),
        "$SYSTEM" => system_root(home),
        _ => None,
    }
}

fn home_is_real(home: &Path) -> bool {
    sys::home_dir().map(|real_home| real(&real_home) == real(home)).unwrap_or(false)
}

pub fn user_temp(home: &Path, pristine: bool) -> PathBuf {
    if !pristine {
        #[cfg(windows)]
        {
            return home.join("AppData/Local/Temp");
        }
        #[cfg(not(windows))]
        {
            return home.join(".cache/tmp");
        }
    }
    std::env::var_os("TEMP")
        .or_else(|| std::env::var_os("TMP"))
        .or_else(|| std::env::var_os("TMPDIR"))
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(std::env::temp_dir)
}

fn windows_dir() -> Option<PathBuf> {
    std::env::var_os("SystemRoot").or_else(|| std::env::var_os("WINDIR")).map(PathBuf::from)
}

fn program_data(home: &Path) -> Option<PathBuf> {
    std::env::var_os("ProgramData").map(PathBuf::from).or_else(|| Some(home.join("ProgramData")))
}

fn system_root(home: &Path) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let _ = home;
        windows_dir().and_then(|w| w.parent().map(Path::to_path_buf).or(Some(w)))
    }
    #[cfg(not(windows))]
    {
        let _ = home;
        Some(PathBuf::from("/"))
    }
}

fn temp_roots(home: &Path, pristine: bool) -> Vec<PathBuf> {
    let mut roots = vec![user_temp(home, pristine)];
    #[cfg(windows)]
    if pristine {
        if let Some(windows) = windows_dir() {
            roots.push(windows.join("Temp"));
        }
    }
    roots
}

fn trash_roots(home: &Path) -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        vec![home.join(".Trash")]
    }
    #[cfg(target_os = "macos")]
    {
        vec![home.join(".Trash")]
    }
    #[cfg(target_os = "linux")]
    {
        vec![home.join(".local/share/Trash/files"), home.join(".local/share/Trash/info")]
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    {
        vec![home.join(".Trash")]
    }
}

fn bloat_roots(home: &Path, pristine: bool) -> Vec<PathBuf> {
    let mut roots = vec![
        home.join("AppData/Local"),
        home.join("AppData/Roaming"),
        home.join("Library/Application Support"),
        home.join(".local/share"),
    ];
    if pristine {
        if let Some(data) = program_data(home) {
            roots.push(data);
        }
    }
    roots
}

fn audit_files(cfg: &Config) -> Vec<(PathBuf, Text)> {
    let mut files = Vec::new();
    if cfg.mac_pristine {
        #[cfg(windows)]
        {
            if let Some(root) = windows_dir().and_then(|w| w.parent().map(Path::to_path_buf)) {
                files.push((root.join("hiberfil.sys"), t!("Windows hibernation file. Size only, never removed by togok")));
                files.push((root.join("pagefile.sys"), t!("Windows page file. Size only, never removed by togok")));
            }
            files.push((
                windows_dir().unwrap_or_else(|| PathBuf::from("C:/Windows")).join("SoftwareDistribution/Download"),
                t!("Windows Update cache. Suggested command: Dism.exe /Online /Cleanup-Image /StartComponentCleanup"),
            ));
        }
        #[cfg(target_os = "macos")]
        {
            files.push((PathBuf::from("/System/Volumes/VM"), t!("macOS sleep image and swap. Size only, never removed by togok")));
        }
        #[cfg(target_os = "linux")]
        {
            files.push((PathBuf::from("/var/log/journal"), t!("systemd journal. Suggested command: journalctl --vacuum-time=7d")));
        }
    }
    files
}

fn package_caches(cfg: &Config) -> Vec<(PathBuf, &'static str, &'static str)> {
    if !cfg.mac_pristine {
        return vec![];
    }
    #[cfg(target_os = "macos")]
    {
        vec![(cfg.home.join("Library/Caches/Homebrew"), "Homebrew cache", "brew cleanup")]
    }
    #[cfg(target_os = "linux")]
    {
        let mut out = Vec::new();
        if Path::new("/var/cache/apt/archives").is_dir() {
            out.push((PathBuf::from("/var/cache/apt/archives"), "APT package cache", "sudo apt-get clean"));
        }
        if Path::new("/var/cache/pacman/pkg").is_dir() {
            out.push((PathBuf::from("/var/cache/pacman/pkg"), "pacman package cache", "sudo paccache -r"));
        }
        if Path::new("/var/cache/dnf").is_dir() {
            out.push((PathBuf::from("/var/cache/dnf"), "DNF package cache", "sudo dnf clean all"));
        }
        out
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = cfg;
        vec![]
    }
}

fn allowed_roots(home: &Path, pristine: bool) -> Vec<PathBuf> {
    let mut roots = vec![
        user_temp(home, pristine),
        home.join("Downloads"),
        home.join(".Trash"),
        home.join("AppData/Local/Temp"),
        home.join("AppData/Local/CrashDumps"),
        home.join("AppData/Local/NVIDIA/DXCache"),
        home.join("AppData/Local/AMD/DxCache"),
        home.join("AppData/Local/Intel/ShaderCache"),
        home.join("AppData/Local/D3DSCache"),
        home.join("AppData/Local/Microsoft/Windows/Explorer"),
        home.join("AppData/Local/Google/Chrome/User Data"),
        home.join("AppData/Local/Microsoft/Edge/User Data"),
        home.join("AppData/Local/BraveSoftware/Brave-Browser/User Data"),
        home.join("AppData/Local/Mozilla/Firefox/Profiles"),
        home.join("AppData/Roaming/discord"),
        home.join("AppData/Roaming/Spotify"),
        home.join("AppData/Roaming/Slack"),
        home.join("AppData/Local/Microsoft/Teams"),
        home.join("Library/Caches"),
        home.join("Library/Logs"),
        home.join("Library/Developer/CoreSimulator/Caches"),
        home.join("Library/Containers/com.apple.mail/Data/Library/Mail Downloads"),
        home.join(".cache"),
        home.join(".local/share/Trash"),
    ];
    roots.extend(temp_roots(home, pristine));
    roots.extend(trash_roots(home));
    if pristine {
        #[cfg(windows)]
        if let Some(windows) = windows_dir() {
            roots.push(windows.join("Temp"));
            roots.push(windows.join("Minidump"));
            roots.push(windows.join("SoftwareDistribution/Download"));
            if let Some(drive) = windows.parent() {
                roots.push(drive.join("hiberfil.sys"));
                roots.push(drive.join("pagefile.sys"));
            }
        }
        if let Some(data) = program_data(home) {
            roots.push(data);
        }
        #[cfg(target_os = "macos")]
        {
            roots.push(PathBuf::from("/Library/Logs"));
            roots.push(PathBuf::from("/System/Volumes/VM"));
        }
        #[cfg(target_os = "linux")]
        {
            roots.extend(["/var/cache/apt/archives", "/var/cache/pacman/pkg", "/var/cache/dnf", "/var/log/journal"].map(PathBuf::from));
        }
    }
    roots
}
