//! Menu macOS dan pintasannya. Tindakan yang tidak dilayani halaman yang terbuka tampil redup:
//! macOS menanyakannya sebelum menu dibuka, jadi cukup tidak memasang penanganannya.
use super::*;

actions!(togok, [BukaSetelan, PindaiLagi, Cari, PilihSemua, TampilkanDiFinder, Urungkan]);

/// Pindah ke halaman ke-n di sidebar, dihitung dari 0.
#[derive(Clone, Copy, Debug, PartialEq, Action)]
#[action(namespace = togok, no_json)]
pub(super) struct KeHalaman(pub(super) usize);

fn daftar() -> Vec<Menu> {
    let halaman = MENU.iter().enumerate().map(|(n, m)| MenuItem::action(Teks::kunci(m.2, vec![]), KeHalaman(n)));
    vec![
        Menu {
            name: crate::channel::NAME.into(),
            items: vec![MenuItem::action(t!("Settings…"), BukaSetelan), MenuItem::separator(), MenuItem::action(t!("Quit"), Keluar)],
        },
        Menu {
            name: t!("Edit").into(),
            items: vec![
                MenuItem::action(t!("Undo"), Urungkan),
                MenuItem::separator(),
                MenuItem::action(t!("Select All"), PilihSemua),
                MenuItem::action(t!("Find…"), Cari),
            ],
        },
        Menu {
            name: t!("View").into(),
            items: halaman.chain([
                MenuItem::separator(),
                MenuItem::action(t!("Show in Finder"), TampilkanDiFinder),
                MenuItem::action(t!("Scan Again"), PindaiLagi),
            ]).collect(),
        },
    ]
}

/// Pintasan dipasang dulu, supaya ikut tertulis di menunya.
pub(super) fn pasang(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-,", BukaSetelan, None),
        KeyBinding::new("cmd-r", PindaiLagi, None),
        KeyBinding::new("cmd-f", Cari, None),
        KeyBinding::new("cmd-a", PilihSemua, None),
        KeyBinding::new("cmd-enter", TampilkanDiFinder, None),
        KeyBinding::new("cmd-z", Urungkan, None),
    ]);
    cx.bind_keys((0..MENU.len()).map(|n| KeyBinding::new(&format!("cmd-{}", n + 1), KeHalaman(n), None)));
    cx.set_menus(daftar());
    #[cfg(all(target_os = "macos", not(test)))]
    {
        unsafe extern "C" {
            fn togok_menu_return();
        }
        // SAFETY: dipanggil di thread UI, sesudah GPUI memasang menunya.
        unsafe { togok_menu_return() };
    }
}

impl Jendela {
    /// Pasang yang bisa dilakukan sekarang. Selama dialog terbuka, halaman di belakangnya tidak berubah.
    /// ⌘Return dipasang di tiap baris, supaya yang ditunjukkan selalu baris yang difokus.
    pub(super) fn layani_menu(&self, d: Div, w: &Window, cx: &mut Context<Self>) -> Div {
        if self.dialog.is_some() {
            return d;
        }
        let bisa_pindai = Self::bisa_pindai(&self.pusat.lihat());
        // selagi mengetik, ⌘Z tidak boleh mengubah daftar Exclude
        let urung = self.pemberitahuan.as_ref().and_then(|k| k.urung.clone()).filter(|_| !self.fokus_cari.is_focused(w));
        d.on_action(cx.listener(|s, h: &KeHalaman, w, cx| s.ke_halaman(MENU[h.0].0, w, cx)))
            .on_action(cx.listener(|s, _: &BukaSetelan, w, cx| s.ke_halaman(Layar::Setelan, w, cx)))
            .when(bisa_pindai, |d| d.on_action(cx.listener(|s, _: &PindaiLagi, _, cx| s.pindai_lagi(cx))))
            .when(self.bisa_pilih_semua(), |d| d.on_action(cx.listener(|s, _: &PilihSemua, _, cx| s.pilih_semua(cx))))
            .when_some(urung, |d, u| d.on_action(cx.listener(move |s, _: &Urungkan, _, cx| s.urungkan(&u, cx))))
            .when(self.punya_filter(), |d| {
                d.on_action(cx.listener(|s, _: &Cari, w, cx| {
                    s.fokus_cari.focus(w);
                    s.filter_mut().input.pilih_semua();
                    cx.notify();
                }))
            })
    }

    /// Yang tadinya difokus hilang bersama halamannya, jadi Tab mulai lagi dari awal.
    fn ke_halaman(&mut self, l: Layar, w: &mut Window, cx: &mut Context<Self>) {
        self.fokus.focus(w);
        self.buka(l, cx);
    }
}
