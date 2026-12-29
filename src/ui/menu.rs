

use super::*;

actions!(togok, [About, OpenSettings, ScanAgain, Find, SelectAll, ShowAtFinder, Revert]);


#[derive(Clone, Copy, Debug, PartialEq, Action)]
#[action(namespace = togok, no_json)]
pub(super) struct ToPage(pub(super) usize);

fn list() -> Vec<Menu> {
    let page = MENU.iter().enumerate().map(|(n, m)| MenuItem::action(Text::key(m.2, vec![]), ToPage(n)));
    vec![
        Menu {
            name: crate::channel::NAME.into(),
            items: vec![MenuItem::action(t!("About {0}", crate::channel::NAME), About), MenuItem::separator(), MenuItem::action(t!("Settings…"), OpenSettings), MenuItem::separator(), MenuItem::action(t!("Quit"), Exit)],
        },
        Menu {
            name: t!("Edit").into(),
            items: vec![
                MenuItem::action(t!("Undo"), Revert),
                MenuItem::separator(),
                MenuItem::action(t!("Select All"), SelectAll),
                MenuItem::action(t!("Find…"), Find),
            ],
        },
        Menu {
            name: t!("View").into(),
            items: page.chain([
                MenuItem::separator(),
                MenuItem::action(t!("Show in Finder"), ShowAtFinder),
                MenuItem::action(t!("Scan Again"), ScanAgain),
            ]).collect(),
        },
    ]
}


pub(super) fn install(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-,", OpenSettings, None),
        KeyBinding::new("cmd-r", ScanAgain, None),
        KeyBinding::new("cmd-f", Find, None),
        KeyBinding::new("cmd-a", SelectAll, None),
        KeyBinding::new("cmd-enter", ShowAtFinder, None),
        KeyBinding::new("cmd-z", Revert, None),
        KeyBinding::new("ctrl-,", OpenSettings, None),
        KeyBinding::new("ctrl-r", ScanAgain, None),
        KeyBinding::new("ctrl-f", Find, None),
        KeyBinding::new("ctrl-a", SelectAll, None),
        KeyBinding::new("ctrl-enter", ShowAtFinder, None),
        KeyBinding::new("ctrl-z", Revert, None),
    ]);
    cx.bind_keys((0..MENU.len()).map(|n| KeyBinding::new(&format!("cmd-{}", (n + 1) % 10), ToPage(n), None)));
    cx.bind_keys((0..MENU.len()).map(|n| KeyBinding::new(&format!("ctrl-{}", (n + 1) % 10), ToPage(n), None)));
    cx.set_menus(list());
    #[cfg(all(target_os = "macos", not(test)))]
    {
        unsafe extern "C" {
            fn togok_menu_return();
        }
        
        unsafe { togok_menu_return() };
    }
}

impl AppWindow {
    
    
    pub(super) fn serve_menu(&self, d: Div, w: &Window, cx: &mut Context<Self>) -> Div {
        if self.dialog.is_some() {
            return d;
        }
        let can_scan = Self::can_scan(&self.hub.view());
        
        let undo = self.notification.as_ref().and_then(|k| k.undo.clone()).filter(|_| !self.focus_ring_find.is_focused(w));
        d.on_action(cx.listener(|s, h: &ToPage, w, cx| s.to_page(MENU[h.0].0, w, cx)))
            .on_action(cx.listener(|s, _: &About, w, cx| s.to_page(Screen::About, w, cx)))
            .on_action(cx.listener(|s, _: &OpenSettings, w, cx| s.to_page(Screen::Settings, w, cx)))
            .when(can_scan, |d| d.on_action(cx.listener(|s, _: &ScanAgain, _, cx| s.scan_again(cx))))
            .when(self.can_select_all(), |d| d.on_action(cx.listener(|s, _: &SelectAll, _, cx| s.select_all(cx))))
            .when_some(undo, |d, u| d.on_action(cx.listener(move |s, _: &Revert, _, cx| s.revert(&u, cx))))
            .when(self.has_filter(), |d| {
                d.on_action(cx.listener(|s, _: &Find, w, cx| {
                    s.focus_ring_find.focus(w);
                    s.filter_mut().input.select_all();
                    cx.notify();
                }))
            })
    }

    
    fn to_page(&mut self, l: Screen, w: &mut Window, cx: &mut Context<Self>) {
        self.focus_ring.focus(w);
        self.open(l, cx);
    }
}
