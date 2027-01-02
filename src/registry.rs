//! Windows uninstall leftovers that live in the registry.

use crate::language::Text;
#[cfg(windows)]
mod catalog;
#[cfg(windows)]
pub(crate) use catalog::{Registration, RegistrySnapshot, local_path};
#[cfg(windows)]
pub(crate) use windows::snapshot;
#[cfg(windows)]
use std::sync::{Arc, Mutex, OnceLock};
#[cfg(windows)]
use crate::t;
use serde::{Deserialize, Serialize};
#[cfg(windows)]
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub hive: String,
    pub view: u32,
    pub path: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub value: String,
}

impl Entry {
    pub fn label(&self) -> String {
        if self.value.is_empty() {
            format!("{}\\{}", self.hive, self.path)
        } else {
            format!("{}\\{}\\{}", self.hive, self.path, self.value)
        }
    }
}

#[cfg(windows)]
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Saved {
    entry: Entry,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    data: Option<String>,
}

pub fn stash(session: &Path, keys: &[Entry]) -> Vec<(String, Text)> {
    #[cfg(windows)]
    {
        windows::stash(session, keys)
    }
    #[cfg(not(windows))]
    {
        let _ = (session, keys);
        vec![]
    }
}

pub fn restore(session: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        windows::restore(session)
    }
    #[cfg(not(windows))]
    {
        let _ = session;
        Ok(())
    }
}

pub fn present(entry: &Entry) -> bool {
    #[cfg(windows)]
    {
        windows::present(entry)
    }
    #[cfg(not(windows))]
    {
        let _ = entry;
        false
    }
}

pub fn folder(session: &Path) -> PathBuf {
    session.join("registry")
}

#[cfg(windows)]
fn snapshot_cache() -> &'static Mutex<Option<Arc<RegistrySnapshot>>> {
    static CACHE: OnceLock<Mutex<Option<Arc<RegistrySnapshot>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

#[cfg(windows)]
fn cached_snapshot() -> Arc<RegistrySnapshot> {
    let mut slot = snapshot_cache().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(snapshot) = slot.as_ref() {
        return snapshot.clone();
    }
    let snapshot = Arc::new(snapshot());
    *slot = Some(snapshot.clone());
    snapshot
}

#[cfg(windows)]
pub(crate) fn refresh_snapshot() {
    *snapshot_cache().lock().unwrap_or_else(|e| e.into_inner()) = None;
}

#[cfg(windows)]
pub fn owns_location(path: &Path) -> bool {
    cached_snapshot().owns_location(path)
}

#[cfg(not(windows))]
pub fn owns_location(_path: &Path) -> bool {
    false
}

#[cfg(windows)]
pub(crate) fn fold(path: &Path) -> String {
    let text = path.to_string_lossy().replace('/', "\\");
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
    text.trim_end_matches('\\').to_lowercase()
}

#[cfg(windows)]
fn command_path(text: &str) -> Option<PathBuf> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let raw = if let Some(rest) = text.strip_prefix('"') {
        rest.split('"').next().unwrap_or(rest)
    } else if let Some(end) = text.to_ascii_lowercase().find(".exe") {
        &text[..end + 4]
    } else {
        text.split(',').next().unwrap_or(text).trim()
    };
    let raw = raw.trim().trim_matches('"');
    (!raw.is_empty()).then(|| PathBuf::from(raw))
}

#[cfg(windows)]
mod windows {
    use super::*;
    use crate::sys;
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};

    const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;
    const HKEY_LOCAL_MACHINE: isize = 0x8000_0002u32 as i32 as isize;
    const KEY_READ: u32 = 0x20019;
    const KEY_WOW64_64KEY: u32 = 0x0100;
    const KEY_WOW64_32KEY: u32 = 0x0200;
    const REG_SZ: u32 = 1;
    const REG_EXPAND_SZ: u32 = 2;
    const ERROR_SUCCESS: i32 = 0;
    const ERROR_NO_MORE_ITEMS: i32 = 259;
    const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
    const APP_PATHS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths";
    const RUN: [&str; 2] = [
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run",
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce",
    ];

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegOpenKeyExW(key: isize, sub: *const u16, options: u32, access: u32, out: *mut isize) -> i32;
        fn RegEnumKeyExW(key: isize, index: u32, name: *mut u16, name_len: *mut u32, reserved: *mut u32, class: *mut u16, class_len: *mut u32, written: *mut u8) -> i32;
        fn RegEnumValueW(key: isize, index: u32, name: *mut u16, name_len: *mut u32, reserved: *mut u32, kind: *mut u32, data: *mut u8, data_len: *mut u32) -> i32;
        fn RegQueryValueExW(key: isize, name: *const u16, reserved: *mut u32, kind: *mut u32, data: *mut u8, data_len: *mut u32) -> i32;
        fn RegCloseKey(key: isize) -> i32;
        fn RegSetValueExW(key: isize, name: *const u16, reserved: u32, kind: u32, data: *const u8, data_len: u32) -> i32;
        fn RegCreateKeyExW(key: isize, sub: *const u16, reserved: u32, class: *mut u16, options: u32, access: u32, security: *mut u8, out: *mut isize, disposition: *mut u32) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn ExpandEnvironmentStringsW(src: *const u16, dst: *mut u16, size: u32) -> u32;
    }

    struct Key(isize);
    impl Drop for Key {
        fn drop(&mut self) {
            unsafe { RegCloseKey(self.0) };
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        std::ffi::OsStr::new(text).encode_wide().chain(Some(0)).collect()
    }

    fn hive_key(hive: &str) -> isize {
        if hive.eq_ignore_ascii_case("HKLM") { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER }
    }

    fn view_flag(view: u32) -> u32 {
        if view == 32 { KEY_WOW64_32KEY } else { KEY_WOW64_64KEY }
    }

    fn open(hive: &str, path: &str, view: u32) -> Option<Key> {
        let mut key = 0isize;
        let status = unsafe { RegOpenKeyExW(hive_key(hive), wide(path).as_ptr(), 0, KEY_READ | view_flag(view), &mut key) };
        (status == ERROR_SUCCESS).then_some(Key(key))
    }

    fn expand(text: &str) -> String {
        if !text.contains('%') {
            return text.to_string();
        }
        let src = wide(text);
        let mut dst = vec![0u16; 32768];
        let n = unsafe { ExpandEnvironmentStringsW(src.as_ptr(), dst.as_mut_ptr(), dst.len() as u32) };
        if n == 0 || n as usize > dst.len() {
            text.to_string()
        } else {
            OsString::from_wide(&dst[..n as usize - 1]).to_string_lossy().into_owned()
        }
    }

    fn query(key: &Key, name: Option<&str>) -> Option<String> {
        let name = name.map(wide);
        let ptr = name.as_ref().map_or(std::ptr::null(), |n| n.as_ptr());
        let mut kind = 0u32;
        let mut len = 0u32;
        let status = unsafe { RegQueryValueExW(key.0, ptr, std::ptr::null_mut(), &mut kind, std::ptr::null_mut(), &mut len) };
        if status != ERROR_SUCCESS || !matches!(kind, REG_SZ | REG_EXPAND_SZ) || len < 2 {
            return None;
        }
        let mut data = vec![0u8; len as usize];
        let status = unsafe { RegQueryValueExW(key.0, ptr, std::ptr::null_mut(), &mut kind, data.as_mut_ptr(), &mut len) };
        if status != ERROR_SUCCESS {
            return None;
        }
        let wide: Vec<u16> = data.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
        let text = OsString::from_wide(&wide).to_string_lossy().into_owned();
        Some(if kind == REG_EXPAND_SZ { expand(&text) } else { text })
    }

    fn subkeys(key: &Key) -> Vec<String> {
        let mut out = Vec::new();
        let mut index = 0u32;
        loop {
            let mut name = [0u16; 512];
            let mut len = name.len() as u32;
            let status = unsafe { RegEnumKeyExW(key.0, index, name.as_mut_ptr(), &mut len, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) };
            if status == ERROR_NO_MORE_ITEMS {
                break;
            }
            if status == ERROR_SUCCESS {
                out.push(OsString::from_wide(&name[..len as usize]).to_string_lossy().into_owned());
            }
            index += 1;
            if index > 20_000 {
                break;
            }
        }
        out
    }

    fn values(key: &Key) -> Vec<(String, String)> {
        let mut out = Vec::new();
        let mut index = 0u32;
        loop {
            let mut name = [0u16; 512];
            let mut name_len = name.len() as u32;
            let mut kind = 0u32;
            let mut data = vec![0u8; 8192];
            let mut data_len = data.len() as u32;
            let status = unsafe { RegEnumValueW(key.0, index, name.as_mut_ptr(), &mut name_len, std::ptr::null_mut(), &mut kind, data.as_mut_ptr(), &mut data_len) };
            if status == ERROR_NO_MORE_ITEMS {
                break;
            }
            if status == ERROR_SUCCESS && matches!(kind, REG_SZ | REG_EXPAND_SZ) {
                let label = OsString::from_wide(&name[..name_len as usize]).to_string_lossy().into_owned();
                let wide: Vec<u16> = data[..data_len as usize].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
                let mut text = OsString::from_wide(&wide).to_string_lossy().into_owned();
                if kind == REG_EXPAND_SZ {
                    text = expand(&text);
                }
                out.push((label, text));
            }
            index += 1;
            if index > 20_000 {
                break;
            }
        }
        out
    }

    fn dword(key: &Key, name: &str) -> Option<u32> {
        let (mut kind, mut len, mut value) = (0, 4, [0u8; 4]);
        let status = unsafe { RegQueryValueExW(key.0, wide(name).as_ptr(), std::ptr::null_mut(), &mut kind, value.as_mut_ptr(), &mut len) };
        (status == ERROR_SUCCESS && kind == 4 && len == 4).then(|| u32::from_le_bytes(value))
    }

    pub(crate) fn snapshot() -> RegistrySnapshot {
        let mut out = Vec::new();
        for (hive, view) in [("HKCU", 64), ("HKLM", 64), ("HKLM", 32)] {
            let Some(root) = open(hive, UNINSTALL, view) else { continue };
            for name in subkeys(&root) {
                let path = format!(r"{UNINSTALL}\{name}");
                let Some(key) = open(hive, &path, view) else { continue };
                let text = |name| query(&key, Some(name)).unwrap_or_default();
                let location = PathBuf::from(expand(&text("InstallLocation")).trim().trim_matches('"'));
                out.push(Registration {
                    keys: vec![Entry { hive: hive.into(), view, path, value: String::new() }],
                    display: text("DisplayName").trim().into(),
                    publisher: text("Publisher"), date: text("InstallDate"), version: text("DisplayVersion"),
                    estimated: dword(&key, "EstimatedSize").filter(|&n| n > 0).map(|n| u64::from(n) * 1024),
                    system: dword(&key, "SystemComponent") == Some(1) || text("SystemComponent").trim() == "1",
                    parent: query(&key, Some("ParentKeyName")).is_some(),
                    release: text("ReleaseType"),
                    location: local_path(&location).then_some(location),
                    icon: command_path(&expand(&text("DisplayIcon"))).filter(|p| local_path(p)),
                    uninstall: text("UninstallString"), quiet: text("QuietUninstallString"),
                    shared: false,
                });
            }
        }
        let mut related = app_paths();
        related.extend(run_values());
        RegistrySnapshot::build(out, related)
    }

    fn app_paths() -> Vec<(Entry, PathBuf)> {
        let mut out = Vec::new();
        for (hive, view) in [("HKCU", 64), ("HKLM", 64), ("HKLM", 32)] {
            let Some(root) = open(hive, APP_PATHS, view) else { continue };
            for name_key in subkeys(&root) {
                let path = format!(r"{APP_PATHS}\{name_key}");
                let Some(key) = open(hive, &path, view) else { continue };
                if let Some(target) = query(&key, None).and_then(|v| command_path(&v)) {
                    out.push((Entry { hive: hive.into(), view, path, value: String::new() }, target));
                }
            }
        }
        out
    }

    fn run_values() -> Vec<(Entry, PathBuf)> {
        let mut out = Vec::new();
        for hive in ["HKCU", "HKLM"] {
            for run in RUN {
                let Some(key) = open(hive, run, 64) else { continue };
                for (value, data) in values(&key) {
                    if !value.is_empty() && let Some(target) = command_path(&data) {
                        out.push((Entry { hive: hive.into(), view: 64, path: run.into(), value }, target));
                    }
                }
            }
        }
        out
    }

    fn reg() -> PathBuf {
        PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into())).join(r"System32\reg.exe")
    }

    fn run_reg(args: &[&str]) -> io::Result<()> {
        let output = sys::command(reg()).args(args).output()?;
        if output.status.success() {
            Ok(())
        } else {
            let err = String::from_utf8_lossy(&output.stderr);
            let out = String::from_utf8_lossy(&output.stdout);
            let text = [err.trim(), out.trim()].into_iter().find(|s| !s.is_empty()).unwrap_or("registry command failed");
            Err(io::Error::other(text.to_string()))
        }
    }

    fn key_arg(entry: &Entry) -> String {
        format!("{}\\{}", entry.hive, entry.path)
    }

    fn view_arg(view: u32) -> &'static str {
        if view == 32 { "/reg:32" } else { "/reg:64" }
    }

    pub fn present(entry: &Entry) -> bool {
        let Some(key) = open(&entry.hive, &entry.path, entry.view) else { return false };
        if entry.value.is_empty() {
            true
        } else {
            query(&key, Some(&entry.value)).is_some()
        }
    }

    pub fn stash(session: &Path, keys: &[Entry]) -> Vec<(String, Text)> {
        let mut skipped = Vec::new();
        if keys.is_empty() {
            return skipped;
        }
        let dir = folder(session);
        if fs::create_dir_all(&dir).is_err() {
            return keys.iter().map(|k| (k.label(), t!("Windows could not save this registry entry"))).collect();
        }
        let mut saved = read_saved(session);
        for entry in keys {
            if !present(entry) {
                continue;
            }
            let index = saved.len();
            let mut item = Saved { entry: entry.clone(), file: None, data: None };
            let ready = if entry.value.is_empty() {
                let file = format!("{index}.reg");
                let path = dir.join(&file);
                match run_reg(&["export", &key_arg(entry), &path.to_string_lossy(), "/y", view_arg(entry.view)]) {
                    Ok(()) => {
                        item.file = Some(file);
                        true
                    }
                    Err(_) => false,
                }
            } else if let Some(key) = open(&entry.hive, &entry.path, entry.view) {
                item.data = query(&key, Some(&entry.value));
                item.data.is_some()
            } else {
                false
            };
            if !ready {
                skipped.push((entry.label(), t!("Windows could not save this registry entry")));
                continue;
            }
            let deleted = if entry.value.is_empty() {
                run_reg(&["delete", &key_arg(entry), "/f", view_arg(entry.view)])
            } else {
                run_reg(&["delete", &key_arg(entry), "/v", &entry.value, "/f", view_arg(entry.view)])
            };
            if deleted.is_err() || present(entry) {
                skipped.push((entry.label(), t!("needs administrator")));
                continue;
            }
            saved.push(item);
        }
        let _ = fs::write(dir.join("index.json"), serde_json::to_vec_pretty(&saved).unwrap_or_default());
        skipped
    }

    fn read_saved(session: &Path) -> Vec<Saved> {
        fs::read(folder(session).join("index.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn restore(session: &Path) -> io::Result<()> {
        let dir = folder(session);
        if !dir.is_dir() {
            return Ok(());
        }
        for item in read_saved(session) {
            if present(&item.entry) {
                continue;
            }
            if let Some(file) = &item.file {
                run_reg(&["import", &dir.join(file).to_string_lossy()])?;
            } else if let Some(data) = &item.data {
                let mut key = 0isize;
                let status = unsafe {
                    RegCreateKeyExW(hive_key(&item.entry.hive), wide(&item.entry.path).as_ptr(), 0, std::ptr::null_mut(), 0, 0x20006 | view_flag(item.entry.view), std::ptr::null_mut(), &mut key, std::ptr::null_mut())
                };
                if status != ERROR_SUCCESS {
                    return Err(io::Error::other("registry key could not be restored"));
                }
                let wide_data = wide(data);
                let bytes = unsafe { std::slice::from_raw_parts(wide_data.as_ptr().cast::<u8>(), wide_data.len() * 2) };
                let set = unsafe { RegSetValueExW(key, wide(&item.entry.value).as_ptr(), 0, REG_SZ, bytes.as_ptr(), bytes.len() as u32) };
                unsafe { RegCloseKey(key) };
                if set != ERROR_SUCCESS {
                    return Err(io::Error::other("registry value could not be restored"));
                }
            }
        }
        Ok(())
    }
}
