
use super::*;

const HEIGHT_MENU: f32 = 26.;
const GAP_MENU: f32 = 2.;

const SEPARATOR: f32 = 13.;


const HEIGHT_FOOTER: f32 = 46.;


fn placement_menu(screen: Screen) -> Option<f32> {
    let mut y = 0.;
    for (target, _, _) in MENU {
        if target == Screen::Settings { continue; }
        if target == Screen::Quarantine { y += SEPARATOR + GAP_MENU; }
        if target == screen.parent() { return Some(y); }
        y += HEIGHT_MENU + GAP_MENU;
    }
    None
}

impl AppWindow {
    pub(super) fn sidebar(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let k = self.hub.view();
        let (total, empty) = k.disk;
        let job = k.job.as_ref().map(|k| k.0);
        let (at_stash, at_trash) = (k.quarantine.len(), k.trash.as_ref().and_then(|s| s.as_ref().ok()).map_or(0, Vec::len));
        let count = |l: Screen| match l {
            Screen::Quarantine => at_stash,
            Screen::Trash => at_trash,
            _ => 0,
        };
        drop(k);
        let current = self.screen.parent();
        let mut menu = div().flex_none().relative().flex().flex_col().gap(px(GAP_MENU));
        if let Some(placement) = placement_menu(current) {
            let highlight = p.path_set;
            menu = menu.child(motion::moving("penanda", None, [placement], motion::FAST, move |[y]| {
                div().absolute().left_0().right_0().top(px(y)).h(px(HEIGHT_MENU)).rounded_md().bg(highlight)
            }));
        }
        let mut settings = None;
        for (i, (target, icon, title)) in MENU.iter().enumerate() {
            if *target == Screen::Quarantine {
                menu = menu.child(div().h(px(SEPARATOR)).flex_none().flex().items_center().px_2()
                    .child(div().w_full().h(px(1.)).bg(p.line)));
            }
            let active = *target == current;
            let (highlight, light, text) = (p.path_set, p.text, if active { p.text } else { p.dim });
            let row = div().id(("menu", i)).flex_none().flex().items_center().gap_2().h(px(HEIGHT_MENU)).px_2().rounded_md().text_size(px(13.)).text_color(text)
                .cursor_pointer().tab_index(0).when(active, |d| d.font_weight(FontWeight::MEDIUM))
                .when(active && *target == Screen::Settings, |d| d.bg(highlight))
                .hover(move |s| s.bg(highlight)).focus_ring(p, move |s| s.text_color(light).bg(highlight))
                .on_click(cx.listener(move |s, _, _, cx| s.open(*target, cx)))
                .child(svg().path(*icon).flex_none().size(px(ICON)).text_color(if active { p.accent } else { p.dim }))
                .child(div().flex_1().child(Text::key(*title, vec![]).to_string()))
                .when(count(*target) > 0, |d| d.child(div().flex_none().text_size(px(11.)).text_color(p.dim).child(count(*target).to_string())));
            if *target == Screen::Settings {
                settings = Some(row);
            } else {
                menu = menu.child(row);
            }
        }
        let low = status::low((total, empty), self.hub.cfg.settings.low_space_gb());
        let used = if total > 0 { 1. - empty as f32 / total as f32 } else { 0. };
        let brand = div().flex_none().flex().items_center().gap_2().px_2().pb_3().child(components::logo(24.)).child(
            div().child(div().text_size(px(14.)).line_height(px(16.)).font_weight(FontWeight::BOLD).child(crate::channel::NAME))
                .child(div().text_size(px(10.)).line_height(px(13.)).text_color(p.dim).child(if crate::channel::PRODUCTION { t!("Keep your {0} light", crate::sys::os_name()) } else { t!("Local build") }.to_string())),
        );
        div().flex_none().w(px(158.)).h_full().flex().flex_col().gap(px(2.)).pt(px(if cfg!(target_os = "macos") { 38. } else { 12. })).pb_4().px_2().bg(p.side).border_r_1().border_color(p.line)
            .child(brand)
            .child(menu)
            .child(div().flex_1())
            .children(self.mark_update_progress(p, cx))
            .children(settings)
            .child(
                div().flex_none().mt_1().pt_2().border_t_1().border_color(p.line).px_2().flex().flex_col().gap_1().text_size(px(11.)).line_height(px(14.)).text_color(p.dim)
                    .children(job.map(|j| self.progress(p, "berjalan", aliases(j)).pb_1()))
                    .child(div().when(low, |d| d.text_color(p.error).font_weight(FontWeight::SEMIBOLD))
                        .child(if low { t!("Low · {0} free", size_ui(empty)) } else if total == 0 { t!("Space unavailable") }
                            else { t!("{0} free", size_ui(empty)) }.to_string()))
                    .child(components::track(p, used, if low { p.error } else if used > 0.9 { p.yellow } else { p.blue }))
                    .child(div().flex().items_center().justify_between()
                        .child(t!("{0}% used", (used * 100.).round() as usize).to_string())
                        .child(div().text_size(px(10.)).child(concat!("v", env!("CARGO_PKG_VERSION"))))),
            )
    }

    pub(super) fn title_page(&self) -> Text {
        match self.screen {
            Screen::About => t!("About"),
            Screen::Changes => t!("Storage Changes"),
            Screen::Explorer => t!("Storage Explorer"),
            Screen::Detail(g) => CLUSTER[g].title(),
            Screen::Kind(j) => self.name_group(j).into(),
            Screen::Info => t!("For your information"),
            Screen::Operation(n) => self.hub.view().history.get(n).map_or(t!("History"), |t| t.title().into()),
            l => MENU.iter().find(|m| m.0 == l).map_or(t!("Overview"), |m| Text::key(m.2, vec![])),
        }
    }

    pub(super) fn head(&self, p: &Palette, title: Text, cx: &mut Context<Self>) -> Div {
        let (parent, light) = (self.screen.parent(), p.text);
        div().flex_none().flex().items_center().gap_3().pt(px(26.)).pb_2().px_6()
            .when(parent != self.screen, |d| {
                d.child(
                    div().id("kembali").text_size(px(12.)).text_color(p.dim).cursor_pointer().tab_index(0)
                        .hover(move |s| s.text_color(light)).focus_ring(p, move |s| s.text_color(light))
                        .on_click(cx.listener(move |s, _, _, cx| s.open(parent, cx)))
                        .child(format!("‹  {}", t!("Back"))),
                )
            })
            .child(motion::enter(("judul", self.screen.number()), self.direction, div().min_w_0().truncate().title_page().child(title.to_string())))
            .when(self.screen == Screen::Settings, |d| {
                d.child(div().flex_1()).child(components::button(p, "about", t!("About"), true)
                    .debug_selector(|| "about".into())
                    .on_click(cx.listener(|s, _, _, cx| s.open(Screen::About, cx))))
            })
            .when(self.screen == Screen::History, |d| {
                d.child(div().flex_1()).child(components::button(p, "changes", t!("Compare Scans"), true)
                    .debug_selector(|| "compare-scans".into())
                    .on_click(cx.listener(|s, _, _, cx| s.open(Screen::Changes, cx))))
            })
            .when(self.screen == Screen::Developer, |d| {
                d.child(div().flex_1()).child(self.mode_developer(p, cx))
            })
            .when(self.screen == Screen::Main, |d| {
                d.child(div().flex_1()).child(Self::button_scan(p, &self.hub.view(), cx))
            })
    }
}

impl AppWindow {
    
    pub(super) fn footer(&self, p: &Palette, bar: Option<Div>) -> Div {
        div().flex_none().h(px(HEIGHT_FOOTER)).overflow_hidden().flex().items_center().gap_3().px_6().border_t_1().border_color(p.line)
            .child(bar.unwrap_or_else(|| div().flex_1()))
    }
}

pub(super) fn caption_bar(window: &Window, p: &Palette) -> Option<Div> {
    if window.is_fullscreen() || !(cfg!(windows) || matches!(window.window_decorations(), Decorations::Client { .. })) {
        return None;
    }
    let controls = window.window_controls();
    let maximized = window.is_maximized();
    let mut bar = div().flex_none().h(px(32.)).w_full().flex().items_center().bg(p.background).child(
        {
            let drag = div().id("window-drag").flex_1().h_full().window_control_area(WindowControlArea::Drag);
            #[cfg(windows)]
            { drag }
            #[cfg(not(windows))]
            {
                drag.on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
                    .on_click(|event, window, _| {
                        if event.click_count() == 2 {
                            window.zoom_window();
                        }
                    })
            }
        },
    );
    if controls.minimize {
        bar = bar.child(caption_button(p, "window-minimize", "window-minimize", t!("Minimize"), WindowControlArea::Min, false, |window| window.minimize_window()));
    }
    if controls.maximize {
        let (id, icon, label) = if maximized { ("window-restore", "window-restore", t!("Restore")) } else { ("window-maximize", "window-maximize", t!("Maximize")) };
        bar = bar.child(caption_button(p, id, icon, label, WindowControlArea::Max, false, toggle_zoom));
    }
    bar = bar.child(caption_button(p, "window-close", "window-close", t!("Close"), WindowControlArea::Close, true, |window| window.remove_window()));
    Some(bar)
}

fn toggle_zoom(window: &mut Window) {
    #[cfg(windows)]
    if window.is_maximized() {
        crate::sys::restore_window();
        window.refresh();
        return;
    }
    window.zoom_window();
}

fn caption_button(p: &Palette, id: &'static str, icon: &'static str, label: Text, area: WindowControlArea, close: bool, action: fn(&mut Window)) -> Stateful<Div> {
    let hover = if close { p.red } else { p.highlight };
    components::hint(
        div().id(id).debug_selector(move || id.into()).flex_none().w(px(46.)).h(px(32.)).flex().items_center().justify_center()
            .cursor_pointer().tab_index(0).window_control_area(area)
            .hover(move |s| s.bg(hover))
            .on_click(move |_, window, cx| {
                action(window);
                cx.stop_propagation();
            })
            .child(svg().path(icon).size(px(12.)).text_color(p.text)),
        label,
    )
}

#[cfg(test)]
mod tests {
    use super::{GAP_MENU, Screen, SEPARATOR, HEIGHT_MENU, placement_menu};

    #[test]
    fn marker_following_group_and_page_parent() {
        let step = HEIGHT_MENU + GAP_MENU;
        assert_eq!(placement_menu(Screen::Main), Some(0.));
        assert_eq!(placement_menu(Screen::Kind(0)), Some(step));
        assert_eq!(placement_menu(Screen::Big), Some(3. * step));
        assert_eq!(placement_menu(Screen::Quarantine), Some(4. * step + SEPARATOR + GAP_MENU));
        assert_eq!(placement_menu(Screen::Operation(0)), placement_menu(Screen::History));
        assert_eq!(placement_menu(Screen::Settings), None);
    }
}
