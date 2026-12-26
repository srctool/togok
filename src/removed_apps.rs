//! Aplikasi yang sudah dihapus tetapi datanya masih tertinggal.
//!
//! Tiga hal dibandingkan: aplikasi yang terpasang, catatan instalasi macOS, dan folder data yang
//! dinamai menurut bundle ID. Data milik pembuat yang masih punya aplikasi di sini tidak dianggap
//! sisa, kecuali ID-nya persis tercatat pernah dipasang. Folder yang dinamai menurut aplikasinya
//! ikut hanya jika ada buktinya: ciri aplikasi Electron, atau namanya tercatat di rules.
use crate::apps::*;
use crate::leftovers::{self, AWALAN, AplikasiTerpasang, Cara, SisaRoot, UMUM, norm, perintah_dengan_lokasi, subfolder};
use crate::rules::Config;
use crate::t;
use crate::util::*;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

/// Vendor yang dipakai banyak pembuat berbeda, jadi produknya ikut menentukan kelompok.
const VENDOR_BERSAMA: [&str; 4] = ["github", "gitlab", "electron", "google"];
/// Bagian ID yang tidak menjelaskan nama aplikasinya.
const TAK_JELAS: [&str; 19] = [
    "app", "mac", "macosx", "osx", "ios", "agent", "gui", "direct", "drive", "vpn", "vpnclient", "family", "installer", "webinstaller", "editor", "servers",
    "autoupdate", "shared", "script",
];

/// Pernah dipasang lewat Installer atau App Store, dan sekarang tidak ada lagi.
struct Pernah {
    nama: String,
    id: String,
}

/// "9699UND7H5.group.com.a.b.plist" menjadi "com.a.b".
fn label(n: &str) -> &str {
    let n = [".plist", ".savedState", ".binarycookies", ".ShipIt"].iter().find_map(|x| n.strip_suffix(x)).unwrap_or(n);
    tanpa_awalan_grup(tanpa_awalan_grup(n))
}

/// "com.a.b" menjadi "com.a".
fn vendor(id: &str) -> String {
    id.split('.').take(2).collect::<Vec<_>>().join(".")
}

/// Nama pembuat di dalam ID, misalnya "a" dari "com.a.b".
fn pembuat(id: &str) -> &str {
    id.split('.').nth(1).unwrap_or("")
}

fn pernah_dipasang(cfg: &Config, apps: &AplikasiTerpasang) -> Vec<Pernah> {
    let Ok(v) = plist::Value::from_file(&cfg.catatan_instalasi) else { return vec![] };
    let mut hasil: Vec<Pernah> = Vec::new();
    for d in v.as_array().into_iter().flatten().filter_map(|x| x.as_dictionary()) {
        // sebagian nama diawali tanda arah tulisan yang tidak terlihat
        let nama = d.get("displayName").and_then(|x| x.as_string()).unwrap_or("").replace('\u{200e}', "");
        for id in d.get("packageIdentifiers").and_then(|x| x.as_array()).into_iter().flatten().filter_map(|x| x.as_string()) {
            let id = id.to_lowercase();
            if id.split('.').count() >= 3 && !id_dilindungi(&id) && !apps.punya(&nama, &id) && !hasil.iter().any(|h| h.id == id) {
                hasil.push(Pernah { nama: nama.clone(), id });
            }
        }
    }
    hasil
}

/// Nama yang bisa dikenali orang, dari semua ID milik satu kelompok. Kalau produknya bermacam-macam,
/// nama pembuatnya lebih jelas daripada salah satu produk.
fn nama_dari_id(label: &[String]) -> String {
    let samar = |x: &str| x.len() < 3 || UMUM.contains(&x.to_lowercase().as_str()) || TAK_JELAS.contains(&x.to_lowercase().as_str());
    let mut produk: Vec<&str> = label.iter().filter_map(|l| l.split('.').nth(2)).filter(|x| !samar(x)).collect();
    produk.sort_by_key(|x| x.len());
    let p = pembuat(label.first().map_or("", |x| x));
    let depan = produk.first().map_or(String::new(), |x| norm(x).chars().take(5).collect());
    let bernama = produk.iter().find(|x| norm(x).contains(&norm(p)));
    let sekeluarga = produk.first().filter(|_| produk.iter().all(|x| norm(x).starts_with(&depan)));
    leftovers::huruf_besar(bernama.or(sekeluarga).unwrap_or(&p))
}

/// Folder data yang dibuat Electron, yang isinya selalu sama.
fn milik_electron(p: &Path) -> bool {
    p.join("Local Storage").is_dir() && p.join("Preferences").is_file() && ["Cookies", "Network Persistent State"].iter().any(|n| p.join(n).is_file())
}

/// Nama folder di Application Support yang dinamai menurut aplikasi, dan aplikasinya sudah tidak ada.
fn nama_tanpa_aplikasi(cfg: &Config, apps: &AplikasiTerpasang, bukan: impl Fn(&Path) -> bool) -> Vec<String> {
    let sisa = &cfg.aturan.sisa;
    let ada = |daftar: &[String], n: &str| daftar.iter().any(|x| x.eq_ignore_ascii_case(n));
    subfolder(&cfg.home.join(DENGAN_NAMA[0])).into_iter()
        .filter(|p| ada(&sisa.nama_aplikasi, &nama(p)) || milik_electron(p))
        .filter(|p| !apps.kenal_nama(&nama(p)) && !ada(&sisa.bukan_sisa, &nama(p)) && !bukan(p))
        .map(|p| nama(&p))
        .collect()
}

/// "balenaetcher" dan "etcher", atau "graphiql" dan "graphiqlapp".
fn sekerabat(a: &str, b: &str) -> bool {
    let (pendek, panjang) = if a.len() < b.len() { (a, b) } else { (b, a) };
    pendek.len() >= 5 && (panjang.starts_with(pendek) || panjang.ends_with(pendek))
}

/// Tambahkan data yang hanya cocok namanya. Dipakai baru-baru ini berarti bisa jadi milik alat lain.
fn tambah_bernama(a: &mut Aplikasi, p: &Path, cfg: &Config) {
    let hari = umur_hari(p);
    let baru = (hari < BARU_HARI).then(|| t!("changed {0} days ago, may belong to something else", hari));
    match baru.or_else(|| tertahan(p, cfg)) {
        Some(s) => a.ditahan.push((p.to_path_buf(), s)),
        None => a.data.push((p.to_path_buf(), 0)),
    }
}

/// Data di home yang ID-nya tidak cocok dengan aplikasi mana pun, satu kelompok per pembuat.
fn kelompok(cfg: &Config, apps: &AplikasiTerpasang, pernah: &[Pernah]) -> Vec<Aplikasi> {
    let perintah: HashSet<String> = perintah_dengan_lokasi(cfg).into_iter().map(|x| x.0).collect();
    let aktif: Vec<String> = cfg.proyek.kini().aktif.iter().map(|p| norm(&nama(p))).filter(|n| n.len() >= 5).collect();
    let aturan = &cfg.aturan;
    let sudah_diurus = leftovers::sudah_diurus(cfg);
    let milik_aktif = |n: &str| aktif.iter().any(|a| norm(n).contains(a.as_str()));
    let bukan = |id: &str| aturan.sisa.bukan_sisa.iter().any(|b| id == b || id.starts_with(&format!("{b}.")));

    let mut temu: BTreeMap<String, (Vec<String>, Vec<PathBuf>)> = BTreeMap::new();
    for folder in folder_id(cfg) {
        let dengan_nama = DENGAN_NAMA.iter().any(|d| folder == cfg.home.join(d));
        for p in isi(&folder) {
            let penuh = nama(&p);
            let asli = label(&penuh);
            let id = asli.to_lowercase();
            let b: Vec<&str> = id.split('.').collect();
            if b.len() < 3 || !AWALAN.contains(&b[0]) || id_dilindungi(&id) || bukan(&id) {
                continue;
            }
            let kunci = if apps.kenal(&id) || apps.mirip(&id) {
                let Some(x) = pernah.iter().find(|x| cocok_id(&id, &x.id)) else { continue };
                x.id.clone()
            } else {
                b[..if VENDOR_BERSAMA.contains(&b[1]) { 3 } else { 2 }].join(".")
            };
            // alat terminal menyimpan data di folder yang sama; aplikasi proyek aktif bukan sisa
            let milik_perintah = b.contains(&"cli") || (dengan_nama && b[1..].iter().any(|x| perintah.contains(&norm(x))));
            if milik_perintah || milik_aktif(&id) || sudah_diurus(&p) {
                continue;
            }
            let k = temu.entry(kunci).or_default();
            k.0.push(asli.to_string());
            k.1.push(p);
        }
    }

    let mut bernama = bernama(cfg);
    let titik = subfolder(&cfg.home).into_iter().filter(|p| nama(p).starts_with('.') && !perintah.contains(&norm(&nama(p))));
    bernama.extend(subfolder(&cfg.home.join(PENGATURAN)).into_iter().chain(titik).map(|p| (p.clone(), norm(&nama(&p)))));
    let mut hasil: Vec<Aplikasi> = Vec::new();
    let mut produk: Vec<Vec<String>> = Vec::new(); // sejajar dengan `hasil`
    for (kunci, (mut label, mut data)) in temu {
        label.sort_by_key(|l| (l.split('.').count(), l.len()));
        let tercatat = pernah.iter().find(|x| x.id == kunci).or_else(|| pernah.iter().find(|x| vendor(&x.id) == kunci));
        let dari_id = nama_dari_id(&label);
        let nama_app = tercatat.map_or(dari_id.clone(), |x| x.nama.clone());
        let sebutan: Vec<String> = [&nama_app, &dari_id, pembuat(&kunci)].map(norm).into_iter().filter(|n| n.len() >= 4).collect();
        produk.push(label.iter().filter_map(|l| l.split('.').nth(2)).map(norm).chain(sebutan.iter().cloned()).collect());
        let mut a = bekas(cfg, nama_app, &kunci, label.swap_remove(0));
        // yang hanya cocok namanya bisa milik alat lain: dipakai baru-baru ini berarti bukan sisa, dan
        // untuk pembuat yang masih punya aplikasi di sini namanya saja tidak cukup
        let satu_pembuat = kunci.split('.').count() == 2;
        for (p, _) in bernama.iter().filter(|(p, n)| satu_pembuat && sebutan.contains(n) && !apps.kenal(n) && !data.contains(p)) {
            tambah_bernama(&mut a, p, cfg);
        }
        data.sort();
        if kunci == "com.example" {
            a.catatan = Some(t!("com.example is the default ID of apps you build yourself. Check them first."));
        }
        for p in data {
            match tertahan(&p, cfg) {
                Some(s) => a.ditahan.push((p, s)),
                None => a.data.push((p, 0)),
            }
        }
        a.data.sort();
        hasil.push(a);
    }

    let bukan = |p: &Path| perintah.contains(&norm(&nama(p))) || milik_aktif(&nama(p)) || sudah_diurus(p);
    for n in nama_tanpa_aplikasi(cfg, apps, bukan) {
        let polos = norm(&n);
        let milik = |a: &Aplikasi, p: &Path| a.data.iter().map(|d| &d.0).chain(a.ditahan.iter().map(|d| &d.0)).any(|x| x == p);
        let baru: Vec<&PathBuf> = bernama.iter().filter(|(p, x)| *x == polos && !hasil.iter().any(|a| milik(a, p))).map(|x| &x.0).collect();
        if let Some(i) = produk.iter().position(|d| d.iter().any(|x| sekerabat(x, &polos))) {
            baru.iter().for_each(|p| tambah_bernama(&mut hasil[i], p, cfg));
            hasil[i].data.sort();
            if norm(&hasil[i].nama) == polos {
                hasil[i].nama = n; // ejaan aslinya: "LibreOffice", bukan "Libreoffice"
            }
            continue;
        }
        let mut a = bekas(cfg, n.clone(), &polos, n);
        baru.iter().for_each(|p| tambah_bernama(&mut a, p, cfg));
        // semuanya baru dipakai: aplikasinya mungkin ada di tempat lain
        if !a.data.is_empty() {
            a.catatan = Some(t!("Found by its folder name. It may hold your own files or settings."));
            hasil.push(a);
        }
    }
    hasil
}

/// Path-nya sengaja tidak ada; hanya dipakai sebagai penanda.
fn bekas(cfg: &Config, nama: String, kunci: &str, id: String) -> Aplikasi {
    Aplikasi { nama, path: cfg.folder_aplikasi[0].join(format!("{kunci}.app")), id, bekas: true, ..Default::default() }
}

/// Sisa di folder sistem, termasuk milik aplikasi yang hanya diketahui dari catatan instalasi.
pub fn root(cfg: &Config) -> Vec<SisaRoot> {
    if !cfg.mac_asli {
        return vec![];
    }
    let apps = AplikasiTerpasang::baru(&cfg.folder_aplikasi);
    let pernah = pernah_dipasang(cfg, &apps);
    let semua = kelompok(cfg, &apps, &pernah).into_iter().map(|a| (a.nama, a.id)).chain(pernah.into_iter().map(|x| (x.nama, x.id)));
    // nama yang pendek atau umum bisa salah orang
    let mut nama: Vec<String> = semua.flat_map(|(n, id)| [norm(&n), norm(pembuat(&id))]).collect();
    nama.retain(|n| n.len() >= 5 && !UMUM.contains(&n.as_str()) && !apps.kenal(n));
    nama.sort();
    nama.dedup();
    leftovers::pindai_root(&apps, &nama, &cfg.kecuali)
}

/// Aplikasi yang sudah tidak ada tetapi datanya masih tersisa. Ukurannya belum dihitung.
/// Sisa di folder sistem ikut aplikasinya, dan yang tidak dikenali punya barisnya sendiri.
pub fn hilang(cfg: &Config, root: &[SisaRoot]) -> Vec<Aplikasi> {
    let apps = AplikasiTerpasang::baru(&cfg.folder_aplikasi);
    let pernah = pernah_dipasang(cfg, &apps);
    let mut hasil = kelompok(cfg, &apps, &pernah);
    // symlink putus di /usr/local/bin bukan milik satu aplikasi, jadi tetap di halaman Needs root saja
    for r in root.iter().filter(|r| r.isi.iter().any(|i| i.cara != Cara::Hapus)) {
        let n = norm(&r.nama);
        let cocok = |nama: &str, id: &str| [norm(nama), norm(pembuat(id))].iter().any(|x| *x == n || (x.len() >= 5 && n.starts_with(x.as_str())));
        let x = hasil.iter().position(|a| cocok(&a.nama, &a.id)).unwrap_or_else(|| {
            hasil.push(match pernah.iter().find(|x| cocok(&x.nama, &x.id)) {
                Some(x) => bekas(cfg, x.nama.clone(), &vendor(&x.id), x.id.clone()),
                None => bekas(cfg, r.nama.clone(), &n, r.nama.clone()),
            });
            hasil.len() - 1
        });
        hasil[x].root.push(r.clone());
    }
    hasil.sort_by_key(|a| a.nama.to_lowercase());
    hasil
}
