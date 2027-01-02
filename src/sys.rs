//! Platform helpers so the rest of Togok can stay mostly OS-agnostic.

use std::fs::{self, Metadata, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

pub fn home_dir() -> Result<PathBuf, String> {
    for key in ["HOME", "USERPROFILE"] {
        if let Some(raw) = std::env::var_os(key)
            && let Some(path) = normalize_home(raw)
        {
            return Ok(path);
        }
    }
    #[cfg(windows)]
    if let (Some(drive), Some(path)) = (std::env::var_os("HOMEDRIVE"), std::env::var_os("HOMEPATH")) {
        let joined = PathBuf::from(drive).join(path);
        if joined.is_absolute() {
            return Ok(joined);
        }
    }
    Err("HOME is not set".into())
}

fn normalize_home(raw: std::ffi::OsString) -> Option<PathBuf> {
    let path = PathBuf::from(&raw);
    if path.is_absolute() {
        return Some(path);
    }
    #[cfg(windows)]
    {
        let text = raw.to_string_lossy();
        let bytes = text.as_bytes();
        if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && (bytes[2] == b'/' || bytes[2] == b'\\') {
            let drive = (bytes[1] as char).to_ascii_uppercase();
            let rest = text[3..].replace('/', "\\");
            return Some(PathBuf::from(format!("{drive}:\\{rest}")));
        }
    }
    None
}

pub fn for_git(path: &Path) -> String {
    slash(path)
}

pub fn slash(path: &Path) -> String {
    strip_verbatim(path.to_path_buf()).to_string_lossy().replace('\\', "/")
}

pub fn strip_verbatim(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        let text = path.to_string_lossy();
        if let Some(rest) = text.strip_prefix(r"\\?\") {
            if let Some(unc) = rest.strip_prefix(r"UNC\") {
                return PathBuf::from(format!(r"\\{unc}"));
            }
            return PathBuf::from(rest);
        }
    }
    path
}

pub fn mtime(meta: &Metadata) -> i64 {
    meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64)
}

pub fn atime(meta: &Metadata) -> i64 {
    meta.accessed().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or_else(|| mtime(meta), |d| d.as_secs() as i64)
}

pub fn hide_console() {
    #[cfg(all(windows, not(test)))]
    windows::hide_console();
}

pub fn command(program: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    let mut cmd = std::process::Command::new(program);
    no_window(&mut cmd);
    cmd
}

pub fn no_window(cmd: &mut std::process::Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

pub fn show_app_icon() {
    #[cfg(all(target_os = "macos", not(test)))]
    {
        let png: &[u8] = if crate::channel::PRODUCTION {
            include_bytes!("../docs/images/icon.png")
        } else {
            include_bytes!("../docs/images/icon-dev.png")
        };
        unsafe extern "C" {
            fn togok_set_dock_icon(bytes: *const u8, len: usize);
        }
        // SAFETY: the bytes stay alive for the call, and AppKit copies them into an NSImage.
        unsafe { togok_set_dock_icon(png.as_ptr(), png.len()) };
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    linux_desktop_icon();
}

#[cfg(all(unix, not(target_os = "macos")))]
fn linux_desktop_icon() {
    let Ok(home) = home_dir() else { return };
    let Ok(exe) = std::env::current_exe() else { return };
    let png: &[u8] = if crate::channel::PRODUCTION {
        include_bytes!("../docs/images/icon.png")
    } else {
        include_bytes!("../docs/images/icon-dev.png")
    };
    let id = crate::channel::BUNDLE_ID;
    let icon = home.join(".local/share/icons").join(format!("{id}.png"));
    let desktop = home.join(".local/share/applications").join(format!("{id}.desktop"));
    let exec = exe.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"");
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName={}\nExec=\"{exec}\" --ui\nIcon={}\nStartupWMClass={id}\nTerminal=false\nCategories=Utility;\n",
        crate::channel::NAME,
        icon.display(),
    );
    let _ = fs::create_dir_all(icon.parent().unwrap());
    let _ = fs::create_dir_all(desktop.parent().unwrap());
    if fs::read(&icon).ok().as_deref() != Some(png) {
        let _ = fs::write(&icon, png);
    }
    if fs::read_to_string(&desktop).ok().as_deref() != Some(entry.as_str()) {
        let _ = fs::write(&desktop, entry);
    }
}

pub fn os_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else if cfg!(target_os = "linux") {
        "Linux"
    } else {
        std::env::consts::OS
    }
}

pub fn app_move_blocked() -> crate::language::Text {
    #[cfg(windows)]
    {
        if privileged() {
            crate::t!("blocked by Windows; close the app, then try again")
        } else {
            crate::t!("blocked by Windows; close the app and run {0} as administrator, then try again", crate::channel::NAME)
        }
    }
    #[cfg(target_os = "macos")]
    {
        crate::t!("blocked by macOS; allow {0} in System Settings > Privacy & Security > App Management, then try again", crate::channel::NAME)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        crate::t!("blocked by Linux; check that you can write to the app folder, then try again")
    }
}

pub fn protected_app_data() -> crate::language::Text {
    #[cfg(windows)]
    {
        crate::t!("protected by Windows; close the app, then try again")
    }
    #[cfg(target_os = "macos")]
    {
        crate::t!("protected by macOS; delete it yourself in Finder")
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        crate::t!("protected by Linux; close the app or remove it in your file manager")
    }
}

pub fn locked_app_data() -> crate::language::Text {
    #[cfg(windows)]
    {
        crate::t!("protected by Windows; remove it in Explorer")
    }
    #[cfg(target_os = "macos")]
    {
        crate::t!("protected by macOS; remove it in Finder")
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        crate::t!("protected by Linux; remove it in your file manager")
    }
}

pub fn mtime_nsec(meta: &Metadata) -> i64 {
    meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.subsec_nanos() as i64)
}

pub fn ctime(meta: &Metadata) -> i64 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        meta.ctime()
    }
    #[cfg(not(unix))]
    {
        meta.created().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or_else(|| mtime(meta), |d| d.as_secs() as i64)
    }
}

pub fn ctime_nsec(meta: &Metadata) -> i64 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        meta.ctime_nsec()
    }
    #[cfg(not(unix))]
    {
        meta.created().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or_else(|| mtime_nsec(meta), |d| d.subsec_nanos() as i64)
    }
}

pub fn allocated(path: &Path, meta: &Metadata) -> u64 {
    #[cfg(unix)]
    {
        let _ = path;
        use std::os::unix::fs::MetadataExt;
        meta.blocks().saturating_mul(512)
    }
    #[cfg(windows)]
    {
        windows::allocated(path, meta)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = path;
        meta.len()
    }
}

pub fn device(path: &Path, meta: &Metadata) -> u64 {
    #[cfg(unix)]
    {
        let _ = path;
        use std::os::unix::fs::MetadataExt;
        meta.dev()
    }
    #[cfg(windows)]
    {
        let _ = meta;
        windows::file_id(path).map(|id| id.0).unwrap_or(0)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (path, meta);
        0
    }
}

pub fn inode(path: &Path, meta: &Metadata) -> u64 {
    #[cfg(unix)]
    {
        let _ = path;
        use std::os::unix::fs::MetadataExt;
        meta.ino()
    }
    #[cfg(windows)]
    {
        let _ = meta;
        windows::file_id(path).map(|id| id.1).unwrap_or(0)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (path, meta);
        0
    }
}

pub fn nlink(path: &Path, meta: &Metadata) -> u64 {
    #[cfg(unix)]
    {
        let _ = path;
        use std::os::unix::fs::MetadataExt;
        meta.nlink()
    }
    #[cfg(windows)]
    {
        let _ = meta;
        windows::file_id(path).map(|id| id.2).unwrap_or(1)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (path, meta);
        1
    }
}

pub fn owned_by_me(path: &Path, meta: &Metadata) -> bool {
    #[cfg(unix)]
    {
        let _ = path;
        use std::os::unix::fs::MetadataExt;
        meta.uid() == unsafe { libc::getuid() }
    }
    #[cfg(not(unix))]
    {
        let _ = (path, meta);
        true
    }
}

pub fn privileged() -> bool {
    #[cfg(unix)]
    {
        unsafe { libc::geteuid() == 0 }
    }
    #[cfg(windows)]
    {
        windows::elevated()
    }
    #[cfg(not(any(unix, windows)))]
    {
        false
    }
}

pub fn uninstall_needs_privilege(path: &Path) -> bool {
    if privileged() {
        return false;
    }
    #[cfg(windows)]
    {
        ["ProgramFiles", "ProgramFiles(x86)"].into_iter().filter_map(std::env::var_os).any(|root| under(path, Path::new(&root)))
    }
    #[cfg(not(windows))]
    {
        fs::symlink_metadata(path).ok().is_some_and(|meta| !owned_by_me(path, &meta))
    }
}

pub fn stash_needs_privilege(path: &Path) -> bool {
    cfg!(windows) && !privileged() && path.exists() && !can_delete_tree(path)
}

pub fn adopt_stash(path: &Path) {
    #[cfg(windows)]
    if path.exists() {
        let _ = command("icacls").arg(path).args(["/reset", "/T", "/C", "/Q"]).status();
    }
    #[cfg(not(windows))]
    {
        let _ = path;
    }
}

fn can_delete_tree(path: &Path) -> bool {
    #[cfg(windows)]
    {
        if !windows::can_delete(path) {
            return false;
        }
        let Ok(meta) = fs::symlink_metadata(path) else { return false };
        if meta.is_dir() && !meta.file_type().is_symlink() {
            let Ok(entries) = fs::read_dir(path) else { return false };
            return entries.flatten().all(|entry| can_delete_tree(&entry.path()));
        }
        true
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        true
    }
}

pub fn elevate_job_path(home: &Path) -> PathBuf {
    home.join(crate::channel::DATA_DIR).join("elevate-job.json")
}

pub fn elevate_result_path(home: &Path) -> PathBuf {
    home.join(crate::channel::DATA_DIR).join("elevate-result.json")
}

pub fn run_elevated_job() -> Result<(), String> {
    #[cfg(windows)]
    {
        windows::run_elevated_job()
    }
    #[cfg(not(windows))]
    {
        Err("administrator uninstall is only used on Windows".into())
    }
}

fn under(path: &Path, root: &Path) -> bool {
    let small = |p: &Path| p.to_string_lossy().replace('\\', "/").to_lowercase().trim_end_matches('/').to_string();
    let (child, parent) = (small(path), small(root));
    child == parent || child.starts_with(&format!("{parent}/"))
}

pub fn ignore_sigpipe() {
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
}

pub fn disk(path: &Path) -> (u64, u64) {
    #[cfg(unix)]
    {
        let Ok(c) = std::ffi::CString::new(path.to_string_lossy().as_bytes()) else { return (0, 0) };
        let mut s: libc::statfs = unsafe { std::mem::zeroed() };
        if unsafe { libc::statfs(c.as_ptr(), &mut s) } != 0 {
            return (0, 0);
        }
        (s.f_blocks * s.f_bsize as u64, s.f_bavail * s.f_bsize as u64)
    }
    #[cfg(windows)]
    {
        windows::disk(path)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = path;
        (0, 0)
    }
}

pub fn rename_exclusive(from: &Path, to: &Path) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::ffi::OsStrExt;
        let from = std::ffi::CString::new(from.as_os_str().as_bytes())?;
        let to = std::ffi::CString::new(to.as_os_str().as_bytes())?;
        let result = unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) };
        if result == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if to.exists() {
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, "destination exists"));
        }
        fs::rename(from, to)
    }
    #[cfg(windows)]
    {
        windows::rename_exclusive(from, to)
    }
    #[cfg(not(any(unix, windows)))]
    {
        fs::rename(from, to)
    }
}

pub fn create_private_dir(path: &Path, recursive: bool) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        let mut builder = fs::DirBuilder::new();
        builder.recursive(recursive).mode(0o700);
        builder.create(path)
    }
    #[cfg(not(unix))]
    {
        if recursive { fs::create_dir_all(path) } else { fs::create_dir(path) }
    }
}

pub fn open_private_append(path: &Path) -> io::Result<fs::File> {
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

pub fn open_private_new(path: &Path) -> io::Result<fs::File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

pub fn make_tree_writable(path: &Path) {
    let open = |folder: &Path| {
        if let Ok(meta) = fs::symlink_metadata(folder)
            && meta.is_dir()
        {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(folder, fs::Permissions::from_mode(meta.permissions().mode() | 0o700));
            }
            #[cfg(not(unix))]
            {
                let mut permissions = meta.permissions();
                permissions.set_readonly(false);
                let _ = fs::set_permissions(folder, permissions);
            }
        }
        #[cfg(not(unix))]
        if let Ok(meta) = fs::symlink_metadata(folder)
            && meta.is_file()
        {
            let mut permissions = meta.permissions();
            permissions.set_readonly(false);
            let _ = fs::set_permissions(folder, permissions);
        }
    };
    open(path);
    crate::util::walk(path, |root, dirs, files| {
        dirs.iter().for_each(|d| open(&root.join(d)));
        #[cfg(not(unix))]
        files.iter().for_each(|f| open(&root.join(f)));
        #[cfg(unix)]
        let _ = files;
        dirs
    });
}

pub fn sparse_file(path: &Path, len: u64) -> io::Result<()> {
    let file = fs::File::create(path)?;
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        const FSCTL_SET_SPARSE: u32 = 0x0009_00C4;
        let mut returned = 0u32;
        let ok = unsafe {
            windows::DeviceIoControl(file.as_raw_handle() as isize, FSCTL_SET_SPARSE, std::ptr::null_mut(), 0, std::ptr::null_mut(), 0, &mut returned, std::ptr::null_mut())
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    file.set_len(len)
}

pub fn is_command(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|meta| {
        if !meta.is_file() {
            return false;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            meta.permissions().mode() & 0o111 != 0
        }
        #[cfg(not(unix))]
        {
            true
        }
    })
}

pub fn writable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        std::ffi::CString::new(path.as_os_str().as_bytes()).is_ok_and(|c| unsafe { libc::access(c.as_ptr(), libc::W_OK) } == 0)
    }
    #[cfg(not(unix))]
    {
        fs::metadata(path).map(|m| !m.permissions().readonly()).unwrap_or(false) || path.is_dir() && fs::OpenOptions::new().write(true).open(path.join(".togok-write-test")).map(|f| {
            drop(f);
            let _ = fs::remove_file(path.join(".togok-write-test"));
            true
        }).unwrap_or(false)
    }
}

pub fn symlink(src: &Path, dst: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(src, dst)
    }
    #[cfg(windows)]
    {
        let outcome = if src.is_file() {
            std::os::windows::fs::symlink_file(src, dst)
        } else {
            std::os::windows::fs::symlink_dir(src, dst)
        };
        if outcome.is_ok() {
            return outcome;
        }
        if src.is_file() {
            return outcome;
        }
        let dst = strip_verbatim(dst.to_path_buf());
        let src = strip_verbatim(src.to_path_buf());
        let dst_text = dst.to_string_lossy().replace('/', "\\");
        let src_text = src.to_string_lossy().replace('/', "\\");
        let status = command("cmd")
            .args(["/D", "/C", "mklink", "/J", &dst_text, &src_text])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()?;
        if status.success() || dst.exists() { Ok(()) } else { outcome }
    }
}

pub fn volumes() -> Vec<crate::explorer::Volume> {
    #[cfg(target_os = "macos")]
    {
        macos_volumes()
    }
    #[cfg(windows)]
    {
        windows::volumes()
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let path = PathBuf::from("/");
        let (total, available) = disk(&path);
        vec![crate::explorer::Volume { name: crate::t!("Startup Disk").to_string(), path, internal: None, total, available }]
    }
}

#[cfg(target_os = "macos")]
fn macos_volumes() -> Vec<crate::explorer::Volume> {
    use std::ffi::{CStr, c_char, c_int, c_void};
    use std::os::unix::ffi::OsStrExt;
    type Add = extern "C" fn(*mut c_void, *const c_char, *const c_char, c_int);
    unsafe extern "C" {
        fn togok_volumes(context: *mut c_void, add: Add);
    }
    extern "C" fn add(context: *mut c_void, path: *const c_char, name: *const c_char, internal: c_int) {
        if path.is_null() || name.is_null() {
            return;
        }
        let (list, path, name) =
            unsafe { (&mut *context.cast::<Vec<crate::explorer::Volume>>(), CStr::from_ptr(path), CStr::from_ptr(name)) };
        let path = PathBuf::from(std::ffi::OsStr::from_bytes(path.to_bytes()));
        let (total, available) = disk(&path);
        list.push(crate::explorer::Volume {
            name: name.to_string_lossy().into_owned(),
            path,
            internal: (internal >= 0).then_some(internal != 0),
            total,
            available,
        });
    }
    let mut list = Vec::<crate::explorer::Volume>::new();
    unsafe { togok_volumes((&mut list as *mut Vec<crate::explorer::Volume>).cast(), add) };
    if !list.iter().any(|v| v.path == Path::new("/")) {
        let path = PathBuf::from("/");
        let (total, available) = disk(&path);
        list.push(crate::explorer::Volume { name: crate::t!("Startup Disk").to_string(), path, internal: None, total, available });
    }
    list.sort_by_key(|v| (v.path.as_os_str() != "/", v.internal != Some(true), v.name.to_lowercase()));
    list
}

pub fn preview_file(path: &Path) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("/usr/bin/qlmanage").arg("-p").arg(path).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status()?;
        Ok(())
    }
    #[cfg(windows)]
    {
        command("cmd").args(["/C", "start", "", &path.to_string_lossy()]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status()?;
        Ok(())
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        std::process::Command::new("xdg-open").arg(path).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status()?;
        Ok(())
    }
}

pub fn open_text(path: &Path) -> bool {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("/usr/bin/open").arg("-t").arg(path).status().is_ok_and(|s| s.success())
    }
    #[cfg(windows)]
    {
        command("cmd").args(["/C", "start", "", &path.to_string_lossy()]).status().is_ok_and(|s| s.success())
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        std::process::Command::new("xdg-open").arg(path).status().is_ok_and(|s| s.success())
    }
}

pub fn file_manager_name() -> &'static str {
    if cfg!(windows) {
        "Explorer"
    } else if cfg!(target_os = "macos") {
        "Finder"
    } else {
        "Files"
    }
}

#[cfg(windows)]
pub fn restore_window() {
    windows::restore_window()
}

pub fn null_device() -> &'static str {
    if cfg!(windows) { "NUL" } else { "/dev/null" }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::os::windows::fs::MetadataExt;

    const INVALID_HANDLE: isize = -1;
    const FILE_SHARE_ALL: u32 = 0x0000_0007;
    const OPEN_EXISTING: u32 = 3;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const FILE_READ_ATTRIBUTES: u32 = 0x0080;
    const DRIVE_FIXED: u32 = 3;
    const DRIVE_REMOVABLE: u32 = 2;
    const TOKEN_QUERY: u32 = 0x0008;
    const TOKEN_ELEVATION: u32 = 20;

    #[repr(C)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    #[repr(C)]
    struct ByHandleFileInformation {
        attributes: u32,
        creation: FileTime,
        access: FileTime,
        write: FileTime,
        volume: u32,
        size_high: u32,
        size_low: u32,
        links: u32,
        index_high: u32,
        index_low: u32,
    }

    #[repr(C)]
    struct TokenElevation {
        token_is_elevated: u32,
    }

    #[repr(C)]
    struct ProcessEntry32W {
        size: u32,
        usage: u32,
        process_id: u32,
        default_heap: usize,
        module_id: u32,
        threads: u32,
        parent: u32,
        pri_class: i32,
        flags: u32,
        exe: [u16; 260],
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(path: *const u16, free_available: *mut u64, total: *mut u64, free_total: *mut u64) -> i32;
        fn GetCompressedFileSizeW(path: *const u16, high: *mut u32) -> u32;
        fn CreateFileW(name: *const u16, access: u32, share: u32, security: *mut u8, disposition: u32, flags: u32, template: isize) -> isize;
        fn GetFileInformationByHandle(handle: isize, info: *mut ByHandleFileInformation) -> i32;
        fn CloseHandle(handle: isize) -> i32;
        fn WaitForSingleObject(handle: isize, millis: u32) -> u32;
        fn GetExitCodeProcess(handle: isize, code: *mut u32) -> i32;
        fn GetLastError() -> u32;
        fn MoveFileW(from: *const u16, to: *const u16) -> i32;
        fn GetLogicalDriveStringsW(len: u32, buffer: *mut u16) -> u32;
        fn GetDriveTypeW(root: *const u16) -> u32;
        fn GetVolumeInformationW(root: *const u16, name: *mut u16, name_len: u32, serial: *mut u32, max_component: *mut u32, flags: *mut u32, fs: *mut u16, fs_len: u32) -> i32;
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> isize;
        fn Process32FirstW(snapshot: isize, entry: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(snapshot: isize, entry: *mut ProcessEntry32W) -> i32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
        fn QueryFullProcessImageNameW(process: isize, flags: u32, name: *mut u16, size: *mut u32) -> i32;
        fn GetCurrentProcess() -> isize;
        #[cfg_attr(test, allow(dead_code))]
        fn FreeConsole() -> i32;
        fn DuplicateHandle(source_process: isize, source: isize, target_process: isize, target: *mut isize, access: u32, inherit: i32, options: u32) -> i32;
        fn GetFileType(handle: isize) -> u32;
        fn GetFinalPathNameByHandleW(handle: isize, path: *mut u16, len: u32, flags: u32) -> u32;
        fn ReadProcessMemory(process: isize, address: *const u8, buffer: *mut u8, size: usize, read: *mut usize) -> i32;
        pub fn DeviceIoControl(handle: isize, code: u32, in_buf: *mut u8, in_len: u32, out_buf: *mut u8, out_len: u32, returned: *mut u32, overlapped: *mut u8) -> i32;
    }

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtQueryInformationProcess(process: isize, class: u32, info: *mut u8, len: u32, needed: *mut u32) -> i32;
        fn NtQuerySystemInformation(class: u32, info: *mut u8, len: u32, needed: *mut u32) -> i32;
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn OpenProcessToken(process: isize, access: u32, token: *mut isize) -> i32;
        fn GetTokenInformation(token: isize, class: u32, info: *mut u8, len: u32, needed: *mut u32) -> i32;
    }

    fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str().encode_wide().chain(Some(0)).collect()
    }

    pub fn disk(path: &Path) -> (u64, u64) {
        let mut available = 0u64;
        let mut total = 0u64;
        let mut free = 0u64;
        let wide = wide(path);
        if unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut available, &mut total, &mut free) } == 0 {
            return (0, 0);
        }
        (total, available)
    }

    pub fn allocated(path: &Path, meta: &Metadata) -> u64 {
        if meta.is_dir() {
            return 0;
        }
        let wide = wide(path);
        let mut high = 0u32;
        let low = unsafe { GetCompressedFileSizeW(wide.as_ptr(), &mut high) };
        if low == u32::MAX && std::io::Error::last_os_error().raw_os_error() != Some(0) {
            return meta.file_size();
        }
        ((high as u64) << 32) | low as u64
    }

    pub fn file_id(path: &Path) -> Option<(u64, u64, u64)> {
        let wide = wide(path);
        let handle = unsafe {
            CreateFileW(
                wide.as_ptr(),
                FILE_READ_ATTRIBUTES,
                FILE_SHARE_ALL,
                std::ptr::null_mut(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                0,
            )
        };
        if handle == 0 || handle == INVALID_HANDLE {
            return None;
        }
        let mut info = unsafe { std::mem::zeroed::<ByHandleFileInformation>() };
        let ok = unsafe { GetFileInformationByHandle(handle, &mut info) };
        unsafe { CloseHandle(handle) };
        (ok != 0).then_some((info.volume as u64, ((info.index_high as u64) << 32) | info.index_low as u64, info.links as u64))
    }

    pub fn rename_exclusive(from: &Path, to: &Path) -> io::Result<()> {
        let from = wide(from);
        let to_w = wide(to);
        if unsafe { MoveFileW(from.as_ptr(), to_w.as_ptr()) } != 0 {
            return Ok(());
        }
        let err = io::Error::last_os_error();
        if to.exists() {
            Err(io::Error::new(io::ErrorKind::AlreadyExists, err))
        } else {
            Err(err)
        }
    }

    pub fn can_delete(path: &Path) -> bool {
        const DELETE: u32 = 0x0001_0000;
        let wide = wide(path);
        let handle = unsafe {
            CreateFileW(
                wide.as_ptr(),
                DELETE,
                FILE_SHARE_ALL,
                std::ptr::null_mut(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                0,
            )
        };
        if handle == INVALID_HANDLE {
            return false;
        }
        unsafe { CloseHandle(handle) };
        true
    }

    pub fn elevated() -> bool {
        let mut token = 0isize;
        if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
            return false;
        }
        let mut elevation = TokenElevation { token_is_elevated: 0 };
        let mut needed = 0u32;
        let ok = unsafe {
            GetTokenInformation(token, TOKEN_ELEVATION, (&mut elevation as *mut TokenElevation).cast(), std::mem::size_of::<TokenElevation>() as u32, &mut needed)
        };
        unsafe { CloseHandle(token) };
        ok != 0 && elevation.token_is_elevated != 0
    }

    pub fn volumes() -> Vec<crate::explorer::Volume> {
        let mut buffer = vec![0u16; 256];
        let len = unsafe { GetLogicalDriveStringsW(buffer.len() as u32, buffer.as_mut_ptr()) };
        if len == 0 {
            return vec![];
        }
        buffer.truncate(len as usize);
        let mut list = Vec::new();
        for root in buffer.split(|c| *c == 0).filter(|s| !s.is_empty()) {
            let mut wide = root.to_vec();
            wide.push(0);
            let kind = unsafe { GetDriveTypeW(wide.as_ptr()) };
            if kind != DRIVE_FIXED && kind != DRIVE_REMOVABLE {
                continue;
            }
            let path = PathBuf::from(std::ffi::OsString::from_wide(root));
            let (total, available) = disk(&path);
            if total == 0 {
                continue;
            }
            let mut name = vec![0u16; 261];
            let mut serial = 0u32;
            let mut max_component = 0u32;
            let mut flags = 0u32;
            let mut fs_name = vec![0u16; 261];
            let label = if unsafe { GetVolumeInformationW(wide.as_ptr(), name.as_mut_ptr(), name.len() as u32, &mut serial, &mut max_component, &mut flags, fs_name.as_mut_ptr(), fs_name.len() as u32) } != 0 {
                let end = name.iter().position(|c| *c == 0).unwrap_or(name.len());
                String::from_utf16_lossy(&name[..end])
            } else {
                String::new()
            };
            let letter = path.to_string_lossy().trim_end_matches(['\\', '/']).to_string();
            let name = if label.is_empty() { letter.clone() } else { format!("{label} ({letter})") };
            list.push(crate::explorer::Volume {
                name,
                path,
                internal: Some(kind == DRIVE_FIXED),
                total,
                available,
            });
        }
        list.sort_by_key(|v| (v.internal != Some(true), v.name.to_lowercase()));
        list
    }

    fn image_name(pid: u32) -> Option<PathBuf> {
        const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if handle == 0 || handle == INVALID_HANDLE {
            return None;
        }
        let mut buffer = vec![0u16; 1024];
        let mut size = buffer.len() as u32;
        let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buffer.as_mut_ptr(), &mut size) };
        unsafe { CloseHandle(handle) };
        (ok != 0).then(|| PathBuf::from(std::ffi::OsString::from_wide(&buffer[..size as usize])))
    }

    pub fn processes() -> Vec<(u32, PathBuf)> {
        const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snapshot == 0 || snapshot == INVALID_HANDLE {
            return vec![];
        }
        let mut entry = ProcessEntry32W {
            size: std::mem::size_of::<ProcessEntry32W>() as u32,
            usage: 0,
            process_id: 0,
            default_heap: 0,
            module_id: 0,
            threads: 0,
            parent: 0,
            pri_class: 0,
            flags: 0,
            exe: [0; 260],
        };
        let mut out = Vec::new();
        let mut ok = unsafe { Process32FirstW(snapshot, &mut entry) };
        while ok != 0 {
            let path = image_name(entry.process_id).unwrap_or_else(|| {
                let end = entry.exe.iter().position(|c| *c == 0).unwrap_or(entry.exe.len());
                PathBuf::from(std::ffi::OsString::from_wide(&entry.exe[..end]))
            });
            out.push((entry.process_id, path));
            ok = unsafe { Process32NextW(snapshot, &mut entry) };
        }
        unsafe { CloseHandle(snapshot) };
        out
    }

    pub fn quit_matching(pattern: &str) {
        for (pid, path) in processes() {
            if path.to_string_lossy().contains(pattern) {
                let _ = super::command("taskkill").args(["/PID", &pid.to_string()]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
            }
        }
    }

    fn command_paths(command: &str) -> Vec<PathBuf> {
        let mut out = Vec::new();
        let mut rest = command;
        while !rest.is_empty() {
            rest = rest.trim_start();
            if rest.is_empty() {
                break;
            }
            if let Some(quoted) = rest.strip_prefix('"') {
                if let Some(end) = quoted.find('"') {
                    out.push(PathBuf::from(&quoted[..end]));
                    rest = &quoted[end + 1..];
                    continue;
                }
            }
            let (token, next) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            out.push(PathBuf::from(token));
            rest = next;
        }
        out
    }

    fn process_label(pid: u32, path: &Path) -> String {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "process".into());
        format!("{name} (PID {pid})")
    }

    fn command_line(pid: u32) -> Option<String> {
        const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if handle == 0 || handle == INVALID_HANDLE {
            return None;
        }
        let mut needed = 0u32;
        unsafe { NtQueryInformationProcess(handle, 60, std::ptr::null_mut(), 0, &mut needed) };
        if needed == 0 {
            unsafe { CloseHandle(handle) };
            return None;
        }
        let mut buffer = vec![0u8; needed as usize];
        let status = unsafe { NtQueryInformationProcess(handle, 60, buffer.as_mut_ptr(), needed, &mut needed) };
        unsafe { CloseHandle(handle) };
        if status != 0 || buffer.len() < 16 {
            return None;
        }
        let length = u16::from_le_bytes(buffer[0..2].try_into().ok()?) as usize;
        let pointer = usize::from_le_bytes(buffer[8..16].try_into().ok()?);
        if length == 0 || pointer == 0 {
            return None;
        }
        let start = pointer.saturating_sub(buffer.as_ptr() as usize);
        if start + length > buffer.len() {
            return None;
        }
        let wide = unsafe { std::slice::from_raw_parts(buffer[start..].as_ptr() as *const u16, length / 2) };
        Some(String::from_utf16_lossy(wide))
    }

    #[repr(C)]
    struct ProcessBasicInformation {
        exit_status: isize,
        peb: usize,
        affinity: usize,
        priority: isize,
        pid: usize,
        parent: usize,
    }

    #[repr(C)]
    struct UnicodeString {
        length: u16,
        maximum: u16,
        buffer: usize,
    }

    fn read_mem<T>(handle: isize, address: usize, value: &mut T) -> bool {
        let mut read = 0usize;
        unsafe { ReadProcessMemory(handle, address as *const u8, (value as *mut T).cast(), std::mem::size_of::<T>(), &mut read) != 0 && read == std::mem::size_of::<T>() }
    }

    fn current_directory(pid: u32) -> Option<PathBuf> {
        const PROCESS_QUERY_INFORMATION: u32 = 0x0400;
        const PROCESS_VM_READ: u32 = 0x0010;
        let handle = unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, pid) };
        if handle == 0 || handle == INVALID_HANDLE {
            return None;
        }
        let mut info = ProcessBasicInformation { exit_status: 0, peb: 0, affinity: 0, priority: 0, pid: 0, parent: 0 };
        let status = unsafe { NtQueryInformationProcess(handle, 0, (&mut info as *mut ProcessBasicInformation).cast(), std::mem::size_of::<ProcessBasicInformation>() as u32, std::ptr::null_mut()) };
        let mut params = 0usize;
        let mut dos = UnicodeString { length: 0, maximum: 0, buffer: 0 };
        let ok = status == 0
            && info.peb != 0
            && read_mem(handle, info.peb + 0x20, &mut params)
            && params != 0
            && read_mem(handle, params + 0x38, &mut dos)
            && dos.length > 0
            && dos.buffer != 0;
        if !ok {
            unsafe { CloseHandle(handle) };
            return None;
        }
        let mut wide = vec![0u16; (dos.length as usize) / 2];
        let mut read = 0usize;
        let copied = unsafe { ReadProcessMemory(handle, dos.buffer as *const u8, wide.as_mut_ptr().cast(), dos.length as usize, &mut read) };
        unsafe { CloseHandle(handle) };
        (copied != 0).then(|| {
            let text = String::from_utf16_lossy(&wide);
            PathBuf::from(text.trim_end_matches(['\\', '/', '\0']))
        })
    }

    #[allow(dead_code)]
    fn handle_table() -> Option<(Vec<u8>, usize)> {
        const STATUS_INFO_LENGTH_MISMATCH: i32 = -1073741820;
        let mut needed = 0u32;
        let mut buffer = vec![0u8; 1 << 20];
        loop {
            let status = unsafe { NtQuerySystemInformation(64, buffer.as_mut_ptr(), buffer.len() as u32, &mut needed) };
            if status == 0 {
                break;
            }
            if status != STATUS_INFO_LENGTH_MISMATCH || needed as usize <= buffer.len() {
                return None;
            }
            buffer.resize(needed as usize + 65536, 0);
        }
        if buffer.len() < 16 {
            return None;
        }
        let count = usize::from_le_bytes(buffer[0..8].try_into().ok()?);
        Some((buffer, count))
    }

    #[allow(dead_code)]
    fn file_type_index() -> Option<u16> {
        use std::os::windows::io::AsRawHandle;
        let path = std::env::temp_dir().join(format!("togok-handle-{}", std::process::id()));
        let file = fs::File::create(&path).ok()?;
        let raw = file.as_raw_handle() as usize;
        let (buffer, count) = handle_table()?;
        let me = std::process::id();
        let mut found = None;
        for i in 0..count {
            let offset = 16 + i * 40;
            if offset + 40 > buffer.len() {
                break;
            }
            let pid = usize::from_le_bytes(buffer[offset + 8..offset + 16].try_into().ok()?) as u32;
            let value = usize::from_le_bytes(buffer[offset + 16..offset + 24].try_into().ok()?);
            if pid == me && value == raw {
                found = Some(u16::from_le_bytes(buffer[offset + 30..offset + 32].try_into().ok()?));
                break;
            }
        }
        drop(file);
        let _ = fs::remove_file(path);
        found
    }

    #[allow(dead_code)]
    fn open_files() -> Vec<(u32, PathBuf)> {
        let Some(file_type) = file_type_index() else { return vec![] };
        let Some((buffer, count)) = handle_table() else { return vec![] };
        let mut out = Vec::new();
        let mut handles: std::collections::HashMap<u32, isize> = std::collections::HashMap::new();
        for i in 0..count {
            let offset = 16 + i * 40;
            if offset + 40 > buffer.len() {
                break;
            }
            let pid = usize::from_le_bytes(buffer[offset + 8..offset + 16].try_into().unwrap_or([0; 8])) as u32;
            let value = usize::from_le_bytes(buffer[offset + 16..offset + 24].try_into().unwrap_or([0; 8])) as isize;
            let kind = u16::from_le_bytes(buffer[offset + 30..offset + 32].try_into().unwrap_or([0; 2]));
            if pid == 0 || pid == std::process::id() || kind != file_type {
                continue;
            }
            let process = *handles.entry(pid).or_insert_with(|| unsafe { OpenProcess(0x0040 | 0x1000, 0, pid) });
            if process == 0 || process == INVALID_HANDLE {
                continue;
            }
            let mut dup = 0isize;
            if unsafe { DuplicateHandle(process, value, GetCurrentProcess(), &mut dup, 0, 0, 0x0000_0002) } == 0 {
                continue;
            }
            if unsafe { GetFileType(dup) } == 1 {
                let mut name = vec![0u16; 1024];
                let n = unsafe { GetFinalPathNameByHandleW(dup, name.as_mut_ptr(), name.len() as u32, 0) };
                if n > 0 && (n as usize) < name.len() {
                    out.push((pid, strip_verbatim(PathBuf::from(std::ffi::OsString::from_wide(&name[..n as usize])))));
                }
            }
            unsafe { CloseHandle(dup) };
        }
        for handle in handles.into_values() {
            if handle != 0 && handle != INVALID_HANDLE {
                unsafe { CloseHandle(handle) };
            }
        }
        out
    }

    pub fn process_list() -> Vec<(u32, String)> {
        processes().into_iter().map(|(pid, path)| {
            let command = command_line(pid).unwrap_or_else(|| path.display().to_string());
            (pid, command)
        }).collect()
    }

    pub fn open_paths(all: bool) -> Vec<(PathBuf, String)> {
        let mut labels = std::collections::HashMap::new();
        let mut out = Vec::new();
        for (pid, path) in processes() {
            if pid == std::process::id() {
                continue;
            }
            let label = process_label(pid, &path);
            labels.insert(pid, label.clone());
            out.push((strip_verbatim(path), label.clone()));
            if let Some(cwd) = current_directory(pid) {
                out.push((strip_verbatim(cwd), label.clone()));
            }
            if all
                && let Some(command) = command_line(pid)
            {
                for path in command_paths(&command) {
                    if path.is_absolute() && path.exists() {
                        out.push((strip_verbatim(path), label.clone()));
                    }
                }
            }
        }
        out
    }

    pub fn installed_apps() -> Vec<(PathBuf, String, String)> {
        let mut apps = Vec::new();
        for root in program_roots() {
            let Ok(entries) = fs::read_dir(&root) else { continue };
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                if name.is_empty() || name.starts_with('.') || matches!(name.to_ascii_lowercase().as_str(), "windowsapps" | "common files" | "internet explorer" | "windows defender" | "microsoft" | "windows nt" | "windows mail" | "windows media player" | "uninstall information") {
                    continue;
                }
                apps.push((path, name.to_lowercase(), name));
            }
        }
        apps
    }

    pub fn program_roots() -> Vec<PathBuf> {
        let mut roots = Vec::new();
        for key in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
            if let Some(value) = std::env::var_os(key) {
                let path = PathBuf::from(value);
                roots.push(if key == "LOCALAPPDATA" { path.join("Programs") } else { path });
            }
        }
        roots
    }

    pub fn app_icon(path: &Path) -> Option<Vec<u8>> {
        let (width, height, rgba) = app_pixels(path)?;
        png_rgba(width, height, &rgba)
    }

    pub fn app_pixels(path: &Path) -> Option<(u32, u32, Vec<u8>)> {
        let _com = ComScope::enter();
        let source = icon_source(path);
        let icon = shell_icon(&source).or_else(|| (source != path).then(|| shell_icon(path)).flatten())?;
        let pixels = icon_pixels(icon);
        unsafe { DestroyIcon(icon) };
        pixels
    }

    fn icon_source(path: &Path) -> PathBuf {
        if path.is_file() {
            return path.to_path_buf();
        }
        let want = path.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        let mut best: Option<(u8, u64, PathBuf)> = None;
        collect_icon_files(path, &want, &mut best);
        best.map(|(_, _, p)| p).unwrap_or_else(|| path.to_path_buf())
    }

    fn collect_icon_files(dir: &Path, want: &str, best: &mut Option<(u8, u64, PathBuf)>) {
        let Ok(entries) = fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else { continue };
            if !kind.is_file() {
                continue;
            }
            let name = path.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            if !matches!(ext.as_str(), "exe" | "ico" | "lnk") {
                continue;
            }
            if ["unins", "setup", "update", "crash", "helper"].iter().any(|skip| name.contains(skip)) {
                continue;
            }
            let stem = path.file_stem().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
            let rank = if stem == *want || name == *want { 3 } else if !want.is_empty() && (stem.contains(want) || want.contains(&stem)) { 2 } else { 1 };
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            if best.as_ref().is_none_or(|(old_rank, old_size, _)| (rank, size) > (*old_rank, *old_size)) {
                *best = Some((rank, size, path));
            }
        }
    }

    fn shell_icon(path: &Path) -> Option<isize> {
        let mut info = ShFileInfoW { icon: 0, icon_index: 0, attributes: 0, display: [0; 260], type_name: [0; 80] };
        let wide = wide(path);
        let ok = unsafe { SHGetFileInfoW(wide.as_ptr(), 0, &mut info, std::mem::size_of::<ShFileInfoW>() as u32, 0x0000_0100) };
        (ok != 0 && info.icon != 0).then_some(info.icon)
    }

    fn icon_pixels(icon: isize) -> Option<(u32, u32, Vec<u8>)> {
        let mut info = IconInfo { icon: 0, x: 0, y: 0, mask: 0, color: 0 };
        if unsafe { GetIconInfo(icon, &mut info) } == 0 {
            return None;
        }
        let bitmap = if info.color != 0 { info.color } else { info.mask };
        let mut object = Bitmap { kind: 0, width: 0, height: 0, width_bytes: 0, planes: 0, bits_pixel: 0, bits: std::ptr::null_mut() };
        let read = unsafe { GetObjectW(bitmap, std::mem::size_of::<Bitmap>() as i32, &mut object as *mut _ as *mut u8) };
        let width = object.width.max(0) as u32;
        let mut height = object.height.max(0) as u32;
        if info.color == 0 && height >= 2 && height % 2 == 0 {
            height /= 2;
        }
        let pixels = if read != 0 && width > 0 && height > 0 { icon_rgba(bitmap, info.mask, width, height, info.color != 0) } else { None };
        if info.color != 0 { unsafe { DeleteObject(info.color) }; }
        if info.mask != 0 { unsafe { DeleteObject(info.mask) }; }
        pixels.map(|rgba| (width, height, rgba))
    }

    fn icon_rgba(color: isize, mask: isize, width: u32, height: u32, has_color: bool) -> Option<Vec<u8>> {
        let dc = unsafe { CreateCompatibleDC(0) };
        if dc == 0 {
            return None;
        }
        let mut header = BitmapInfoHeader {
            size: 40, width: width as i32, height: -(height as i32), planes: 1, bit_count: 32,
            compression: 0, size_image: 0, x_ppm: 0, y_ppm: 0, colors_used: 0, colors_important: 0,
        };
        let mut bgra = vec![0u8; (width * height * 4) as usize];
        let color_ok = unsafe { GetDIBits(dc, color, 0, height, bgra.as_mut_ptr(), &mut header, 0) } != 0;
        header.height = -(height as i32);
        header.bit_count = 32;
        header.compression = 0;
        let mut mask_bits = vec![0u8; (width * height * 4) as usize];
        let mask_ok = mask != 0 && unsafe { GetDIBits(dc, mask, 0, height, mask_bits.as_mut_ptr(), &mut header, 0) } != 0;
        unsafe { DeleteDC(dc) };
        if !color_ok {
            return None;
        }
        let mut rgba = vec![0u8; bgra.len()];
        let mut opaque = false;
        for i in 0..(width * height) as usize {
            let (b, g, r, a) = (bgra[i * 4], bgra[i * 4 + 1], bgra[i * 4 + 2], bgra[i * 4 + 3]);
            let masked = mask_ok && mask_bits[i * 4] == 0 && mask_bits[i * 4 + 1] == 0 && mask_bits[i * 4 + 2] == 0;
            let alpha = if !has_color { if masked { 255 } else { 0 } } else if a != 0 { opaque = true; a } else { 0 };
            rgba[i * 4] = r;
            rgba[i * 4 + 1] = g;
            rgba[i * 4 + 2] = b;
            rgba[i * 4 + 3] = alpha;
        }
        if has_color && !opaque {
            for i in 0..(width * height) as usize {
                let masked = mask_ok && mask_bits[i * 4] == 0 && mask_bits[i * 4 + 1] == 0 && mask_bits[i * 4 + 2] == 0;
                rgba[i * 4 + 3] = if mask_ok { if masked { 255 } else { 0 } } else { 255 };
            }
        }
        Some(rgba)
    }

    fn png_rgba(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
        if rgba.len() != (width * height * 4) as usize {
            return None;
        }
        let mut raw = Vec::with_capacity(((width * 4 + 1) * height) as usize);
        for y in 0..height as usize {
            raw.push(0);
            let start = y * width as usize * 4;
            raw.extend_from_slice(&rgba[start..start + width as usize * 4]);
        }
        let mut zlib = vec![0x78, 0x01];
        let mut offset = 0;
        while offset < raw.len() {
            let end = (offset + 65535).min(raw.len());
            let last = end == raw.len();
            let len = (end - offset) as u16;
            zlib.push(if last { 1 } else { 0 });
            zlib.extend_from_slice(&len.to_le_bytes());
            zlib.extend_from_slice(&(!len).to_le_bytes());
            zlib.extend_from_slice(&raw[offset..end]);
            offset = end;
        }
        zlib.extend_from_slice(&adler32(&raw).to_be_bytes());
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&width.to_be_bytes());
        ihdr.extend_from_slice(&height.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
        chunk(&mut png, b"IHDR", &ihdr);
        chunk(&mut png, b"IDAT", &zlib);
        chunk(&mut png, b"IEND", &[]);
        Some(png)
    }

    fn chunk(png: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        png.extend_from_slice(&(data.len() as u32).to_be_bytes());
        png.extend_from_slice(kind);
        png.extend_from_slice(data);
        let mut crc = 0xffff_ffffu32;
        for byte in kind.iter().chain(data) {
            crc ^= *byte as u32;
            for _ in 0..8 {
                crc = if crc & 1 != 0 { 0xedb8_8320 ^ (crc >> 1) } else { crc >> 1 };
            }
        }
        png.extend_from_slice(&(!crc).to_be_bytes());
    }

    fn adler32(data: &[u8]) -> u32 {
        let (mut a, mut b) = (1u32, 0u32);
        for byte in data {
            a = (a + *byte as u32) % 65521;
            b = (b + a) % 65521;
        }
        (b << 16) | a
    }

    #[repr(C)]
    struct ShFileInfoW {
        icon: isize,
        icon_index: i32,
        attributes: u32,
        display: [u16; 260],
        type_name: [u16; 80],
    }

    #[repr(C)]
    struct IconInfo {
        icon: i32,
        x: u32,
        y: u32,
        mask: isize,
        color: isize,
    }

    #[repr(C)]
    struct Bitmap {
        kind: i32,
        width: i32,
        height: i32,
        width_bytes: i32,
        planes: u16,
        bits_pixel: u16,
        bits: *mut u8,
    }

    #[repr(C)]
    struct BitmapInfoHeader {
        size: u32,
        width: i32,
        height: i32,
        planes: u16,
        bit_count: u16,
        compression: u32,
        size_image: u32,
        x_ppm: i32,
        y_ppm: i32,
        colors_used: u32,
        colors_important: u32,
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHGetFileInfoW(path: *const u16, attributes: u32, info: *mut ShFileInfoW, size: u32, flags: u32) -> usize;
        fn ShellExecuteExW(info: *mut ShellExecuteInfoW) -> i32;
    }

    #[repr(C)]
    struct ShellExecuteInfoW {
        cb_size: u32,
        f_mask: u32,
        hwnd: isize,
        lp_verb: *const u16,
        lp_file: *const u16,
        lp_parameters: *const u16,
        lp_directory: *const u16,
        n_show: i32,
        h_inst_app: isize,
        lp_id_list: *mut std::ffi::c_void,
        lp_class: *const u16,
        hkey_class: isize,
        dw_hot_key: u32,
        h_icon: isize,
        h_process: isize,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetIconInfo(icon: isize, info: *mut IconInfo) -> i32;
        fn DestroyIcon(icon: isize) -> i32;
        fn GetActiveWindow() -> isize;
        fn GetForegroundWindow() -> isize;
        fn GetWindowThreadProcessId(window: isize, process: *mut u32) -> u32;
        fn ShowWindowAsync(window: isize, command: i32) -> i32;
    }

    #[cfg_attr(test, allow(dead_code))]
    pub fn hide_console() {
        unsafe { FreeConsole() };
    }

    pub fn restore_window() {
        let mut window = unsafe { GetActiveWindow() };
        if window == 0 {
            window = unsafe { GetForegroundWindow() };
        }
        if window == 0 {
            return;
        }
        let mut process = 0;
        unsafe { GetWindowThreadProcessId(window, &mut process) };
        if process == std::process::id() {
            unsafe { ShowWindowAsync(window, 1) };
        }
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn GetObjectW(object: isize, size: i32, out: *mut u8) -> i32;
        fn DeleteObject(object: isize) -> i32;
        fn CreateCompatibleDC(dc: isize) -> isize;
        fn DeleteDC(dc: isize) -> i32;
        fn GetDIBits(dc: isize, bitmap: isize, start: u32, lines: u32, bits: *mut u8, info: *mut BitmapInfoHeader, usage: u32) -> i32;
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(reserved: *mut u8, flags: u32) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(clsid: *const Guid, outer: *mut u8, context: u32, iid: *const Guid, out: *mut *mut u8) -> i32;
    }

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    const CLSID_SHELL_LINK: Guid = Guid { data1: 0x0002_1401, data2: 0, data3: 0, data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46] };
    const IID_ISHELL_LINK_W: Guid = Guid { data1: 0x0002_14F9, data2: 0, data3: 0, data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46] };
    const IID_IPERSIST_FILE: Guid = Guid { data1: 0x0000_010B, data2: 0, data3: 0, data4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46] };
    const CLSCTX_INPROC_SERVER: u32 = 1;

    unsafe fn com_method(this: *mut u8, index: usize) -> *const usize {
        unsafe { (*(this as *const *const *const usize)).add(index) as *const usize }
    }

    unsafe fn release(this: *mut u8) {
        if this.is_null() {
            return;
        }
        let release: unsafe extern "system" fn(*mut u8) -> u32 = unsafe { std::mem::transmute(*com_method(this, 2)) };
        unsafe { release(this) };
    }

    fn shell_link() -> Option<*mut u8> {
        let mut link = std::ptr::null_mut();
        let created = unsafe { CoCreateInstance(&CLSID_SHELL_LINK, std::ptr::null_mut(), CLSCTX_INPROC_SERVER, &IID_ISHELL_LINK_W, &mut link) };
        (created >= 0 && !link.is_null()).then_some(link)
    }

    fn persist_file(link: *mut u8) -> Option<*mut u8> {
        let query: unsafe extern "system" fn(*mut u8, *const Guid, *mut *mut u8) -> i32 = unsafe { std::mem::transmute(*com_method(link, 0)) };
        let mut file = std::ptr::null_mut();
        let queried = unsafe { query(link, &IID_IPERSIST_FILE, &mut file) };
        (queried >= 0 && !file.is_null()).then_some(file)
    }

    pub fn shortcut_target(path: &Path) -> Option<PathBuf> {
        shortcut_info(path).0
    }

    pub(crate) struct ComScope(bool);
    impl ComScope {
        pub(crate) fn enter() -> Self {
            Self(unsafe { CoInitializeEx(std::ptr::null_mut(), 0x2) } >= 0)
        }
    }
    impl Drop for ComScope {
        fn drop(&mut self) {
            if self.0 { unsafe { CoUninitialize() }; }
        }
    }

    pub fn shortcut_info(path: &Path) -> (Option<PathBuf>, Option<PathBuf>) {
        let _com = ComScope::enter();
        let Some(link) = shell_link() else { return (None, None) };
        let Some(file) = persist_file(link) else {
            unsafe { release(link) };
            return (None, None);
        };
        let load: unsafe extern "system" fn(*mut u8, *const u16, u32) -> i32 = unsafe { std::mem::transmute(*com_method(file, 5)) };
        let loaded = unsafe { load(file, wide(path).as_ptr(), 0) };
        let mut target = None;
        let mut workdir = None;
        if loaded >= 0 {
            let get_path: unsafe extern "system" fn(*mut u8, *mut u16, i32, *mut u8, u32) -> i32 = unsafe { std::mem::transmute(*com_method(link, 3)) };
            let mut buffer = [0u16; 32768];
            if unsafe { get_path(link, buffer.as_mut_ptr(), buffer.len() as i32, std::ptr::null_mut(), 0) } >= 0 {
                target = wide_path(&buffer);
            }
            let get_dir: unsafe extern "system" fn(*mut u8, *mut u16, i32) -> i32 = unsafe { std::mem::transmute(*com_method(link, 8)) };
            let mut dir = [0u16; 32768];
            if unsafe { get_dir(link, dir.as_mut_ptr(), dir.len() as i32) } >= 0 {
                workdir = wide_path(&dir);
            }
        }
        unsafe {
            release(file);
            release(link);
        }
        (target, workdir)
    }

    fn wide_path(buffer: &[u16]) -> Option<PathBuf> {
        let len = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
        (len > 0).then(|| PathBuf::from(std::ffi::OsString::from_wide(&buffer[..len])))
    }

    pub fn run_elevated_job() -> Result<(), String> {
        const SEE_MASK_NOCLOSEPROCESS: u32 = 0x0000_0040;
        const SEE_MASK_NOASYNC: u32 = 0x0000_0100;
        const SW_HIDE: i32 = 0;
        const INFINITE: u32 = 0xFFFF_FFFF;
        const ERROR_CANCELLED: u32 = 1223;
        unsafe { CoInitializeEx(std::ptr::null_mut(), 0x2) };
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let directory = exe.parent().unwrap_or(Path::new("."));
        let verb = wide_text("runas");
        let file = wide(&exe);
        let parameters = wide_text("--elevate-job");
        let directory = wide(directory);
        let mut info = ShellExecuteInfoW {
            cb_size: std::mem::size_of::<ShellExecuteInfoW>() as u32,
            f_mask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
            hwnd: unsafe { GetForegroundWindow() },
            lp_verb: verb.as_ptr(),
            lp_file: file.as_ptr(),
            lp_parameters: parameters.as_ptr(),
            lp_directory: directory.as_ptr(),
            n_show: SW_HIDE,
            h_inst_app: 0,
            lp_id_list: std::ptr::null_mut(),
            lp_class: std::ptr::null(),
            hkey_class: 0,
            dw_hot_key: 0,
            h_icon: 0,
            h_process: 0,
        };
        let started = unsafe { ShellExecuteExW(&mut info) };
        if started == 0 {
            let error = unsafe { GetLastError() };
            return Err(if error == 5 || error == ERROR_CANCELLED {
                "Administrator permission was not granted".into()
            } else {
                "Windows did not start the administrator uninstall".into()
            });
        }
        if info.h_process == 0 {
            return Err("Windows did not start the administrator uninstall".into());
        }
        unsafe { WaitForSingleObject(info.h_process, INFINITE) };
        let mut code = 1u32;
        let read = unsafe { GetExitCodeProcess(info.h_process, &mut code) };
        unsafe { CloseHandle(info.h_process) };
        if read == 0 {
            return Err("Windows did not finish the administrator uninstall".into());
        }
        if let Ok(home) = super::home_dir() {
            let result = super::elevate_result_path(&home);
            if let Ok(bytes) = std::fs::read(&result) {
                let _ = std::fs::remove_file(&result);
                if let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) {
                    if value.get("ok").and_then(|v| v.as_bool()) == Some(true) {
                        return Ok(());
                    }
                    if let Some(error) = value.get("error").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                        return Err(error.to_string());
                    }
                }
            }
        }
        if code == 0 {
            Ok(())
        } else {
            Err("The administrator uninstall did not finish".into())
        }
    }

    fn wide_text(text: &str) -> Vec<u16> {
        std::ffi::OsStr::new(text).encode_wide().chain(Some(0)).collect()
    }

    pub fn write_shortcut(link_path: &Path, target: &Path) -> io::Result<()> {
        write_shortcut_workdir(link_path, target, target.parent())
    }

    pub fn write_shortcut_workdir(link_path: &Path, target: &Path, workdir: Option<&Path>) -> io::Result<()> {
        let _com = ComScope::enter();
        let link = shell_link().ok_or_else(|| io::Error::other("shortcut could not be created"))?;
        let set_path: unsafe extern "system" fn(*mut u8, *const u16) -> i32 = unsafe { std::mem::transmute(*com_method(link, 20)) };
        let set = unsafe { set_path(link, wide(target).as_ptr()) };
        if set >= 0
            && let Some(dir) = workdir
        {
            let set_dir: unsafe extern "system" fn(*mut u8, *const u16) -> i32 = unsafe { std::mem::transmute(*com_method(link, 9)) };
            let _ = unsafe { set_dir(link, wide(dir).as_ptr()) };
        }
        let file = persist_file(link);
        let saved = if set >= 0 {
            file.map(|file| {
                let save: unsafe extern "system" fn(*mut u8, *const u16, i32) -> i32 = unsafe { std::mem::transmute(*com_method(file, 6)) };
                unsafe { save(file, wide(link_path).as_ptr(), 1) }
            }).unwrap_or(-1)
        } else {
            set
        };
        unsafe {
            if let Some(file) = file {
                release(file);
            }
            release(link);
        }
        if saved >= 0 { Ok(()) } else { Err(io::Error::other("shortcut could not be saved")) }
    }
}

#[cfg(windows)]
pub fn windows_processes() -> Vec<(u32, PathBuf)> {
    windows::processes()
}

#[cfg(windows)]
pub fn windows_process_list() -> Vec<(u32, String)> {
    windows::process_list()
}

#[cfg(windows)]
pub fn windows_open_paths(all: bool) -> Vec<(PathBuf, String)> {
    windows::open_paths(all)
}

#[cfg(windows)]
pub fn windows_quit_matching(pattern: &str) {
    windows::quit_matching(pattern)
}

#[cfg(windows)]
pub fn installed_apps() -> Vec<(PathBuf, String, String)> {
    windows::installed_apps()
}

#[cfg(windows)]
pub fn program_roots() -> Vec<PathBuf> {
    windows::program_roots()
}

#[cfg(windows)]
pub(crate) use windows::{ComScope, app_pixels};

#[cfg(windows)]
pub fn app_icon(path: &Path) -> Option<Vec<u8>> {
    windows::app_icon(path)
}

#[cfg(windows)]
pub fn shortcut_target(path: &Path) -> Option<PathBuf> {
    windows::shortcut_target(path)
}

#[cfg(windows)]
pub fn shortcut_info(path: &Path) -> (Option<PathBuf>, Option<PathBuf>) {
    windows::shortcut_info(path)
}

#[cfg(windows)]
pub fn write_shortcut(link: &Path, target: &Path) -> io::Result<()> {
    windows::write_shortcut(link, target)
}

#[cfg(windows)]
pub fn write_shortcut_workdir(link: &Path, target: &Path, workdir: Option<&Path>) -> io::Result<()> {
    windows::write_shortcut_workdir(link, target, workdir)
}
