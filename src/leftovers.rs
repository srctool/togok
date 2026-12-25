//! Mengenali data milik aplikasi atau perintah yang sudah tidak terpasang.
use crate::exclude::Kecuali;
use crate::language::Teks;
use crate::rules::{Cek, Config};
use crate::safety;
use crate::t;
use crate::util::*;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

pub const AWALAN: [&str; 22] = [
    "com", "org", "net", "io", "dev", "app", "ai", "me", "us", "co", "id", "fr", "ch", "de", "ru", "cc", "in", "jp", "tv", "xyz", "sh", "llc",
];
pub const UMUM: [&str; 14] = [
    "desktop", "client", "helper", "service", "update", "updater", "macos", "example", "mobile", "studio", "audio",
    "remote", "device", "plugin",
];

pub fn norm(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

pub fn subfolder(akar: &Path) -> Vec<PathBuf> {
    let Ok(isi) = fs::read_dir(akar) else { return vec![] };
    let mut h: Vec<_> = isi.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect();
    h.sort();
    h
}

/// Bundel .app langsung di folder atau satu tingkat di bawahnya. Symlink ikut: beberapa aplikasi
/// hanya ditautkan ke /Applications.
pub fn bundel_di(akar: &Path) -> Vec<PathBuf> {
    let app = |p: &Path| p.extension().is_some_and(|x| x == "app");
    let isi = |p: &Path| fs::read_dir(p).map(|d| d.flatten().map(|e| e.path()).collect::<Vec<_>>()).unwrap_or_default();
    isi(akar).into_iter().flat_map(|p| if app(&p) { vec![p] } else { isi(&p).into_iter().filter(|x| app(x)).collect() }).collect()
}

/// (bundle ID, nama lain) dari Info.plist.
pub fn info_bundel(p: &Path) -> Option<(String, Vec<String>)> {
    let v = plist::Value::from_file(p.join("Contents/Info.plist")).ok()?;
    let d = v.as_dictionary()?;
    let ambil = |k: &str| d.get(k).and_then(|x| x.as_string()).filter(|s| !s.is_empty()).map(String::from);
    Some((ambil("CFBundleIdentifier")?, ["CFBundleName", "CFBundleDisplayName"].into_iter().filter_map(ambil).collect()))
}

#[derive(Default)]
pub struct AplikasiTerpasang {
    id: HashSet<String>,
    nama: HashSet<String>,
    kata: HashSet<String>,
}

impl AplikasiTerpasang {
    pub fn baru(folder: &[PathBuf]) -> Self {
        let mut s = Self::default();
        for a in folder.iter().flat_map(|f| bundel_di(f)) {
            s.nama.insert(norm(&a.file_stem().unwrap_or_default().to_string_lossy()));
            // Info.plist rusak: nama aplikasi tetap dipakai
            if let Some((id, _)) = info_bundel(&a) {
                s.tambah_id(&id);
            }
        }
        s
    }

    pub fn tambah_id(&mut self, id: &str) {
        let id = id.to_lowercase();
        if id.is_empty() {
            return;
        }
        self.kata.extend(id.split('.').filter(|k| k.len() >= 4 && !AWALAN.contains(k) && !UMUM.contains(k)).map(norm));
        self.id.insert(id);
    }

    /// True jika aplikasi dengan nama atau ID ini, atau turunannya, masih terpasang.
    pub fn punya(&self, nama: &str, id: &str) -> bool {
        self.nama.contains(&norm(nama)) || self.id.iter().any(|i| i == id || i.starts_with(&format!("{id}.")))
    }

    /// Lebih longgar daripada `kenal`: salah satu bagian ID menyebut aplikasi yang terpasang, misalnya
    /// versi lain dari pembuat yang sama dengan ID yang berbeda.
    pub fn mirip(&self, id: &str) -> bool {
        id.split('.').skip(1).map(norm).filter(|b| b.len() >= 4 && !UMUM.contains(&b.as_str())).any(|b| {
            self.nama.contains(&b) || self.kata.contains(&b) || self.nama.iter().any(|n| n.len() >= 5 && b.contains(n.as_str()))
        })
    }

    /// True jika nama folder atau label mungkin milik aplikasi terpasang. Ragu dianggap kenal.
    pub fn kenal(&self, nama: &str) -> bool {
        let n = nama.to_lowercase();
        if n.starts_with("com.apple.") || n.starts_with("group.com.apple.") || n == "apple" {
            return true;
        }
        if self.id.iter().any(|i| n == *i || n.starts_with(&format!("{i}.")) || i.starts_with(&format!("{n}."))) {
            return true;
        }
        let bagian: Vec<&str> = n.split('.').filter(|b| !b.is_empty()).collect();
        if bagian.len() >= 3 && AWALAN.contains(&bagian[0]) {
            let vendor = format!("{}.{}.", bagian[0], bagian[1]);
            return self.id.iter().any(|i| i.starts_with(&vendor)) || self.nama.contains(&norm(bagian[bagian.len() - 1]));
        }
        let s = norm(nama);
        self.nama.contains(&s) || self.kata.contains(&s) || Self::beririsan(self.nama.iter().chain(&self.kata), &s)
    }

    /// Untuk folder yang sudah pasti milik sebuah aplikasi: apakah aplikasinya masih terpasang. Situs
    /// tempat menyimpan kode dipakai banyak pembuat, jadi bukan petunjuk.
    pub fn kenal_nama(&self, nama: &str) -> bool {
        Self::beririsan(self.nama.iter().chain(self.kata.iter().filter(|k| !["github", "gitlab"].contains(&k.as_str()))), &norm(nama))
    }

    fn beririsan<'a>(mut dikenal: impl Iterator<Item = &'a String>, s: &str) -> bool {
        dikenal.any(|x| x.len() >= 4 && (s.contains(x.as_str()) || (s.len() >= 4 && x.contains(s))))
    }
}

/// Nama perintah yang bisa dijalankan. Symlink putus tidak dihitung.
fn perintah_terpasang(cfg: &Config) -> HashSet<String> {
    perintah_dengan_lokasi(cfg).into_iter().map(|x| x.0).collect()
}

/// (nama, lokasi asli setelah symlink diikuti).
pub fn perintah_dengan_lokasi(cfg: &Config) -> Vec<(String, PathBuf)> {
    let bisa = |p: &Path| fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0);
    let isi = cfg.path_perintah.iter().filter_map(|f| fs::read_dir(f).ok()).flat_map(|d| d.flatten());
    isi.filter(|e| bisa(&e.path())).map(|e| (norm(&e.file_name().to_string_lossy()), nyata(&e.path()))).collect()
}

fn cadangan(n: &str) -> bool {
    let n = n.to_lowercase();
    [".bak", ".backup", ".old", ".orig"].iter().any(|x| n.ends_with(x))
}

/// True jika path adalah isi langsung dari lokasi yang diperiksa untuk sisa aplikasi.
pub fn lokasi_sah(p: &Path, cfg: &Config) -> bool {
    let Some(induk) = p.parent() else { return false };
    if induk == cfg.home {
        let n = nama(p);
        return n.starts_with('.') && !safety::titik_dilarang(&n);
    }
    if induk == cfg.home.join("Library/LaunchAgents") {
        return p.extension().is_some_and(|x| x == "plist");
    }
    cfg.aturan.sisa.aplikasi.iter().chain(&cfg.aturan.sisa.perintah).any(|a| cfg.di(a) == induk)
}

/// Memeriksa apakah sebuah folder sudah dikenal lewat aturan lokasi atau catatan. Aturan umum seperti
/// "Application Support/*/Cache" tidak menjelaskan milik siapa foldernya, jadi tidak dihitung.
pub fn sudah_diurus(cfg: &Config) -> impl Fn(&Path) -> bool {
    let khusus = cfg.aturan.lokasi.iter().filter(|l| l.cek != Some(Cek::AplikasiTerpasang));
    let pola = khusus.map(|l| &l.path).chain(cfg.aturan.catatan.iter().map(|c| &c.path));
    // bagian sebelum bintang pertama, dan semua path yang cocok
    let dikenal: Vec<(PathBuf, Vec<PathBuf>)> = pola.map(|p| (Path::new(&cfg.di(p)).iter().take_while(|x| !x.to_string_lossy().contains('*')).collect(), cfg.cari(p))).collect();
    move |p| dikenal.iter().any(|(dasar, cocok)| cocok.iter().any(|x| di_dalam(p, x) || (di_dalam(x, p) && di_dalam(dasar, p))))
}

/// (path, alasan) folder data yang aplikasinya atau perintahnya tidak ditemukan.
pub fn calon(apps: &AplikasiTerpasang, cfg: &Config) -> Vec<(PathBuf, Teks)> {
    let s = &cfg.aturan.sisa;
    let mut hasil = Vec::new();
    for akar in &s.aplikasi {
        hasil.extend(subfolder(&cfg.di(akar)).into_iter().filter(|p| !apps.kenal(&nama(p))).map(|p| (p, "its app was not found")));
    }
    let perintah = perintah_terpasang(cfg);
    let mut titik: Vec<PathBuf> = subfolder(&cfg.home).into_iter().filter(|p| nama(p).starts_with('.')).collect();
    titik.extend(s.perintah.iter().flat_map(|a| subfolder(&cfg.di(a))));
    for p in titik {
        let penuh = nama(&p);
        let n = penuh.trim_start_matches('.');
        let depan = norm(n.split(['-', '_', '.', ' ']).next().unwrap_or(""));
        if cadangan(&penuh) {
            hasil.push((p, "backup copy"));
        } else if !(apps.kenal(n)
            || perintah.contains(&norm(n))
            || (depan.len() >= 3 && perintah.contains(&depan))
            || cfg.path_perintah.iter().any(|f| di_dalam(f, &p)))
        {
            hasil.push((p, "its app or command was not found"));
        }
    }
    // yang sudah diurus aturan lokasi atau catatan tidak disebut dua kali
    let sudah = sudah_diurus(cfg);
    let terpasang = cfg.aturan.aplikasi.iter().filter(|a| apps.punya("", &a.id.to_lowercase()));
    let dipakai: Vec<PathBuf> = terpasang.flat_map(|a| &a.data).flat_map(|d| cfg.cari(d)).collect();
    hasil
        .into_iter()
        .filter(|(p, _)| !s.bukan_sisa.contains(&nama(p)) && !safety::titik_dilarang(&nama(p)))
        .filter(|(p, _)| safety::terlarang(&cfg.home, p).is_none())
        .filter(|(p, _)| !sudah(p) && !dipakai.iter().any(|x| di_dalam(x, p)))
        .map(|(p, a)| (p, Teks::kunci(a, vec![])))
        .collect()
}

pub fn target_plist(p: &Path) -> Option<String> {
    let v = plist::Value::from_file(p).ok()?;
    let d = v.as_dictionary()?;
    let program = d.get("Program").and_then(|x| x.as_string());
    program.or_else(|| d.get("ProgramArguments")?.as_array()?.first()?.as_string()).map(String::from)
}

// ---------- lokasi root (hanya informasi) ----------

/// Cara mengurus satu sisa lewat perintah yang dijalankan sendiri oleh pengguna.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cara {
    /// Tidak boleh atau tidak bisa lewat perintah.
    Tidak,
    Pindah,
    /// Layanan sistem: dihentikan dulu.
    HentikanLaluPindah,
    /// Symlink putus, tidak ada isinya yang perlu disimpan.
    Hapus,
}

#[derive(Clone, Debug)]
pub struct IsiRoot {
    /// Untuk ekstensi sistem ini bukan path, melainkan nama dan ID-nya.
    pub path: String,
    pub jenis: Teks,
    pub ukuran: u64,
    pub cara: Cara,
}

/// Semua sisa satu aplikasi di lokasi sistem, digabung supaya cukup diputuskan sekali.
#[derive(Clone, Debug, Default)]
pub struct SisaRoot {
    pub nama: String,
    pub isi: Vec<IsiRoot>,
    pub catatan: Option<Teks>,
}

impl SisaRoot {
    pub fn ukuran(&self) -> u64 {
        self.isi.iter().map(|i| i.ukuran).sum()
    }
}

/// Satu perintah untuk semua sisa ini, atau None jika tidak ada yang bisa diurus lewat perintah.
/// Tempat asalnya ikut dalam path tujuan, jadi file yang namanya sama tidak saling menimpa.
pub fn perintah<'a>(isi: impl IntoIterator<Item = &'a IsiRoot>) -> Option<String> {
    let (mut hentikan, mut pindah, mut hapus) = (Vec::new(), BTreeMap::<String, Vec<String>>::new(), Vec::new());
    for i in isi {
        let p = kutip(&i.path);
        match i.cara {
            Cara::Tidak => continue,
            Cara::Hapus => {
                hapus.push(p);
                continue;
            }
            // gagal berarti layanannya memang tidak berjalan, jadi langkah berikutnya tetap lanjut
            Cara::HentikanLaluPindah => hentikan.push(format!("sudo launchctl bootout system {p}")),
            Cara::Pindah => {}
        }
        let induk = Path::new(&i.path).parent().unwrap_or(Path::new("/")).to_string_lossy().into_owned();
        pindah.entry(kutip(&format!("{WADAH_ROOT}{induk}"))).or_default().push(p);
    }
    let mut langkah = Vec::new();
    if !pindah.is_empty() {
        langkah.push(format!("sudo mkdir -p {}", pindah.keys().cloned().collect::<Vec<_>>().join(" ")));
        langkah.extend(pindah.iter().map(|(ke, dari)| format!("sudo mv -n {} {ke}", dari.join(" "))));
    }
    if !hapus.is_empty() {
        langkah.push(format!("sudo rm {}", hapus.join(" ")));
    }
    (!langkah.is_empty()).then(|| hentikan.into_iter().chain([langkah.join(" && ")]).collect::<Vec<_>>().join("; "))
}

const WADAH_ROOT: &str = "/Users/Shared/togok-root";
/// Biasanya dipasang oleh kantor; menghapusnya bisa memutus akses kerja.
const MILIK_KANTOR: [&str; 9] = ["paloalto", "globalprotect", "crowdstrike", "jamf", "sentinel", "zscaler", "cisco", "fortinet", "sophos"];

/// "com.docker.vmnetd" menjadi "docker"; "BlackHole2ch" tetap.
fn pemilik(label: &str) -> String {
    let b: Vec<&str> = label.split('.').collect();
    if b.len() >= 3 { b[1].to_string() } else { label.to_string() }
}

pub fn huruf_besar(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |a| a.to_uppercase().collect::<String>() + c.as_str())
}

/// Tidak ada yang dijalankan; perintahnya hanya untuk disalin. `hilang` adalah nama aplikasi yang
/// diketahui sudah tidak ada: miliknya disebut sekecil apa pun, juga di folder yang biasanya milik macOS.
pub fn pindai_root(apps: &AplikasiTerpasang, hilang: &[String], kecuali: &Kecuali) -> Vec<SisaRoot> {
    let mut semua: Vec<(String, SisaRoot)> = Vec::new();
    // (pemilik, path, jenis, cara)
    let mut temu: Vec<(String, PathBuf, Teks, Cara)> = Vec::new();
    let isi = |folder: &str, ext: &str| {
        let mut v: Vec<PathBuf> = fs::read_dir(folder)
            .map(|d| d.flatten().map(|e| e.path()).filter(|p| ext.is_empty() || p.extension().is_some_and(|x| x == ext)).collect())
            .unwrap_or_default();
        v.sort();
        v
    };
    let batang = |p: &Path| p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    for (folder, cara) in [("/Library/LaunchDaemons", Cara::HentikanLaluPindah), ("/Library/LaunchAgents", Cara::Pindah)] {
        for p in isi(folder, "plist").into_iter().filter(|p| !apps.kenal(&batang(p))) {
            temu.push((pemilik(&batang(&p)), p, t!("background service"), cara));
        }
    }
    for p in isi("/Library/PrivilegedHelperTools", "").into_iter().filter(|p| !apps.kenal(&nama(p))) {
        temu.push((pemilik(&nama(&p)), p, t!("helper with root access"), Cara::Pindah));
    }
    for p in subfolder(Path::new("/Library/Application Support")).into_iter().filter(|p| !apps.kenal(&nama(p))) {
        if ukur(&p).0 >= 5 * MB {
            temu.push((nama(&p), p, t!("system-wide app data"), Cara::Pindah));
        }
    }
    for folder in ["/Library", "/Library/Application Support", "/Library/Preferences", "/Library/Caches", "/Library/Logs", "/Library/Frameworks", "/Users/Shared"] {
        for p in isi(folder, "").into_iter().filter(|p| !p.is_symlink() && !apps.kenal(&batang(p))) {
            let n = norm(&nama(&p));
            let label = norm(&pemilik(&batang(&p)));
            if let Some(h) = hilang.iter().find(|h| n.starts_with(h.as_str()) || label == **h)
                && !temu.iter().any(|t| t.1 == p)
            {
                temu.push((h.clone(), p, t!("system-wide app data"), Cara::Pindah));
            }
        }
    }
    for p in isi("/Library/Audio/Plug-Ins/HAL", "driver").into_iter().filter(|p| !apps.kenal(&batang(p))) {
        temu.push((batang(&p), p, t!("audio driver"), Cara::Pindah));
    }
    for p in isi("/Library/Security/SecurityAgentPlugins", "bundle").into_iter().filter(|p| !apps.kenal(&batang(p))) {
        temu.push((batang(&p), p, t!("login screen plugin"), Cara::Tidak));
    }

    temu.retain(|t| kecuali.alasan(&t.1).is_none());

    let mut ambil = |kunci: String, nama: String| -> usize {
        let kunci = norm(&kunci);
        semua.iter().position(|(k, _)| *k == kunci).unwrap_or_else(|| {
            semua.push((kunci, SisaRoot { nama, ..Default::default() }));
            semua.len() - 1
        })
    };
    let nomor: Vec<usize> = temu.iter().map(|(k, ..)| ambil(k.clone(), huruf_besar(k))).collect();
    let pola = regex::Regex::new(r"\t([\w.-]+) \([^)]*\)\t([^\t]+)\t\[activated enabled\]").expect("regex tetap");
    let (_, k) = run("/usr/bin/systemextensionsctl", ["list"], 20);
    let ekstensi: Vec<(usize, String, String)> = pola
        .captures_iter(&k)
        .filter(|c| !apps.kenal(&c[1]))
        .map(|c| (ambil(pemilik(&c[1]), c[2].to_string()), c[1].to_string(), c[2].to_string()))
        .collect();

    for ((_, p, jenis, cara), n) in temu.into_iter().zip(nomor) {
        let s = &mut semua[n].1;
        let audio = p.starts_with("/Library/Audio");
        s.isi.push(IsiRoot { path: p.to_string_lossy().into_owned(), jenis, ukuran: ukur(&p).0, cara });
        if cara == Cara::Tidak {
            s.catatan = Some(t!("Do NOT move this by hand, it can lock you out of your Mac. Use the vendor's uninstaller."));
        }
        if audio {
            s.catatan = Some(t!("Audio drivers often have no app. Move it only if you do not use it, then restart your Mac."));
        }
    }
    for (n, id, nama_ekstensi) in ekstensi {
        let s = &mut semua[n].1;
        s.isi.push(IsiRoot { path: format!("{nama_ekstensi} ({id})"), jenis: t!("system extension"), ukuran: 0, cara: Cara::Tidak });
        s.catatan = Some(t!("Turn it off in System Settings > General > Login Items & Extensions."));
    }
    for (kunci, s) in &mut semua {
        if MILIK_KANTOR.iter().any(|x| kunci.contains(x)) {
            s.catatan = Some(t!("Often installed by a company (VPN or security). Ask your admin first."));
        }
    }
    let putus: Vec<PathBuf> = isi("/usr/local/bin", "").into_iter().filter(|p| p.is_symlink() && !p.exists() && !kecuali.memuat(p)).collect();
    if !putus.is_empty() {
        let isi = putus.iter().map(|p| IsiRoot { path: p.to_string_lossy().into_owned(), jenis: t!("broken shortcut to a command"), ukuran: 0, cara: Cara::Hapus }).collect();
        semua.push((String::new(), SisaRoot { nama: "/usr/local/bin".into(), isi, catatan: None }));
    }
    let mut hasil: Vec<SisaRoot> = semua.into_iter().map(|x| x.1).collect();
    hasil.sort_by_key(|s| (s.isi.iter().all(|i| i.cara == Cara::Tidak), std::cmp::Reverse(s.ukuran())));
    hasil
}
