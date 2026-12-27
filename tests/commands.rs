//! Menjalankan program sungguhan, termasuk lewat pseudo-terminal, dengan HOME tiruan.
mod common;
use common::*;
use togok::quarantine::{daftar, pindahkan};
use togok::rules::Kategori::*;
use std::fs;
use std::io::{Read, Write};
use std::os::fd::FromRawFd;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_togok");

fn potret(akar: &Path) -> Vec<(PathBuf, i64)> {
    let mut v = Vec::new();
    togok::util::jelajah(akar, |a, d, f| {
        for x in d.iter().chain(f) {
            let p = a.join(x);
            v.push((p.clone(), fs::symlink_metadata(&p).unwrap().mtime_nsec()));
        }
        d
    });
    v.sort();
    v
}

fn perintah(r: &Rumah, args: &[&str]) -> Command {
    let mut c = Command::new(BIN);
    c.args(args).env("HOME", &r.home).env_remove("NO_COLOR").env("TERM", "xterm-256color");
    c
}

fn polos(r: &Rumah, args: &[&str]) -> Output {
    perintah(r, args).stdin(Stdio::null()).output().unwrap()
}

/// Jalankan di pseudo-terminal dan jawab setiap pertanyaan secara berurutan.
fn terminal(mut c: Command, jawaban: &[(&str, &str)]) -> String {
    let (mut induk, mut anak) = (0, 0);
    let nol: *mut u8 = std::ptr::null_mut();
    // SAFETY: kedua fd diisi oleh openpty dan langsung dimiliki oleh File di bawah.
    let (mut induk, anak) = unsafe {
        assert_eq!(libc::openpty(&mut induk, &mut anak, nol.cast(), nol.cast(), nol.cast()), 0);
        libc::fcntl(induk, libc::F_SETFD, libc::FD_CLOEXEC);
        (fs::File::from_raw_fd(induk), fs::File::from_raw_fd(anak))
    };
    let mut proses = c.stdin(anak.try_clone().unwrap()).stdout(anak.try_clone().unwrap()).stderr(anak).spawn().unwrap();
    drop(c);
    let (mut keluar, mut sisa, mut buf) = (String::new(), jawaban.iter(), [0; 65536]);
    let mut kini = sisa.next();
    while let Ok(n) = induk.read(&mut buf) {
        if n == 0 {
            break;
        }
        keluar += &String::from_utf8_lossy(&buf[..n]);
        if let Some((tanya, jawab)) = kini.filter(|(t, _)| keluar.trim_end_matches(' ').ends_with(t)) {
            let _ = tanya;
            writeln!(induk, "{jawab}").unwrap();
            kini = sisa.next();
        }
    }
    proses.wait().unwrap();
    assert!(kini.is_none(), "{keluar}");
    keluar
}

#[test]
fn alur_penuh_di_terminal() {
    let r = Rumah::baru();
    let (nm, aktif) = (r.proyek("lama").join("node_modules"), r.proyek("github/kerja/api").join("node_modules"));
    tulis(nm.join("besar"), vec![1; 2 * MB]);
    let bersih = || perintah(&r, &["--clean", "--category", "dev", "--min-size", "1"]);
    assert!(terminal(bersih(), &[("cancel:", "safe"), ("continue:", "no")]).contains("Cancelled"));
    assert!(terminal(bersih(), &[("cancel:", "safe"), ("continue:", "no")]).contains("Impact: may need internet"));
    assert!(nm.exists());
    terminal(bersih(), &[("cancel:", "safe"), ("continue:", "yes")]);
    assert!(!nm.exists());
    assert!(terminal(perintah(&r, &["--delete"]), &[("cancel:", "1"), ("continue:", "yes")]).contains("Cancelled"));
    assert_eq!(daftar(&r.cfg()).len(), 1);
    assert!(terminal(perintah(&r, &["--restore"]), &[("cancel:", "1")]).contains("1 item restored"));
    assert!(nm.exists());
    terminal(bersih(), &[("cancel:", "1"), ("continue:", "yes")]);
    assert!(terminal(perintah(&r, &["--delete"]), &[("cancel:", "all"), ("continue:", "DELETE")]).contains("Done"));
    assert!(daftar(&r.cfg()).is_empty() && !nm.exists() && aktif.exists());
    let log = String::from_utf8(polos(&r, &["--log"]).stdout).unwrap();
    let judul: Vec<&str> = log.lines().filter(|l| l.contains("node_modules (project)")).map(|l| l.split(' ').nth(1).unwrap()).collect();
    assert_eq!(judul, ["Delete", "Stash", "Restore", "Stash"], "{log}");
    assert_eq!(log.matches("~/Development/lama/node_modules").count(), 4);
}

#[test]
fn preview_menampilkan_tanpa_mengubah() {
    let r = Rumah::baru();
    let (a, b) = (r.proyek("lama").join("node_modules"), r.proyek("lain").join("node_modules"));
    tulis(b.join("besar"), vec![1; 21 * MB]);
    pindahkan(&[item(&a, Dev)], &r.cfg()).unwrap();
    let awal = potret(&r.home);
    let h = polos(&r, &["--preview"]);
    let k = String::from_utf8(h.stdout).unwrap();
    assert!(h.status.success(), "{}", String::from_utf8_lossy(&h.stderr));
    let pola = regex::Regex::new(r"(?s)will be permanently deleted \(stash\).*node_modules \(project\) +1 .*TOTAL +1 ").unwrap();
    assert!(pola.is_match(&k), "{k}");
    assert!(!k.contains('\x1b')); // tanpa terminal: polos
    let di = |s: &str| k.find(s).unwrap_or_else(|| panic!("tidak ada {s}: {k}"));
    assert!(di("lama/node_modules") < di("NEXT CANDIDATES") && di("NEXT CANDIDATES") < di("lain/node_modules"));
    assert!(di("lain/node_modules") < di("SUMMARY: next") && di("SUMMARY: next") < di("SUMMARY: will be"));
    // gabungan yang salah dan singkatan ditolak; aksi yang mengubah tidak jalan tanpa terminal
    for salah in [&["--preview", "--delete"][..], &["--del"], &["--preview", "--category", "dev"], &["--delete"], &["--restore"],
        &["--clean"], &["--clean", "--json"], &["kosongkan"], &["--scan", "--category", "x"], &["--scan", "--min-size"], &["--ui=1"], &[]] {
        assert!(!polos(&r, salah).status.success(), "{salah:?}");
    }
    assert!(String::from_utf8_lossy(&polos(&r, &["--clean"]).stderr).contains("terminal"));
    assert_eq!(potret(&r.home), awal);
}

#[test]
fn ringkasan_berwarna_di_terminal() {
    let r = Rumah::baru();
    pindahkan(&[item(r.proyek("lama").join("node_modules"), Dev)], &r.cfg()).unwrap();
    let k = terminal(perintah(&r, &["--preview"]), &[]);
    assert!(k.contains("\x1b[1;97;41m SUMMARY: will be permanently") && k.contains("\x1b[1;97;41m  TOTAL"), "{k}");
    let mut c = perintah(&r, &["--preview"]);
    c.env("NO_COLOR", "1");
    assert!(!terminal(c, &[]).contains("\x1b[1;97;41m"));
}

#[test]
fn json_rules_dan_config_rusak() {
    let r = Rumah::baru();
    r.proyek("lama");
    let h = polos(&r, &["--scan", "--json", "--category=dev", "--min-size=0"]);
    let d: serde_json::Value = serde_json::from_slice(&h.stdout).unwrap();
    assert_eq!((d[0]["category"].as_str(), d[0]["level"].as_str()), (Some("dev"), Some("safe")));
    assert_eq!(d[0]["impact"], serde_json::json!(["download"])); // node_modules diunduh lagi
    let k = String::from_utf8(polos(&r, &["--rules"]).stdout).unwrap();
    assert!(k.contains("node_modules") && k.contains("~/Development/github/kerja"));
    assert!(!polos(&r, &["--init"]).status.success()); // tidak menimpa
    tulis(r.home.join(togok::channel::DATA_DIR).join("config.toml"), "aktiv = []");
    let h = polos(&r, &["--scan"]);
    assert!(!h.status.success() && String::from_utf8_lossy(&h.stderr).contains("aktiv"));
}

#[test]
fn riwayat_mencetak_semua_jenis_tindakan() {
    use togok::history::{Aksi, Pencatat};
    let r = Rumah::baru();
    let c = r.cfg();
    for a in [Aksi::Stash, Aksi::Restore, Aksi::Delete, Aksi::Uninstall, Aksi::Cleanup, Aksi::Empty] {
        Pencatat::mulai(&c, a).unwrap().catat_path(&r.home.join("a"), 1, String::new(), String::new()).unwrap();
    }
    let k = polos(&r, &["--log"]);
    assert!(k.status.success(), "{}", String::from_utf8_lossy(&k.stderr));
}
