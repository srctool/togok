
use super::*;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ActionPath {
    Finder,
    Copy,
    Exclude,
    Include,
}

struct Destination {
    location: Option<PathBuf>,
    except: Vec<PathBuf>,
    name: String,
}

impl Destination {
    fn menu(&self, list: &[PathBuf], exists: bool) -> Vec<Option<(ActionPath, Text)>> {
        use ActionPath::*;
        let mut menu = Vec::new();
        if let Some(path) = &self.location {
            let item = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
            let cluster = self.except.len() > 1;
            if exists {
                menu.push(Some((Finder, if cluster { t!("Show “{0}” in Finder", item.as_ref()) } else { t!("Show in Finder") })));
            }
            if path.to_str().is_some() {
                menu.push(Some((Copy, if cluster { t!("Copy Path of “{0}”", item.as_ref()) } else { t!("Copy Path") })));
            }
        }
        let n = self.except.len();
        if n > 0 {
            if !menu.is_empty() {
                menu.push(None);
            }
            menu.push(Some(if self.except.iter().all(|x| list.contains(x)) {
                (Include, if n == 1 { t!("Include") } else { t!("Include {0} Paths", n) })
            } else {
                (Exclude, if n == 1 { t!("Exclude") } else { t!("Exclude {0} Paths", n) })
            }));
        }
        menu
    }

    fn open(&self, s: &AppWindow, cx: &mut Context<AppWindow>) {
        if s.dialog.is_some() { return; }
        let exists = self.location.as_ref().is_some_and(|p| p.symlink_metadata().is_ok());
        let menu = self.menu(&s.hub.cfg.except.list(), exists);
        if menu.is_empty() { return; }
        let outcome = show(&menu);
        let (location, path) = (self.location.clone(), self.except.clone());
        let name = if self.name.is_empty() { location.as_ref().map(|x| s.hub.cfg.short(x)).unwrap_or_default() } else { self.name.clone() };
        cx.spawn(async move |this, cx| {
            let Ok(index) = outcome.await else { return };
            let Some(Some((action, _))) = menu.get(index) else { return };
            let _ = this.update(cx, |s, cx| {
                if s.dialog.is_some() { return; }
                match action {
                    ActionPath::Finder => {
                        if let Some(x) = location { cx.reveal_path(&x); }
                    }
                    ActionPath::Copy => {
                        if let Some(x) = location.as_deref().and_then(Path::to_str) {
                            cx.write_to_clipboard(ClipboardItem::new_string(x.to_owned()));
                        }
                    }
                    ActionPath::Exclude => s.exclude(&name, &path, cx),
                    ActionPath::Include => s.include(&name, &path, cx),
                }
            });
        }).detach();
    }
}

impl AppWindow {
    
    fn show(&mut self, path: &Path, cx: &mut Context<Self>) {
        if path.symlink_metadata().is_ok() {
            cx.reveal_path(path);
        } else {
            self.notification = Some(t!("{0} is no longer there.", self.hub.cfg.short(path)).into());
            cx.notify();
        }
    }
}

pub(super) trait MenuPath: InteractiveElement + Sized {
    fn menu_path(self, path: &Path, can: bool, cx: &Context<AppWindow>) -> Self {
        let path = path.to_owned();
        self.menu_cluster(Some(path.clone()), if can { vec![path] } else { vec![] }, String::new(), cx)
    }

    fn menu_cluster(self, location: Option<PathBuf>, mut except: Vec<PathBuf>, name: String, cx: &Context<AppWindow>) -> Self {
        let location = location.filter(|p| p.is_absolute());
        except.retain(|p| p.is_absolute());
        if location.is_none() && except.is_empty() { return self; }
        let destination = Destination { location, except, name };
        let this = self.debug_selector(|| marker(destination.location.as_deref()));
        let this = match destination.location.clone() {
            Some(x) => this.on_action(cx.listener(move |s, _: &menu::ShowAtFinder, _, cx| s.show(&x, cx))),
            None => this,
        };
        this.on_mouse_down(MouseButton::Right, cx.listener(move |s, _, w, cx| {
            cx.stop_propagation();
            if s.focus_ring_find.is_focused(w) { s.focus_ring.focus(w); } 
            destination.open(s, cx);
        }))
    }
}

impl<E: InteractiveElement> MenuPath for E {}


fn marker(location: Option<&Path>) -> String {
    format!("baris:{}", location.and_then(Path::file_name).unwrap_or_default().to_string_lossy())
}

#[cfg(target_os = "macos")]
pub(super) fn show<T>(menu: &[Option<(T, Text)>]) -> futures_channel::oneshot::Receiver<usize> {
    use futures_channel::oneshot;
    use std::ffi::{CString, c_char, c_void};
    unsafe extern "C" {
        fn togok_menu(titles: *const *const c_char, count: usize, context: *mut c_void, finish: extern "C" fn(*mut c_void, usize));
    }
    extern "C" fn done(context: *mut c_void, selection: usize) {
        
        let tx = unsafe { Box::from_raw(context.cast::<oneshot::Sender<usize>>()) };
        if let Some(n) = selection.checked_sub(1) { let _ = tx.send(n); }
    }
    let (tx, rx) = oneshot::channel::<usize>();
    let title: Vec<_> = menu.iter().map(|x| x.as_ref().map(|(_, t)| CString::new(t.to_string().replace('\0', "�")).expect("NUL sudah diganti"))).collect();
    let ptr: Vec<_> = title.iter().map(|x| x.as_ref().map_or(std::ptr::null(), |s| s.as_ptr())).collect();
    
    unsafe { togok_menu(ptr.as_ptr(), ptr.len(), Box::into_raw(Box::new(tx)).cast(), done) };
    rx
}

#[cfg(windows)]
pub(super) fn show<T>(menu: &[Option<(T, Text)>]) -> futures_channel::oneshot::Receiver<usize> {
    use windows_popup::track;
    let (tx, rx) = futures_channel::oneshot::channel::<usize>();
    if let Some(n) = track(menu) {
        let _ = tx.send(n);
    }
    rx
}

#[cfg(all(not(target_os = "macos"), not(windows)))]
pub(super) fn show<T>(_: &[Option<(T, Text)>]) -> futures_channel::oneshot::Receiver<usize> {
    futures_channel::oneshot::channel().1
}

#[cfg(windows)]
mod windows_popup {
    use super::Text;

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn CreatePopupMenu() -> isize;
        fn AppendMenuW(menu: isize, flags: u32, id: usize, text: *const u16) -> i32;
        fn TrackPopupMenu(menu: isize, flags: u32, x: i32, y: i32, reserved: i32, hwnd: isize, rect: *const u8) -> i32;
        fn DestroyMenu(menu: isize) -> i32;
        fn GetCursorPos(point: *mut Point) -> i32;
        fn GetForegroundWindow() -> isize;
    }

    pub fn track<T>(menu: &[Option<(T, Text)>]) -> Option<usize> {
        const MF_STRING: u32 = 0;
        const MF_SEPARATOR: u32 = 0x800;
        const TPM_RETURNCMD: u32 = 0x0100;
        const TPM_LEFTALIGN: u32 = 0;
        let handle = unsafe { CreatePopupMenu() };
        if handle == 0 {
            return None;
        }
        for (index, item) in menu.iter().enumerate() {
            match item {
                Some((_, title)) => {
                    let mut wide: Vec<u16> = title.to_string().encode_utf16().chain(Some(0)).collect();
                    unsafe { AppendMenuW(handle, MF_STRING, index + 1, wide.as_mut_ptr()) };
                }
                None => {
                    unsafe { AppendMenuW(handle, MF_SEPARATOR, 0, std::ptr::null()) };
                }
            }
        }
        let mut point = Point { x: 0, y: 0 };
        unsafe { GetCursorPos(&mut point) };
        let hwnd = unsafe { GetForegroundWindow() };
        let chosen = unsafe { TrackPopupMenu(handle, TPM_RETURNCMD | TPM_LEFTALIGN, point.x, point.y, 0, hwnd, std::ptr::null()) };
        unsafe { DestroyMenu(handle) };
        (chosen > 0).then_some((chosen as usize) - 1)
    }
}

#[cfg(test)]
mod tests {
    use super::{ActionPath::*, Destination};
    use std::path::PathBuf;

    #[test]
    fn history_and_stash_not_can_excluded() {
        let s = Destination { location: Some("/data/file".into()), except: vec![], name: String::new() };
        let action = |exists| s.menu(&[], exists).into_iter().flatten().map(|x| x.0).collect::<Vec<_>>();
        assert_eq!(action(true), [Finder, Copy]);
        assert_eq!(action(false), [Copy]);
    }

    #[test]
    fn cluster_following_list_exclude_and_mentions_count_path() {
        let paths = vec![PathBuf::from("/data/a"), PathBuf::from("/data/b")];
        let s = Destination { location: Some(paths[0].clone()), except: paths.clone(), name: String::new() };
        let menu = s.menu(&paths[..1], true);
        assert_eq!(menu.iter().map(|x| x.as_ref().map(|(a, _)| *a)).collect::<Vec<_>>(),
            [Some(Finder), Some(Copy), None, Some(Exclude)]);
        assert_eq!(menu[3].as_ref().unwrap().1.to_string(), "Exclude 2 Paths");
        assert_eq!(s.menu(&paths, true)[3].as_ref().unwrap().0, Include);
    }
}
