



use crate::language::Text;
use crate::t;
use crate::util::{delete_permanent, run};
use serde::Deserialize;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

pub(crate) const REPO: &str = "srctool/togok";
use crate::channel::PROD_ID as BUNDLE_ID;

const LARGEST: u64 = 300 << 20;


#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u64; 3], bool);

impl Version {
    pub fn read(s: &str) -> Option<Self> {
        let (number, test) = s.split_once('-').map_or((s, false), |(a, _)| (a, true));
        let mut part = number.split('.').map(|x| x.parse().ok());
        let mut content = [0; 3];
        for (n, x) in content.iter_mut().enumerate() {
            *x = match part.next() {
                Some(b) => b?,
                None if n > 0 => 0,
                None => return None,
            };
        }
        part.next().is_none().then_some(Self(content, !test))
    }
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub size: u64,
    
    pub page: String,
    zip: String,
    name_zip: String,
    list_sha: String,
}


#[derive(Clone, Debug)]
pub struct Source {
    
    pub api: String,
    
    pub release: String,
    pub version: String,
    
    pub app: Option<PathBuf>,
    
    pub job: PathBuf,
}

#[derive(Deserialize)]
struct Response {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    browser_download_url: String,
}


pub fn app_this() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.ancestors().nth(3).filter(|p| p.extension().is_some_and(|e| e == "app")).map(Path::to_path_buf)
}

impl Source {
    pub fn new(home: &Path, app: Option<PathBuf>) -> Self {
        Self {
            api: format!("https://api.github.com/repos/{REPO}/releases/latest"),
            release: format!("https://github.com/{REPO}/releases"),
            version: env!("CARGO_PKG_VERSION").into(),
            app: app.filter(|_| crate::channel::PRODUCTION),
            job: home.join(crate::channel::DATA_DIR).join("update"),
        }
    }

    
    pub fn target(&self) -> Result<&Path, Text> {
        let app = self.app.as_deref().ok_or(t!("this copy of Togok cannot replace itself"))?;
        
        if app.components().any(|c| c.as_os_str() == "AppTranslocation") {
            return Err(t!("move Togok to the Applications folder and open it from there first"));
        }
        let can_written = |p: &Path| crate::sys::writable(p);
        match app.parent() {
            Some(folder) if can_written(folder) && can_written(app) => Ok(app),
            _ => Err(t!("this account cannot change {0}", app.display().to_string())),
        }
    }

    
    pub fn find(&self) -> Result<Option<Release>, Text> {
        if !cfg!(target_os = "macos") {
            return Ok(None);
        }
        let (code, content) = run(curl_bin(), self.options_curl().iter().map(String::as_str).chain(["--max-time", "20", "-w", "\n%{http_code}", "-H", "Accept: application/vnd.github+json", &self.api]), 25);
        let (content, status) = content.rsplit_once('\n').unwrap_or_default();
        match (code, status) {
            (0, "200") => {}
            (0, "404") => return Ok(None), 
            (0, "403" | "429") => return Err(t!("GitHub is limiting requests; try again later")),
            (0, s) => return Err(t!("GitHub answered with {0}", s)),
            _ => return Err(t!("GitHub could not be reached")),
        }
        let x: Response = serde_json::from_str(content).map_err(|_| t!("the answer from GitHub could not be read"))?;
        let version = x.tag_name.strip_prefix('v').unwrap_or(&x.tag_name);
        let (Some(new), Some(current)) = (Version::read(version), Version::read(&self.version)) else {
            return Err(t!("the version {0} could not be read", version));
        };
        if new <= current {
            return Ok(None);
        }
        let kind = if cfg!(target_arch = "aarch64") { "arm64" } else { "x86_64" };
        let find = |name: &str| x.assets.iter().find(|a| a.name == name);
        let zip = ["universal", kind].iter().find_map(|j| find(&format!("Togok-{version}-macos-{j}.zip")));
        let (Some(zip), Some(sha)) = (zip, find("SHA256SUMS.txt")) else {
            return Err(t!("version {0} has no file for this Mac", version));
        };
        let cursor = format!("{}/download/{}/", self.release, x.tag_name);
        if [zip, sha].iter().any(|a| !a.browser_download_url.starts_with(&cursor)) || zip.size > LARGEST {
            return Err(t!("version {0} has an unexpected file", version));
        }
        Ok(Some(Release {
            version: version.into(),
            size: zip.size,
            page: format!("{}/tag/{}", self.release, x.tag_name),
            zip: zip.browser_download_url.clone(),
            name_zip: zip.name.clone(),
            list_sha: sha.browser_download_url.clone(),
        }))
    }

    
    pub fn fetch(&self, r: &Release, progress: &mut dyn FnMut(u64)) -> Result<(), Text> {
        self.target()?;
        self.tidy();
        let outcome = self.fetch_and_check(r, progress);
        if outcome.is_err() {
            self.tidy();
        }
        outcome
    }

    fn fetch_and_check(&self, r: &Release, progress: &mut dyn FnMut(u64)) -> Result<(), Text> {
        fs::create_dir_all(&self.job).map_err(|e| t!("the update could not be saved: {0}", e.to_string()))?;
        let (zip, sha) = (self.job.join("Togok.zip"), self.job.join("SHA256SUMS.txt"));
        self.take(&r.list_sha, &sha, &mut |_| ())?;
        self.take(&r.zip, &zip, progress)?;
        progress(r.size); 
        let list = fs::read_to_string(&sha).unwrap_or_default();
        let hope = list.lines().filter_map(|b| b.split_once(char::is_whitespace)).find(|(_, name)| name.trim_start().trim_start_matches('*') == r.name_zip);
        let real = run(if cfg!(windows) { "certutil" } else { "/usr/bin/shasum" }, if cfg!(windows) { ["-hashfile".as_ref(), zip.as_os_str(), "SHA256".as_ref()] } else { ["-a".as_ref(), "256".as_ref(), zip.as_os_str()] }, 120).1;
        let real = real.split_whitespace().next().unwrap_or_default();
        if real.len() != 64 || hope.is_none_or(|(h, _)| !h.eq_ignore_ascii_case(real)) {
            return Err(t!("the download does not match its checksum"));
        }
        let content = self.job.join("unpacked");
        if run("/usr/bin/ditto", ["-x".as_ref(), "-k".as_ref(), zip.as_os_str(), content.as_os_str()], 120).0 != 0 {
            return Err(t!("the download could not be unpacked"));
        }
        check_app(&self.download(), &r.version)
    }

    
    fn download(&self) -> PathBuf {
        self.job.join("unpacked/Togok.app")
    }

    
    pub fn install(&self, r: &Release) -> Result<(), Text> {
        let app = self.target()?;
        
        let side = app.with_file_name(".togok-update");
        let _ = delete_permanent(&side);
        let outcome = (|| {
            let new = side.join("Togok.app");
            if run("/usr/bin/ditto", [self.download().as_os_str(), new.as_os_str()], 120).0 != 0 {
                return Err(t!("the update could not be copied next to {0}", app.display().to_string()));
            }
            check_app(&new, &r.version)?;
            swap(&new, app).map_err(|e| match e.kind() {
                io::ErrorKind::PermissionDenied => t!("macOS did not allow it. Turn on Togok in System Settings > Privacy & Security > App Management, then try again"),
                _ => t!("the app could not be replaced: {0}", e.to_string()),
            })
        })();
        let _ = delete_permanent(&side); 
        if outcome.is_ok() {
            self.tidy();
        }
        outcome
    }

    
    pub fn tidy(&self) {
        let _ = delete_permanent(&self.job);
    }

    
    fn options_curl(&self) -> Vec<String> {
        let protocol = format!("={}", self.release.split(':').next().unwrap_or("https"));
        ["-q", "-sSL", "--proto", &protocol, "--proto-redir", &protocol, "--connect-timeout", "15", "-A", "Togok"].map(String::from).to_vec()
    }

    fn take(&self, url: &str, to: &Path, progress: &mut dyn FnMut(u64)) -> Result<(), Text> {
        let failed = || t!("the download did not finish");
        let mut child = Command::new(curl_bin())
            .args(self.options_curl())
            .args(["-f", "--speed-limit", "500", "--speed-time", "30", "--max-filesize", &LARGEST.to_string(), "-o"])
            .arg(to)
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| failed())?;
        loop {
            match child.try_wait() {
                Ok(Some(s)) if s.success() => return Ok(()),
                Ok(None) => {
                    progress(fs::metadata(to).map_or(0, |m| m.len()));
                    std::thread::sleep(Duration::from_millis(100));
                }
                _ => return Err(failed()),
            }
        }
    }
}


fn check_app(app: &Path, version: &str) -> Result<(), Text> {
    let info = plist::Value::from_file(app.join("Contents/Info.plist")).ok();
    let read = |key: &str| info.as_ref().and_then(|x| x.as_dictionary()?.get(key)?.as_string()).unwrap_or_default();
    if read("CFBundleIdentifier") != BUNDLE_ID || read("CFBundleShortVersionString") != version {
        return Err(t!("the download is not Togok {0}", version));
    }
    if run("/usr/bin/codesign", ["--verify".as_ref(), "--strict".as_ref(), "--deep".as_ref(), app.as_os_str()], 60).0 != 0 {
        return Err(t!("the signature of the download is not valid"));
    }
    let needs = read("LSMinimumSystemVersion");
    if Version::read(needs) > Version::read(run("/usr/bin/sw_vers", ["-productVersion"], 10).1.trim()) {
        return Err(t!("version {0} needs macOS {1} or newer", version, needs));
    }
    if run(&app.join("Contents/MacOS/togok").to_string_lossy(), ["--help"], 30).0 != 0 {
        return Err(t!("version {0} does not start on this Mac", version));
    }
    Ok(())
}


fn curl_bin() -> &'static str {
    if cfg!(windows) { "curl.exe" } else { "/usr/bin/curl" }
}

fn swap(a: &Path, b: &Path) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::ffi::OsStrExt;
        let c = |p: &Path| std::ffi::CString::new(p.as_os_str().as_bytes()).map_err(io::Error::other);
        let (a, b) = (c(a)?, c(b)?);
        match unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP) } {
            0 => Ok(()),
            _ => Err(io::Error::last_os_error()),
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let tmp = b.with_file_name(".togok-swap");
        fs::rename(b, &tmp)?;
        match fs::rename(a, b) {
            Ok(()) => {
                let _ = delete_permanent(&tmp);
                Ok(())
            }
            Err(e) => {
                let _ = fs::rename(&tmp, b);
                Err(e)
            }
        }
    }
}
