//! Pemindai. Hanya membaca disk; tidak ada yang dipindah di sini.
use crate::apps::{self, Pemilik};
use crate::git::{self, Status};
use crate::impact::Dampak;
use crate::language::Teks;
use crate::leftovers;
use crate::rules::*;
use crate::safety::{tandai_terpakai, terlarang, worktree_dilindungi};
use crate::t;
use crate::util::*;
use std::cell::LazyCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::os::unix::fs::MetadataExt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Item {
    pub kategori: Kategori,
    pub path: PathBuf,
    pub level: Level,
    pub alasan: Teks,
    pub ukuran: u64,
    pub terakhir: String,
    pub proses: Vec<String>,
    /// Jenis proyek (Flutter, Android, ...); kosong jika bukan milik satu jenis.
    pub jenis: String,
    /// Akar artefak lokal untuk pengelompokan UI. Cache dan SDK global tidak punya pemilik.
    pub proyek: Option<PathBuf>,
    pub dependensi: bool,
    pub dampak: Dampak,
    /// Waktu perubahan file di proyek, termasuk isi artefak. Nol jika tidak diketahui.
    pub aktivitas: i64,
    /// Berisi pekerjaan yang belum ada di remote; kalau dihapus permanen, tidak ada salinannya.
    pub berisiko: bool,
    /// Ada di daftar Exclude: hanya disebut, tidak diukur.
    pub diabaikan: bool,
    /// Program yang sedang memakainya; tidak bisa dipilih sampai program itu ditutup.
    pub dipakai: Option<Teks>,
    /// macOS tidak mengizinkan folder ini dibaca, jadi isinya tidak diketahui.
    pub terkunci: bool,
    /// Tipe saat dipindai, agar UI tidak perlu membaca disk.
    pub folder: bool,
}

impl Item {
    pub fn baru(kategori: Kategori, path: PathBuf, level: Level, alasan: impl Into<Teks>) -> Self {
        let terakhir = tanggal_ubah(&path);
        Self { kategori, folder: path.is_dir(), path, level, alasan: alasan.into(), ukuran: 0, terakhir, proses: vec![], jenis: String::new(), proyek: None, dependensi: false, dampak: Dampak::default(), aktivitas: 0, berisiko: false, diabaikan: false, dipakai: None, terkunci: false }
    }

    /// Boleh dipilih saat ini.
    pub fn bisa(&self) -> bool {
        self.level != Level::Catatan && self.dipakai.is_none()
    }

    /// Tandai jika path-nya ada di daftar Exclude. True jika kena.
    pub fn abaikan(&mut self, cfg: &Config) -> bool {
        let Some(s) = cfg.kecuali.alasan(&self.path) else { return false };
        (self.level, self.alasan, self.ukuran, self.berisiko, self.diabaikan, self.dipakai) = (Level::Catatan, s, 0, false, true, None);
        true
    }

    fn berjenis(mut self, j: &str) -> Self {
        self.jenis = j.to_string();
        self
    }
    fn berdampak(mut self, d: Dampak) -> Self {
        self.dampak = d;
        self
    }
    fn dengan_proses(mut self, p: &[String]) -> Self {
        self.proses = p.to_vec();
        self
    }
}

/// Dahulukan repo atau pilihan aktif terdekat. Tanpa keduanya, gunakan
/// penanda aturan artefak, lalu folder tingkat pertama seperti Manage Projects.
fn akar_proyek(path: &Path, cfg: &Config) -> Option<PathBuf> {
    let proyek = cfg.proyek.kini();
    let induk = path.parent()?;
    let akar = proyek.akar_dari(induk)?;
    let relatif = induk.strip_prefix(akar).ok()?;
    for p in induk.ancestors().take(relatif.components().count() + 1) {
        if proyek.berbuild.iter().any(|a| a == p) || p.join(".git").exists() {
            return Some(p.to_path_buf());
        }
    }
    if cfg.aturan.artefak_untuk(path).is_some_and(|a| !a.penanda.is_empty()) {
        return Some(induk.to_path_buf());
    }
    Some(relatif.iter().next().map_or_else(|| akar.to_path_buf(), |nama| akar.join(nama)))
}

fn isi_ukuran(items: Vec<Item>, cfg: &Config) -> Vec<Item> {
    paralel(items, |mut i| {
        if matches!(i.kategori, Kategori::Dev | Kategori::Active) {
            i.proyek = akar_proyek(&i.path, cfg);
        }
        if !i.abaikan(cfg) {
            let (ukuran, terbaru) = ukur(&i.path);
            i.ukuran = ukuran;
            if i.proyek.is_some() { i.aktivitas = terbaru; }
        }
        i
    })
}

/// (level, alasan, dampak) untuk folder artefak, atau None jika tidak boleh disentuh.
pub fn nilai_artefak(folder: &Path, cfg: &Config) -> Option<(Level, Teks, Dampak)> {
    if !fs::symlink_metadata(folder).is_ok_and(|m| m.is_dir()) {
        return None;
    }
    let (aturan, induk) = (cfg.aturan.artefak_untuk(folder)?, folder.parent()?);
    let git = git::status(folder);
    if git == Status::Terlacak {
        return None;
    }
    let mut ragu: Vec<Teks> = Vec::new();
    if git == Status::BelumDiabaikan {
        ragu.push(t!("not in .gitignore"));
    }
    if git == Status::TanpaGit && aturan.ragu_tanpa_git {
        ragu.push(t!("project without git"));
    }
    if folder.join(".git").exists() {
        ragu.push(t!("contains its own git repository"));
    }
    // sejauh ini semua keraguan berarti isinya mungkin bukan hasil build
    let mut dampak = aturan.dampak.unwrap_or_default();
    dampak.data |= !ragu.is_empty();
    let proyek = cfg.proyek.kini();
    if !aturan.butuh.is_empty() {
        let cukup = induk
            .ancestors()
            .take_while(|p| proyek.di_dalam_akar(p))
            .take(if aturan.butuh_sampai_akar { usize::MAX } else { 1 })
            .any(|p| ada(p, &aturan.butuh));
        if !cukup {
            ragu.push(if aturan.jika_tanpa.is_empty() { t!("no {0}", aturan.butuh.join("/")) } else { Teks::kunci(aturan.jika_tanpa.clone(), vec![]) });
        }
    }
    if !proyek.diketahui {
        ragu.push(t!("no config yet, so active projects are unknown"));
    }
    Some(if ragu.is_empty() { (Level::Aman, t!("can be rebuilt"), dampak) } else { (Level::Tinjau, Teks::gabung(ragu, "; "), dampak) })
}

/// Catat waktu file saat folder sedang dijelajahi. Pemilik baru diketahui
/// setelah aturan artefak diperiksa. Tidak perlu menjelajahi pohon untuk kedua kalinya.
#[derive(Default)]
struct Aktivitas(Vec<(PathBuf, i64)>);

impl Aktivitas {
    fn catat(&mut self, folder: &Path, files: &[String]) {
        let terbaru = files.iter().filter(|n| !matches!(n.as_str(), ".DS_Store" | ".git"))
            .filter_map(|n| fs::symlink_metadata(folder.join(n)).ok())
            .filter(|m| m.is_file()).map(|m| m.mtime()).max();
        if let Some(ts) = terbaru { self.0.push((folder.to_path_buf(), ts)); }
    }

    fn gabung(self, items: &mut [Item]) {
        let mut waktu = HashMap::<PathBuf, i64>::new();
        for i in items.iter() {
            if let Some(p) = &i.proyek {
                let ts = waktu.entry(p.clone()).or_default();
                *ts = (*ts).max(i.aktivitas);
            }
        }
        if waktu.is_empty() { return; }
        for (folder, ts) in self.0 {
            for p in folder.ancestors() {
                if let Some(t) = waktu.get_mut(p) {
                    *t = (*t).max(ts);
                    break;
                }
            }
        }
        for i in items {
            if let Some(p) = &i.proyek { i.aktivitas = waktu[p]; }
        }
    }
}

/// Satu kali jalan di setiap dev_root: kumpulkan folder artefak dan repo git.
fn cari_dev(cfg: &Config, mut aktivitas: Option<&mut Aktivitas>) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let (mut artefak, mut repo, proyek) = (Vec::new(), Vec::new(), cfg.proyek.kini());
    for akar in proyek.akar_pindai() {
        jelajah(akar, |akar, dirs, files| {
            if proyek.dilindungi.iter().any(|l| di_dalam(akar, l)) || cfg.kecuali.memuat(akar) {
                return vec![];
            }
            if let Some(a) = &mut aktivitas { a.catat(akar, files); }
            if dirs.iter().chain(files).any(|x| x == ".git") {
                repo.push(akar.to_path_buf());
            }
            let mut lanjut = Vec::new();
            for d in dirs {
                if d == ".git" {
                    continue;
                }
                if cfg.aturan.nama_artefak(&d) {
                    let p = akar.join(&d);
                    // Lokasi yang dipilih bisa bernama seperti artefak, misalnya "build".
                    if proyek.memuat_akar(&p) {
                        lanjut.push(d);
                        continue;
                    }
                    let telusuri = cfg.aturan.artefak.iter().any(|a| a.nama == d && a.telusuri);
                    // folder bernama umum seperti 'build' bisa saja kode biasa: tetap dimasuki jika bukan artefak
                    if !telusuri || nilai_artefak(&p, cfg).is_some() {
                        artefak.push(p);
                        continue;
                    }
                }
                lanjut.push(d);
            }
            lanjut
        });
    }
    (artefak, repo)
}

fn pindai_dev(cfg: &Config, artefak: Vec<PathBuf>) -> Vec<Item> {
    let mut items: Vec<Item> = paralel(artefak, |a| {
        let aturan = cfg.aturan.artefak_untuk(&a)?;
        let (level, alasan, dampak) = nilai_artefak(&a, cfg)?;
        let mut i = Item::baru(Kategori::Dev, a, level, alasan).berjenis(&aturan.jenis);
        (i.dependensi, i.dampak) = (aturan.dependensi, dampak);
        Some(i)
    })
    .into_iter()
    .flatten()
    .collect();
    let proyek = cfg.proyek.kini();
    for t in &cfg.dev_tambahan {
        let p = t.path.clone();
        if proyek.di_dalam_akar(&p) && !proyek.memuat_akar(&p) && p.is_dir() && !items.iter().any(|i| i.path == p) && git::status(&p) != Status::Terlacak {
            let jenis = if t.jenis.is_empty() { JENIS_LAIN } else { &t.jenis };
            items.push(Item::baru(Kategori::Dev, p, Level::Tinjau, Teks::kunci(t.alasan.clone(), vec![])).berjenis(jenis).berdampak(t.dampak));
        }
    }
    isi_ukuran(items, cfg)
}

fn pindai_aktif(cfg: &Config, aktivitas: &mut Aktivitas) -> Vec<Item> {
    let (mut items, proyek) = (Vec::<Item>::new(), cfg.proyek.kini());
    // proyek di dalam proyek lain bisa ditandai di kedua file; masing-masing cukup dijelajah sekali
    let mut sudah = HashSet::new();
    for akar_aktif in &proyek.berbuild {
        jelajah(akar_aktif, |akar, dirs, files| {
            if cfg.kecuali.memuat(akar) || !proyek.boleh_build(akar) || !sudah.insert(akar.to_path_buf()) {
                return vec![];
            }
            aktivitas.catat(akar, files);
            let mut lanjut = Vec::new();
            for d in dirs {
                if d == ".git" || cfg.lewati.contains(&d) {
                    continue;
                }
                let p = akar.join(&d);
                match cfg.aturan.artefak.iter().find(|a| (a.aktif || !a.telusuri) && a.cocok(&p)) {
                    Some(a) => {
                        if !proyek.memuat_akar(&p) && git::status(&p) == Status::Diabaikan {
                            // yang bukan hasil build, misalnya node_modules, hanya disebut
                            let (level, alasan) = if a.aktif {
                                (Level::Tinjau, Teks::kunci(a.alasan_aktif.clone(), vec![]))
                            } else if a.dependensi {
                                (Level::Catatan, t!("dependencies of an active project, never removed"))
                            } else {
                                (Level::Catatan, t!("protected output of an active project, never removed"))
                            };
                            let mut i = Item::baru(Kategori::Active, p, level, alasan).dengan_proses(&a.proses).berjenis(&a.jenis);
                            (i.dependensi, i.dampak) = (a.dependensi, a.dampak.unwrap_or_default());
                            items.push(i);
                        }
                    }
                    None if cfg.aturan.artefak.iter().any(|a| a.nama == d && !a.telusuri) => {}
                    None => lanjut.push(d),
                }
            }
            lanjut
        });
    }
    isi_ukuran(items, cfg)
}

fn pindai_proyek(cfg: &Config, repo: &[PathBuf]) -> Vec<Item> {
    let atas = repo.iter().filter(|r| !repo.iter().any(|x| x != *r && di_dalam(r, x))).collect();
    let batas = sekarang() - cfg.umur_proyek_hari * 86400;
    paralel(atas, |r: &PathBuf| {
        let akhir = git::commit_terakhir(r);
        if akhir > batas {
            return None;
        }
        let mut i = Item::baru(Kategori::Project, r.clone(), Level::Tinjau, "");
        if i.abaikan(cfg) {
            return Some(i);
        }
        let u = ukur(r).0;
        if u < cfg.min_mb * MB {
            return None;
        }
        (i.ukuran, i.terakhir) = (u, tanggal(akhir));
        // Pemindahannya pasti ditolak, jadi alasannya disebut sejak awal dan tidak bisa dipilih.
        let proyek = cfg.proyek.kini();
        let isi = proyek.dilindungi.iter().find(|l| di_dalam(l, r))
            .map(|l| t!("contains an active or protected project: {0}", cfg.singkat(l)))
            .or_else(|| proyek.memuat_akar(r).then(|| t!("This folder is or contains a project location from Settings.")))
            .or_else(|| worktree_dilindungi(r, cfg).map(|w| t!("contains a worktree of a protected project: {0}", cfg.singkat(&w))));
        if let Some(alasan) = isi {
            (i.level, i.alasan) = (Level::Catatan, alasan);
            return Some(i);
        }
        let mut m = Vec::new();
        for x in repo.iter().filter(|x| di_dalam(x, r)) {
            let masalah = git::masalah(x, cfg);
            if masalah.is_empty() { continue; }
            let alasan = Teks::gabung(masalah, " · ");
            let relatif = x.strip_prefix(r).unwrap_or(x);
            m.push(if x == r { alasan } else { t!("{0} — {1}", relatif.display().to_string(), alasan) });
        }
        let berisiko = !m.is_empty();
        i.alasan = if berisiko {
            t!("May exist only on this Mac: {0}", Teks::gabung(m, "\n"))
        } else {
            t!("No local Git warnings. Check that your remote is still reachable.")
        };
        i.berisiko = berisiko;
        // tanpa pekerjaan lokal, proyeknya cukup di-clone lagi
        i.dampak = Dampak { data: berisiko, unduh: !berisiko, bangun: false };
        Some(i)
    })
    .into_iter()
    .flatten()
    .collect()
}

/// System image yang dipakai emulator, relatif terhadap folder SDK.
fn image_avd(cfg: &Config) -> HashSet<String> {
    let mut hasil = HashSet::new();
    for ini in cfg.cari("~/.android/avd/*.avd/config.ini") {
        for b in fs::read_to_string(ini).unwrap_or_default().lines() {
            if let Some((k, v)) = b.split_once('=')
                && k.trim() == "image.sysdir.1"
            {
                hasil.insert(v.trim().trim_matches('/').to_lowercase());
            }
        }
    }
    hasil
}

/// Versi NDK yang disebut Flutter terpasang atau file Gradle proyek aktif.
fn ndk_dibutuhkan(cfg: &Config) -> HashSet<String> {
    let ekor = "packages/flutter_tools/gradle/src/main/kotlin/FlutterExtension.kt";
    let mut berkas = cfg.cari(&format!("~/fvm/versions/*/{ekor}"));
    berkas.push(Path::new("/opt/homebrew/share/flutter").join(ekor));
    for f in &cfg.path_perintah {
        if let Ok(asli) = fs::canonicalize(f.join("flutter"))
            && let Some(sdk) = asli.parent().and_then(Path::parent)
        {
            berkas.push(sdk.join(ekor));
        }
    }
    for akar_aktif in &cfg.proyek.kini().aktif {
        jelajah(akar_aktif, |akar, dirs, files| {
            berkas.extend(files.iter().filter(|f| *f == "build.gradle" || *f == "build.gradle.kts").map(|f| akar.join(f)));
            dirs.into_iter().filter(|d| d != ".git" && !cfg.aturan.nama_artefak(d) && !cfg.lewati.contains(d)).collect()
        });
    }
    let pola = regex::Regex::new(r#"ndkVersion[^\n"']*["']([\d.]+)["']"#).expect("regex tetap");
    berkas
        .iter()
        .filter_map(|b| fs::read(b).ok())
        .flat_map(|b| pola.captures_iter(&String::from_utf8_lossy(&b)).map(|c| c[1].to_string()).collect::<Vec<_>>())
        .collect()
}

/// Versi Flutter yang dipakai proyek aktif, proyek yang dikenal fvm, atau dijadikan bawaan.
fn fvm_dipakai(cfg: &Config) -> HashSet<String> {
    let json = |p: &Path| fs::read(p).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).unwrap_or_default();
    let mut proyek: Vec<PathBuf> = json(&cfg.di("~/fvm/projects.json"))["projects"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).map(PathBuf::from).collect();
    for akar_aktif in &cfg.proyek.kini().aktif {
        jelajah(akar_aktif, |akar, dirs, files| {
            if files.iter().any(|f| f == ".fvmrc") || dirs.iter().any(|d| d == ".fvm") {
                proyek.push(akar.to_path_buf());
            }
            dirs.into_iter().filter(|d| d != ".git" && !cfg.aturan.nama_artefak(d) && !cfg.lewati.contains(d)).collect()
        });
    }
    let bawaan = fs::read_link(cfg.di("~/fvm/default")).ok().map(|p| nama(&p));
    let disebut = proyek.iter().flat_map(|p| [(".fvmrc", "flutter"), (".fvm/fvm_config.json", "flutterSdkVersion")].map(|(f, k)| json(&p.join(f))[k].as_str().map(String::from)));
    disebut.flatten().chain(bawaan).collect()
}

/// Folder milik aplikasi yang disebut aturan, tetapi ditutup oleh macOS. Disebut supaya tidak dikira kosong.
fn terkunci(kategori: Kategori, p: PathBuf) -> Item {
    Item { terkunci: true, ..Item::baru(kategori, p, Level::Catatan, t!("macOS blocked this folder. Enable {0} in Full Disk Access to include it. Reopen {0} if prompted", crate::channel::NAME)) }
}

/// Mencocokkan data dengan aplikasi terpasang cukup sekali per pemindaian, dan hanya jika diperlukan.
type SemuaPemilik<'a> = LazyCell<Vec<Pemilik>, Box<dyn FnOnce() -> Vec<Pemilik> + 'a>>;

fn pindai_lokasi(cfg: &Config, kategori: Kategori, pemilik: &SemuaPemilik) -> Vec<Item> {
    let aturan: Vec<&Lokasi> = cfg.aturan.lokasi.iter().filter(|l| l.kategori == kategori).collect();
    let butuh = |c: Cek| aturan.iter().any(|l| l.cek == Some(c));
    let avd = if butuh(Cek::Avd) { image_avd(cfg) } else { HashSet::new() };
    let ndk = if butuh(Cek::Ndk) { ndk_dibutuhkan(cfg) } else { HashSet::new() };
    let fvm = if butuh(Cek::Fvm) { fvm_dipakai(cfg) } else { HashSet::new() };
    let diurus = LazyCell::new(|| leftovers::sudah_diurus(cfg));
    let data_aplikasi = ["Library/Application Support", "Library/Caches"].map(|d| cfg.home.join(d));
    let tidak_terbaca = |p: &Path| fs::read_dir(p).is_err_and(|e| e.kind() == io::ErrorKind::PermissionDenied);
    let (mut items, mut sudah, mut tertutup) = (Vec::new(), BTreeSet::new(), BTreeSet::new());
    for l in aturan {
        let (cocok, tidak_boleh) = cfg.cari_rinci(&l.path);
        // hanya untuk aplikasi yang disebut namanya; pola umum juga melewati banyak folder milik macOS
        if !l.proses.is_empty() {
            tertutup.extend(tidak_boleh);
        }
        for p in cocok {
            if !fs::symlink_metadata(&p).is_ok_and(|m| m.is_dir()) || terlarang(&cfg.home, &p).is_some() || !sudah.insert(p.clone()) {
                continue;
            }
            if !l.proses.is_empty() && tidak_terbaca(&p) {
                tertutup.insert(p);
                continue;
            }
            let (mut alasan, mut dampak) = (Teks::kunci(l.alasan.clone(), vec![]), l.dampak);
            let milik = data_aplikasi.iter().any(|d| di_dalam(&p, d)).then(|| pemilik.iter().find(|m| di_dalam(&p, &m.data))).flatten();
            match l.cek {
                Some(Cek::AplikasiTerpasang) => match milik.filter(|m| m.data == p && !diurus(&p)) {
                    Some(m) => alasan = Teks::gabung(vec![(&m.nama).into(), alasan], ": "),
                    None => continue,
                },
                Some(Cek::Avd) => {
                    let ekor = p.to_string_lossy().to_lowercase();
                    let ekor = ekor.split_once("/sdk/").map_or("", |x| x.1).to_string() + "/";
                    if avd.iter().any(|x| format!("{x}/").starts_with(&ekor)) {
                        continue;
                    }
                }
                Some(Cek::Chromium) if !p.with_file_name("Code Cache").is_dir() => continue,
                Some(Cek::Ndk) if ndk.contains(&nama(&p)) => continue,
                Some(Cek::Fvm) if fvm.contains(&nama(&p)) => continue,
                Some(Cek::DerivedData) => {
                    let ws = plist::Value::from_file(p.join("info.plist")).ok().and_then(|v| {
                        v.as_dictionary()?.get("WorkspacePath")?.as_string().map(PathBuf::from)
                    });
                    if let Some(ws) = ws.filter(|w| !w.exists()) {
                        alasan = t!("its project no longer exists: {0}", cfg.singkat(&ws));
                        dampak = Dampak::default(); // tidak ada lagi yang akan membuatnya ulang
                    }
                }
                _ => {}
            }
            // tanpa nama program di aturan, aplikasi pemiliknya yang tidak boleh sedang terbuka
            let proses = if l.proses.is_empty() { milik.map(|m| apps::pola_proses(&m.app)).into_iter().collect() } else { l.proses.clone() };
            items.push((Item::baru(kategori, p, l.level, alasan).dengan_proses(&proses).berjenis(&l.jenis).berdampak(dampak), l.hari));
        }
    }
    let terukur = paralel(items, |(mut i, hari)| {
        if i.abaikan(cfg) {
            return Some(i);
        }
        let (ukuran, diubah) = ukur(&i.path);
        i.ukuran = ukuran;
        (hari == 0 || (sekarang() - diubah) / 86400 >= hari).then_some(i)
    });
    let tertutup = tertutup.into_iter().filter(|p| terlarang(&cfg.home, p).is_none() && !cfg.kecuali.memuat(p));
    terukur.into_iter().flatten().chain(tertutup.map(|p| terkunci(kategori, p))).collect()
}

fn pindai_catatan(cfg: &Config) -> Vec<Item> {
    let ada = cfg.aturan.catatan.iter().flat_map(|c| cfg.cari(&c.path).into_iter().map(move |p| (p, c)));
    isi_ukuran(ada.map(|(p, c)| Item::baru(Kategori::Note, p, Level::Catatan, Teks::kunci(c.alasan.clone(), vec![])).berjenis(&c.jenis)).collect(), cfg)
}

pub fn pindai_sisa(cfg: &Config, apps: &leftovers::AplikasiTerpasang) -> Vec<Item> {
    let calon = leftovers::calon(apps, cfg);
    let kini = sekarang();
    let mut items: Vec<Item> = paralel(calon, |(p, mut alasan)| {
        let mut i = Item::baru(Kategori::Leftover, p.clone(), Level::Tinjau, "");
        if i.abaikan(cfg) {
            return Some(i);
        }
        let (u, m) = ukur(&p);
        if m == 0 || u < 5 * MB {
            return None;
        }
        let (hari, mut level) = ((kini - m) / 86400, Level::Tinjau);
        if hari < cfg.umur_masih_dipakai_hari {
            if u < cfg.sisa_catatan_mb * MB {
                return None;
            }
            level = Level::Catatan;
            alasan = t!("{0}, but its contents changed {1} days ago, so something still uses it", alasan, hari);
        } else if hari < cfg.umur_sisa_app_hari {
            alasan = t!("{0}; last changed {1} days ago, make sure it is not in use", alasan, hari);
        }
        if level == Level::Tinjau
            && let Some(w) = worktree_dilindungi(&p, cfg)
        {
            (level, alasan) = (Level::Catatan, t!("contains a worktree of a protected project: {0}", cfg.singkat(&w)));
        }
        (i.level, i.alasan, i.ukuran, i.terakhir) = (level, alasan, u, tanggal(m));
        i.dampak.data = true; // pemiliknya sudah tidak ada, jadi isinya tidak bisa dipastikan
        Some(i)
    })
    .into_iter()
    .flatten()
    .collect();
    for pl in cfg.cari("~/Library/LaunchAgents/*.plist") {
        if let Some(t) = leftovers::target_plist(&pl).filter(|t| t.starts_with('/') && !Path::new(t).exists()) {
            let alasan = t!("runs at login, but its program no longer exists: {0}", t);
            let mut i = Item::baru(Kategori::Leftover, pl, Level::Tinjau, alasan);
            if !i.abaikan(cfg) {
                i.ukuran = fs::metadata(&i.path).map_or(0, |m| m.len());
            }
            items.push(i);
        }
    }
    items
}

/// Pindai kategori yang diminta, urut per kategori lalu terbesar dulu.
pub fn pindai_semua(cfg: &Config, kategori: &[Kategori], min_mb: u64, kabar: &dyn Fn(Teks)) -> Vec<Item> {
    let mut items = Vec::new();
    let minta = |k| kategori.contains(&k);
    let mut aktivitas = Aktivitas::default();
    if minta(Kategori::Dev) || minta(Kategori::Project) {
        kabar(t!("Scanning projects"));
        let (artefak, repo) = cari_dev(cfg, minta(Kategori::Dev).then_some(&mut aktivitas));
        if minta(Kategori::Dev) {
            items.extend(pindai_dev(cfg, artefak));
        }
        if minta(Kategori::Project) {
            items.extend(pindai_proyek(cfg, &repo));
        }
    }
    let pemilik: SemuaPemilik = LazyCell::new(Box::new(|| apps::pemilik_data(cfg)));
    for k in Kategori::SEMUA {
        if !minta(k) || matches!(k, Kategori::Dev | Kategori::Project) {
            continue;
        }
        kabar(t!("Scanning {0}", k.judul()));
        items.extend(match k {
            Kategori::Active => pindai_aktif(cfg, &mut aktivitas),
            Kategori::Leftover => pindai_sisa(cfg, &leftovers::AplikasiTerpasang::baru(&cfg.folder_aplikasi)),
            Kategori::Note => pindai_catatan(cfg),
            _ => pindai_lokasi(cfg, k, &pemilik),
        });
    }
    aktivitas.gabung(&mut items);
    items.retain(|i| i.diabaikan || i.terkunci || i.ukuran >= min_mb * MB || i.kategori == Kategori::Leftover);
    tandai_terpakai(&mut items, cfg);
    items.sort_by(|a, b| a.kategori.cmp(&b.kategori).then(b.ukuran.cmp(&a.ukuran)));
    items
}

/// Jika sebuah folder dan isinya sama-sama dipilih, cukup folder induknya.
pub fn buang_anak(items: Vec<Item>) -> Vec<Item> {
    let semua: Vec<PathBuf> = items.iter().map(|i| i.path.clone()).collect();
    items.into_iter().filter(|i| !semua.iter().any(|j| *j != i.path && di_dalam(&i.path, j))).collect()
}
