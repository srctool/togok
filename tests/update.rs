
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
#[cfg(unix)]
use togok::state::{Hub, Phase};
use togok::update::{Release, Source, Version};

type Page = Arc<Mutex<HashMap<String, (u16, Vec<u8>)>>>;

fn spawn(program: &str, args: &[&str]) -> String {
    let o = Command::new(program).args(args).output().unwrap();
    assert!(o.status.success(), "{program} {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap()
}


fn program(code: u8) -> &'static Path {
    static EXISTS: [OnceLock<PathBuf>; 2] = [OnceLock::new(), OnceLock::new()];
    EXISTS[code as usize].get_or_init(|| {
        let d = Path::new(env!("CARGO_TARGET_TMPDIR"));
        let c = write(d.join(format!("program-{code}.c")), format!("int main(void) {{ return {code}; }}"));
        let p = c.with_extension("");
        spawn("cc", &["-o", p.to_str().unwrap(), c.to_str().unwrap()]);
        p
    })
}

struct Shape {
    id: &'static str,
    version: &'static str,
    macos: &'static str,
    code: u8,
}

const GOOD: Shape = Shape { id: "local.togok", version: "0.2.0", macos: "12.0", code: 0 };

fn create_app(app: &Path, b: &Shape) {
    write(app.join("Contents/MacOS/togok"), "");
    fs::copy(program(b.code), app.join("Contents/MacOS/togok")).unwrap();
    write(
        app.join("Contents/Info.plist"),
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>{}</string><key>CFBundleExecutable</key><string>togok</string>
<key>CFBundlePackageType</key><string>APPL</string><key>CFBundleShortVersionString</key><string>{}</string>
<key>LSMinimumSystemVersion</key><string>{}</string></dict></plist>"#,
            b.id, b.version, b.macos
        ),
    );
    spawn("codesign", &["--force", "--sign", "-", app.to_str().unwrap()]);
}

fn version_app(app: &Path) -> String {
    spawn("plutil", &["-extract", "CFBundleShortVersionString", "raw", app.join("Contents/Info.plist").to_str().unwrap()]).trim().into()
}

struct Test {
    r: Home,
    source: Source,
    app: PathBuf,
    page: Page,
    address: String,
}

#[cfg_attr(windows, allow(dead_code))]
#[cfg_attr(windows, allow(dead_code))]
impl Test {
    
    fn new() -> Self {
        Self::with_version("0.1.0")
    }

    fn with_version(version: &'static str) -> Self {
        let r = Home::new();
        let app = r.home.join("Applications/Togok.app");
        create_app(&app, &Shape { version, ..GOOD });
        let page = Page::default();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let h = page.clone();
        std::thread::spawn(move || {
            for s in listener.incoming() {
                let mut s = s.unwrap();
                let mut row = BufReader::new(s.try_clone().unwrap()).lines().map_while(Result::ok);
                let path = row.next().unwrap_or_default().split(' ').nth(1).unwrap_or_default().to_string();
                row.take_while(|b| !b.is_empty()).for_each(drop);
                let (status, content) = h.lock().unwrap().get(&path).cloned().unwrap_or((404, vec![]));
                let _ = write!(s, "HTTP/1.1 {status} x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", content.len());
                let _ = s.write_all(&content);
            }
        });
        let source = Source { api: format!("{address}/latest"), release: format!("{address}/releases"), version: version.into(), app: Some(app.clone()), job: r.home.join(togok::channel::DATA_DIR).join("update") };
        Self { r, source, app, page, address }
    }

    fn install_page(&self, path: &str, status: u16, content: impl Into<Vec<u8>>) {
        self.page.lock().unwrap().insert(path.into(), (status, content.into()));
    }

    fn answer(&self, tag: &str, download: &str, size: usize) {
        let zip = format!("Togok-{}-macos-universal.zip", tag.trim_start_matches('v'));
        let asset = |n: &str, u: usize| format!(r#"{{"name":"{n}","size":{u},"browser_download_url":"{download}/{tag}/{n}"}}"#);
        self.install_page("/latest", 200, format!(r#"{{"tag_name":"{tag}","assets":[{},{}]}}"#, asset(&zip, size), asset("SHA256SUMS.txt", 99)));
    }

    
    fn publish(&self, app: &Path) {
        let zip = self.r.home.join("rilis.zip");
        spawn("ditto", &["-c", "-k", "--norsrc", "--noextattr", "--keepParent", app.to_str().unwrap(), zip.to_str().unwrap()]);
        let content = fs::read(&zip).unwrap();
        let sha = spawn("shasum", &["-a", "256", zip.to_str().unwrap()]);
        self.answer("v0.2.0", &format!("{}/releases/download", self.address), content.len());
        self.install_page("/releases/download/v0.2.0/SHA256SUMS.txt", 200, format!("{}  lain.zip\n{}  Togok-0.2.0-macos-universal.zip\n", "0".repeat(64), &sha[..64]));
        self.install_page("/releases/download/v0.2.0/Togok-0.2.0-macos-universal.zip", 200, content);
    }

    fn publish_shape(&self, b: Shape) {
        let app = self.r.home.join("build/Togok.app");
        create_app(&app, &b);
        self.publish(&app);
    }

    fn release(&self) -> Release {
        self.source.find().unwrap().expect("ada versi baru")
    }

    
    fn rejected(&self, reason: &str) {
        let e = self.source.fetch(&self.release(), &mut |_| ()).unwrap_err().to_string();
        assert!(e.contains(reason), "{e}");
        self.whole();
        assert!(!self.source.job.exists());
    }

    fn whole(&self) {
        assert_eq!(version_app(&self.app), "0.1.0");
        assert_eq!(self.content_applications(), ["Togok.app"]);
    }

    fn content_applications(&self) -> Vec<String> {
        let mut v: Vec<_> = fs::read_dir(self.app.parent().unwrap()).unwrap().map(|x| x.unwrap().file_name().into_string().unwrap()).collect();
        v.sort();
        v
    }

    fn cfg(&self) -> Config {
        let mut c = self.r.cfg();
        c.source = self.source.clone();
        c
    }
}

#[test]
fn order_version() {
    let v = |s: &str| Version::read(s).unwrap();
    assert!(v("0.0.2") > v("0.0.1") && v("0.10.0") > v("0.9.9") && v("1.0.0") > v("0.99.99"));
    assert!(v("0.1.0") > v("0.1.0-beta.1") && v("0.1.0-beta.1") > v("0.0.9") && v("26.2") == v("26.2.0"));
    assert!(["", "x", "1.x", "1.2.3.4", "1..2", "-1"].iter().all(|s| Version::read(s).is_none()));
}

#[test]
#[cfg(unix)]
fn only_version_which_more_new_offered() {
    let u = Test::new();
    let at = format!("{}/releases/download", u.address);
    assert_eq!(u.source.find().unwrap(), None); 
    for tag in ["v0.1.0", "v0.0.9", "v0.1.0-beta"] {
        u.answer(tag, &at, 10);
        assert_eq!(u.source.find().unwrap(), None, "{tag}");
    }
    u.answer("v0.1.1", &at, 10);
    let r = u.release();
    assert_eq!((r.version.as_str(), r.size, r.page), ("0.1.1", 10, format!("{}/releases/tag/v0.1.1", u.address)));
}

#[test]
#[cfg(unix)]
fn response_which_wrong_explained() {
    let mut u = Test::new();
    let reason = |u: &Test| u.source.find().unwrap_err().to_string();
    
    u.answer("v0.2.0", "http://127.0.0.1:1/orang/lain/releases/download", 10);
    assert!(reason(&u).contains("unexpected file"));
    u.answer("v0.2.0", &format!("{}/releases/download", u.address), 1 << 40);
    assert!(reason(&u).contains("unexpected file"));
    u.install_page("/latest", 200, r#"{"tag_name":"v0.2.0","assets":[]}"#);
    assert!(reason(&u).contains("no file for this Mac"));
    u.install_page("/latest", 200, r#"{"tag_name":"terbaru","assets":[]}"#);
    assert!(reason(&u).contains("could not be read"));
    u.install_page("/latest", 200, "<html>");
    assert!(reason(&u).contains("could not be read"));
    u.install_page("/latest", 403, "{}");
    assert!(reason(&u).contains("limiting requests"));
    u.install_page("/latest", 500, "");
    assert!(reason(&u).contains("500"));
    u.source.api = "http://127.0.0.1:1/latest".into();
    assert!(reason(&u).contains("could not be reached"));
    
    (u.source.api, u.source.release) = (format!("{}/latest", u.address), "https://github.com/x/releases".into());
    u.install_page("/latest", 404, "");
    assert!(reason(&u).contains("could not be reached"));
}

#[test]
#[cfg(unix)]
fn from_check_until_installed() {
    let u = Test::new();
    let other = write(u.r.home.join("Applications/Lain.app/isi"), "x");
    u.publish_shape(GOOD);
    let p = Hub::new(u.cfg());
    let phase = || p.view().update_progress.phase;
    assert!(!p.fetch_update_progress() && !p.install_update_progress()); 
    assert!(p.check_update_progress());
    wait(&p);
    assert_eq!(phase(), Phase::Found);
    assert!(!p.install_update_progress());
    assert!(p.fetch_update_progress());
    wait(&p);
    assert_eq!((phase(), p.view().update_progress.error.clone()), (Phase::Ready, None));
    assert_eq!(version_app(&u.app), "0.1.0"); 
    assert!(p.install_update_progress());
    wait(&p);
    assert_eq!((phase(), p.view().update_progress.error.clone()), (Phase::Installed, None));
    assert_eq!(version_app(&u.app), "0.2.0");
    spawn("codesign", &["--verify", "--strict", u.app.to_str().unwrap()]);
    assert!(other.exists() && !u.source.job.exists());
    assert_eq!(u.content_applications(), ["Lain.app", "Togok.app"]);
    assert!(!p.scan()); 
}

#[test]
#[cfg(unix)]
fn download_which_broken_rejected() {
    let u = Test::new();
    let zip = "/releases/download/v0.2.0/Togok-0.2.0-macos-universal.zip";
    u.publish_shape(GOOD);
    let mut content = u.page.lock().unwrap()[zip].1.clone();
    let n = content.len() / 2;
    content[n] ^= 1;
    u.install_page(zip, 200, content);
    u.rejected("checksum");
    u.install_page(zip, 404, "");
    u.rejected("did not finish");
    u.publish_shape(GOOD);
    u.install_page("/releases/download/v0.2.0/SHA256SUMS.txt", 200, "abc  lain.zip\n");
    u.rejected("checksum");
}

#[test]
#[cfg(unix)]
fn app_which_not_matches_rejected() {
    let u = Test::new();
    for (b, reason) in [
        (Shape { id: "com.orang.lain", ..GOOD }, "is not Togok 0.2.0"),
        (Shape { version: "0.3.0", ..GOOD }, "is not Togok 0.2.0"),
        (Shape { macos: "99.0", ..GOOD }, "needs macOS 99.0"),
        (Shape { code: 1, ..GOOD }, "does not start"),
    ] {
        u.publish_shape(b);
        u.rejected(reason);
    }
    
    let app = u.r.home.join("build/Togok.app");
    create_app(&app, &GOOD);
    write(app.join("Contents/Resources/tambahan"), "x");
    u.publish(&app);
    u.rejected("signature");
}

#[test]
#[cfg(unix)]
fn download_checked_again_before_swapped() {
    let u = Test::new();
    u.publish_shape(GOOD);
    let r = u.release();
    let mut enter = vec![];
    u.source.fetch(&r, &mut |n| enter.push(n)).unwrap();
    assert!(enter.is_sorted() && enter.last() == Some(&r.size));
    write(u.source.job.join("unpacked/Togok.app/Contents/Resources/selundupan"), "x");
    assert!(u.source.install(&r).unwrap_err().to_string().contains("signature"));
    u.whole();
}

#[test]
#[cfg(unix)]
fn which_not_can_replaced_given_know_before_downloading() {
    use std::os::unix::fs::PermissionsExt;
    let mut u = Test::new();
    u.publish_shape(GOOD);
    let r = u.release();
    let folder = u.app.parent().unwrap().to_path_buf();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o555)).unwrap();
    let e = u.source.fetch(&r, &mut |_| ()).unwrap_err().to_string();
    fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(e.contains("this account cannot change"), "{e}");
    u.source.app = Some("/private/var/folders/x/AppTranslocation/y/d/Togok.app".into());
    assert!(u.source.fetch(&r, &mut |_| ()).unwrap_err().to_string().contains("Applications folder"));
    u.source.app = None;
    assert!(u.source.fetch(&r, &mut |_| ()).is_err());
    assert!(!u.source.job.exists());
    
    assert_eq!(u.r.cfg().source.app, None);
}

#[test]
fn settings_saved_without_deleting_which_other() {
    let r = Home::new();
    write(r.home.join(togok::channel::DATA_DIR).join("settings.json"), r#"{"big_file_mb": 250}"#); 
    let s = r.cfg().settings;
    assert!(s.check_automatic());
    s.set_check_automatic(false).unwrap();
    s.set_min_big(500).unwrap();
    let s = r.cfg().settings;
    assert_eq!((s.check_automatic(), s.min_big_mb()), (false, 500));
}

#[test]
fn welcome_only_for_profile_new() {
    let r = Home::new();
    let data = r.home.join(togok::channel::DATA_DIR);
    assert!(r.cfg().settings.needs_welcome());
    write(data.join("config.toml"), ""); 
    let s = r.cfg().settings;
    s.set_min_big(500).unwrap(); 
    assert!(s.needs_welcome() && r.cfg().settings.needs_welcome());
    s.welcome_done().unwrap();
    let s = r.cfg().settings;
    assert!(!s.needs_welcome() && s.min_big_mb() == 500);
    assert!(s.needs_summary());
    s.summary_done().unwrap();
    assert!(!r.cfg().settings.needs_summary());

    
    for (file, content) in [("settings.json", r#"{"big_file_mb": 250}"#), ("exclude", ""), ("history.jsonl", ""), ("stash/20261224-205441-1/isi", "")] {
        let r = Home::new();
        write(r.home.join(togok::channel::DATA_DIR).join(file), content);
        assert!(!r.cfg().settings.needs_welcome(), "{file}");
        assert!(!r.cfg().settings.needs_summary(), "{file}");
    }
}

#[test]
#[ignore = "requires the packaged universal release"]
fn packaged_update_can_retry_after_rejected_install() {
    let u = Test::with_version("0.0.0");
    let version = env!("CARGO_PKG_VERSION");
    let name = format!("Togok-{version}-macos-universal.zip");
    let archive = Path::new("dist").join(&name);
    let data = fs::read(&archive).unwrap();
    let sha = spawn("shasum", &["-a", "256", archive.to_str().unwrap()]);
    let tag = format!("v{version}");
    let base = format!("/releases/download/{tag}");
    u.answer(&tag, &format!("{}/releases/download", u.address), data.len());
    u.install_page(&format!("{base}/SHA256SUMS.txt"), 200, format!("{}  {name}\n", &sha[..64]));
    u.install_page(&format!("{base}/{name}"), 200, data);
    let rel = u.release();
    let previous = fs::read(u.app.join("Contents/MacOS/togok")).unwrap();
    let marker = write(u.r.home.join(".togok/stash/fixture/original"), "keep");
    u.source.fetch(&rel, &mut |_| ()).unwrap();
    write(u.source.job.join("unpacked/Togok.app/Contents/Resources/changed"), "changed");
    assert!(u.source.install(&rel).is_err());
    assert_eq!(fs::read(u.app.join("Contents/MacOS/togok")).unwrap(), previous);
    assert_eq!(version_app(&u.app), "0.0.0");
    assert_eq!(fs::read_to_string(&marker).unwrap(), "keep");
    u.source.fetch(&rel, &mut |_| ()).unwrap();
    u.source.install(&rel).unwrap();
    assert_eq!(version_app(&u.app), version);
    let output = Command::new(u.app.join("Contents/MacOS/togok")).env("HOME", &u.r.home)
        .arg("--version").output().unwrap();
    assert!(output.status.success());
    assert_eq!(String::from_utf8(output.stdout).unwrap().trim(), format!("Togok {version} (local.togok, ~/.togok)"));
    assert_eq!(fs::read_to_string(marker).unwrap(), "keep");
}
