//! Pembaruan diuji dengan rilis tiruan dari server kecil di komputer ini, bukan dari GitHub.
mod common;
use common::*;
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, OnceLock};
use togok::rules::Config;
use togok::state::{Pusat, Tahap};
use togok::update::{Rilis, Sumber, Versi};

type Halaman = Arc<Mutex<HashMap<String, (u16, Vec<u8>)>>>;

fn jalankan(program: &str, args: &[&str]) -> String {
    let o = Command::new(program).args(args).output().unwrap();
    assert!(o.status.success(), "{program} {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap()
}

/// Program kecil yang selesai dengan kode `kode`, dikompilasi sekali saja.
fn program(kode: u8) -> &'static Path {
    static ADA: [OnceLock<PathBuf>; 2] = [OnceLock::new(), OnceLock::new()];
    ADA[kode as usize].get_or_init(|| {
        let d = Path::new(env!("CARGO_TARGET_TMPDIR"));
        let c = tulis(d.join(format!("program-{kode}.c")), format!("int main(void) {{ return {kode}; }}"));
        let p = c.with_extension("");
        jalankan("cc", &["-o", p.to_str().unwrap(), c.to_str().unwrap()]);
        p
    })
}

struct Bentuk {
    id: &'static str,
    versi: &'static str,
    macos: &'static str,
    kode: u8,
}

const BAIK: Bentuk = Bentuk { id: "local.togok", versi: "0.2.0", macos: "12.0", kode: 0 };

fn buat_app(app: &Path, b: &Bentuk) {
    tulis(app.join("Contents/MacOS/togok"), "");
    fs::copy(program(b.kode), app.join("Contents/MacOS/togok")).unwrap();
    tulis(
        app.join("Contents/Info.plist"),
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>{}</string><key>CFBundleExecutable</key><string>togok</string>
<key>CFBundlePackageType</key><string>APPL</string><key>CFBundleShortVersionString</key><string>{}</string>
<key>LSMinimumSystemVersion</key><string>{}</string></dict></plist>"#,
            b.id, b.versi, b.macos
        ),
    );
    jalankan("codesign", &["--force", "--sign", "-", app.to_str().unwrap()]);
}

fn versi_app(app: &Path) -> String {
    jalankan("plutil", &["-extract", "CFBundleShortVersionString", "raw", app.join("Contents/Info.plist").to_str().unwrap()]).trim().into()
}

struct Uji {
    r: Rumah,
    sumber: Sumber,
    app: PathBuf,
    halaman: Halaman,
    alamat: String,
}

impl Uji {
    /// Togok 0.1.0 sudah terpasang; belum ada rilis.
    fn baru() -> Self {
        let r = Rumah::baru();
        let app = r.home.join("Applications/Togok.app");
        buat_app(&app, &Bentuk { versi: "0.1.0", ..BAIK });
        let halaman = Halaman::default();
        let pendengar = TcpListener::bind("127.0.0.1:0").unwrap();
        let alamat = format!("http://{}", pendengar.local_addr().unwrap());
        let h = halaman.clone();
        std::thread::spawn(move || {
            for s in pendengar.incoming() {
                let mut s = s.unwrap();
                let mut baris = BufReader::new(s.try_clone().unwrap()).lines().map_while(Result::ok);
                let path = baris.next().unwrap_or_default().split(' ').nth(1).unwrap_or_default().to_string();
                baris.take_while(|b| !b.is_empty()).for_each(drop);
                let (status, isi) = h.lock().unwrap().get(&path).cloned().unwrap_or((404, vec![]));
                let _ = write!(s, "HTTP/1.1 {status} x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", isi.len());
                let _ = s.write_all(&isi);
            }
        });
        let sumber = Sumber { api: format!("{alamat}/latest"), rilis: format!("{alamat}/releases"), versi: "0.1.0".into(), app: Some(app.clone()), kerja: r.home.join(togok::channel::DATA_DIR).join("update") };
        Self { r, sumber, app, halaman, alamat }
    }

    fn pasang_halaman(&self, path: &str, status: u16, isi: impl Into<Vec<u8>>) {
        self.halaman.lock().unwrap().insert(path.into(), (status, isi.into()));
    }

    fn jawab(&self, tag: &str, unduhan: &str, ukuran: usize) {
        let zip = format!("Togok-{}-macos-universal.zip", tag.trim_start_matches('v'));
        let aset = |n: &str, u: usize| format!(r#"{{"name":"{n}","size":{u},"browser_download_url":"{unduhan}/{tag}/{n}"}}"#);
        self.pasang_halaman("/latest", 200, format!(r#"{{"tag_name":"{tag}","assets":[{},{}]}}"#, aset(&zip, ukuran), aset("SHA256SUMS.txt", 99)));
    }

    /// Terbitkan `app` sebagai versi 0.2.0, dikemas seperti `scripts/package-macos.sh`.
    fn terbitkan(&self, app: &Path) {
        let zip = self.r.home.join("rilis.zip");
        jalankan("ditto", &["-c", "-k", "--norsrc", "--noextattr", "--keepParent", app.to_str().unwrap(), zip.to_str().unwrap()]);
        let isi = fs::read(&zip).unwrap();
        let sha = jalankan("shasum", &["-a", "256", zip.to_str().unwrap()]);
        self.jawab("v0.2.0", &format!("{}/releases/download", self.alamat), isi.len());
        self.pasang_halaman("/releases/download/v0.2.0/SHA256SUMS.txt", 200, format!("{}  lain.zip\n{}  Togok-0.2.0-macos-universal.zip\n", "0".repeat(64), &sha[..64]));
        self.pasang_halaman("/releases/download/v0.2.0/Togok-0.2.0-macos-universal.zip", 200, isi);
    }

    fn terbitkan_bentuk(&self, b: Bentuk) {
        let app = self.r.home.join("build/Togok.app");
        buat_app(&app, &b);
        self.terbitkan(&app);
    }

    fn rilis(&self) -> Rilis {
        self.sumber.cari().unwrap().expect("ada versi baru")
    }

    /// Unduhannya ditolak karena `sebab`, dan tidak ada yang berubah atau tertinggal.
    fn ditolak(&self, sebab: &str) {
        let e = self.sumber.unduh(&self.rilis(), &mut |_| ()).unwrap_err().to_string();
        assert!(e.contains(sebab), "{e}");
        self.utuh();
        assert!(!self.sumber.kerja.exists());
    }

    fn utuh(&self) {
        assert_eq!(versi_app(&self.app), "0.1.0");
        assert_eq!(self.isi_applications(), ["Togok.app"]);
    }

    fn isi_applications(&self) -> Vec<String> {
        let mut v: Vec<_> = fs::read_dir(self.app.parent().unwrap()).unwrap().map(|x| x.unwrap().file_name().into_string().unwrap()).collect();
        v.sort();
        v
    }

    fn cfg(&self) -> Config {
        let mut c = self.r.cfg();
        c.sumber = self.sumber.clone();
        c
    }
}

#[test]
fn urutan_versi() {
    let v = |s: &str| Versi::baca(s).unwrap();
    assert!(v("0.0.2") > v("0.0.1") && v("0.10.0") > v("0.9.9") && v("1.0.0") > v("0.99.99"));
    assert!(v("0.1.0") > v("0.1.0-beta.1") && v("0.1.0-beta.1") > v("0.0.9") && v("26.2") == v("26.2.0"));
    assert!(["", "x", "1.x", "1.2.3.4", "1..2", "-1"].iter().all(|s| Versi::baca(s).is_none()));
}

#[test]
fn hanya_versi_yang_lebih_baru_ditawarkan() {
    let u = Uji::baru();
    let di = format!("{}/releases/download", u.alamat);
    assert_eq!(u.sumber.cari().unwrap(), None); // 404: belum pernah ada rilis
    for tag in ["v0.1.0", "v0.0.9", "v0.1.0-beta"] {
        u.jawab(tag, &di, 10);
        assert_eq!(u.sumber.cari().unwrap(), None, "{tag}");
    }
    u.jawab("v0.1.1", &di, 10);
    let r = u.rilis();
    assert_eq!((r.versi.as_str(), r.ukuran, r.halaman), ("0.1.1", 10, format!("{}/releases/tag/v0.1.1", u.alamat)));
}

#[test]
fn jawaban_yang_salah_dijelaskan() {
    let mut u = Uji::baru();
    let sebab = |u: &Uji| u.sumber.cari().unwrap_err().to_string();
    // berkas dari luar halaman rilis Togok tidak diterima
    u.jawab("v0.2.0", "http://127.0.0.1:1/orang/lain/releases/download", 10);
    assert!(sebab(&u).contains("unexpected file"));
    u.jawab("v0.2.0", &format!("{}/releases/download", u.alamat), 1 << 40);
    assert!(sebab(&u).contains("unexpected file"));
    u.pasang_halaman("/latest", 200, r#"{"tag_name":"v0.2.0","assets":[]}"#);
    assert!(sebab(&u).contains("no file for this Mac"));
    u.pasang_halaman("/latest", 200, r#"{"tag_name":"terbaru","assets":[]}"#);
    assert!(sebab(&u).contains("could not be read"));
    u.pasang_halaman("/latest", 200, "<html>");
    assert!(sebab(&u).contains("could not be read"));
    u.pasang_halaman("/latest", 403, "{}");
    assert!(sebab(&u).contains("limiting requests"));
    u.pasang_halaman("/latest", 500, "");
    assert!(sebab(&u).contains("500"));
    u.sumber.api = "http://127.0.0.1:1/latest".into();
    assert!(sebab(&u).contains("could not be reached"));
    // sumber https tidak pernah turun ke http
    (u.sumber.api, u.sumber.rilis) = (format!("{}/latest", u.alamat), "https://github.com/x/releases".into());
    u.pasang_halaman("/latest", 404, "");
    assert!(sebab(&u).contains("could not be reached"));
}

#[test]
fn dari_periksa_sampai_terpasang() {
    let u = Uji::baru();
    let lain = tulis(u.r.home.join("Applications/Lain.app/isi"), "x");
    u.terbitkan_bentuk(BAIK);
    let p = Pusat::baru(u.cfg());
    let tahap = || p.lihat().pembaruan.tahap;
    assert!(!p.unduh_pembaruan() && !p.pasang_pembaruan()); // belum ada yang bisa diunduh atau dipasang
    assert!(p.periksa_pembaruan());
    tunggu(&p);
    assert_eq!(tahap(), Tahap::Ada);
    assert!(!p.pasang_pembaruan());
    assert!(p.unduh_pembaruan());
    tunggu(&p);
    assert_eq!((tahap(), p.lihat().pembaruan.galat.clone()), (Tahap::Siap, None));
    assert_eq!(versi_app(&u.app), "0.1.0"); // mengunduh belum mengubah apa pun
    assert!(p.pasang_pembaruan());
    tunggu(&p);
    assert_eq!((tahap(), p.lihat().pembaruan.galat.clone()), (Tahap::Terpasang, None));
    assert_eq!(versi_app(&u.app), "0.2.0");
    jalankan("codesign", &["--verify", "--strict", u.app.to_str().unwrap()]);
    assert!(lain.exists() && !u.sumber.kerja.exists());
    assert_eq!(u.isi_applications(), ["Lain.app", "Togok.app"]);
    assert!(!p.pindai()); // tinggal dibuka ulang, jadi tidak ada pekerjaan baru
}

#[test]
fn unduhan_yang_rusak_ditolak() {
    let u = Uji::baru();
    let zip = "/releases/download/v0.2.0/Togok-0.2.0-macos-universal.zip";
    u.terbitkan_bentuk(BAIK);
    let mut isi = u.halaman.lock().unwrap()[zip].1.clone();
    let n = isi.len() / 2;
    isi[n] ^= 1;
    u.pasang_halaman(zip, 200, isi);
    u.ditolak("checksum");
    u.pasang_halaman(zip, 404, "");
    u.ditolak("did not finish");
    u.terbitkan_bentuk(BAIK);
    u.pasang_halaman("/releases/download/v0.2.0/SHA256SUMS.txt", 200, "abc  lain.zip\n");
    u.ditolak("checksum");
}

#[test]
fn aplikasi_yang_tidak_cocok_ditolak() {
    let u = Uji::baru();
    for (b, sebab) in [
        (Bentuk { id: "com.orang.lain", ..BAIK }, "is not Togok 0.2.0"),
        (Bentuk { versi: "0.3.0", ..BAIK }, "is not Togok 0.2.0"),
        (Bentuk { macos: "99.0", ..BAIK }, "needs macOS 99.0"),
        (Bentuk { kode: 1, ..BAIK }, "does not start"),
    ] {
        u.terbitkan_bentuk(b);
        u.ditolak(sebab);
    }
    // diubah setelah ditandatangani
    let app = u.r.home.join("build/Togok.app");
    buat_app(&app, &BAIK);
    tulis(app.join("Contents/Resources/tambahan"), "x");
    u.terbitkan(&app);
    u.ditolak("signature");
}

#[test]
fn unduhan_diperiksa_lagi_sebelum_ditukar() {
    let u = Uji::baru();
    u.terbitkan_bentuk(BAIK);
    let r = u.rilis();
    let mut masuk = vec![];
    u.sumber.unduh(&r, &mut |n| masuk.push(n)).unwrap();
    assert!(masuk.is_sorted() && masuk.last() == Some(&r.ukuran));
    tulis(u.sumber.kerja.join("unpacked/Togok.app/Contents/Resources/selundupan"), "x");
    assert!(u.sumber.pasang(&r).unwrap_err().to_string().contains("signature"));
    u.utuh();
}

#[test]
fn yang_tidak_bisa_diganti_diberi_tahu_sebelum_mengunduh() {
    use std::os::unix::fs::PermissionsExt;
    let mut u = Uji::baru();
    u.terbitkan_bentuk(BAIK);
    let r = u.rilis();
    let folder = u.app.parent().unwrap().to_path_buf();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o555)).unwrap();
    let e = u.sumber.unduh(&r, &mut |_| ()).unwrap_err().to_string();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(e.contains("this account cannot change"), "{e}");
    u.sumber.app = Some("/private/var/folders/x/AppTranslocation/y/d/Togok.app".into());
    assert!(u.sumber.unduh(&r, &mut |_| ()).unwrap_err().to_string().contains("Applications folder"));
    u.sumber.app = None;
    assert!(u.sumber.unduh(&r, &mut |_| ()).is_err());
    assert!(!u.sumber.kerja.exists());
    // dengan HOME tiruan, aplikasi yang sedang berjalan tidak pernah diganti
    assert_eq!(u.r.cfg().sumber.app, None);
}

#[test]
fn setelan_disimpan_tanpa_menghapus_yang_lain() {
    let r = Rumah::baru();
    tulis(r.home.join(togok::channel::DATA_DIR).join("settings.json"), r#"{"big_file_mb": 250}"#); // ditulis oleh versi lama
    let s = r.cfg().setelan;
    assert!(s.periksa_otomatis());
    s.atur_periksa_otomatis(false).unwrap();
    s.atur_min_besar(500).unwrap();
    let s = r.cfg().setelan;
    assert_eq!((s.periksa_otomatis(), s.min_besar_mb()), (false, 500));
}

#[test]
fn sambutan_hanya_untuk_profil_baru() {
    let r = Rumah::baru();
    let data = r.home.join(togok::channel::DATA_DIR);
    assert!(r.cfg().setelan.perlu_sambutan());
    tulis(data.join("config.toml"), ""); // dibuat --init sebelum aplikasinya dibuka
    let s = r.cfg().setelan;
    s.atur_min_besar(500).unwrap(); // setelan lain tidak menandai sambutannya selesai
    assert!(s.perlu_sambutan() && r.cfg().setelan.perlu_sambutan());
    s.sambutan_selesai().unwrap();
    let s = r.cfg().setelan;
    assert!(!s.perlu_sambutan() && s.min_besar_mb() == 500);
    assert!(s.perlu_ringkasan());
    s.ringkasan_selesai().unwrap();
    assert!(!r.cfg().setelan.perlu_ringkasan());

    // yang sudah memakai versi sebelumnya tidak disambut lagi
    for (file, isi) in [("settings.json", r#"{"big_file_mb": 250}"#), ("exclude", ""), ("history.jsonl", ""), ("stash/20261224-205441-1/isi", "")] {
        let r = Rumah::baru();
        tulis(r.home.join(togok::channel::DATA_DIR).join(file), isi);
        assert!(!r.cfg().setelan.perlu_sambutan(), "{file}");
        assert!(!r.cfg().setelan.perlu_ringkasan(), "{file}");
    }
}
