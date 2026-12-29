use super::*;

#[derive(Default)]
pub(super) struct Status {
    pub(super) labels: Vec<String>,
    pub(super) refresh: Option<Instant>,
    version: u64,
}

const PAGES: [Screen; 4] = [Screen::Main, Screen::Quarantine, Screen::Changes, Screen::Settings];

#[cfg(all(target_os = "macos", not(test)))]
fn update(labels: &[String]) {
    use std::ffi::{CString, c_char};
    unsafe extern "C" {
        fn togok_status_update(labels: *const *const c_char, count: usize);
    }
    let strings: Vec<_> = labels.iter().map(|s| CString::new(s.replace('\0', "�")).unwrap()).collect();
    let ptrs: Vec<_> = strings.iter().map(|s| s.as_ptr()).collect();
    // SAFETY: AppKit copies each title synchronously on the main thread.
    unsafe {
        togok_status_update(ptrs.as_ptr(), ptrs.len());
    }
}

#[cfg(not(all(target_os = "macos", not(test))))]
fn update(_: &[String]) {}

#[cfg(all(target_os = "macos", not(test)))]
fn action() -> usize {
    unsafe extern "C" {
        fn togok_status_action() -> usize;
    }
    // SAFETY: this runs on GPUI's main thread with the status item.
    unsafe { togok_status_action() }
}
#[cfg(not(all(target_os = "macos", not(test))))]
fn action() -> usize {
    0
}

impl AppWindow {
    pub(super) fn sync_status(&mut self, cx: &mut Context<Self>) {
        let enabled = !self.welcome && self.hub.cfg.settings.menu_bar();
        let threshold = self.hub.cfg.settings.low_space_gb();
        if !self.welcome && (enabled || threshold > 0) {
            if self.status.refresh.is_none_or(|t| t.elapsed() >= Duration::from_secs(60)) {
                self.status.refresh = Some(Instant::now());
                self.hub.refresh_disk();
            }
        } else {
            self.status.refresh = None;
        }
        if !enabled {
            if !self.status.labels.is_empty() {
                update(&[]);
                self.status.labels.clear();
            }
            return;
        }
        if self.dialog.is_none()
            && self.editor_project.is_none()
            && let Some(page) = action().checked_sub(1).and_then(|n| PAGES.get(n))
        {
            self.open(*page, cx);
        }
        let k = self.hub.view();
        if self.status.version == k.version && !self.status.labels.is_empty() {
            return;
        }
        self.status.version = k.version;
        let last = k.last_scan.map_or_else(|| t!("No completed scan"), |stamp| t!("Last scan · {0}", time(stamp)));
        let bytes = k.quarantine.iter().map(|c| c.content.size).sum();
        let free = if k.disk.0 == 0 {
            t!("Free space unavailable")
        } else if low(k.disk, threshold) {
            t!("Low space · {0} free", size_ui(k.disk.1))
        } else {
            t!("{0} free", size_ui(k.disk.1))
        };
        let labels = vec![
            crate::channel::NAME.to_owned(),
            free.to_string(),
            t!("Stash · {0}", size_ui(bytes)).to_string(),
            last.to_string(),
            t!("Show Overview").to_string(),
            t!("Open Stash").to_string(),
            t!("Compare Scans").to_string(),
            t!("Settings…").to_string(),
        ];
        drop(k);
        if labels != self.status.labels {
            update(&labels);
            self.status.labels = labels;
        }
    }

    pub(super) fn settings_capacity(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let current = self.hub.cfg.settings.low_space_gb();
        div().flex().items_center().gap_3().px_3().text_sm()
            .child(div().flex_1().min_w_0()
                .child(div().font_weight(FontWeight::MEDIUM).child(t!("Low Space Reminder").to_string()))
                .child(div().note().text_color(p.dim).child(t!("Warn when free space drops below this limit. Checks once a minute while the app is open.").to_string())))
            .child(div().flex().gap_1().children([0u64, 5, 10, 20].map(|limit| {
                let label = if limit == 0 { t!("Off") } else { t!("{0} GB", limit as usize) };
                components::button(p, ("space", limit as usize), label, true)
                    .when(limit == current, |d| d.bg(p.blue).border_color(p.blue).text_color(white()))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.notification = s.hub.cfg.settings.set_low_space_gb(limit).err().map(Message::from);
                        s.status.refresh = None;
                        s.sync_status(cx);
                        cx.notify();
                    }))
            })))
    }

    pub(super) fn settings_status(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let current = self.hub.cfg.settings.menu_bar();
        div()
            .flex()
            .items_center()
            .gap_3()
            .px_3()
            .text_sm()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().font_weight(FontWeight::MEDIUM).child(t!("Show in Menu Bar").to_string()))
                    .child(
                        div().note().text_color(p.dim).child(
                            t!("See free space, Stash size, and the last scan while the app is open.").to_string(),
                        ),
                    ),
            )
            .children([(true, t!("On")), (false, t!("Off"))].map(|(on, label)| {
                components::button(p, ("status", on as usize), label, true)
                    .when(on == current, |d| d.bg(p.blue).border_color(p.blue).text_color(white()))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.notification = s.hub.cfg.settings.set_menu_bar(on).err().map(Message::from);
                        s.sync_status(cx);
                        cx.notify();
                    }))
            }))
    }
}

pub(super) fn low((total, available): (u64, u64), limit: u64) -> bool {
    total > 0 && available < limit.saturating_mul(GB)
}
