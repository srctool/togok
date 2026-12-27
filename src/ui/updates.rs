
use super::*;
use crate::update::Release;

impl AppWindow {
    
    pub(super) fn mark_update_progress(&self, p: &Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        let x = self.hub.view().update_progress.clone();
        let r = x.release?;
        let text = match x.phase {
            Phase::Downloading(n) if n < r.size => t!("Downloading {0}%", percent(n, &r)),
            Phase::Downloading(_) => t!("Verifying..."),
            Phase::Ready => t!("Ready to install"),
            Phase::Memasang | Phase::Installed => t!("Installing..."),
            _ => t!("Update available"),
        };
        let (highlight, light) = (p.path_set, p.text);
        let d = div().pb_2().child(
            div().id("pembaruan").flex().items_center().gap_2().h(px(HEIGHT_MARK)).px_2().rounded_md().note().text_color(p.text).cursor_pointer().tab_index(0)
                .hover(move |s| s.bg(highlight)).active(|s| s.opacity(0.65)).focus_ring(p, move |s| s.bg(highlight).text_color(light))
                .on_click(cx.listener(|s, _, _, cx| s.open(Screen::Settings, cx)))
                .child(div().flex_none().size(px(6.)).rounded_full().bg(p.blue))
                .child(div().flex_1().min_w_0().truncate().child(text.to_string())),
        );
        Some(motion::fold("update-mark", true, true, None, d).into_any_element())
    }

    pub(super) fn settings_update_progress(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let x = self.hub.view().update_progress.clone();
        let source = &self.hub.cfg.source;
        if !crate::channel::PRODUCTION {
            return div().px_3().text_sm()
                .child(div().font_weight(FontWeight::MEDIUM).child(t!("Togok Dev · {0}", &source.version).to_string()))
                .child(div().text_color(p.dim).child(t!("Local build · ~/{0} · GitHub updates disabled", crate::channel::DATA_DIR).to_string()));
        }
        let obstacle = source.target().err().filter(|_| x.release.is_some());
        let version = x.release.as_ref().map(|r| r.version.clone()).unwrap_or_default();
        let desc = match (&x.phase, &x.release) {
            (Phase::Checking, _) => t!("Checking..."),
            (Phase::Downloading(n), Some(r)) if *n < r.size => t!("Downloading {0}, {1} of {2}", version, size_ui(*n), size_ui(r.size)),
            (Phase::Downloading(_), _) => t!("Verifying {0}...", version),
            (Phase::Ready, _) => t!("Version {0} is ready. Togok restarts when you install it.", version),
            (Phase::Memasang | Phase::Installed, _) => t!("Installing {0}...", version),
            (Phase::Found, Some(r)) => t!("Version {0} is available, {1}.", version, size_ui(r.size)),
            (Phase::Latest, _) => t!("You have the latest version."),
            _ => t!("See if there is a newer version."),
        };
        let small = |color: Rgba, text: Text| div().note().text_color(color).child(text.to_string());
        let main = |id: &'static str, text: Text| components::button(p, id, text, true).bg(p.blue).border_color(p.blue).text_color(white());
        let operation = match x.phase {
            Phase::Checking | Phase::Downloading(_) | Phase::Memasang | Phase::Installed => None,
            Phase::Ready => Some(main("pasang", t!("Install")).on_click(cx.listener(|s, _, _, cx| s.start(|x| x.install_update_progress(), cx)))),
            
            Phase::Found if obstacle.is_some() => x.release.clone().map(|r| main("open-release", t!("Open page")).on_click(move |_, _, cx| cx.open_url(&r.page))),
            Phase::Found => Some(main("unduh", t!("Download")).on_click(cx.listener(|s, _, _, cx| s.start(|x| x.fetch_update_progress(), cx)))),
            _ => Some(components::button(p, "periksa", t!("Check now"), true).on_click(cx.listener(|s, _, _, cx| s.start(|x| x.check_update_progress(), cx)))),
        };
        let progress = match (&x.phase, &x.release) {
            (Phase::Downloading(n), Some(r)) => Some(percent(*n, r) as f32 / 100.),
            _ => None,
        };
        let page = x.release.map(|r| components::link(p, "content-release", t!("What's new")).on_click(move |_, _, cx| cx.open_url(&r.page)));
        let automatic = self.hub.cfg.settings.check_automatic();
        div().flex().flex_col().gap_3().px_3().text_sm()
            .child(
                div().flex().items_center().gap_3()
                    .child(
                        div().flex_1().min_w_0()
                            .child(div().font_weight(FontWeight::MEDIUM).child(t!("Version {0}", &source.version).to_string()))
                            .child(small(p.dim, desc))
                            .children(progress.map(|n| div().pt_2().max_w(px(260.)).child(components::track(p, n, p.blue))))
                            .children(obstacle.map(|s| small(p.dim, t!("It cannot be installed from here: {0}.", s))))
                            .children(x.error.map(|s| small(p.error, t!("Failed: {0}.", s)))),
                    )
                    .children(page)
                    .children(operation),
            )
            .child(
                div().flex().items_center().gap_3()
                    .child(
                        div().flex_1().min_w_0()
                            .child(div().font_weight(FontWeight::MEDIUM).child(t!("Check for updates automatically").to_string()))
                            .child(small(p.dim, t!("When Togok opens, and once a day. You decide when to install."))),
                    )
                    .child(div().flex_none().flex().gap_1().children([(true, t!("On")), (false, t!("Off"))].map(|(on, text)| {
                        components::button(p, ("otomatis", on as usize), text, true).when(on == automatic, |d| d.bg(p.blue).border_color(p.blue).text_color(white()))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.notification = s.hub.cfg.settings.set_check_automatic(on).err().map(Message::from);
                                cx.notify();
                            }))
                    }))),
            )
    }
}

const HEIGHT_MARK: f32 = 24.;

fn percent(n: u64, r: &Release) -> usize {
    (n * 100 / r.size.max(1)).min(100) as usize
}
