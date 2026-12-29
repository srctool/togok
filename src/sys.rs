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
        let status = std::process::Command::new("cmd")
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
        std::process::Command::new("cmd").args(["/C", "start", "", &path.to_string_lossy()]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status()?;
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
        std::process::Command::new("cmd").args(["/C", "start", "", &path.to_string_lossy()]).status().is_ok_and(|s| s.success())
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        std::process::Command::new("xdg-open").arg(path).status().is_ok_and(|s| s.success())
    }
}

pub fn file_manager_name() -> &'static str {
    if cfg!(windows) { "Explorer" } else { "Finder" }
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
                let _ = std::process::Command::new("taskkill").args(["/PID", &pid.to_string()]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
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
