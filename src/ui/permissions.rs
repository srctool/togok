
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Permission { Disk, Finder }

impl AppWindow {
    pub(super) fn open_permission(&mut self, permission: Permission, cx: &mut Context<Self>) {
        self.waiting_permission = Some(permission);
        cx.open_url(match permission {
            Permission::Disk => "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles",
            Permission::Finder => "x-apple.systempreferences:com.apple.preference.security?Privacy_Automation",
        });
    }

    pub(super) fn back_permission(&mut self, cx: &mut Context<Self>) {
        if let Some(permission) = self.waiting_permission.take() {
            self.again_permission = Some(permission);
            self.check_permission(cx);
        }
    }

    pub(super) fn check_permission(&mut self, cx: &mut Context<Self>) {
        let Some(permission) = self.again_permission else { return };
        if !self.at_front || self.dialog.is_some() || self.editor_project.is_some() || self.busy() {
            return;
        }
        if permission == Permission::Finder && self.hub.seeing_trash() { return; }
        self.again_permission = None;
        match permission {
            Permission::Disk => self.scan_again(cx),
            Permission::Finder => self.hub.load_trash(),
        }
    }

    pub(super) fn settings_permission(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let seeing = self.hub.seeing_trash();
        let k = self.hub.view();
        let limited = k.items.values().any(|i| i.locked && !i.ignored);
        let disk = if k.scan() { t!("Scanning…") }
            else if !k.already_scan { t!("Not scanned") }
            else if limited { t!("Limited access") }
            else { t!("No blocked folders reported") };
        let finder = match &k.trash {
            _ if seeing => t!("Checking…"),
            None => t!("Not checked"),
            Some(Ok(_)) => t!("Trash accessible"),
            Some(Err(Error::Forbidden)) => t!("Finder access denied"),
            Some(Err(_)) => t!("Couldn’t open Finder Trash"),
        };
        let row = |permission, title: Text, status: Text, message: Text, problem| {
            let id = if permission == Permission::Disk { "permission-disk" } else { "permission-finder" };
            let active = k.job.is_none() && (permission == Permission::Disk || !seeing);
            div().flex().items_center().gap_3()
                .child(div().flex_1().min_w_0()
                    .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(title.to_string()))
                    .child(div().note().text_color(if problem { p.yellow } else { p.dim }).child(status.to_string()))
                    .child(div().note().text_color(p.dim).child(message.to_string())))
                .child(components::button(p, id, t!("System Settings…"), active).debug_selector(move || id.into())
                    .when(active, |b| b.on_click(cx.listener(move |s, _, _, cx| s.open_permission(permission, cx)))))
        };
        let access = if crate::sys::privileged() { t!("Administrator") } else { t!("Standard user") };
        div().flex().flex_col().gap_3().px_3()
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t!("{0} permissions", crate::sys::os_name()).to_string()))
            .child(div().note().text_color(p.dim).child(t!("{0} · {1}", crate::sys::os_name(), access).to_string()))
            .child(row(Permission::Disk, t!("Full Disk Access"), disk,
                t!("Lets {0} scan protected app folders. Without it, blocked folders are skipped. Returning starts a scan.", crate::channel::NAME), limited))
            .child(row(Permission::Finder, t!("Automation → Finder"), finder,
                t!("If {0} can’t read Trash directly, it needs Finder to list or empty it. Returning only refreshes the list.", crate::channel::NAME),
                matches!(k.trash, Some(Err(_)))))
    }
}
