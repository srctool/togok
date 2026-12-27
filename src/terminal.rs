//! Perintah terminal.
use crate::apps::{self, Aplikasi};
use crate::big_files;
use crate::history::{self, Pencatat};
use crate::impact::jelaskan;
use crate::leftovers;
use crate::quarantine::{self, Isi, jenis_isi};
use crate::removed_apps;
use crate::rules::{Config, Kategori, Level, di_bundel};
use crate::scan::{Item, buang_anak, pindai_semua};
use crate::state::item;
use crate::util::*;
use std::collections::{BTreeSet, HashMap};
use std::io::{BufRead, IsTerminal, Write};
use std::path::PathBuf;

const BANTUAN: &str = "\
Cleaner for your projects folder and macOS caches. Without options: open the menu.

Usage: togok [ACTION] [OPTIONS]

Actions:
  --ui               open the app window
  --preview          list and summary of what would be deleted, changes nothing
  --scan             find candidates, changes nothing
  --clean            choose candidates and stash them
  --restore          put stashed items back
  --delete           permanently delete the stash (asks first)
  --log              history of everything that was cleaned, restored, or deleted
  --apps             installed apps, and data of removed ones, changes nothing
  --big              files of 1024 MB or more in your home folder, changes nothing
  --root             explain app leftovers that need root
  --rules            show the active scan rules
  --init             create a first config for this computer
  --version          show the build and data folder
  --help             show this help

Options for --scan and --clean:
  --category NAME    limit to a category, can be repeated:
                     dev, active, xcode, android, cache, junk, leftover, project, note
  --min-size MB      minimum size
  --include-active   include build folders of active projects
  --json             JSON output (--scan only)
";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Aksi {
    Menu,
    Ui,
    Preview,
    Scan,
    Clean,
    Restore,
    Delete,
    Log,
    Apps,
    Big,
    Root,
    Rules,
    Init,
    Help,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Opsi {
    pub aksi: Aksi,
    pub kategori: Vec<Kategori>,
    pub min: Option<u64>,
    pub aktif: bool,
    pub json: bool,
}

pub fn urai(args: &[String]) -> Result<Opsi, String> {
    let mut o = Opsi { aksi: Aksi::Menu, kategori: vec![], min: None, aktif: false, json: false };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let (nama, mut nilai) = match a.split_once('=') {
            Some((n, v)) => (n, Some(v.to_string())),
            None => (a.as_str(), None),
        };
        let mut ambil = || nilai.take().or_else(|| it.next().cloned()).ok_or(format!("{nama} needs a value"));
        let aksi = match nama {
            "--ui" => Aksi::Ui,
            "--preview" => Aksi::Preview,
            "--scan" => Aksi::Scan,
            "--clean" => Aksi::Clean,
            "--restore" => Aksi::Restore,
            "--delete" => Aksi::Delete,
            "--log" => Aksi::Log,
            "--apps" => Aksi::Apps,
            "--big" => Aksi::Big,
            "--root" => Aksi::Root,
            "--rules" => Aksi::Rules,
            "--init" => Aksi::Init,
            "--help" | "-h" => Aksi::Help,
            "--category" => {
                let v = ambil()?;
                o.kategori.push(Kategori::dari(&v).ok_or(format!("unknown category: {v}"))?);
                continue;
            }
            "--min-size" => {
                o.min = Some(ambil()?.parse().map_err(|_| "--min-size must be a number of MB".to_string())?);
                continue;
            }
            "--include-active" if nilai.is_none() => {
                o.aktif = true;
                continue;
            }
            "--json" if nilai.is_none() => {
                o.json = true;
                continue;
            }
            _ => return Err(format!("unknown option: {a}")),
        };
        if nilai.is_some() {
            return Err(format!("{nama} does not take a value"));
        }
        if o.aksi != Aksi::Menu {
            return Err("choose only one action".into());
        }
        o.aksi = aksi;
    }
    if !matches!(o.aksi, Aksi::Scan | Aksi::Clean) && (!o.kategori.is_empty() || o.min.is_some() || o.aktif) {
        return Err("--category, --min-size, and --include-active only work with --scan or --clean".into());
    }
    if o.json && o.aksi != Aksi::Scan {
        return Err("--json only works with --scan".into());
    }
    Ok(o)
}

/// Titik masuk program. Mengembalikan kode keluar.
pub fn utama(args: Vec<String>) -> i32 {
    // SAFETY: mengembalikan perilaku bawaan SIGPIPE supaya `togok --scan | head` berhenti tenang.
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };
    let gagal = |kode: i32, s: &str| {
        eprintln!("togok: {s}");
        kode
    };
    // SAFETY: geteuid tidak pernah gagal.
    if unsafe { libc::geteuid() } == 0 {
        return gagal(1, "do not run this with sudo.");
    }
    if args == ["--version"] {
        println!("{} {} ({}, ~/{})", crate::channel::NAME, env!("CARGO_PKG_VERSION"), crate::channel::BUNDLE_ID, crate::channel::DATA_DIR);
        return 0;
    }
    let mut o = match urai(&args) {
        Ok(o) => o,
        Err(e) => return gagal(2, &format!("{e}\nSee: togok --help")),
    };
    if o.aksi == Aksi::Help {
        print!("{BANTUAN}");
        return 0;
    }
    if o.aksi == Aksi::Menu && di_bundel() && !std::io::stdin().is_terminal() {
        o.aksi = Aksi::Ui; // dibuka dari Finder
    }
    let muat = || Config::muat().and_then(|c| quarantine::pindahkan_folder_lama(&c).map(|_| c).map_err(|e| format!("could not move the old stash folder: {e}")));
    let cfg = match muat() {
        Ok(c) => c,
        Err(e) if o.aksi == Aksi::Ui => return crate::ui::tampilkan_kesalahan(e),
        Err(e) => return gagal(1, &e),
    };
    if o.aksi == Aksi::Ui {
        return crate::ui::jalankan(cfg);
    }
    if !crate::channel::PRODUCTION && std::io::stderr().is_terminal() && !o.json {
        eprintln!("Togok Dev · ~/{} · actions affect real files", crate::channel::DATA_DIR);
    }
    match jalankan(&cfg, &o) {
        Ok(()) => 0,
        Err(e) => gagal(1, &e),
    }
}

fn jalankan(cfg: &Config, o: &Opsi) -> Result<(), String> {
    match o.aksi {
        Aksi::Scan => pindai(cfg, o).map(|_| ()),
        Aksi::Clean => bersihkan(cfg, o),
        Aksi::Preview => preview(cfg),
        Aksi::Restore => karantina_aksi(cfg, false),
        Aksi::Delete => karantina_aksi(cfg, true),
        Aksi::Log => log(cfg),
        Aksi::Apps => apps(cfg),
        Aksi::Big => {
            besar(cfg);
            Ok(())
        }
        Aksi::Root => root(cfg),
        Aksi::Rules => aturan(cfg),
        Aksi::Init => {
            let p = cfg.buat_awal()?;
            println!("Config created: {}\nNext, list the projects you still work on under 'active'.", cfg.singkat(&p));
            Ok(())
        }
        Aksi::Menu => menu(cfg),
        Aksi::Ui | Aksi::Help => Ok(()),
    }
}

// ---------- tampilan ----------

const MERAH: &str = "1;31";
const HIJAU: &str = "32";
const KUNING: &str = "33";
const REDUP: &str = "2";
const TEBAL: &str = "1";
const BLOK_MERAH: &str = "1;97;41";
const BLOK_BIRU: &str = "1;97;44";

fn warna_level(l: Level) -> &'static str {
    [HIJAU, KUNING, REDUP][l as usize]
}

/// Warna hanya di terminal; keluaran ke file atau pipa tetap polos.
fn warna(teks: &str, kode: &str) -> String {
    let polos = kode.is_empty()
        || !std::io::stdout().is_terminal()
        || std::env::var_os("NO_COLOR").is_some()
        || std::env::var("TERM").is_ok_and(|t| t == "dumb");
    if polos { teks.to_string() } else { format!("\x1b[{kode}m{teks}\x1b[0m") }
}

fn info(teks: &str) {
    if std::io::stderr().is_terminal() {
        eprint!("\r\x1b[K{teks}{}", if teks.is_empty() { "" } else { "..." });
    }
}

fn cetak(cfg: &Config, items: &[Item]) {
    let mut kat = None;
    for (n, i) in items.iter().enumerate() {
        if kat != Some(i.kategori) {
            kat = Some(i.kategori);
            println!("\n{}", warna(&i.kategori.judul().to_string(), TEBAL));
        }
        let no = if !i.bisa() { "   -".into() } else { format!("{:4}", n + 1) };
        let level = warna(&format!("{:<7}", i.level.teks()), warna_level(i.level));
        let ukuran = if i.diabaikan || i.terkunci { "-".into() } else { manusia(i.ukuran) };
        println!("{no}  {ukuran:>7}  {level}  {:<10}  {}\n{:28}{}", i.terakhir, cfg.singkat(&i.path), "", i.alasan);
        if let Some((s, berisiko)) = jelaskan([i]).filter(|_| i.level != Level::Catatan) {
            println!("{:28}{}", "", warna(&s.to_string(), if berisiko { KUNING } else { REDUP }));
        }
        if let Some(s) = &i.dipakai {
            println!("{:28}{}", "", warna(&s.to_string(), KUNING));
        }
    }
}

/// Tabel berwarna. Baris: (jenis, ukuran, kode warna jenis). Terbesar dulu, lalu total.
fn ringkasan(judul: &str, baris: &[(String, u64, &'static str)], blok: &str) {
    let mut per: HashMap<&str, (usize, u64, &str)> = HashMap::new();
    for (j, u, kode) in baris {
        let x = per.entry(j).or_insert((0, 0, kode));
        (x.0, x.1) = (x.0 + 1, x.1 + u);
    }
    let mut per: Vec<_> = per.into_iter().collect();
    per.sort_by_key(|(j, x)| (std::cmp::Reverse(x.1), *j));
    println!("\n{}", warna(&format!(" {judul:<66} "), blok));
    println!("{}", warna(&format!("  {:<48} {:>5}  {:>8}", "Kind", "Items", "Size"), REDUP));
    for (j, (n, u, kode)) in per {
        let besar = if u >= GB { MERAH } else { "" };
        println!("  {} {n:5}  {}", warna(&format!("{j:<48}"), kode), warna(&format!("{:>8}", manusia(u)), besar));
    }
    let total = manusia(baris.iter().map(|b| b.1).sum());
    println!("{}", warna(&format!("  {:<48} {:5}  {total:>8}  ", "TOTAL", baris.len()), blok));
}

fn ringkasan_kandidat(items: &[Item], judul: &str) {
    // proyek tidak dijumlahkan karena artefaknya sudah terhitung di kategori dev
    let hitung: Vec<&Item> = items.iter().filter(|i| i.bisa() && i.kategori != Kategori::Project).collect();
    let baris: Vec<_> = hitung.iter().map(|i| (format!("{} [{}]", i.kategori.judul(), i.level.teks()), i.ukuran, warna_level(i.level))).collect();
    ringkasan(judul, &baris, BLOK_BIRU);
    let jml = |l| manusia(hitung.iter().filter(|i| i.level == l).map(|i| i.ukuran).sum());
    println!("  {}   {}", warna(&format!("safe: {}", jml(Level::Aman)), HIJAU), warna(&format!("needs review: {}", jml(Level::Tinjau)), KUNING));
    let dipakai: Vec<u64> = items.iter().filter(|i| i.dipakai.is_some()).map(|i| i.ukuran).collect();
    if !dipakai.is_empty() {
        println!("  {}", warna(&format!("In use: {}, {}. Quit those apps, then scan again.", item(dipakai.len()), manusia(dipakai.iter().sum())), KUNING));
    }
    if items.iter().any(|i| i.kategori == Kategori::Project) {
        println!("{}", warna("  Whole projects are not part of the total.", REDUP));
    }
}

fn catatan_kecuali(cfg: &Config) {
    let d: Vec<String> = cfg.kecuali.daftar().iter().map(|p| cfg.singkat(p)).collect();
    if !d.is_empty() {
        println!("\n{}", warna(&format!("Ignored, on your Exclude list: {}", d.join(", ")), REDUP));
    }
}

fn tanpa_config(cfg: &Config) {
    if !cfg.proyek.kini().diketahui {
        println!("{}", warna("\nNo config yet, so your active projects are unknown. Create one with: --init", KUNING));
    }
}

// ---------- aksi ----------

fn pindai(cfg: &Config, o: &Opsi) -> Result<Vec<Item>, String> {
    let mut kategori = o.kategori.clone();
    if kategori.is_empty() {
        kategori = Kategori::SEMUA.into_iter().filter(|k| *k != Kategori::Active).collect();
    }
    if o.aktif && !kategori.contains(&Kategori::Active) {
        kategori.push(Kategori::Active);
    }
    let items = pindai_semua(cfg, &kategori, o.min.unwrap_or(cfg.min_mb), &|t| info(&t.to_string()));
    info("");
    if o.json {
        let d: Vec<_> = items
            .iter()
            .map(|i| {
                serde_json::json!({"category": i.kategori.kode(), "type": i.jenis, "path": i.path, "level": i.level.teks(),
                    "size": i.ukuran, "last_changed": i.terakhir, "at_risk": i.berisiko, "reason": i.alasan.to_string(), "impact": i.dampak.kode(),
                    "in_use": i.dipakai.as_ref().map(|s| s.to_string()), "blocked": i.terkunci})
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&d).map_err(|e| e.to_string())?);
    } else {
        cetak(cfg, &items);
        ringkasan_kandidat(&items, "SUMMARY: candidates");
        catatan_kecuali(cfg);
        tanpa_config(cfg);
    }
    Ok(items)
}

/// Daftar lengkap, tidak mengubah apa pun: isi karantina, lalu kandidat berikutnya.
fn preview(cfg: &Config) -> Result<(), String> {
    let sesi = quarantine::daftar(cfg);
    println!("{}", warna("WILL BE PERMANENTLY DELETED by '--delete' (stash)", TEBAL));
    if sesi.is_empty() {
        println!("\n  The stash is empty.");
    }
    for (p, data) in &sesi {
        println!("\nSession {}: {}, {}", nama_sesi(p), item(data.len()), manusia(jumlah(data)));
        let mut d: Vec<&Isi> = data.iter().collect();
        d.sort_by_key(|c| std::cmp::Reverse(c.ukuran));
        for (n, c) in d.iter().enumerate() {
            println!("{:4}  {:>7}  {}", n + 1, manusia(c.ukuran), cfg.singkat(&c.asal));
        }
    }
    println!("\n{}", warna("NEXT CANDIDATES for '--clean' (still in place)", TEBAL));
    let kategori: Vec<_> = Kategori::SEMUA
        .into_iter()
        .filter(|k| !matches!(k, Kategori::Active | Kategori::Project | Kategori::Note))
        .collect();
    let items = pindai_semua(cfg, &kategori, cfg.min_mb, &|t| info(&t.to_string()));
    info("");
    cetak(cfg, &items);
    let hapus: Vec<_> = sesi.iter().flat_map(|(_, d)| d).map(|c| (jenis_isi(c, cfg), c.ukuran, "")).collect();
    ringkasan_kandidat(&items, "SUMMARY: next candidates, not moved yet");
    ringkasan("SUMMARY: will be permanently deleted (stash)", &hapus, BLOK_MERAH);
    let kosong = disk(&cfg.home).1;
    let nanti = kosong + hapus.iter().map(|h| h.1).sum::<u64>();
    println!("\nFree space: {} now, up to {} after --delete.", warna(&manusia(kosong), TEBAL), warna(&manusia(nanti), "1;32"));
    catatan_kecuali(cfg);
    tanpa_config(cfg);
    println!("This is only a preview. Nothing was moved or deleted.");
    Ok(())
}

fn jumlah(d: &[Isi]) -> u64 {
    d.iter().map(|c| c.ukuran).sum()
}

fn nama_sesi(p: &std::path::Path) -> String {
    nama(p).chars().take(15).collect()
}

fn butuh_terminal() -> Result<(), String> {
    if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() {
        return Ok(());
    }
    Err("this command asks for confirmation, so run it directly in a terminal.".into())
}

fn tanya(teks: &str) -> String {
    print!("{teks}");
    let _ = std::io::stdout().flush();
    let mut s = String::new();
    if std::io::stdin().lock().read_line(&mut s).unwrap_or(0) == 0 {
        println!();
    }
    s.trim().to_string()
}

/// "safe", "1,3-5", atau gabungannya menjadi daftar item.
pub fn pilih(teks: &str, items: &[Item]) -> Result<Vec<Item>, String> {
    let mut ambil = BTreeSet::new();
    for b in teks.split([',', ' ']).filter(|b| !b.is_empty()) {
        if b == "safe" {
            ambil.extend((0..items.len()).filter(|n| items[*n].level == Level::Aman));
            continue;
        }
        let (a, z) = b.split_once('-').unwrap_or((b, b));
        let (Ok(a), Ok(z)) = (a.parse::<usize>(), z.parse::<usize>()) else { return Err(format!("not recognised: {b}")) };
        if !(1 <= a && a <= z && z <= items.len()) {
            return Err(format!("number not in the list: {b}"));
        }
        ambil.extend(a - 1..z);
    }
    Ok(buang_anak(ambil.into_iter().map(|n| items[n].clone()).filter(Item::bisa).collect()))
}

fn bersihkan(cfg: &Config, o: &Opsi) -> Result<(), String> {
    butuh_terminal()?;
    let items = pindai(cfg, o)?;
    if items.is_empty() {
        return Ok(());
    }
    let dipilih = match pilih(&tanya("\nChoose items (for example: safe  or  1,3-5), Enter to cancel: "), &items) {
        Ok(d) => d,
        Err(e) => {
            println!("Cancelled, {e}");
            return Ok(());
        }
    };
    if dipilih.is_empty() {
        println!("Cancelled, nothing selected.");
        return Ok(());
    }
    println!("\nWill be stashed:");
    for i in &dipilih {
        println!("  {:>7}  {}", manusia(i.ukuran), cfg.singkat(&i.path));
        if i.berisiko {
            println!("           {}", warna(&i.alasan.to_string(), MERAH));
        }
    }
    println!("Total {} in {}.", manusia(dipilih.iter().map(|i| i.ukuran).sum()), item(dipilih.len()));
    if let Some((s, berisiko)) = jelaskan(&dipilih) {
        println!("{}", warna(&s.to_string(), if berisiko { KUNING } else { REDUP }));
    }
    if tanya("Type 'yes' to continue: ").to_lowercase() != "yes" {
        println!("Cancelled.");
        return Ok(());
    }
    let h = quarantine::pindahkan(&dipilih, cfg).map_err(|e| e.to_string())?;
    for (i, sebab) in &h.dilewati {
        println!("  skipped: {} ({sebab})", cfg.singkat(&i.path));
    }
    println!("{} moved, {}.", item(h.pindah.len()), manusia(jumlah(&h.pindah)));
    if h.sesi.is_some() {
        println!("Disk space is not freed yet. Check your projects first, then run: --delete\nTo undo: --restore");
    }
    Ok(())
}

fn karantina_aksi(cfg: &Config, hapus: bool) -> Result<(), String> {
    butuh_terminal()?;
    let sesi = quarantine::daftar(cfg);
    if sesi.is_empty() {
        println!("The stash is empty.");
        return Ok(());
    }
    for (n, (p, data)) in sesi.iter().enumerate() {
        println!("{:3}  {}  {:>7}  {}", n + 1, nama_sesi(p), manusia(jumlah(data)), item(data.len()));
        for c in data.iter().take(5) {
            println!("       {}", cfg.singkat(&c.asal));
        }
        if data.len() > 5 {
            println!("       ... and {} more", data.len() - 5);
        }
    }
    let x = tanya("\nSession number, or 'all', Enter to cancel: ");
    let dipilih: Vec<&PathBuf> = match x.parse::<usize>() {
        _ if x == "all" => sesi.iter().map(|s| &s.0).collect(),
        Ok(n) if (1..=sesi.len()).contains(&n) => vec![&sesi[n - 1].0],
        _ => {
            println!("Cancelled.");
            return Ok(());
        }
    };
    if !hapus {
        let mut catat = Pencatat::mulai(cfg, history::Aksi::Restore).map_err(|e| e.to_string())?;
        let mut n = 0;
        for p in dipilih {
            let (pulih, lewat) = quarantine::pulihkan(p, None, cfg, &mut catat).map_err(|e| e.to_string())?;
            n += pulih.len();
            for (a, s) in lewat {
                println!("  skipped: {} ({s})", cfg.singkat(&a));
            }
        }
        println!("{} restored.", item(n));
        return Ok(());
    }
    for c in sesi.iter().filter(|s| dipilih.contains(&&s.0)).flat_map(|s| &s.1).filter(|c| c.berisiko) {
        println!("  {} {}", warna("only copy:", MERAH), cfg.singkat(&c.asal));
    }
    if tanya("This is permanent and cannot be undone. Type 'DELETE' to continue: ") != "DELETE" {
        println!("Cancelled.");
        return Ok(());
    }
    let mut catat = Pencatat::mulai(cfg, history::Aksi::Delete).map_err(|e| e.to_string())?;
    let awal = disk(&cfg.home).1;
    for p in dipilih {
        quarantine::hapus(p, None, cfg, &mut catat).map_err(|e| e.to_string())?;
    }
    println!("Done. Free space: {} -> {}", manusia(awal), manusia(disk(&cfg.home).1));
    Ok(())
}

/// Hanya daftar; uninstall ada di jendela aplikasi, tempat isinya bisa ditinjau dulu.
fn apps(cfg: &Config) -> Result<(), String> {
    info("Measuring apps");
    let semua = apps::daftar(cfg).into_iter().chain(removed_apps::hilang(cfg, &removed_apps::root(cfg))).collect();
    let mut semua = paralel(semua, |mut a: Aplikasi| {
        a.ukur();
        a
    });
    info("");
    semua.sort_by_key(|a| std::cmp::Reverse(a.total()));
    let (hilang, ada): (Vec<_>, Vec<_>) = semua.into_iter().partition(|a| a.bekas);
    println!("{}", warna("INSTALLED", TEBAL));
    ada.iter().for_each(|a| cetak_aplikasi(cfg, a));
    println!("\n{}", warna("REMOVED, but their data is still here", TEBAL));
    hilang.iter().for_each(|a| cetak_aplikasi(cfg, a));
    let jumlah = |d: &[Aplikasi]| format!("{}, {}", d.len(), manusia(d.iter().map(|a| a.total()).sum()));
    println!("\nInstalled: {}. Removed: {}. Apple apps are not listed.", jumlah(&ada), jumlah(&hilang));
    Ok(())
}

fn besar(cfg: &Config) {
    info("Looking for big files");
    let mut semua = big_files::cari(cfg);
    info("");
    semua.sort_by_key(|i| std::cmp::Reverse(i.ukuran));
    for i in &semua {
        println!("{:>7} {}  {} ({})", manusia(i.ukuran), cfg.singkat(&i.path), i.alasan, i.terakhir);
    }
    let total = manusia(semua.iter().map(|i| i.ukuran).sum());
    println!("\n{} of {} MB or more, {total}. Change the size in Settings.", item(semua.len()), cfg.setelan.min_besar_mb());
}

fn cetak_aplikasi(cfg: &Config, a: &Aplikasi) {
    let kapan = match (a.dibuka.as_str(), a.bekas) {
        ("", _) => String::new(),
        (d, true) => format!("{}, changed {d}", a.id),
        (d, false) => format!("opened {d}"),
    };
    println!("{} {}  {}", warna(&format!("{:>7}", manusia(a.total())), TEBAL), warna(&a.nama, TEBAL), warna(&kapan, REDUP));
    if !a.bekas {
        println!("         {:>7}  {}", manusia(a.ukuran), cfg.singkat(&a.path));
    }
    for (p, u) in &a.data {
        println!("         {:>7}  {}", manusia(*u), cfg.singkat(p));
    }
    for (p, u, s) in &a.review {
        println!("         {:>7}  {}", manusia(*u), warna(&format!("{} ({s}, not selected for you)", cfg.singkat(p)), KUNING));
    }
    for (p, s) in &a.ditahan {
        println!("            {}", warna(&format!("kept  {} ({s})", cfg.singkat(p)), REDUP));
    }
    for i in a.isi_root() {
        println!("         {:>7}  {}", manusia(i.ukuran), warna(&format!("{} ({}, see --root)", i.path, i.jenis), KUNING));
    }
    for s in a.peringatan() {
        println!("            {}", warna(&s.to_string(), KUNING));
    }
}

/// Seperti `git log --stat`, yang terbaru dulu.
fn log(cfg: &Config) -> Result<(), String> {
    let semua = history::baca(cfg);
    if semua.is_empty() {
        println!("No history yet.");
    }
    for t in semua.iter().rev() {
        let (tanda, kode) = (t.aksi.tanda(), [KUNING, HIJAU, MERAH, KUNING, KUNING, MERAH][t.aksi as usize]);
        println!("{} {}", warna(&t.id, "36"), warna(&t.judul(), TEBAL));
        println!("{}  {}", waktu(t.waktu), warna(&format!("{tanda}{}", manusia(t.ukuran())), kode));
        for b in &t.isi {
            println!("  {} {:>7}  {}", warna(tanda, kode), manusia(b.size), cfg.singkat(&b.path));
        }
        println!();
    }
    Ok(())
}

fn root(cfg: &Config) -> Result<(), String> {
    let hasil = removed_apps::root(cfg);
    println!("\nLOCATIONS THAT NEED ROOT (togok never runs sudo)\n");
    if hasil.is_empty() {
        println!("No app leftovers found.");
    }
    for r in &hasil {
        let u = if r.ukuran() > 0 { format!("  {}", manusia(r.ukuran())) } else { String::new() };
        println!("{}{u}", warna(&r.nama, TEBAL));
        for i in &r.isi {
            println!("  {}  {}", i.path, warna(&i.jenis.to_string(), REDUP));
        }
        if let Some(c) = &r.catatan {
            println!("  {}", warna(&c.to_string(), KUNING));
        }
        if let Some(x) = leftovers::perintah(&r.isi) {
            println!("  Command: {x}");
        }
        println!();
    }
    if hasil.iter().any(|r| leftovers::perintah(&r.isi).is_some()) {
        println!("The mv commands move files to {}, so you can still put them back.", crate::channel::ROOT_DIR);
    }
    Ok(())
}

fn aturan(cfg: &Config) -> Result<(), String> {
    println!("{}", warna("Config of this computer", TEBAL));
    let proyek = cfg.proyek.kini();
    let ada = if cfg.file_config.exists() { "" } else { "  (none yet, create one with --init)" };
    println!("  file        {}{ada}", cfg.singkat(&cfg.file_config));
    for akar in &proyek.dev_roots { println!("  dev_root    {}", cfg.singkat(akar)); }
    for (judul, d) in [("active", &proyek.aktif), ("protected", &proyek.dilindungi)] {
        println!("  {judul:<10}  {}", d.iter().map(|p| cfg.singkat(p)).collect::<Vec<_>>().join(", "));
    }
    if cfg.proyek.file().exists() {
        println!("  from the app  {}", cfg.singkat(cfg.proyek.file()));
    }
    println!("\n{}", warna("Build folders, recognised by a marker in their parent folder", TEBAL));
    for a in &cfg.aturan.artefak {
        let bukti = if a.penanda.is_empty() { format!("contains {}", a.isi_wajib) } else { a.penanda.join(", ") };
        println!("  {:<14}  {bukti}", a.nama);
    }
    println!("\n{}", warna("Fixed locations", TEBAL));
    for l in &cfg.aturan.lokasi {
        println!("  {}  {:<8} {}", warna(&format!("{:<7}", l.level.teks()), warna_level(l.level)), l.kategori.kode(), l.path);
    }
    println!("\nTurn a rule off with 'disable' in the config. Add rules as .toml files in ~/{}/rules/", crate::channel::DATA_DIR);
    Ok(())
}

fn menu(cfg: &Config) -> Result<(), String> {
    butuh_terminal()?;
    loop {
        println!(
            "\ntogok   free space: {}\n  1  Preview: list and summary, deletes nothing\n  2  Stash\n  3  Stash, including build folders of active projects\n  4  Locations that need root (explanation only)\n  5  Restore from the stash\n  6  Permanently delete the stash\n  7  Open the app window\n  8  History\n  0  Quit",
            manusia(disk(&cfg.home).1)
        );
        let args: &[&str] = match tanya("Choose: ").as_str() {
            "" | "0" => return Ok(()),
            "1" => &["--preview"],
            "2" => &["--clean"],
            "3" => &["--clean", "--include-active"],
            "4" => &["--root"],
            "5" => &["--restore"],
            "6" => &["--delete"],
            "8" => &["--log"],
            "7" => {
                let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                std::process::Command::new(exe).arg("--ui").spawn().map_err(|e| e.to_string())?;
                return Ok(());
            }
            _ => continue,
        };
        jalankan(cfg, &urai(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())?)?;
    }
}
