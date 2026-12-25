//! Pembaruan Togok dari GitHub Releases: cari, unduh, periksa, lalu ganti aplikasinya.
//!
//! Aplikasi yang terpasang baru disentuh di langkah terakhir, dan ditukar sekaligus. Jika ada yang
//! tidak cocok di langkah mana pun, yang lama tetap utuh.
use crate::language::Teks;
use crate::t;
use crate::util::{hapus_permanen, run};
use serde::Deserialize;
use std::ffi::CString;
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

const REPO: &str = "srctool/togok";
use crate::channel::PROD_ID as BUNDLE_ID;
/// Jauh di atas ukuran wajar, supaya unduhan yang salah tidak memenuhi disk.
const TERBESAR: u64 = 300 << 20;

/// Versi seperti `0.1.0`. Versi uji (`0.1.0-beta`) lebih rendah daripada versi jadinya.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Versi([u64; 3], bool);

impl Versi {
    pub fn baca(s: &str) -> Option<Self> {
        let (angka, uji) = s.split_once('-').map_or((s, false), |(a, _)| (a, true));
        let mut bagian = angka.split('.').map(|x| x.parse().ok());
        let mut isi = [0; 3];
        for (n, x) in isi.iter_mut().enumerate() {
            *x = match bagian.next() {
                Some(b) => b?,
                None if n > 0 => 0,
                None => return None,
            };
        }
        bagian.next().is_none().then_some(Self(isi, !uji))
    }
}

/// Rilis yang lebih baru daripada yang terpasang.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rilis {
    pub versi: String,
    pub ukuran: u64,
    /// Halaman rilisnya, berisi apa saja yang berubah.
    pub halaman: String,
    zip: String,
    nama_zip: String,
    daftar_sha: String,
}

/// Dari mana pembaruan diambil, dan aplikasi mana yang diganti.
#[derive(Clone, Debug)]
pub struct Sumber {
    /// Alamat yang menjawab dengan rilis terakhir.
    pub api: String,
    /// Halaman semua rilis. Berkas di luar alamat ini tidak pernah diunduh.
    pub rilis: String,
    pub versi: String,
    /// None jika Togok tidak berjalan sebagai aplikasi yang boleh diganti.
    pub app: Option<PathBuf>,
    /// Tempat unduhan selama diperiksa.
    pub kerja: PathBuf,
}

#[derive(Deserialize)]
struct Jawaban {
    tag_name: String,
    assets: Vec<Aset>,
}

#[derive(Deserialize)]
struct Aset {
    name: String,
    size: u64,
    browser_download_url: String,
}

/// `/x/Togok.app` jika program ini ada di dalamnya.
pub fn aplikasi_ini() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.ancestors().nth(3).filter(|p| p.extension().is_some_and(|e| e == "app")).map(Path::to_path_buf)
}

impl Sumber {
    pub fn baru(home: &Path, app: Option<PathBuf>) -> Self {
        Self {
            api: format!("https://api.github.com/repos/{REPO}/releases/latest"),
            rilis: format!("https://github.com/{REPO}/releases"),
            versi: env!("CARGO_PKG_VERSION").into(),
            app: app.filter(|_| crate::channel::PRODUCTION),
            kerja: home.join(crate::channel::DATA_DIR).join("update"),
        }
    }

    /// Aplikasi yang akan diganti, atau sebab ia tidak bisa diganti dari sini.
    pub fn tujuan(&self) -> Result<&Path, Teks> {
        let app = self.app.as_deref().ok_or(t!("this copy of Togok cannot replace itself"))?;
        // macOS menjalankan aplikasi yang baru diunduh dari salinan sementara yang hanya bisa dibaca
        if app.components().any(|c| c.as_os_str() == "AppTranslocation") {
            return Err(t!("move Togok to the Applications folder and open it from there first"));
        }
        let bisa_ditulis = |p: &Path| CString::new(p.as_os_str().as_bytes()).is_ok_and(|c| unsafe { libc::access(c.as_ptr(), libc::W_OK) } == 0);
        match app.parent() {
            Some(folder) if bisa_ditulis(folder) && bisa_ditulis(app) => Ok(app),
            _ => Err(t!("this account cannot change {0}", app.display().to_string())),
        }
    }

    /// Rilis terakhir jika lebih baru daripada yang terpasang.
    pub fn cari(&self) -> Result<Option<Rilis>, Teks> {
        let (kode, isi) = run("/usr/bin/curl", self.opsi_curl().iter().map(String::as_str).chain(["--max-time", "20", "-w", "\n%{http_code}", "-H", "Accept: application/vnd.github+json", &self.api]), 25);
        let (isi, status) = isi.rsplit_once('\n').unwrap_or_default();
        match (kode, status) {
            (0, "200") => {}
            (0, "404") => return Ok(None), // belum pernah ada rilis
            (0, "403" | "429") => return Err(t!("GitHub is limiting requests; try again later")),
            (0, s) => return Err(t!("GitHub answered with {0}", s)),
            _ => return Err(t!("GitHub could not be reached")),
        }
        let x: Jawaban = serde_json::from_str(isi).map_err(|_| t!("the answer from GitHub could not be read"))?;
        let versi = x.tag_name.strip_prefix('v').unwrap_or(&x.tag_name);
        let (Some(baru), Some(kini)) = (Versi::baca(versi), Versi::baca(&self.versi)) else {
            return Err(t!("the version {0} could not be read", versi));
        };
        if baru <= kini {
            return Ok(None);
        }
        let jenis = if cfg!(target_arch = "aarch64") { "arm64" } else { "x86_64" };
        let cari = |nama: &str| x.assets.iter().find(|a| a.name == nama);
        let zip = ["universal", jenis].iter().find_map(|j| cari(&format!("Togok-{versi}-macos-{j}.zip")));
        let (Some(zip), Some(sha)) = (zip, cari("SHA256SUMS.txt")) else {
            return Err(t!("version {0} has no file for this Mac", versi));
        };
        let awal = format!("{}/download/{}/", self.rilis, x.tag_name);
        if [zip, sha].iter().any(|a| !a.browser_download_url.starts_with(&awal)) || zip.size > TERBESAR {
            return Err(t!("version {0} has an unexpected file", versi));
        }
        Ok(Some(Rilis {
            versi: versi.into(),
            ukuran: zip.size,
            halaman: format!("{}/tag/{}", self.rilis, x.tag_name),
            zip: zip.browser_download_url.clone(),
            nama_zip: zip.name.clone(),
            daftar_sha: sha.browser_download_url.clone(),
        }))
    }

    /// Unduh dan periksa. `kemajuan` menerima jumlah byte yang sudah masuk.
    pub fn unduh(&self, r: &Rilis, kemajuan: &mut dyn FnMut(u64)) -> Result<(), Teks> {
        self.tujuan()?;
        self.bereskan();
        let hasil = self.unduh_dan_periksa(r, kemajuan);
        if hasil.is_err() {
            self.bereskan();
        }
        hasil
    }

    fn unduh_dan_periksa(&self, r: &Rilis, kemajuan: &mut dyn FnMut(u64)) -> Result<(), Teks> {
        fs::create_dir_all(&self.kerja).map_err(|e| t!("the update could not be saved: {0}", e.to_string()))?;
        let (zip, sha) = (self.kerja.join("Togok.zip"), self.kerja.join("SHA256SUMS.txt"));
        self.ambil(&r.daftar_sha, &sha, &mut |_| ())?;
        self.ambil(&r.zip, &zip, kemajuan)?;
        kemajuan(r.ukuran); // sudah masuk semua; sisanya memeriksa
        let daftar = fs::read_to_string(&sha).unwrap_or_default();
        let harapan = daftar.lines().filter_map(|b| b.split_once(char::is_whitespace)).find(|(_, nama)| nama.trim_start().trim_start_matches('*') == r.nama_zip);
        let nyata = run("/usr/bin/shasum", ["-a".as_ref(), "256".as_ref(), zip.as_os_str()], 120).1;
        let nyata = nyata.split_whitespace().next().unwrap_or_default();
        if nyata.len() != 64 || harapan.is_none_or(|(h, _)| !h.eq_ignore_ascii_case(nyata)) {
            return Err(t!("the download does not match its checksum"));
        }
        let isi = self.kerja.join("unpacked");
        if run("/usr/bin/ditto", ["-x".as_ref(), "-k".as_ref(), zip.as_os_str(), isi.as_os_str()], 120).0 != 0 {
            return Err(t!("the download could not be unpacked"));
        }
        periksa_aplikasi(&self.unduhan(), &r.versi)
    }

    /// Aplikasi hasil unduhan yang sudah diperiksa.
    fn unduhan(&self) -> PathBuf {
        self.kerja.join("unpacked/Togok.app")
    }

    /// Tukar aplikasi yang terpasang dengan hasil unduhan. Perlu dibuka ulang sesudahnya.
    pub fn pasang(&self, r: &Rilis) -> Result<(), Teks> {
        let app = self.tujuan()?;
        // disiapkan di samping aplikasinya: penukaran sekaligus hanya bisa di disk yang sama
        let samping = app.with_file_name(".togok-update");
        let _ = hapus_permanen(&samping);
        let hasil = (|| {
            let baru = samping.join("Togok.app");
            if run("/usr/bin/ditto", [self.unduhan().as_os_str(), baru.as_os_str()], 120).0 != 0 {
                return Err(t!("the update could not be copied next to {0}", app.display().to_string()));
            }
            periksa_aplikasi(&baru, &r.versi)?;
            tukar(&baru, app).map_err(|e| match e.kind() {
                io::ErrorKind::PermissionDenied => t!("macOS did not allow it. Turn on Togok in System Settings > Privacy & Security > App Management, then try again"),
                _ => t!("the app could not be replaced: {0}", e.to_string()),
            })
        })();
        let _ = hapus_permanen(&samping); // setelah ditukar, isinya aplikasi yang lama
        if hasil.is_ok() {
            self.bereskan();
        }
        hasil
    }

    /// Hapus sisa unduhan.
    pub fn bereskan(&self) {
        let _ = hapus_permanen(&self.kerja);
    }

    /// Hanya lewat protokol yang sama dengan alamat rilisnya, juga saat dialihkan.
    fn opsi_curl(&self) -> Vec<String> {
        let protokol = format!("={}", self.rilis.split(':').next().unwrap_or("https"));
        ["-q", "-sSL", "--proto", &protokol, "--proto-redir", &protokol, "--connect-timeout", "15", "-A", "Togok"].map(String::from).to_vec()
    }

    fn ambil(&self, url: &str, ke: &Path, kemajuan: &mut dyn FnMut(u64)) -> Result<(), Teks> {
        let gagal = || t!("the download did not finish");
        let mut anak = Command::new("/usr/bin/curl")
            .args(self.opsi_curl())
            .args(["-f", "--speed-limit", "500", "--speed-time", "30", "--max-filesize", &TERBESAR.to_string(), "-o"])
            .arg(ke)
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| gagal())?;
        loop {
            match anak.try_wait() {
                Ok(Some(s)) if s.success() => return Ok(()),
                Ok(None) => {
                    kemajuan(fs::metadata(ke).map_or(0, |m| m.len()));
                    std::thread::sleep(Duration::from_millis(100));
                }
                _ => return Err(gagal()),
            }
        }
    }
}

/// Pastikan ini Togok versi yang diminta, utuh, dan bisa berjalan di Mac ini.
fn periksa_aplikasi(app: &Path, versi: &str) -> Result<(), Teks> {
    let info = plist::Value::from_file(app.join("Contents/Info.plist")).ok();
    let baca = |kunci: &str| info.as_ref().and_then(|x| x.as_dictionary()?.get(kunci)?.as_string()).unwrap_or_default();
    if baca("CFBundleIdentifier") != BUNDLE_ID || baca("CFBundleShortVersionString") != versi {
        return Err(t!("the download is not Togok {0}", versi));
    }
    if run("/usr/bin/codesign", ["--verify".as_ref(), "--strict".as_ref(), "--deep".as_ref(), app.as_os_str()], 60).0 != 0 {
        return Err(t!("the signature of the download is not valid"));
    }
    let perlu = baca("LSMinimumSystemVersion");
    if Versi::baca(perlu) > Versi::baca(run("/usr/bin/sw_vers", ["-productVersion"], 10).1.trim()) {
        return Err(t!("version {0} needs macOS {1} or newer", versi, perlu));
    }
    if run(&app.join("Contents/MacOS/togok").to_string_lossy(), ["--help"], 30).0 != 0 {
        return Err(t!("version {0} does not start on this Mac", versi));
    }
    Ok(())
}

/// Tukar dua folder dalam satu langkah, jadi tidak pernah ada saat tanpa aplikasi.
fn tukar(a: &Path, b: &Path) -> io::Result<()> {
    let c = |p: &Path| CString::new(p.as_os_str().as_bytes()).map_err(io::Error::other);
    let (a, b) = (c(a)?, c(b)?);
    match unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP) } {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}
