
use super::*;
use crate::quarantine::Content;
use crate::state::ContentQuarantine;
use core::prelude::v1::test; 
use std::fs;

const SHIFT: Modifiers = Modifiers { control: false, alt: false, shift: true, platform: false, function: false };
const CMD: Modifiers = Modifiers { platform: true, shift: false, ..SHIFT };
const CMD_SHIFT: Modifiers = Modifiers { platform: true, ..SHIFT };

struct Test {
    cx: VisualTestContext,
    
    v: WeakEntity<AppWindow>,
    home: PathBuf,
    _t: tempfile::TempDir,
}

impl Test {
    
    fn new() -> Self {
        Self::profile(|home| {
            let settings = Config::load_from(home).unwrap().settings;
            settings.welcome_done().unwrap();
            settings.summary_done().unwrap();
        })
    }

    fn profile(prepare: impl FnOnce(&std::path::Path)) -> Self {
        let t = tempfile::tempdir().unwrap();
        let home = crate::util::real(t.path());
        prepare(&home);
        let mut cfg = Config::load_from(&home).unwrap();
        assert!(!cfg.mac_pristine);
        (cfg.folder_app, cfg.path_command) = (vec![], vec![]);
        let hub = Hub::new(cfg);
        let mut cx = TestAppContext::single();
        cx.update(common);
        let (v, cx) = cx.add_window_view(|w, cx| AppWindow::new(hub, w, cx));
        
        let cx = VisualTestContext::from_window(cx.window_handle(), cx);
        let mut u = Self { cx, v: v.downgrade(), home, _t: t };
        u.wait();
        u
    }

    
    fn wait(&mut self) {
        let hub = self.read(|s| s.hub.clone());
        for _ in 0..600 {
            if hub.quiet() { break; }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(hub.quiet());
        self.change(|s, cx| s.sync(cx));
    }

    fn v(&self) -> Entity<AppWindow> {
        self.v.upgrade().expect("jendela masih terbuka")
    }

    fn read<R>(&self, f: impl FnOnce(&AppWindow) -> R) -> R {
        let v = self.v();
        self.cx.read(|cx| f(v.read(cx)))
    }

    fn change(&mut self, f: impl FnOnce(&mut AppWindow, &mut Context<AppWindow>)) {
        let v = self.v();
        self.cx.update(|_, cx| v.update(cx, f));
        self.cx.run_until_parked();
    }

    fn state(&mut self, f: impl FnOnce(&mut State)) {
        self.change(|s, cx| {
            {
                let mut k = s.hub.view();
                f(&mut k);
                k.version += 1;
            }
            s.sync(cx);
        });
    }

    
    fn items(&mut self, content: &[(Id, Category, Level, &str, u64, &str)]) {
        let home = self.home.clone();
        self.state(|k| {
            k.items = content.iter().map(|&(id, category, level, name, size, kind)| {
                let path = home.join(name);
                fs::write(&path, "x").unwrap();
                let mut i = Item::new(category, path, level, "uji");
                (i.size, i.kind) = (size, kind.into());
                (id, i)
            }).collect();
        });
    }

    fn stash(&mut self, content: &[(&str, &str)]) {
        let session = self.home.join("stash/20261224-205441-1");
        self.state(|k| {
            k.quarantine = content.iter().map(|&(name, kind)| ContentQuarantine {
                session: session.clone(),
                content: Content { origin: PathBuf::from("/asal").join(name), quarantine: session.join(name), size: 1, deleted_partial: false, kind: String::new(), reason: String::new(), at_risk: false },
                kind: kind.into(),
            }).collect();
        });
    }

    fn open(&mut self, l: Screen) {
        self.change(|s, cx| s.open(l, cx));
        self.wait();
    }

    
    fn click(&mut self, row: &'static str, button: Modifiers) {
        let b = self.cx.debug_bounds(row).unwrap_or_else(|| panic!("{row} tidak tampil"));
        self.cx.simulate_click(point(b.left() + px(60.), b.center().y), button);
    }

    fn click_button(&mut self, id: &'static str) {
        self.cx.update(|w, cx| w.draw(cx).clear());
        let b = self.cx.debug_bounds(id).unwrap_or_else(|| panic!("{id} tidak tampil"));
        self.cx.simulate_click(b.center(), Modifiers::default());
        self.cx.run_until_parked();
    }

    
    fn press(&mut self, button: &str) {
        for t in button.split(' ') {
            self.cx.simulate_keystrokes(t);
            self.cx.simulate_event(KeyUpEvent { keystroke: Keystroke::parse(t).unwrap() });
        }
    }

    fn chosen(&self) -> Vec<Id> {
        let mut d: Vec<_> = self.read(|s| s.chosen.iter().copied().collect());
        d.sort();
        d
    }

    
    fn available(&mut self, action: &dyn Action) -> bool {
        self.cx.update(|w, cx| { w.draw(cx).clear(); w.is_action_available(action, cx) })
    }

    
    fn shown(&self) -> Vec<Id> {
        self.read(|s| s.hub.view().items.iter().filter(|(id, i)| s.shown(**id, i)).map(|(id, _)| *id).collect())
    }

    fn history_entries(&self) -> Vec<usize> {
        self.read(|s| s.filter_history.history_entries(&s.hub.view().history).map(|(n, _, _)| n).collect())
    }
}

impl Drop for Test {
    fn drop(&mut self) {
        if !std::thread::panicking() { self.cx.quit(); }
    }
}

fn big(u: &mut Test) {
    use Category::Big;
    u.items(&[
        (1, Big, Level::Review, "a.iso", 50, ""), (2, Big, Level::Review, "b.zip", 40, ""),
        (3, Big, Level::Review, "c.iso", 30, ""), (4, Big, Level::Note, "d.iso", 20, ""),
        (5, Big, Level::Review, "e.iso", 10, ""),
    ]);
    u.state(|k| k.big = Searching::Done);
    u.open(Screen::Big);
}

fn find(u: &mut Test, text: &str) {
    let v = u.v();
    u.cx.update(|w, cx| v.read(cx).focus_ring_find.focus(w));
    u.cx.simulate_input(text);
}

#[test]
fn click_shift_and_command_at_big_files() {
    let mut u = Test::new();
    big(&mut u);
    u.click("baris:a.iso", Modifiers::default());
    assert_eq!(u.chosen(), [1]);
    u.click("baris:e.iso", SHIFT);
    assert_eq!(u.chosen(), [1, 2, 3, 5]); 
    u.click("baris:b.zip", SHIFT);
    assert_eq!(u.chosen(), [1, 2]);
    u.click("baris:e.iso", CMD);
    assert_eq!(u.chosen(), [1, 2, 5]);
    u.click("baris:c.iso", CMD_SHIFT);
    assert_eq!(u.chosen(), [1, 2, 3, 5]);
    u.click("baris:d.iso", CMD);
    assert_eq!(u.chosen(), [1, 2, 3, 5]);
}

#[test]
fn filter_saving_selection_hidden_until_which_last_released() {
    let mut u = Test::new();
    big(&mut u);
    u.click("baris:a.iso", Modifiers::default());
    u.click("baris:e.iso", SHIFT);
    find(&mut u, "iso");
    assert_eq!(u.read(|s| s.filter().input.query.clone()), "iso");
    assert_eq!(u.shown(), [1, 3, 4, 5]);
    assert_eq!(u.read(|s| s.coverage().to_string()), "1 selected item is hidden and won’t be processed.");
    
    u.click("baris:c.iso", SHIFT);
    assert_eq!(u.chosen(), [1, 2, 3]);
    for x in ["baris:a.iso", "baris:c.iso"] { u.click(x, CMD); }
    assert_eq!(u.chosen(), [2]);
    u.cx.simulate_keystrokes("escape"); 
    assert_eq!(u.read(|s| s.screen), Screen::Big);
    u.change(|s, cx| { *s.filter_mut() = Default::default(); s.outcome_changed(cx); });
    u.click("baris:b.zip", CMD);
    assert_eq!(u.chosen(), [] as [Id; 0]);
}

#[test]
fn span_developer_only_changing_item_safe() {
    let mut u = Test::new();
    let [a, b, c] = u.read(|s| [0, 1, 2].map(|j| s.kind[j].clone()));
    let name = |j: &str| -> &'static str { format!("group:{j}").leak() };
    use Category::Dev;
    u.items(&[(1, Dev, Level::Safe, "a1", 50, &a), (2, Dev, Level::Review, "a2", 1, &a), (3, Dev, Level::Safe, "b1", 40, &b), (4, Dev, Level::Safe, "c1", 30, &c)]);
    u.change(|s, cx| { s.chosen.clear(); s.selection_changed(cx); });
    u.open(Screen::Developer);
    u.click(name(&a), CMD);
    assert_eq!(u.chosen(), [1]);
    u.click(name(&c), SHIFT);
    assert_eq!(u.chosen(), [1, 3, 4]);
    u.click(name(&b), SHIFT);
    assert_eq!(u.chosen(), [1, 3]);
    assert_eq!(u.read(|s| s.screen), Screen::Developer);
    u.click(name(&a), Modifiers::default());
    assert_eq!(u.read(|s| s.screen), Screen::Kind(0));
}

#[test]
fn span_stash_passing_group_collapsed() {
    let mut u = Test::new();
    u.stash(&[("a", "Satu"), ("b1", "Dua"), ("b2", "Dua"), ("c", "Tiga")]);
    u.open(Screen::Quarantine);
    let select = |u: &Test| {
        let mut d: Vec<_> = u.read(|s| s.select_quarantine.iter().map(|p| name(p)).collect());
        d.sort();
        d
    };
    assert!(u.cx.debug_bounds("baris:b1").is_none());
    u.click("baris:a", Modifiers::default());
    u.click("baris:c", SHIFT);
    assert_eq!(select(&u), ["a", "c"]);
}

#[cfg(windows)]
#[test]
fn apps_load_only_visible_icons_and_clear_them_on_refresh() {
    let mut u = Test::new();
    let icon = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("explorer.exe");
    let rows: Vec<_> = (0..100).map(|i| AppEntry {
        name: format!("App {i:03}"), path: u.home.join(format!("App{i:03}")),
        display_icon: Some(icon.clone()), estimated: Some(1024), ..Default::default()
    }).collect();
    let first = rows[0].path.clone();
    let last = rows[99].path.clone();
    u.state(|k| k.app = Some(rows));
    u.open(Screen::AppEntry);
    u.cx.update(|w, cx| w.draw(cx).clear());
    u.cx.run_until_parked();
    assert!(u.read(|s| s.icon.get(0, &first).is_some()));
    assert!(u.read(|s| s.icon.get(0, &last).is_none()));
    u.state(|k| {
        k.app_generation += 1;
        k.app.as_mut().unwrap()[0].display_icon = None;
        k.app.as_mut().unwrap()[0].unverified = true;
    });
    assert!(u.read(|s| s.icon.get(1, &first).is_none()));
}

#[test]
fn span_apps_only_at_tab_removed() {
    let mut u = Test::new();
    let home = u.home.clone();
    u.state(|k| k.app = Some(["Satu", "Dua", "Tiga"].iter().zip([30, 20, 10]).map(|(n, size)| {
        let data = home.join(n);
        fs::write(&data, "x").unwrap();
        AppEntry { name: n.to_string(), path: format!("/Applications/{n}.app").into(), data: vec![(data, size)], leftover: true, measured: true, ..Default::default() }
    }).collect()));
    u.change(|s, cx| { s.view_leftover = true; s.open(Screen::AppEntry, cx); });
    u.click("baris:Satu", CMD);
    u.click("baris:Tiga", SHIFT);
    assert_eq!(u.read(|s| s.select_leftover.len()), 3);
    u.click("baris:Dua", CMD);
    assert_eq!(u.read(|s| s.select_leftover.len()), 2);
    assert!(u.read(|s| s.app_open.is_none()));
}

#[test]
fn shortcut_page_stays_works_after_focus_gone() {
    let mut u = Test::new();
    big(&mut u);
    u.click("baris:a.iso", Modifiers::default()); 
    u.change(|s, cx| s.open(Screen::Main, cx));
    for (n, m) in MENU.iter().enumerate() {
        u.cx.simulate_keystrokes(&format!("cmd-{}", (n + 1) % 10));
        assert_eq!(u.read(|s| s.screen), m.0);
        u.wait();
    }
    u.cx.simulate_keystrokes("cmd-1 cmd-,");
    assert_eq!(u.read(|s| s.screen), Screen::Settings);
}

#[test]
fn find_only_available_at_page_filtered() {
    let mut u = Test::new();
    assert!(!u.available(&menu::Find));
    u.cx.simulate_keystrokes("cmd-f");
    let v = u.v();
    assert!(!u.cx.update(|w, cx| v.read(cx).focus_ring_find.is_focused(w)));
    big(&mut u);
    assert!(u.available(&menu::Find));
    find(&mut u, "zip");
    u.cx.simulate_keystrokes("cmd-f"); 
    u.cx.simulate_input("iso");
    assert_eq!(u.read(|s| s.filter().input.query.clone()), "iso");
    
    u.cx.simulate_keystrokes("cmd-3");
    u.cx.simulate_input("x");
    assert_eq!(u.read(|s| s.filter().input.query.clone()), "");
}

#[test]
fn scan_again_waiting_work_and_dialog() {
    let mut u = Test::new();
    big(&mut u);
    let before = u.read(|s| s.hub.view().version);
    u.change(|s, cx| s.open_dialog(Dialog::DeleteHistory, cx));
    assert!(!u.available(&menu::ScanAgain) && !u.available(&menu::ToPage(0)));
    u.cx.simulate_keystrokes("cmd-r cmd-1");
    assert_eq!(u.read(|s| (s.screen, s.hub.view().version)), (Screen::Big, before));
    u.cx.simulate_keystrokes("escape");
    u.state(|k| k.job = Some((Job::Clean, "".into())));
    assert!(!u.available(&menu::ScanAgain) && u.available(&menu::ToPage(0)));
    u.state(|k| k.job = None);
    u.items(&[(7, Category::Cache, Level::Safe, "lama", 1, "")]);
    u.cx.simulate_keystrokes("cmd-r");
    u.wait();
    
    assert!(u.read(|s| !s.hub.view().items.contains_key(&7) && s.screen == Screen::Big));
}

#[test]
fn escape_back_from_row_which_clicked() {
    let mut u = Test::new();
    let a = u.read(|s| s.kind[0].clone());
    u.items(&[(1, Category::Dev, Level::Safe, "a1", 50, &a)]);
    u.open(Screen::Developer);
    u.click(format!("group:{a}").leak(), Modifiers::default());
    assert_eq!(u.read(|s| s.screen), Screen::Kind(0));
    u.cx.simulate_keystrokes("escape");
    assert_eq!(u.read(|s| s.screen), Screen::Developer);
}

#[test]
fn select_all_only_adding_item_safe_which_appears() {
    let mut u = Test::new();
    let a = u.read(|s| s.kind[0].clone());
    use Category::{Big, Cache, Dev};
    u.items(&[(1, Dev, Level::Safe, "a1", 50, &a), (2, Dev, Level::Review, "a2", 9, &a), (3, Cache, Level::Safe, "c", 5, ""),
        (4, Big, Level::Review, "x.iso", 90, ""), (5, Dev, Level::Note, "a3", 9, &a)]);
    let empty = |u: &mut Test| u.change(|s, cx| { s.chosen.clear(); s.selection_changed(cx); });
    empty(&mut u);
    u.cx.simulate_keystrokes("cmd-a"); 
    assert_eq!(u.chosen(), [1, 3]);
    empty(&mut u);
    u.open(Screen::Kind(0));
    u.click("baris:a2", Modifiers::default());
    u.cx.simulate_keystrokes("cmd-a");
    assert_eq!(u.chosen(), [1, 2]); 
    
    u.state(|k| k.big = Searching::Done);
    u.open(Screen::Big);
    u.cx.simulate_keystrokes("cmd-a");
    assert_eq!(u.chosen(), [1, 2]);
    assert!(u.read(|s| s.notification.is_some()));
    u.open(Screen::History);
    assert!(!u.available(&menu::SelectAll));
}

#[test]
fn page_select_all_and_deselect_stay_on_the_open_list() {
    let mut u = Test::new();
    use Category::{Cache, Junk};
    u.items(&[
        (1, Junk, Level::Safe, "log-a", 50, ""),
        (2, Junk, Level::Review, "log-b", 9, ""),
        (3, Junk, Level::Safe, "log-c", 5, ""),
        (4, Cache, Level::Safe, "cache", 8, ""),
    ]);
    assert_eq!(u.chosen(), [1, 3, 4]);
    u.open(Screen::Detail(2));
    assert!(u.cx.debug_bounds("select-page").is_some());
    assert!(u.cx.debug_bounds("deselect-page").is_some());
    u.click_button("deselect-page");
    assert_eq!(u.chosen(), [4]);
    u.click_button("select-page");
    assert_eq!(u.chosen(), [1, 3, 4]);
    u.click("baris:log-b", Modifiers::default());
    assert_eq!(u.chosen(), [1, 2, 3, 4]);
    u.click_button("deselect-page");
    assert_eq!(u.chosen(), [4]);
    u.open(Screen::Main);
    u.click_button("deselect-page");
    assert!(u.chosen().is_empty());
    u.click_button("select-page");
    assert_eq!(u.chosen(), [1, 3, 4]);
}

#[test]
fn select_all_at_column_find_choosing_text() {
    let mut u = Test::new();
    big(&mut u);
    find(&mut u, "iso");
    u.cx.simulate_keystrokes("cmd-a");
    u.cx.simulate_input("zip");
    assert_eq!(u.read(|s| s.filter().input.query.clone()), "zip");
    assert!(u.chosen().is_empty() && u.read(|s| s.notification.is_none()));
}

#[test]
fn select_all_at_stash_and_apps() {
    let mut u = Test::new();
    u.stash(&[("a", "Satu"), ("b1", "Dua"), ("b2", "Dua")]);
    u.open(Screen::Quarantine);
    u.cx.simulate_keystrokes("cmd-a");
    assert_eq!(u.read(|s| s.select_quarantine.len()), 3); 
    let app = |n: &str, note| AppEntry { name: n.into(), path: format!("/Applications/{n}.app").into(), data: vec![("/x".into(), 1)], leftover: true, measured: true, note, ..Default::default() };
    u.state(|k| k.app = Some(vec![app("Satu", None), app("Dua", Some(t!("Review")))]));
    u.open(Screen::AppEntry);
    assert!(!u.available(&menu::SelectAll)); 
    u.change(|s, cx| { s.view_leftover = true; cx.notify(); });
    u.cx.simulate_keystrokes("cmd-a");
    assert_eq!(u.read(|s| s.select_leftover.iter().map(|p| name(p)).collect::<Vec<_>>()), ["Satu.app"]);
}

#[test]
fn show_at_finder_following_row_which_focused() {
    let mut u = Test::new();
    big(&mut u);
    assert!(!u.available(&menu::ShowAtFinder));
    u.click("baris:a.iso", Modifiers::default());
    assert!(u.available(&menu::ShowAtFinder));
    fs::remove_file(u.home.join("a.iso")).unwrap();
    u.cx.simulate_keystrokes("cmd-enter");
    assert_eq!(u.read(|s| s.notification.as_ref().map(|k| k.text.to_string())).as_deref(), Some("~/a.iso is no longer there."));
    assert_eq!(u.chosen(), [1]); 
}

#[test]
fn revert_exclude_except_while_typing() {
    let mut u = Test::new();
    big(&mut u);
    let path = u.home.join("a.iso");
    assert!(!u.available(&menu::Revert));
    u.click("baris:a.iso", Modifiers::default());
    u.change(|s, cx| s.exclude("a.iso", &[path], cx));
    u.wait();
    let list = |u: &Test| u.read(|s| s.hub.cfg.except.list().len());
    assert!(list(&u) == 1 && u.chosen().is_empty());
    find(&mut u, "iso");
    u.cx.simulate_keystrokes("cmd-z");
    assert_eq!(list(&u), 1);
    u.cx.simulate_keystrokes("enter cmd-z"); 
    u.wait();
    assert!(list(&u) == 0 && !u.available(&menu::Revert));
    assert_eq!(u.chosen(), [1]); 
}

#[test]
fn size_app_window_saved_after_delay_and_when_exit() {
    let mut u = Test::new();
    let file = u.home.join(crate::channel::DATA_DIR).join("window.json");
    let width = |f: &PathBuf| serde_json::from_slice::<serde_json::Value>(&fs::read(f).unwrap()).unwrap()["width"].as_f64();
    let _ = fs::remove_file(&file);
    u.cx.simulate_resize(size(px(1000.), px(600.)));
    u.cx.run_until_parked();
    assert!(!file.exists()); 
    u.cx.executor().advance_clock(Duration::from_millis(600));
    u.cx.run_until_parked();
    assert_eq!(width(&file), Some(1000.));
    u.cx.simulate_resize(size(px(1100.), px(600.)));
    u.cx.update(|w, _| w.remove_window()); 
    u.cx.run_until_parked();
    assert_eq!(width(&file), Some(1100.));
}


fn welcomed_again(u: &Test) -> bool {
    Config::load_from(&u.home).unwrap().settings.needs_welcome()
}

fn already_scan(u: &Test) -> bool {
    u.read(|s| s.hub.view().already_scan)
}

#[test]
fn welcome_holding_scan_until_started() {
    let mut u = Test::profile(|_| {});
    assert!(u.read(|s| s.welcome) && !already_scan(&u) && welcomed_again(&u));
    for action in [&menu::ScanAgain as &dyn Action, &menu::OpenSettings, &menu::ToPage(3), &menu::SelectAll] {
        assert!(!u.available(action));
    }
    u.cx.simulate_keystrokes("cmd-r cmd-4");
    u.wait();
    assert!(u.read(|s| s.welcome && s.screen == Screen::Main) && !already_scan(&u));
    let b = u.cx.debug_bounds("start-welcome").unwrap();
    u.cx.simulate_click(b.center(), Modifiers::default());
    u.wait();
    assert!(!u.read(|s| s.welcome) && already_scan(&u) && !welcomed_again(&u));
    assert!(u.read(|s| matches!(s.dialog, Some(Dialog::ScanFirst(_)))));
    u.press("tab enter");
    assert!(!Config::load_from(&u.home).unwrap().settings.needs_summary());
    u.cx.simulate_keystrokes("cmd-4"); 
    assert_eq!(u.read(|s| s.screen), Screen::Big);
}

#[test]
fn welcome_skipped_without_scan() {
    for button in ["escape", "tab tab enter", "shift-tab enter", "tab tab tab tab tab enter"] {
        let mut u = Test::profile(|_| {});
        u.press(button);
        u.wait();
        assert!(!u.read(|s| s.welcome) && !already_scan(&u) && !welcomed_again(&u), "{button}");
        assert!(u.available(&menu::ScanAgain));
    }
    let mut u = Test::profile(|_| {});
    let b = u.cx.debug_bounds("skip-welcome").unwrap();
    u.cx.simulate_click(b.center(), Modifiers::default());
    assert!(!u.read(|s| s.welcome) && !already_scan(&u) && !welcomed_again(&u));
    let mut u = Test::profile(|_| {});
    u.press("enter"); 
    u.wait();
    assert!(already_scan(&u));
}

#[test]
fn welcome_stays_can_skipped_if_failed_saved() {
    let mut u = Test::profile(|home| fs::create_dir_all(home.join(crate::channel::DATA_DIR).join("settings.tmp")).unwrap());
    u.press("enter");
    u.wait();
    assert!(!u.read(|s| s.welcome) && already_scan(&u) && welcomed_again(&u));
    assert!(u.read(|s| s.notification.as_ref().is_some_and(|k| k.text.to_string().starts_with("could not save the setting"))));
}

#[test]
fn welcome_load_at_app_window_smallest() {
    let mut u = Test::profile(|_| {});
    u.cx.simulate_resize(size(px(window_state::SMALLEST.0), px(window_state::SMALLEST.1)));
    u.cx.update(|w, cx| w.draw(cx).clear());
    let b = u.cx.debug_bounds("start-welcome").unwrap();
    assert!(f32::from(b.bottom()) < window_state::SMALLEST.1 - 16., "{b:?}");
}

#[test]
fn location_project_detected_and_replaced_before_scan() {
    let mut u = Test::profile(|home| fs::create_dir(home.join("Projects")).unwrap());
    assert!(u.read(|s| !s.folder_exists.is_empty() && s.hub.cfg.project.current().dev_roots == [u.home.join("Projects")]));
    let v = u.v();
    u.press("tab");
    assert!(u.cx.update(|w, cx| v.read(cx).focus_ring_folder.is_focused(w)));
    let new = u.home.join("Kode Saya");
    fs::create_dir(&new).unwrap();
    u.change(|s, cx| s.set_folder(&[&new], cx));
    assert!(u.read(|s| s.welcome && s.error_folder.is_none()) && !already_scan(&u));
    assert_eq!(Config::load_from(&u.home).unwrap().project.current().dev_roots, [new]);
    u.press("escape");
    assert!(!already_scan(&u));
    u.press("cmd-,");
    assert!(u.cx.debug_bounds("select-folder").is_some());
    let reset = u.cx.debug_bounds("source-folder").unwrap();
    u.cx.simulate_click(reset.center(), Modifiers::default());
    u.wait();
    assert_eq!(Config::load_from(&u.home).unwrap().project.current().dev_roots, [u.home.join("Projects")]);
    assert!(!already_scan(&u));
}

#[test]
fn folder_failed_not_changing_selection_or_starting_scan() {
    let mut u = Test::profile(|_| {});
    assert!(u.read(|s| s.folder_exists.is_empty()));
    let cursor = u.read(|s| s.hub.cfg.project.current().dev_roots[0].clone());
    for folder in [u.home.join("hilang"), u.home.clone(), u.home.join("Library")] {
        if folder.ends_with("Library") { fs::create_dir_all(&folder).unwrap(); }
        u.change(|s, cx| s.set_folder(&[&folder], cx));
        assert!(u.read(|s| s.error_folder.is_some() && s.hub.cfg.project.current().dev_roots[0] == cursor));
        assert!(!already_scan(&u));
    }
    u.cx.simulate_resize(size(px(window_state::SMALLEST.0), px(window_state::SMALLEST.1)));
    u.cx.update(|w, cx| w.draw(cx).clear());
    let b = u.cx.debug_bounds("start-welcome").unwrap();
    assert!(f32::from(b.bottom()) < window_state::SMALLEST.1 - 8., "{b:?}");
}

#[test]
fn replace_folder_discarding_destination_old_and_scan_again() {
    let mut u = Test::new();
    let new = u.home.join("Code");
    fs::create_dir(&new).unwrap();
    u.items(&[(777, Category::Dev, Level::Safe, "lama", 200, "Rust")]);
    u.state(|k| k.big = Searching::Running { again: false });
    u.change(|s, cx| s.set_folder(&[&new], cx));
    assert!(u.read(|s| s.error_folder.is_some() && s.chosen.contains(&777)));
    u.state(|k| k.big = Searching::Pending);
    u.change(|s, cx| s.set_folder(&[&new], cx));
    u.wait();
    assert!(already_scan(&u));
    assert!(u.read(|s| s.error_folder.is_none() && !s.chosen.contains(&777) && !s.hub.view().items.contains_key(&777)));
    assert!(u.home.join("lama").exists());
}

fn click_project(u: &mut Test, id: &'static str) {
    u.click_button(id);
}

#[test]
fn project_welcome_save_cancel_and_edit_at_settings() {
    let mut u = Test::profile(|home| {
        for name in ["Alpha", "Beta", ".hidden"] {
            fs::create_dir_all(home.join("Development").join(name)).unwrap();
        }
    });
    u.cx.simulate_resize(size(px(800.), px(480.)));
    u.press("tab tab enter");
    assert!(u.read(|s| s.editor_project.is_some()));
    assert!(!u.available(&menu::ScanAgain));
    click_project(&mut u, "project-active-0");
    u.press("escape");
    assert!(u.read(|s| s.editor_project.is_none() && !s.hub.cfg.project.file().exists()));
    click_project(&mut u, "set-project");
    click_project(&mut u, "project-active-0");
    click_project(&mut u, "project-protected-1");
    click_project(&mut u, "save-project");
    assert!(u.read(|s| s.welcome && s.editor_project.is_none()) && !already_scan(&u));
    let project = Config::load_from(&u.home).unwrap().project.current();
    let (a, b) = (u.home.join("Development/Alpha"), u.home.join("Development/Beta"));
    assert_eq!(project.active, [a.clone()]);
    assert!(project.allowed_build(&a) && project.protected.contains(&b) && !project.allowed_build(&b));
    u.press("escape");
    u.open(Screen::Settings);
    click_project(&mut u, "set-project");
    click_project(&mut u, "project-normal-0");
    click_project(&mut u, "save-project");
    let project = Config::load_from(&u.home).unwrap().project.current();
    assert!(project.active.is_empty() && project.known);
    assert_eq!(project.protected, [b]);
    assert!(!already_scan(&u));
}

#[test]
fn editor_keeping_config_and_scan_again_after_save() {
    let content = "# aturan manual\ndev_root = \"~/Projects\"\nprotected = [\"Alpha\"]\n";
    let mut u = Test::profile(|home| {
        for name in ["Alpha", "Beta"] { fs::create_dir_all(home.join("Projects").join(name)).unwrap(); }
        let profile = home.join(crate::channel::DATA_DIR);
        fs::create_dir_all(&profile).unwrap();
        fs::write(profile.join("config.toml"), content).unwrap();
        let settings = Config::load_from(home).unwrap().settings;
        settings.welcome_done().unwrap();
        settings.summary_done().unwrap();
    });
    u.items(&[(991, Category::Dev, Level::Safe, "lama", 555, "Rust")]);
    u.open(Screen::Settings);
    click_project(&mut u, "set-project");
    click_project(&mut u, "project-active-0");
    click_project(&mut u, "project-active-1");
    click_project(&mut u, "save-project");
    u.wait();
    let project = Config::load_from(&u.home).unwrap().project.current();
    assert_eq!(project.active, [u.home.join("Projects/Beta")]);
    assert!(project.protected.contains(&u.home.join("Projects/Alpha")));
    assert_eq!(fs::read_to_string(u.home.join(crate::channel::DATA_DIR).join("config.toml")).unwrap(), content);
    assert!(already_scan(&u) && !u.chosen().contains(&991));
}

#[test]
fn editor_stays_open_when_project_gone() {
    let mut u = Test::profile(|home| fs::create_dir_all(home.join("Projects/Alpha")).unwrap());
    click_project(&mut u, "set-project");
    click_project(&mut u, "project-active-0");
    fs::rename(u.home.join("Projects/Alpha"), u.home.join("Projects/Beta")).unwrap();
    click_project(&mut u, "save-project");
    assert!(u.read(|s| s.editor_project.is_some() && !s.hub.cfg.project.file().exists()));
    u.press("escape");
    assert!(u.read(|s| s.welcome && s.editor_project.is_none()));
}

#[test]
fn permission_disk_waiting_work_and_only_scan_once() {
    let mut u = Test::new();
    u.items(&[(7, Category::Cache, Level::Note, "tertutup", 1, "")]);
    u.state(|k| k.items.get_mut(&7).unwrap().locked = true);
    u.open(Screen::Settings);
    u.click("permission-disk", Modifiers::default());
    assert!(u.read(|s| s.waiting_permission == Some(Permission::Disk)));
    u.state(|k| k.job = Some((Job::Clean, "".into())));
    u.change(|s, cx| s.back_permission(cx));
    assert!(u.read(|s| s.again_permission == Some(Permission::Disk) && s.hub.view().items[&7].locked));
    u.state(|k| k.job = None);
    u.wait();
    assert!(u.read(|s| s.again_permission.is_none() && !s.hub.view().items.contains_key(&7)));
    u.items(&[(8, Category::Cache, Level::Safe, "baru", 1, "")]);
    u.change(|s, cx| s.back_permission(cx));
    u.wait();
    assert!(u.read(|s| s.hub.view().items.contains_key(&8)));
}

#[test]
fn permission_finder_loading_again_trash_without_deleting_or_scan_disk() {
    let mut u = Test::profile(|home| fs::create_dir(home.join(".Trash")).unwrap());
    u.press("escape");
    let file = u.home.join(".Trash/contoh");
    fs::write(&file, "isi").unwrap();
    u.state(|k| k.trash = Some(Err(Error::Forbidden)));
    u.open(Screen::Settings);
    u.click("permission-finder", Modifiers::default());
    assert!(u.read(|s| s.waiting_permission == Some(Permission::Finder)));
    u.change(|s, cx| s.back_permission(cx));
    u.wait();
    assert!(u.read(|s| matches!(&s.hub.view().trash, Some(Ok(content)) if content.len() == 1)));
    assert!(!already_scan(&u) && file.exists());
}

#[test]
fn summary_after_skip_waiting_outcome_and_only_appears_once() {
    use crate::projects::Mark;
    let mut u = Test::profile(|home| {
        for name in ["Alpha", "Beta"] {
            fs::create_dir_all(home.join("Development").join(name)).unwrap();
        }
    });
    u.cx.simulate_resize(size(px(800.), px(480.)));
    u.press("escape");
    let root = u.home.join("Development");
    u.read(|s| s.hub.cfg.project.mark(&[
        (root.join("Alpha"), Mark::InUse), (root.join("Beta"), Mark::Protected),
    ])).unwrap();
    u.state(|k| k.job = Some((Job::Scan, "".into())));
    let home = u.home.clone();
    u.state(|k| {
        for (id, name) in [(1, "app"), (2, "app/build")] {
            let mut i = Item::new(Category::Dev, home.join(name), Level::Review, "");
            i.size = 4096;
            k.items.insert(id, i);
        }
        for n in 0..41 {
            let mut i = Item::new(Category::Cache, home.join(format!("blocked-{}", n % 40)), Level::Note, "");
            i.locked = true;
            k.items.insert(n + 3, i);
        }
        k.already_scan = true;
    });
    assert!(u.read(|s| s.dialog.is_none()));
    u.state(|k| k.job = None);
    u.read(|s| {
        let Some(Dialog::ScanFirst(r)) = &s.dialog else { panic!("ringkasan tidak muncul") };
        assert_eq!((r.count, r.size, r.collapsed.len()), (1, 4096, 40));
        assert_eq!(r.protected, [("~/Development/Alpha".into(), true), ("~/Development/Beta".into(), false)]);
    });
    let b = u.cx.debug_bounds("content-summary").unwrap();
    assert!(b.size.height <= px(211.) && b.bottom() < px(430.), "{b:?}");
    u.press("escape");
    assert!(!Config::load_from(&home).unwrap().settings.needs_summary());
    u.press("cmd-r");
    u.wait();
    assert!(u.read(|s| s.dialog.is_none()));
}

#[test]
fn developer_changing_mode_without_changing_selection_or_mixing_cache() {
    let mut u = Test::profile(|home| {
        fs::create_dir(home.join("Development")).unwrap();
        let profile = home.join(crate::channel::DATA_DIR);
        fs::create_dir_all(&profile).unwrap();
        fs::write(profile.join("settings.json"), "{}").unwrap();
    });
    u.cx.simulate_resize(size(px(800.), px(480.)));
    let [a,b] = u.read(|s| [0,1].map(|j| s.kind[j].clone()));
    u.items(&[(1, Category::Dev, Level::Safe, "a", 40, &a),
        (2, Category::Active, Level::Review, "b", 10, &b),
        (3, Category::Dev, Level::Safe, "c", 25, &a),
        (4, Category::Cache, Level::Safe, "cache", 90, &a)]);
    let root = u.home.join("Development");
    u.state(|k| {
        for (id, i) in &mut k.items {
            if *id != 4 { i.project = Some(root.join(if *id == 3 { "two/api" } else { "one/api" })); }
        }
    });
    u.open(Screen::Developer);
    let toggle = |u: &mut Test, id| {
        let b = u.cx.debug_bounds(id).unwrap();
        u.cx.simulate_click(b.center(), Modifiers::default());
    };
    toggle(&mut u, "by-project");
    assert_eq!(u.chosen(), [1,3,4]);
    u.click("group:one/api", CMD);
    assert_eq!(u.chosen(), [3,4]);
    u.click("group:two/api", SHIFT);
    assert_eq!(u.chosen(), [1,3]);
    u.click("group:one/api", Modifiers::default());
    assert_eq!(u.shown(), [1,2]);
    let recap = u.cx.debug_bounds("project-recap").unwrap();
    assert!(recap.right() <= px(800.) && recap.bottom() < px(400.));
    u.press("escape");
    u.click("group:Shared caches & SDKs", Modifiers::default());
    assert_eq!(u.shown(), [4]);
    
    assert!(u.read(|s| s.project_open().is_none() && s.title_page().to_string() == "Shared caches & SDKs"));
    u.press("escape");
    toggle(&mut u, "by-technology");
    assert_eq!(u.chosen(), [1,3]);
    u.click(format!("group:{a}").leak(), Modifiers::default());
    assert_eq!(u.shown(), [1,3,4]);
}

#[test]
fn project_with_dependency_protected_only_can_reviewed() {
    let mut u = Test::new();
    let root = u.read(|s| s.hub.cfg.project.current().dev_roots[0].join("mobile"));
    u.items(&[(1, Category::Active, Level::Note, "deps", 1 << 30, "JavaScript")]);
    u.state(|k| {
        let i = k.items.get_mut(&1).unwrap();
        i.project = Some(root);
        i.dependency = true;
    });
    u.open(Screen::Developer);
    let b = u.cx.debug_bounds("by-project").unwrap();
    u.cx.simulate_click(b.center(), Modifiers::default());
    u.click("group:mobile", Modifiers::default());
    assert!(u.cx.debug_bounds("project-recap").is_some());
    assert_eq!(u.shown(), [1]);
    u.press("cmd-a");
    assert!(u.chosen().is_empty());
}

#[test]
fn suggestion_not_saving_automatic_and_project_old_can_pinned() {
    let mut u = Test::profile(|home| {
        let root = home.join("Projects");
        fs::create_dir_all(root.join("Alpha")).unwrap();
        fs::create_dir(root.join("Dormant")).unwrap();
        fs::write(root.join("Alpha/app.ts"), "x").unwrap();
    });
    u.cx.simulate_resize(size(px(800.), px(480.)));
    click_project(&mut u, "set-project");
    click_project(&mut u, "search-active");
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert!(u.cx.debug_bounds("suggestion-0").is_some());
    assert!(u.cx.debug_bounds("suggestion-1").is_none());
    assert!(u.read(|s| !s.hub.cfg.project.file().exists()));
    click_project(&mut u, "project-active-1");
    click_project(&mut u, "save-project");
    let saved = || Config::load_from(&u.home).unwrap().project.current();
    assert_eq!(saved().active, [u.home.join("Projects/Dormant")]);
    assert!(!already_scan(&u));
    click_project(&mut u, "set-project");
    click_project(&mut u, "search-active");
    click_project(&mut u, "project-normal-0");
    u.press("escape");
    assert_eq!(Config::load_from(&u.home).unwrap().project.current().active.len(), 1);
    click_project(&mut u, "set-project");
    click_project(&mut u, "project-normal-0");
    click_project(&mut u, "save-project");
    assert!(Config::load_from(&u.home).unwrap().project.current().active.is_empty());
}

#[test]
fn check_git_at_project_able_refreshed_without_changing_selection() {
    let mut u = Test::new();
    let root = u.read(|s| s.hub.cfg.project.current().dev_roots[0].join("git-ui"));
    fs::create_dir_all(&root).unwrap();
    assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(&root).status().unwrap().success());
    u.items(&[(1, Category::Dev, Level::Safe, "build", 800, "Rust")]);
    u.state(|k| k.items.get_mut(&1).unwrap().project = Some(root.clone()));
    u.open(Screen::Developer);
    click_project(&mut u, "by-project");
    click_project(&mut u, "group:git-ui");
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert!(u.cx.debug_bounds("risiko-git-0").is_some());
    assert!(u.cx.debug_bounds("risiko-git-1").is_none());
    fs::write(root.join("main.rs"), "x").unwrap();
    click_project(&mut u, "retry-git");
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert!(u.cx.debug_bounds("risiko-git-1").is_some());
    assert_eq!(u.chosen(), [1]);
}

#[test]
fn project_at_inside_monorepo_using_reason_from_repo_parent() {
    let mut u = Test::new();
    let root = u.read(|s| s.hub.cfg.project.current().dev_roots[0].clone());
    let [web, release] = ["mono/apps/web", "without-git"].map(|x| root.join(x));
    for p in [&web, &release] { fs::create_dir_all(p).unwrap(); }
    assert!(std::process::Command::new("git").args(["init", "-q"]).current_dir(root.join("mono")).status().unwrap().success());
    u.items(&[(1, Category::Active, Level::Review, "build", 800, "Rust"), (2, Category::Dev, Level::Safe, "lain", 400, "Rust")]);
    u.state(|k| for (id, p) in [(1, &web), (2, &release)] { k.items.get_mut(&id).unwrap().project = Some(p.clone()); });
    u.open(Screen::Developer);
    click_project(&mut u, "by-project");
    click_project(&mut u, "group:without-git");
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert!(u.cx.debug_bounds("retry-git").is_some());
    assert!(u.cx.debug_bounds("repo-parent").is_none() && u.cx.debug_bounds("risiko-git-0").is_none());
    u.press("escape");
    click_project(&mut u, "group:mono/apps/web");
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert!(u.cx.debug_bounds("repo-parent").is_some() && u.cx.debug_bounds("risiko-git-0").is_some());
}

#[test]
fn some_location_at_welcome_developer_and_settings() {
    let mut u = Test::profile(|home| {
        for name in ["Projects", "Kode"] {
            let app = home.join(name).join("app");
            fs::create_dir_all(app.join("node_modules")).unwrap();
            fs::write(app.join("package.json"), "{}").unwrap();
            fs::write(app.join("node_modules/index.js"), "x").unwrap();
        }
        let profile = home.join(crate::channel::DATA_DIR);
        fs::create_dir_all(&profile).unwrap();
        fs::write(profile.join("config.toml"), "min_mb = 0").unwrap();
    });
    u.cx.simulate_resize(size(px(800.), px(480.)));
    let [cursor, second, child] = ["Projects", "Kode", "Kode/app"].map(|p| u.home.join(p));
    u.change(|s, cx| s.add_folder(&[second.clone(), child.clone(), cursor.clone()], cx));
    assert!(!already_scan(&u));
    assert_eq!(Config::load_from(&u.home).unwrap().project.current().dev_roots, [cursor.clone(), second.clone(), child]);
    u.cx.update(|w, cx| w.draw(cx).clear());
    let b = u.cx.debug_bounds("start-welcome").unwrap();
    assert!(b.bottom() < px(464.), "{b:?}");
    click_project(&mut u, "lepas-folder-1");
    assert_eq!(u.read(|s| s.hub.cfg.project.current().dev_roots.clone()), [cursor.clone(), second.join("app")]);
    u.change(|s, cx| s.add_folder(std::slice::from_ref(&second), cx));
    click_project(&mut u, "lepas-folder-1");
    click_project(&mut u, "set-project");
    click_project(&mut u, "search-active");
    u.cx.update(|w, cx| w.draw(cx).clear());
    for id in ["suggestion-0", "suggestion-1"] { assert!(u.cx.debug_bounds(id).is_some(), "{id}"); }
    u.press("escape");
    click_project(&mut u, "start-welcome");
    u.wait();
    u.press("escape");
    u.open(Screen::Developer);
    click_project(&mut u, "by-project");
    u.cx.update(|w, cx| w.draw(cx).clear());
    for id in ["group:~/Projects/app", "group:~/Kode/app"] { assert!(u.cx.debug_bounds(id).is_some(), "{id}"); }
    u.open(Screen::Settings);
    click_project(&mut u, "lepas-folder-0");
    u.wait();
    assert_eq!(Config::load_from(&u.home).unwrap().project.current().dev_roots, [second.clone()]);
    let outcome = u.read(|s| s.hub.view().items.values().filter_map(|i| i.project.clone()).collect::<Vec<_>>());
    assert_eq!(outcome, [second.join("app")]);
    assert!(cursor.join("app/node_modules/index.js").exists());
}

#[test]
fn location_offline_not_blocking_change_folder_other() {
    let mut u = Test::profile(|_| {});
    let [one, two, three] = ["Satu", "Dua", "Tiga"].map(|p| u.home.join(p));
    for p in [&one, &two, &three] { fs::create_dir(p).unwrap(); }
    u.change(|s, cx| s.add_folder(&[one.clone(), two.clone()], cx));
    fs::remove_dir(&one).unwrap();
    u.change(|s, cx| s.add_folder(std::slice::from_ref(&three), cx));
    assert_eq!(Config::load_from(&u.home).unwrap().project.current().dev_roots, [one, two.clone(), three.clone()]);
    click_project(&mut u, "set-project");
    assert!(u.read(|s| s.editor_project.is_some()));
    u.press("escape");
    click_project(&mut u, "lepas-folder-0");
    assert_eq!(Config::load_from(&u.home).unwrap().project.current().dev_roots, [two, three]);
}

#[test]
fn copy_command_workspace_from_detail_project_without_running() {
    let mut u = Test::new();
    let mono = u.home.join("Development/Tim Saya");
    let web = mono.join("apps/web");
    fs::create_dir_all(&web).unwrap();
    fs::write(mono.join("package.json"), r#"{"private":true,"workspaces":["apps/*"]}"#).unwrap();
    fs::write(mono.join("pnpm-lock.yaml"), "").unwrap();
    fs::write(web.join("package.json"), "{}").unwrap();
    u.items(&[(1, Category::Dev, Level::Safe, "deps", 600, "JavaScript")]);
    u.state(|k| {
        let i = k.items.get_mut(&1).unwrap();
        i.project = Some(web.clone());
        i.path = web.join("node_modules");
        i.dependency = true;
    });
    u.cx.simulate_resize(size(px(800.), px(480.)));
    u.open(Screen::Developer);
    click_project(&mut u, "by-project");
    click_project(&mut u, "group:Tim Saya/apps/web");
    click_project(&mut u, "salin-perintah-0");
    let clipboard = |u: &mut Test| u.cx.update(|_, cx| cx.read_from_clipboard().and_then(|x| x.text()));
    assert_eq!(clipboard(&mut u), Some(format!("cd '{}' && pnpm install --frozen-lockfile", mono.display())));
    fs::write(web.join("package-lock.json"), "{}").unwrap();
    click_project(&mut u, "retry-git");
    click_project(&mut u, "salin-perintah-0");
    assert_eq!(clipboard(&mut u), Some(format!("cd '{}' && npm ci", web.display())));
    assert_eq!(u.chosen(), [1]);
    assert!(!web.join("node_modules").exists() && !mono.join("node_modules").exists());
    assert!(!u.read(|s| s.waiting_root || s.dialog.is_some()));
}

#[test]
fn commit_at_detail_waiting_confirm_and_not_choosing_file_new() {
    let mut u = Test::new();
    let repo = u.home.join("Development/Uji commit");
    fs::create_dir_all(&repo).unwrap();
    let git = |args: &[&str]| {
        let outcome = std::process::Command::new("git").current_dir(&repo).args(args).output().unwrap();
        assert!(outcome.status.success(), "{args:?}");
        String::from_utf8(outcome.stdout).unwrap().trim().to_string()
    };
    git(&["init", "-q", "-b", "main"]);
    for (key, value) in [("user.name", "Tester"), ("user.email", "tester@example.org"), ("commit.gpgSign", "false"), ("core.hooksPath", crate::sys::null_device())] {
        git(&["config", key, value]);
    }
    fs::write(repo.join("a.txt"),"awal").unwrap();
    git(&["add","a.txt"]);
    git(&["commit","-qm","awal"]);
    fs::write(repo.join("a.txt"),"edit").unwrap();
    for i in 0..25 { fs::write(repo.join(format!("baru-{i}.txt")), "baru").unwrap(); }
    u.items(&[(1, Category::Dev, Level::Safe, "build", 800, "Rust")]);
    u.state(|k| k.items.get_mut(&1).unwrap().project = Some(repo.clone()));
    u.cx.simulate_resize(size(px(800.), px(480.)));
    u.open(Screen::Developer);
    click_project(&mut u, "by-project");
    click_project(&mut u, "group:Uji commit");
    click_project(&mut u, "commit");
    assert!(u.read(|s| matches!(s.dialog, Some(Dialog::Commit))));
    assert!(!u.available(&menu::ScanAgain));
    click_project(&mut u, "send-commit"); 
    assert!(u.read(|s| !s.commit.running));
    u.press("escape");
    assert!(u.read(|s| s.dialog.is_none()));
    assert_eq!(git(&["diff","--cached","--name-only"]), "");
    click_project(&mut u, "commit");
    u.cx.update(|w, cx| w.draw(cx).clear());
    let bounds = u.cx.debug_bounds("send-commit").unwrap();
    assert!(bounds.bottom() < px(464.) && bounds.right() < px(800.), "{bounds:?}");
    u.cx.simulate_input("pesan awal");
    u.press("cmd-a");
    u.cx.simulate_input("Perbaiki layar 📦");
    assert_eq!(u.read(|s| s.commit.message.text.clone()), "Perbaiki layar 📦");
    click_project(&mut u, "file-commit-1");
    assert_eq!(git(&["log", "-1", "--format=%s"]), "awal");
    click_project(&mut u, "send-commit");
    assert!(u.read(|s| s.commit.running));
    u.press("escape");
    assert!(u.read(|s| matches!(s.dialog, Some(Dialog::Commit))));
    u.wait();
    u.cx.run_until_parked();
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert!(u.cx.debug_bounds("result-commit").is_some());
    assert_eq!(git(&["log", "-1", "--format=%s"]), "Perbaiki layar 📦");
    assert_eq!(git(&["diff","HEAD^","HEAD","--name-only"]), "a.txt\nbaru-0.txt");
    click_project(&mut u, "cancel-commit");
    assert!(u.read(|s| s.dialog.is_none() && s.filter_app.input.query.is_empty()));
    assert_eq!(u.chosen(), [1]);
}

#[test]
fn sync_conflict_show_file_then_continue_and_push() {
    let mut u = Test::new();
    let repo = u.home.join("Development/Uji sync");
    fs::create_dir_all(&repo).unwrap();
    let run = |dir: &std::path::Path, args: &[&str]| {
        let outcome = std::process::Command::new("git").current_dir(dir).args(args).output().unwrap();
        assert!(outcome.status.success(), "{args:?}: {}", String::from_utf8_lossy(&outcome.stderr));
        String::from_utf8(outcome.stdout).unwrap().trim().to_string()
    };
    let git = |args: &[&str]| run(&repo, args);
    let adjust = |dir: &std::path::Path| {
        for (key, value) in [("user.name", "Tester"), ("user.email", "tester@example.org"), ("commit.gpgSign", "false"), ("core.hooksPath", crate::sys::null_device())] {
            run(dir, &["config", key, value]);
        }
    };
    git(&["init", "-q", "-b", "main"]);
    adjust(&repo);
    fs::write(repo.join("a.txt"), "awal").unwrap();
    git(&["add", "a.txt"]);
    git(&["commit", "-qm", "awal"]);
    let remote = u.home.join("Development/uji-remote.git");
    fs::create_dir(&remote).unwrap();
    run(&remote, &["init", "-q", "--bare", "-b", "main"]);
    git(&["remote", "add", "origin", &crate::sys::for_git(&remote)]);
    git(&["push", "-q", "-u", "origin", "main"]);
    let other = u.home.join("Development/uji-lain");
    run(&u.home.join("Development"), &["clone", "-q", &crate::sys::for_git(&remote), &crate::sys::for_git(&other)]);
    adjust(&other);
    fs::write(other.join("a.txt"), "remote").unwrap();
    run(&other, &["commit", "-qam", "remote"]);
    run(&other, &["push", "-q", "origin", "main"]);
    fs::write(repo.join("a.txt"), "lokal").unwrap();
    u.items(&[(1, Category::Dev, Level::Safe, "target", 800, "Rust")]);
    u.state(|k| k.items.get_mut(&1).unwrap().project = Some(repo.clone()));
    u.cx.simulate_resize(size(px(800.), px(480.)));
    u.open(Screen::Developer);
    click_project(&mut u, "by-project");
    click_project(&mut u, "group:Uji sync");
    u.change(|s, cx| s.prepare_commit(repo.clone(), crate::git::commit::Method::Sync, cx));
    assert!(u.read(|s| matches!(s.dialog, Some(Dialog::Commit))));
    u.cx.simulate_input("Perbaiki konflik");
    click_project(&mut u, "send-commit");
    assert!(u.read(|s| s.commit.running));
    u.wait();
    u.cx.update(|w, cx| w.draw(cx).clear());
    
    assert!(u.cx.debug_bounds("conflict-local-0").is_some());
    assert!(u.cx.debug_bounds("conflict-remote-0").is_some());
    assert!(u.cx.debug_bounds("conflict-editor-0").is_some());
    let remote_head = run(&remote, &["rev-parse", "HEAD"]);
    assert_eq!(git(&["log", "-1", "--format=%s"]), "Perbaiki konflik");
    assert_eq!(run(&other, &["rev-parse", "HEAD"]), remote_head);
    
    click_project(&mut u, "conflict-continue");
    u.wait();
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert!(u.cx.debug_bounds("conflict-local-0").is_some());
    assert_eq!(git(&["log", "-1", "--format=%s"]), "Perbaiki konflik");
    
    click_project(&mut u, "conflict-local-0");
    assert!(u.read(|s| s.commit.running));
    u.wait();
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert_eq!(fs::read_to_string(repo.join("a.txt")).unwrap(), "lokal");
    assert!(u.cx.debug_bounds("conflict-edit-0").is_some());
    click_project(&mut u, "conflict-continue");
    assert!(u.read(|s| s.commit.running));
    u.wait();
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert!(u.cx.debug_bounds("result-commit").is_some());
    assert_eq!(git(&["rev-parse", "HEAD"]), run(&remote, &["rev-parse", "HEAD"]));
    let parent = git(&["log", "-1", "--format=%P"]);
    assert_eq!(parent.split(' ').count(), 2, "{parent}");
    assert_eq!(fs::read_to_string(repo.join("a.txt")).unwrap(), "lokal");
    click_project(&mut u, "cancel-commit");
    assert!(u.read(|s| s.dialog.is_none()));
}

#[test]
fn sync_conflict_cancel_and_offer_when_opened_again() {
    let mut u = Test::new();
    let repo = u.home.join("Development/Uji batal");
    fs::create_dir_all(&repo).unwrap();
    let run = |dir: &std::path::Path, args: &[&str]| {
        let outcome = std::process::Command::new("git").current_dir(dir).args(args).output().unwrap();
        assert!(outcome.status.success(), "{args:?}: {}", String::from_utf8_lossy(&outcome.stderr));
        String::from_utf8(outcome.stdout).unwrap().trim().to_string()
    };
    let git = |args: &[&str]| run(&repo, args);
    let adjust = |dir: &std::path::Path| {
        for (key, value) in [("user.name", "Tester"), ("user.email", "tester@example.org"), ("commit.gpgSign", "false"), ("core.hooksPath", crate::sys::null_device())] {
            run(dir, &["config", key, value]);
        }
    };
    git(&["init", "-q", "-b", "main"]);
    adjust(&repo);
    fs::write(repo.join("a.txt"), "awal").unwrap();
    git(&["add", "a.txt"]);
    git(&["commit", "-qm", "awal"]);
    let remote = u.home.join("Development/uji-remote.git");
    fs::create_dir(&remote).unwrap();
    run(&remote, &["init", "-q", "--bare", "-b", "main"]);
    git(&["remote", "add", "origin", &crate::sys::for_git(&remote)]);
    git(&["push", "-q", "-u", "origin", "main"]);
    let other = u.home.join("Development/uji-lain");
    run(&u.home.join("Development"), &["clone", "-q", &crate::sys::for_git(&remote), &crate::sys::for_git(&other)]);
    adjust(&other);
    fs::write(other.join("a.txt"), "remote").unwrap();
    run(&other, &["commit", "-qam", "remote"]);
    run(&other, &["push", "-q", "origin", "main"]);
    fs::write(repo.join("a.txt"), "lokal").unwrap();
    u.items(&[(1, Category::Dev, Level::Safe, "target", 800, "Rust")]);
    u.state(|k| k.items.get_mut(&1).unwrap().project = Some(repo.clone()));
    u.cx.simulate_resize(size(px(800.), px(480.)));
    u.open(Screen::Developer);
    click_project(&mut u, "by-project");
    click_project(&mut u, "group:Uji batal");
    u.change(|s, cx| s.prepare_commit(repo.clone(), crate::git::commit::Method::Sync, cx));
    u.cx.simulate_input("Perbaiki konflik");
    click_project(&mut u, "send-commit");
    assert!(u.read(|s| s.commit.running));
    u.wait();
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert!(u.cx.debug_bounds("conflict-abort").is_some());
    let before = git(&["rev-parse", "HEAD"]);
    let remote_head = run(&remote, &["rev-parse", "HEAD"]);
    
    click_project(&mut u, "cancel-commit");
    assert!(u.read(|s| s.dialog.is_none()));
    fs::write(repo.join("z.txt"), "bebas").unwrap();
    
    click_project(&mut u, "retry-git");
    let mut shown = false;
    for _ in 0..200 {
        u.cx.update(|w, cx| w.draw(cx).clear());
        u.cx.run_until_parked();
        if u.read(|s| s.dialog.is_some()) {
            shown = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(shown, "dialog konflik harus ditawarkan saat proyek dibuka lagi");
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert!(u.cx.debug_bounds("conflict-local-0").is_some());
    assert!(u.cx.debug_bounds("conflict-abort").is_some());
    
    click_project(&mut u, "conflict-abort");
    assert!(u.read(|s| s.commit.running));
    u.wait();
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert!(u.cx.debug_bounds("result-commit").is_some());
    assert_eq!(git(&["rev-parse", "HEAD"]), before);
    assert!(!repo.join(".git/MERGE_HEAD").exists());
    assert!(!repo.join(".git/togok-sync").exists());
    assert_eq!(fs::read_to_string(repo.join("a.txt")).unwrap(), "lokal");
    assert_eq!(fs::read_to_string(repo.join("z.txt")).unwrap(), "bebas");
    assert_eq!(run(&remote, &["rev-parse", "HEAD"]), remote_head);
    assert_eq!(git(&["status", "--porcelain", "--untracked-files=no"]), "");
    
    click_project(&mut u, "cancel-commit");
    click_project(&mut u, "retry-git");
    for _ in 0..20 {
        u.cx.update(|w, cx| w.draw(cx).clear());
        u.cx.run_until_parked();
    }
    assert!(u.read(|s| s.dialog.is_none()));
}

#[test]
#[ignore]
fn sleep_until_killed() {
    std::thread::sleep(Duration::from_secs(60));
}

#[test]
fn uninstall_running_app_asks_quit_first() {
    let mut u = Test::new();
    let app = u.home.join("Applications/Kopi.app");
    fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
    let program = app.join("Contents/MacOS/kip");
    fs::copy(std::env::current_exe().unwrap(), &program).unwrap();
    let mut run = std::process::Command::new(&program).args(["--ignored", "--exact", "ui::window_tests::sleep_until_killed"]).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(200));
    let note = t!("Installed with Homebrew. Then also run: brew uninstall --cask kopi");
    let entry = AppEntry { name: "Kopi".into(), path: app.clone(), id: "com.contoh.Kopi".into(), measured: true, note: Some(note), ..Default::default() };
    u.state(|k| k.app = Some(vec![entry]));
    u.change(|s, cx| s.tidy_app(vec![app.clone()], cx));
    let d = u.read(|s| match &s.dialog {
        Some(Dialog::AppRunning(n, _, _, brew, _)) => Some((n.clone(), brew.clone())),
        _ => None,
    });
    assert_eq!(d, Some(("Kopi".to_string(), Some("kopi".to_string()))));
    let _ = run.kill();
    let _ = run.wait();
}

#[cfg(windows)]
#[test]
fn uninstall_program_files_asks_to_continue_as_administrator() {
    if crate::sys::privileged() {
        return;
    }
    let mut u = Test::new();
    let root = PathBuf::from(std::env::var_os("ProgramFiles").expect("ProgramFiles"));
    let app = root.join("CPUID");
    let entry = AppEntry { name: "CPUID".into(), path: app.clone(), id: "cpuid".into(), measured: true, ..Default::default() };
    u.state(|k| k.app = Some(vec![entry]));
    u.change(|s, cx| s.tidy_app(vec![app.clone()], cx));
    assert!(u.read(|s| matches!(&s.dialog, Some(Dialog::NeedsPrivilege(name, path)) if name == "CPUID" && path == &app)));
    assert!(u.read(|s| s.hub.view().job.is_none()));
    let b = u.cx.debug_bounds("cancel").unwrap();
    u.cx.simulate_click(b.center(), Modifiers::default());
    u.cx.run_until_parked();
    assert!(u.read(|s| s.dialog.is_none()));
}

#[cfg(windows)]
#[test]
fn stash_delete_asks_to_continue_as_administrator_when_locked() {
    if crate::sys::privileged() {
        return;
    }
    let mut u = Test::new();
    u.stash(&[("locked", "A")]);
    let path = u.read(|s| s.hub.view().quarantine[0].content.quarantine.clone());
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "x").unwrap();
    let user = std::env::var("USERNAME").unwrap();
    assert!(crate::sys::command("icacls").arg(&path).arg("/deny").arg(format!("{user}:(D)")).status().unwrap().success());
    u.open(Screen::Quarantine);
    u.click("baris:locked", CMD);
    let b = u.cx.debug_bounds("stash-delete").unwrap();
    u.cx.simulate_click(b.center(), Modifiers::default());
    u.click_button("lanjut");
    assert!(u.read(|s| matches!(&s.dialog, Some(Dialog::NeedsPrivilegeStash(paths, false)) if paths == &vec![path.clone()])));
    let b = u.cx.debug_bounds("cancel").unwrap();
    u.cx.simulate_click(b.center(), Modifiers::default());
    u.cx.run_until_parked();
    assert!(u.read(|s| s.dialog.is_none()));
    assert!(path.exists());
    let _ = crate::sys::command("icacls").arg(&path).arg("/remove:d").arg(&user).status();
}

#[cfg(windows)]
#[test]
fn uninstall_user_app_with_machine_registry_does_not_restart() {
    let mut u = Test::new();
    let app = u.home.join("Applications/Gitok");
    fs::create_dir_all(&app).unwrap();
    fs::write(app.join("Gitok.exe"), "x").unwrap();
    let entry = AppEntry {
        name: "Gitok".into(),
        path: app.clone(),
        id: "gitok".into(),
        measured: true,
        registry: vec![r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Gitok_is1".into()],
        ..Default::default()
    };
    u.state(|k| k.app = Some(vec![entry]));
    u.change(|s, cx| s.tidy_app(vec![app.clone()], cx));
    assert!(u.read(|s| s.dialog.is_none()));
    assert!(u.read(|s| s.hub.view().job.is_some() || s.hub.view().outcome.is_some()));
}
#[test]
fn stash_leftover_asks_separately_then_cancel_keeps_files() {
    let mut u = Test::new();
    let home = u.home.clone();
    let data = home.join("Library/Application Support/Kopi");
    fs::create_dir_all(&data).unwrap();
    fs::write(data.join("a"), "x").unwrap();
    let path = home.join("Applications/com.contoh.Kopi.app");
    let entry = AppEntry { name: "Kopi".into(), path: path.clone(), id: "com.contoh.Kopi".into(), data: vec![(data.clone(), 1)], leftover: true, measured: true, ..Default::default() };
    u.state(|k| k.app = Some(vec![entry]));
    u.change(|s, cx| { s.view_leftover = true; s.tidy_app(vec![path.clone()], cx); });
    assert!(u.read(|s| matches!(s.dialog, Some(Dialog::StashLeftover(_)))));
    assert!(u.read(|s| s.hub.view().job.is_none()));
    let b = u.cx.debug_bounds("cancel").unwrap();
    u.cx.simulate_click(b.center(), Modifiers::default());
    u.cx.run_until_parked();
    assert!(u.read(|s| s.dialog.is_none()));
    assert!(data.join("a").exists(), "batal membiarkan file sisa di tempatnya");
    u.change(|s, cx| s.tidy_app(vec![path.clone()], cx));
    let b = u.cx.debug_bounds("lanjut").unwrap();
    u.cx.simulate_click(b.center(), Modifiers::default());
    u.wait();
    assert!(!data.exists(), "file dipindah setelah konfirmasi");
    assert_eq!(u.read(|s| s.hub.view().outcome.as_ref().unwrap().1.count), 1);
}
#[test]
fn outcome_keeps_measured_space_apart_from_item_size() {
    let space = |a: u64, b: u64| t!("Free space: {0} before, {1} after.", size_ui(a), size_ui(b)).to_string();
    let deleted = t!("{0} deleted, {1}.", item(2), size_ui(2048)).to_string();
    let h = Outcome { count: 2, size: 2048, free: Some((1_000_000, 3_000_000)), ..Default::default() };
    let s = messages::title_outcome(Job::Delete, &h).unwrap();
    assert!(s.contains(&deleted), "{s}");
    assert!(s.ends_with(&space(1_000_000, 3_000_000)), "{s}");
    let same = Outcome { count: 2, size: 2048, free: Some((5_000, 5_000)), ..Default::default() };
    assert!(messages::title_outcome(Job::Delete, &same).unwrap().ends_with(&space(5_000, 5_000)));
    let stash = Outcome { count: 1, size: 2048, free: Some((5_000, 5_000)), ..Default::default() };
    assert!(!messages::title_outcome(Job::Clean, &stash).unwrap().contains("Free space"));
}
#[test]
fn outcome_lists_skipped_and_failed_with_history_link() {
    let mut u = Test::new();
    u.state(|k| {
        k.history = vec![crate::history::Operation { id: "1".into(), time: 0, action: Kind::Restore, content: vec![] }];
        k.outcome = Some((Job::Restore, Outcome {
            count: 1, size: 10,
            via: vec![("~/A".into(), "still in use".into())],
            failed_items: vec![("~/B".into(), "gone".into())],
            ..Default::default()
        }));
    });
    u.open(Screen::History);
    u.click_button("history-delete");
    assert!(u.read(|s| s.filter_history.active()));
    u.open(Screen::Quarantine);
    let b = u.cx.debug_bounds("outcome-history").expect("tautan History tampil");
    u.cx.simulate_click(b.center(), Modifiers::default());
    u.cx.run_until_parked();
    assert_eq!(u.read(|s| s.screen), Screen::History);
    assert!(!u.read(|s| s.filter_history.active()));
}

fn history_window() -> Test {
    use crate::history::{Recorder, file};
    let mut u = Test::new();
    let hub = u.read(|s| s.hub.clone());
    let original = u.home.join("Development/Café/target");
    let copy = u.home.join("Rescue/target-copy");
    for action in [Kind::Stash, Kind::Restore, Kind::Delete, Kind::Uninstall, Kind::Cleanup, Kind::Empty] {
        let mut recorder = Recorder::start(&hub.cfg, action).unwrap();
        if action == Kind::Restore {
            recorder.record_path(&u.home.join("Other/archive.zip"), 4096, "Big file".into(), String::new()).unwrap();
            let content = Content {
                origin: original.clone(), quarantine: u.home.join("stash/target"), size: 1024,
                deleted_partial: false, kind: "Rust".into(), reason: String::new(), at_risk: false,
            };
            recorder.restored(&content, &copy, &hub.cfg).unwrap();
        } else {
            let path = if action == Kind::Stash { original.clone() } else { u.home.join("Other/data") };
            recorder.record_path(&path, 1024, "Build".into(), String::new()).unwrap();
        }
    }
    assert!(file(&hub.cfg).exists());
    hub.reload();
    u.cx.simulate_resize(size(px(800.), px(480.)));
    u.open(Screen::History);
    u
}

#[test]
fn history_finds_original_and_restored_paths_and_keeps_the_whole_entry() {
    let mut u = history_window();
    assert!(u.available(&menu::Find));
    let clear = u.cx.debug_bounds("delete-history").unwrap().center();
    u.press("cmd-f");
    u.cx.simulate_input("~/development/CAFÉ");
    u.press("enter");
    assert_eq!(u.history_entries(), [1, 0]);
    let paths = u.read(|s| s.filter_history.history_entries(&s.hub.view().history)
        .map(|(_, _, path)| s.hub.cfg.short(path.unwrap())).collect::<Vec<_>>());
    assert_eq!(paths, ["~/Development/Café/target", "~/Development/Café/target"]);
    u.cx.simulate_click(clear, Modifiers::default());
    assert!(u.read(|s| s.dialog.is_none()));
    u.click_button("history-restore");
    assert_eq!(u.history_entries(), [1]);
    u.click_button("history-entry-1");
    assert_eq!(u.read(|s| s.screen), Screen::Operation(1));
    u.cx.update(|w, cx| w.draw(cx).clear());
    let first = u.cx.debug_bounds("baris:target-copy").unwrap();
    let other = u.cx.debug_bounds("baris:archive.zip").unwrap();
    assert!(first.bottom() <= other.top() && other.bottom() <= px(480.));
    u.press("escape");
    assert_eq!(u.read(|s| s.screen), Screen::History);
    assert_eq!(u.history_entries(), [1]);
    assert_eq!(u.read(|s| s.filter_history.input.text.clone()), "~/development/CAFÉ");
    let id = u.read(|s| s.hub.view().history[1].id.to_uppercase());
    for text in ["rescue/target-copy", "big", &id] {
        u.press("cmd-f");
        u.cx.simulate_input(text);
        u.press("enter");
        assert_eq!(u.history_entries(), [1], "{text}");
    }
    u.press("cmd-f");
    u.cx.simulate_input("missing");
    u.press("enter");
    assert!(u.history_entries().is_empty());
    u.cx.simulate_click(clear, Modifiers::default());
    assert!(u.read(|s| s.dialog.is_none()));
    u.click_button("reset-filter");
    assert!(!u.read(|s| s.filter_history.active()));
    assert_eq!(u.history_entries(), [5, 4, 3, 2, 1, 0]);
}

#[test]
fn history_filters_each_action_and_clears_only_after_confirmation() {
    let mut u = history_window();
    let clear = u.cx.debug_bounds("delete-history").unwrap().center();
    for (n, id) in ["history-stash", "history-restore", "history-delete", "history-uninstall", "history-cleanup", "history-empty"].iter().enumerate() {
        let bounds = u.cx.debug_bounds(id).unwrap();
        assert!(bounds.right() <= px(800.) && bounds.size.width > px(0.));
        u.click_button(id);
        assert_eq!(u.history_entries(), [n], "{id}");
        u.cx.simulate_click(clear, Modifiers::default());
        assert!(u.read(|s| s.dialog.is_none()));
    }
    u.click_button("history-all");
    u.click_button("delete-history");
    assert!(u.read(|s| matches!(s.dialog, Some(Dialog::DeleteHistory))));
    assert_eq!(u.read(|s| s.dialog_history().title.to_string()), "Clear all 6 history entries?");
    u.press("escape");
    let hub = u.read(|s| s.hub.clone());
    assert_eq!(crate::history::read(&hub.cfg).len(), 6);
    let scans = crate::measurements::read(&hub.cfg).unwrap().len();
    u.click_button("delete-history");
    u.click_button("lanjut");
    u.wait();
    assert!(hub.view().history.is_empty() && crate::history::read(&hub.cfg).is_empty());
    assert_eq!(crate::measurements::read(&hub.cfg).unwrap().len(), scans);
    assert!(!u.available(&menu::Find));
    u.cx.simulate_click(clear, Modifiers::default());
    assert!(u.read(|s| s.dialog.is_none()));
}

#[test]
fn stash_search_limits_bulk_actions_and_keeps_hidden_selection() {
    let mut u = Test::new();
    u.stash(&[("other","A"),("one.zip","B"),("two.zip","B")]);
    u.open(Screen::Quarantine);
    u.click("baris:other", CMD);
    assert!(u.available(&menu::Find));
    u.press("cmd-f");
    u.cx.simulate_input("zip");
    assert_eq!(u.read(|s| s.filter().input.query.clone()), "zip");
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert_eq!(u.read(|s| s.coverage().to_string()), "1 selected item is hidden and won’t be processed.");
    assert!(u.cx.debug_bounds("baris:one.zip").is_some());
    assert!(u.cx.debug_bounds("preview:2").is_some());
    u.press("enter cmd-a");
    assert_eq!(u.read(|s| s.select_quarantine.len()), 3);
    let b = u.cx.debug_bounds("stash-delete").unwrap();
    u.cx.simulate_click(b.center(), Modifiers::default());
    assert!(u.read(|s| matches!(&s.dialog, Some(Dialog::DeleteStash(paths)) if paths.len() == 2 && paths.iter().all(|p| name(p).ends_with(".zip")))));
    u.press("escape cmd-f");
    u.cx.simulate_input("/asal/missing");
    u.press("enter");
    assert!(!u.available(&menu::SelectAll));
    assert!(u.read(|s| s.hub.view().quarantine.iter().all(|c| !s.filter_stash.stash(c))));
    assert_eq!(u.read(|s| s.select_quarantine.len()), 3);
}

#[test]
fn restore_session_reviews_only_that_session_and_cancel_preserves_selection() {
    let mut u = Test::new();
    u.stash(&[("first", "A"), ("second", "A"), ("third", "B")]);
    u.state(|k| {
        k.quarantine[0].session.set_file_name("20261223-121314-1");
        k.quarantine[1].content.size = 2048;
        k.quarantine[2].content.size = 1024;
    });
    u.open(Screen::Quarantine);
    u.click("baris:first", CMD);
    let bounds = u.cx.debug_bounds("restore-session-0").unwrap();
    u.cx.simulate_click(bounds.center(), Modifiers::default());
    let b = u.cx.debug_bounds("destination-1").unwrap();
    u.cx.simulate_click(b.center(), Modifiers::default());
    let p = u.cx.update(|w, _| palette(w));
    u.change(|s, cx| {
        let Some(Dialog::RestoreStash(review)) = &s.dialog else { panic!("missing review") };
        assert_eq!(review.mode, crate::quarantine::RestoreMode::KeepBoth);
        assert_eq!(review.items.iter().map(|c| name(&c.content.origin)).collect::<Vec<_>>(), ["second", "third"]);
        assert_eq!(s.dialog_restore(&p, review, cx).title.to_string(), "Restore 2 items, 3 KB?");
        s.close_dialog(cx);
    });
    assert_eq!(u.read(|s| s.select_quarantine.len()), 1);
    assert_eq!(u.read(|s| s.hub.view().quarantine.len()), 3);
}

#[test]
fn stash_reminder_is_opt_in_and_review_does_not_select_or_delete() {
    let mut u = Test::new();
    u.stash(&[("old", "A"), ("fresh", "A"), ("unknown", "A")]);
    u.state(|k| {
        k.quarantine[0].session.set_file_name("20000101-010101-1");
        k.quarantine[0].content.size = 2048;
        k.quarantine[1].session.set_file_name(chrono::Local::now().format("%Y%m%d-%H%M%S").to_string());
        k.quarantine[2].session.set_file_name("legacy");
    });
    assert!(u.read(|s| s.stash_reminder().is_none()));
    u.change(|s, cx| {
        s.hub.cfg.settings.set_stash_reminder_days(Some(30)).unwrap();
        cx.notify();
    });
    assert_eq!(Config::load_from(&u.home).unwrap().settings.stash_reminder_days(), Some(30));
    assert_eq!(u.read(|s| s.stash_reminder().unwrap().to_string()), "1 item in Stash for 30+ days · 2 KB still on disk");
    let b = u.cx.debug_bounds("review-stash").unwrap();
    u.cx.simulate_click(b.center(), Modifiers::default());
    assert!(u.read(|s| s.screen == Screen::Quarantine && s.select_quarantine.is_empty() && s.dialog.is_none()));
    assert_eq!(u.read(|s| s.hub.view().quarantine.len()), 3);
    u.read(|s| s.hub.cfg.settings.set_stash_reminder_days(None).unwrap());
    assert!(u.read(|s| s.stash_reminder().is_none()));
}

fn explorer_fixture() -> Test {
    let mut u = Test::new();
    let path = u.home.join("Disk");
    fs::create_dir_all(path.join("A")).unwrap();
    fs::create_dir_all(path.join("B/Inner")).unwrap();
    fs::write(path.join("A/large"), vec![1u8; 100_000]).unwrap();
    fs::write(path.join("B/Inner/example.txt"), b"test").unwrap();
    u.open(Screen::Explorer);
    u.change(|s, cx| {
        s.explorer.volumes = vec![crate::explorer::Volume {
            name: "Fixture".into(), path, total: 100_000_000, available: 15_000_000, internal: Some(false),
        }];
        cx.notify();
    });
    let b = u.cx.debug_bounds("baris:Disk").unwrap();
    u.cx.simulate_click(b.center(), Modifiers::default());
    u.cx.run_until_parked();
    u
}

#[test]
fn explorer_chart_list_back_and_breadcrumb_share_selection() {
    let mut u = explorer_fixture();
    let selected = |u: &Test| u.read(|s| name(&s.explorer.selected().unwrap().path));
    let click = |u: &mut Test, id| {
        let b = u.cx.debug_bounds(id).unwrap_or_else(|| panic!("missing {id}"));
        u.cx.simulate_click(b.center(), Modifiers::default());
        u.cx.run_until_parked();
    };
    assert_eq!(selected(&u), "A");
    click(&mut u, "segment-1");
    assert_eq!(selected(&u), "B");
    click(&mut u, "baris:A");
    assert_eq!(selected(&u), "A");
    click(&mut u, "baris:B");
    click(&mut u, "open-folder");
    assert_eq!(selected(&u), "Inner");
    click(&mut u, "open-folder");
    assert_eq!(selected(&u), "example.txt");
    click(&mut u, "explorer-back");
    assert_eq!(selected(&u), "Inner");
    click(&mut u, "crumb-0");
    assert_eq!(selected(&u), "B");
    u.press("escape");
    assert_eq!(u.read(|s| s.explorer.depth()), 0);
}

#[test]
fn space_previews_active_path_but_never_intercepts_search_or_dialog() {
    let mut u = explorer_fixture();
    u.press("space");
    assert_eq!(u.read(|s| s.previewed.clone()), Some(u.home.join("Disk/A")));
    big(&mut u);
    u.click("baris:a.iso", Modifiers::default());
    u.press("space");
    assert_eq!(u.read(|s| s.previewed.clone()), Some(u.home.join("a.iso")));
    u.change(|s, _| s.previewed = None);
    u.press("cmd-f space");
    assert!(u.read(|s| s.previewed.is_none()));
    u.cx.simulate_input("zip");
    u.press("enter space");
    assert!(u.read(|s| s.previewed.is_none()));
    u.stash(&[("preview.txt","File")]);
    u.open(Screen::Quarantine);
    u.click("baris:preview.txt", Modifiers::default());
    u.press("space");
    assert_eq!(u.read(|s| s.previewed.clone()), Some(u.home.join("stash/20261224-205441-1/preview.txt")));
    u.change(|s, cx| { s.previewed = None; s.open_dialog(Dialog::DeleteHistory, cx); });
    u.press("space");
    assert!(u.read(|s| s.previewed.is_none()));
}

#[test]
fn scan_history_clear_requires_confirmation_and_off_prevents_recording() {
    let mut u = Test::new();
    assert_eq!(u.read(|s| s.hub.view().measurements.len()), 1);
    u.open(Screen::Settings);
    u.change(|s, cx| s.open_dialog(Dialog::TrimMeasurements(None), cx));
    u.press("escape");
    assert_eq!(u.read(|s| s.hub.view().measurements.len()), 1);
    u.change(|s, cx| s.open_dialog(Dialog::TrimMeasurements(Some(0)), cx));
    let b = u.cx.debug_bounds("lanjut").unwrap();
    u.cx.simulate_click(b.center(), Modifiers::default());
    assert_eq!(u.read(|s| s.hub.cfg.settings.measurement_limit()), 0);
    u.read(|s| assert!(s.hub.scan()));
    u.wait();
    assert!(u.read(|s| s.hub.view().measurements.is_empty()));
}

#[test]
fn compare_scans_only_offers_matching_coverage() {
    let mut u = Test::new();
    u.state(|k| k.measurements = [1, 2, 1, 1].map(|scope| crate::measurements::Summary { scope, ..Default::default() }).to_vec());
    u.open(Screen::History);
    for id in ["compare-scans", "compare-0-0"] {
        let b = u.cx.debug_bounds(id).unwrap();
        u.cx.simulate_click(b.center(), Modifiers::default());
    }
    assert_eq!(u.read(|s| (s.screen, s.compare_start)), (Screen::Changes, Some(0)));
    let b = u.cx.debug_bounds("compare-1-0").unwrap();
    u.cx.simulate_click(b.center(), Modifiers::default());
    assert_eq!(u.read(|s| s.compare_end), Some(2));
    u.press("escape");
    assert_eq!(u.read(|s| s.screen), Screen::History);
}

#[test]
fn status_defaults_to_off_and_toggles_without_starting_scan() {
    let mut u = Test::new();
    u.change(|s, cx| {
        assert!(s.status.labels.is_empty());
        s.hub.cfg.settings.set_menu_bar(true).unwrap();
        s.sync_status(cx);
        assert_eq!(s.status.labels.len(), 8);
        assert!(s.status.labels[1].ends_with(" free"));
        assert!(s.status.labels[2].contains("Stash"));
        assert!(s.status.labels[3].starts_with("Last scan"));
        s.hub.cfg.settings.set_menu_bar(false).unwrap();
        s.sync_status(cx);
        assert!(s.status.labels.is_empty() && s.status.refresh.is_none());
        assert!(!s.hub.view().scan());
    });
}

#[test]
fn capacity_checks_are_opt_in_and_do_not_schedule_scans() {
    let mut u = Test::new();
    assert!(!status::low((0, 0), 10));
    assert!(!status::low((100 * GB, 5 * GB), 5));
    assert!(status::low((100 * GB, 5 * GB), 10));
    u.change(|s, cx| {
        let before = s.hub.view().measurements.len();
        s.hub.cfg.settings.set_low_space_gb(10).unwrap();
        s.sync_status(cx);
        assert!(s.status.refresh.is_some());
        s.status.refresh = Some(Instant::now() - Duration::from_secs(61));
        s.sync_status(cx);
        assert!(s.status.refresh.unwrap().elapsed() < Duration::from_secs(1));
        s.hub.cfg.settings.set_low_space_gb(0).unwrap();
        s.sync_status(cx);
        assert!(s.status.refresh.is_none());
        let version = s.hub.view().version;
        s.sync_status(cx);
        assert_eq!(s.hub.view().version, version);
        assert_eq!(s.hub.view().measurements.len(), before);
    });
}

#[test]
fn about_opens_from_settings_and_returns_without_opening_links() {
    let mut u = Test::new();
    assert!(u.available(&menu::About));
    u.open(Screen::Settings);
    let b = u.cx.debug_bounds("about").unwrap();
    u.cx.simulate_click(b.center(), Modifiers::default());
    assert_eq!(u.read(|s| s.screen), Screen::About);
    for selector in ["about-version", "about-developer", "contributors", "support-0", "support-1", "support-2"] {
        assert!(u.cx.debug_bounds(selector).is_some());
    }
    u.press("escape");
    assert_eq!(u.read(|s| s.screen), Screen::Settings);
}

#[test]
fn finished_scan_shows_how_long_it_took() {
    let mut u = Test::new();
    assert!(u.read(|s| s.hub.view().already_scan && s.hub.view().scan_took.is_some()));
    assert_eq!(u.read(|s| s.screen), Screen::Main);
    assert!(u.cx.debug_bounds("scan-duration").is_some());
    u.open(Screen::Big);
    u.wait();
    assert!(u.read(|s| s.hub.view().big_took.is_some()));
    assert!(u.cx.debug_bounds("big-duration").is_some());
}

#[test]
fn window_buttons_follow_the_platform_titlebar() {
    let mut u = Test::new();
    let shown = cfg!(windows);
    assert_eq!(u.cx.debug_bounds("window-minimize").is_some(), shown);
    assert_eq!(u.cx.debug_bounds("window-maximize").is_some(), shown);
    assert_eq!(u.cx.debug_bounds("window-close").is_some(), shown);
}

fn stash_paths(hub: &Hub, paths: &[PathBuf]) -> PathBuf {
    let items: Vec<_> = paths.iter().map(|path| {
        let mut item = Item::new(Category::Dev, path.clone(), Level::Safe, "uji");
        item.size = 1;
        item
    }).collect();
    let moved = crate::quarantine::relocate(&items, &hub.cfg).unwrap();
    assert!(moved.skipped.is_empty(), "{:?}", moved.skipped);
    hub.reload();
    moved.session.unwrap()
}

fn strip_history_identity(cfg: &Config) {
    let path = crate::history::file(cfg);
    let text = fs::read_to_string(&path).unwrap();
    let out = text.lines().filter(|line| !line.is_empty()).map(|line| {
        let mut value: serde_json::Value = serde_json::from_str(line).unwrap();
        if let Some(object) = value.as_object_mut() {
            object.remove("session");
            object.remove("item");
        }
        serde_json::to_string(&value).unwrap()
    }).collect::<Vec<_>>().join("\n");
    fs::write(path, out + "\n").unwrap();
}

#[test]
fn history_show_in_stash_opens_the_remaining_version() {
    let mut u = Test::new();
    let hub = u.read(|s| s.hub.clone());
    let kopi = u.home.join("Development/kopi/target");
    let lain = u.home.join("Development/lain/target");
    fs::create_dir_all(u.home.join("Development/kopi")).unwrap();
    fs::create_dir_all(u.home.join("Development/lain")).unwrap();
    fs::write(u.home.join("Development/kopi/Cargo.toml"), "[package]\nname = \"kopi\"\n").unwrap();
    fs::write(u.home.join("Development/lain/Cargo.toml"), "[package]\nname = \"lain\"\n").unwrap();
    fs::create_dir_all(kopi.join("v1")).unwrap();
    fs::write(kopi.join("v1/a"), "first").unwrap();
    let first_session = stash_paths(&hub, &[kopi.clone()]);
    fs::create_dir_all(kopi.join("v2")).unwrap();
    fs::write(kopi.join("v2/a"), "second").unwrap();
    fs::create_dir_all(&lain).unwrap();
    fs::write(lain.join("b"), "other").unwrap();
    let second_session = stash_paths(&hub, &[kopi.clone(), lain.clone()]);
    let first = hub.view().quarantine.iter().find(|c| c.session == first_session).cloned().unwrap();
    let rescue = u.home.join("Rescue");
    fs::create_dir_all(&rescue).unwrap();
    assert!(hub.restore_reviewed(vec![first], crate::quarantine::RestoreMode::Folder(rescue.clone())));
    u.wait();
    hub.reload();
    u.change(|s, cx| s.sync(cx));

    let remaining: Vec<_> = hub.view().quarantine.iter().map(|c| c.content.origin.clone()).collect();
    assert_eq!(remaining.len(), 2);
    assert!(remaining.contains(&kopi) && remaining.contains(&lain));
    assert!(rescue.join("target/v1/a").exists());
    assert_eq!(fs::read_to_string(rescue.join("target/v1/a")).unwrap(), "first");
    let second = hub.view().quarantine.iter().find(|c| c.session == second_session && c.content.origin == kopi).unwrap().content.quarantine.clone();
    let other = hub.view().quarantine.iter().find(|c| c.content.origin == lain).unwrap().content.quarantine.clone();

    u.open(Screen::History);
    u.press("cmd-f");
    u.cx.simulate_input("development/kopi/target");
    u.press("enter");
    let old = u.history_entries();
    assert!(old.contains(&0) && old.contains(&1) && old.contains(&2), "{old:?}");
    u.click_button("reset-filter");
    u.press("cmd-f");
    u.cx.simulate_input("rescue/target");
    u.press("enter");
    assert_eq!(u.history_entries(), [2]);
    u.click_button("reset-filter");

    u.click_button("history-entry-0");
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert!(u.cx.debug_bounds("restored-to").is_some());
    assert_eq!(u.read(|s| s.screen), Screen::Operation(0));
    u.press("escape");

    u.change(|s, _| { s.select_quarantine.insert(other.clone()); });
    let kopi_idx = hub.view().history[1].content.iter().position(|b| b.path == kopi).unwrap();
    u.click_button("history-entry-1");
    u.cx.update(|w, cx| w.draw(cx).clear());
    if kopi_idx == 0 {
        assert!(u.cx.debug_bounds("show-in-stash-1-0").is_some());
        u.click_button("show-in-stash-1-0");
    } else {
        assert!(u.cx.debug_bounds("show-in-stash-1-1").is_some());
        u.click_button("show-in-stash-1-1");
    }
    u.wait();
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert_eq!(u.read(|s| s.screen), Screen::Quarantine);
    assert_eq!(u.read(|s| s.stash_focus.clone()), Some(second.clone()));
    assert!(u.cx.debug_bounds("stash-focus").is_some());
    assert_eq!(u.read(|s| s.select_quarantine.clone()), HashSet::from([other.clone()]));
    assert!(!u.read(|s| s.select_quarantine.contains(&second)));
    assert!(u.read(|s| s.open.iter().any(|(session, _)| session == &second_session)));
    assert_eq!(hub.view().quarantine.iter().filter(|c| c.content.origin == kopi).count(), 1);

    strip_history_identity(&hub.cfg);
    hub.reload();
    u.change(|s, cx| s.sync(cx));
    let history = hub.view().history.clone();
    assert_eq!(crate::history::afterwards(&history, 0, &history[0].content[0]), Some(crate::history::Follow::Unconfirmed));
    assert_eq!(crate::history::afterwards(&history, 1, history[1].content.iter().find(|b| b.path == kopi).unwrap()), Some(crate::history::Follow::Unconfirmed));
    u.open(Screen::History);
    u.click_button("history-entry-0");
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert_eq!(u.read(|s| s.screen), Screen::Operation(0));
    assert!(u.cx.debug_bounds("history-unconfirmed").is_some());
    assert!(u.cx.debug_bounds("show-in-stash-0-0").is_none());
    u.press("escape");
    u.click_button("history-entry-1");
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert_eq!(u.read(|s| s.screen), Screen::Operation(1));
    let lain_idx = history[1].content.iter().position(|b| b.path == lain).unwrap();
    if lain_idx == 0 {
        assert!(u.cx.debug_bounds("show-in-stash-1-0").is_some());
    } else {
        assert!(u.cx.debug_bounds("show-in-stash-1-1").is_some());
    }
    u.open(Screen::Quarantine);
    assert!(u.read(|s| s.stash_focus.is_none()));

    let unique = u.home.join("Development/kopi/node_modules");
    fs::write(u.home.join("Development/kopi/package.json"), "{}").unwrap();
    fs::write(u.home.join("Development/kopi/package-lock.json"), "{}").unwrap();
    fs::create_dir_all(&unique).unwrap();
    fs::write(unique.join("c"), "unique").unwrap();
    stash_paths(&hub, std::slice::from_ref(&unique));
    strip_history_identity(&hub.cfg);
    hub.reload();
    u.change(|s, cx| s.sync(cx));
    let unique_item = hub.view().quarantine.iter().find(|c| c.content.origin == unique).unwrap().content.quarantine.clone();
    let unique_entry = hub.view().history.iter().position(|t| t.action == Kind::Stash && t.content.iter().any(|b| b.path == unique)).unwrap();
    u.open(Screen::Operation(unique_entry));
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert!(unique_entry == 3, "{unique_entry}");
    assert!(u.cx.debug_bounds("show-in-stash-3-0").is_some());
    u.click_button("show-in-stash-3-0");
    u.wait();
    u.cx.update(|w, cx| w.draw(cx).clear());
    assert_eq!(u.read(|s| s.stash_focus.clone()), Some(unique_item));
    assert!(u.read(|s| !s.select_quarantine.contains(s.stash_focus.as_ref().unwrap())));
}
