//! Halaman yang ada, menu di sidebar, dan grup hasil pindai.
use super::*;

/// Kategori yang tampil di layar utama.
pub(super) struct Grup {
    pub(super) nama: &'static str,
    pub(super) ket: &'static str,
    pub(super) warna: u32,
}

impl Grup {
    pub(super) fn judul(&self) -> Teks {
        Teks::kunci(self.nama, vec![])
    }
}

pub(super) const N: usize = 5;
pub(super) const DEVELOPER: usize = 0;
pub(super) const GRUP: [Grup; N] = [
    Grup { nama: "Developer", ket: "Build folders, package caches, and SDKs", warna: 0x4c8dff },
    Grup { nama: "Caches", ket: "Browsers, other apps, Homebrew, and AI models", warna: 0x2bb8a8 },
    Grup { nama: "Logs and junk", ket: "App logs and web caches", warna: 0x9b7bff },
    Grup { nama: "App leftovers", ket: "Data from apps you no longer have", warna: 0xf2994a },
    Grup { nama: "Old projects", ket: "Whole project folders you no longer work on", warna: 0xe667a6 },
];

/// Grup sebuah item. Yang punya jenis proyek masuk ke Developer; catatan tidak masuk grup mana pun.
pub(super) fn grup(i: &Item) -> Option<usize> {
    match i.kategori {
        Kategori::Note | Kategori::App | Kategori::Besar => None,
        Kategori::Junk => Some(2),
        Kategori::Leftover => Some(3),
        Kategori::Project => Some(4),
        _ if i.jenis.is_empty() => Some(1),
        _ => Some(DEVELOPER),
    }
}

/// Menu di sidebar: tujuan, ikon, judul.
pub(super) const MENU: [(Layar, &str, &str); 9] = [
    (Layar::Utama, "overview", "Overview"),
    (Layar::Developer, "developer", "Developer"),
    (Layar::Aplikasi, "apps", "Apps"),
    (Layar::Besar, "bigfiles", "Big files"),
    (Layar::Karantina, "stash", "Stash"),
    (Layar::Sampah, "trash", "Finder Trash"),
    (Layar::Riwayat, "history", "History"),
    (Layar::Root, "root", "Needs root"),
    (Layar::Setelan, "settings", "Settings"),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Layar {
    Utama,
    Developer,
    /// Satu teknologi atau proyek menurut mode Developer yang sedang aktif.
    Jenis(usize),
    Rincian(usize),
    Info,
    Besar,
    Karantina,
    Sampah,
    Root,
    Riwayat,
    Aplikasi,
    Setelan,
    /// Satu tindakan di riwayat, dihitung dari yang terlama.
    Tindakan(usize),
}

impl Layar {
    pub(super) fn induk(self) -> Layar {
        match self {
            Layar::Rincian(_) | Layar::Info => Layar::Utama,
            Layar::Jenis(_) => Layar::Developer,
            Layar::Tindakan(_) => Layar::Riwayat,
            l => l,
        }
    }

    pub(super) fn nomor(self) -> usize {
        match self {
            Layar::Utama => 0,
            Layar::Info => 1,
            Layar::Karantina => 2,
            Layar::Root => 3,
            Layar::Riwayat => 4,
            Layar::Aplikasi => 5,
            Layar::Developer => 6,
            Layar::Setelan => 7,
            Layar::Sampah => 8,
            Layar::Besar => 9,
            Layar::Rincian(g) => 10 + g,
            Layar::Jenis(j) => 20 + 2 * j,
            Layar::Tindakan(n) => 21 + 2 * n,
        }
    }
}
