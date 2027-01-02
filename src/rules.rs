





use crate::exclude::Except;
use crate::impact::Impact;
use crate::language::Text;
use crate::projects::{Base, Project, check_dev_root};
use crate::safety;
use crate::settings::Settings;
use crate::update::{self, Source};
use crate::t;
use crate::util::*;
use serde::Deserialize;
use std::fs;
use crate::sys;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    #[serde(rename = "safe", alias = "aman")]
    Safe,
    #[serde(rename = "review", alias = "tinjau")]
    Review,
    #[serde(rename = "info", alias = "catatan")]
    Note,
}

impl Level {
    pub fn text(self) -> &'static str {
        ["safe", "review", "info"][self as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Dev,
    Active,
    Xcode,
    Android,
    Cache,
    
    Junk,
    Leftover,
    Project,
    System,
    Note,
    
    App,
    
    #[serde(rename = "big")]
    Big,
}

impl Category {
    pub const ALL: [Category; 10] = [
        Category::Dev,
        Category::Active,
        Category::Xcode,
        Category::Android,
        Category::Cache,
        Category::Junk,
        Category::Leftover,
        Category::Project,
        Category::System,
        Category::Note,
    ];
    
    pub fn code(self) -> &'static str {
        ["dev", "active", "xcode", "android", "cache", "junk", "leftover", "project", "system", "note", "app", "big"][self as usize]
    }
    pub fn title(self) -> Text {
        let j = [
            "Build output of inactive projects",
            "Build folders of active projects",
            "Xcode (DerivedData and Archives)",
            "Android (Gradle, system images, NDK)",
            "Tool and app caches",
            "App logs and web caches",
            "Possible leftovers of old apps",
            "Inactive projects (whole folder)",
            "System and app junk",
            "Large, but never removed by togok",
            "Apps",
            "Big files",
        ][self as usize];
        Text::key(j, vec![])
    }
    pub fn from(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.code() == s)
    }
}


#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Artifact {
    
    #[serde(rename = "dependency", default)]
    pub dependency: bool,
    #[serde(rename = "name", alias = "nama")]
    pub name: String,
    
    #[serde(rename = "group", alias = "jenis", default)]
    pub kind: String,
    #[serde(rename = "markers", alias = "penanda", default)]
    pub marker: Vec<String>,
    #[serde(rename = "contains", alias = "isi_wajib", default)]
    pub content_required: String,
    #[serde(rename = "needs", alias = "butuh", default)]
    pub needs: Vec<String>,
    #[serde(rename = "needs_in_parents", alias = "butuh_sampai_akar", default)]
    pub needs_until_root: bool,
    #[serde(rename = "if_missing", alias = "jika_tanpa", default)]
    pub if_without: String,
    #[serde(rename = "review_without_git", alias = "ragu_tanpa_git", default)]
    pub doubt_without_git: bool,
    #[serde(rename = "search_inside", alias = "telusuri", default)]
    pub search: bool,
    #[serde(rename = "active", alias = "aktif", default)]
    pub active: bool,
    #[serde(rename = "active_reason", alias = "alasan_aktif", default)]
    pub reason_active: String,
    #[serde(rename = "processes", alias = "proses", default)]
    pub process: Vec<String>,
    
    #[serde(rename = "impact")]
    pub impact: Option<Impact>,
}

impl Artifact {
    
    pub fn matches(&self, folder: &Path) -> bool {
        name(folder) == self.name
            && (self.marker.is_empty() || folder.parent().is_some_and(|i| exists(i, &self.marker)))
            && (self.content_required.is_empty() || folder.join(&self.content_required).is_file())
    }
}

pub fn exists(parent: &Path, name: &[String]) -> bool {
    name.iter().any(|n| parent.join(n).exists())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Check {
    DerivedData,
    Avd,
    Ndk,
    Chromium,
    
    Fvm,
    
    #[serde(rename = "installed-app")]
    AppInstalled,
}

fn category_cache() -> Category {
    Category::Cache
}


#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Location {
    pub path: String,
    
    #[serde(rename = "group", alias = "jenis", default)]
    pub kind: String,
    #[serde(rename = "category", alias = "kategori", default = "category_cache")]
    pub category: Category,
    pub level: Level,
    #[serde(rename = "reason", alias = "alasan")]
    pub reason: String,
    #[serde(rename = "processes", alias = "proses", default)]
    pub process: Vec<String>,
    #[serde(rename = "check", alias = "cek")]
    pub check: Option<Check>,
    
    #[serde(rename = "unchanged_days", alias = "hari", default)]
    pub days: i64,
    #[serde(rename = "impact", default)]
    pub impact: Impact,
}


#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    pub path: String,
    
    #[serde(rename = "group", alias = "jenis", default)]
    pub kind: String,
    #[serde(rename = "reason", alias = "alasan")]
    pub reason: String,
}


#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DataApp {
    pub id: String,
    pub data: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Leftover {
    #[serde(rename = "apps", alias = "aplikasi")]
    pub app: Vec<String>,
    #[serde(rename = "commands", alias = "perintah")]
    pub command: Vec<String>,
    #[serde(rename = "app_names", alias = "nama_aplikasi")]
    pub name_app: Vec<String>,
    #[serde(rename = "not_apps", alias = "bukan_sisa")]
    pub not_leftover: Vec<String>,
}


#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileKind {
    #[serde(rename = "name", alias = "nama")]
    pub name: String,
    #[serde(rename = "extensions", alias = "akhiran")]
    pub suffix: Vec<String>,
}


#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct File {
    
    #[serde(rename = "packages", alias = "paket")]
    pub package: Vec<String>,
    
    #[serde(rename = "whole", alias = "utuh")]
    pub whole: Vec<String>,
    #[serde(rename = "type", alias = "jenis")]
    pub kind: Vec<FileKind>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Rule {
    #[serde(rename = "group", alias = "jenis")]
    pub kind: String,
    #[serde(rename = "artifact", alias = "artefak")]
    pub artifact: Vec<Artifact>,
    #[serde(rename = "location", alias = "lokasi")]
    pub location: Vec<Location>,
    #[serde(rename = "note", alias = "catatan")]
    pub note: Vec<Note>,
    #[serde(rename = "app", alias = "aplikasi")]
    pub app: Vec<DataApp>,
    #[serde(rename = "leftover", alias = "sisa")]
    pub leftover: Leftover,
    #[serde(rename = "files", alias = "berkas")]
    pub file: File,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DevExtra {
    pub path: PathBuf,
    #[serde(rename = "reason", alias = "alasan")]
    pub reason: String,
    #[serde(rename = "group", alias = "jenis", default)]
    pub kind: String,
    #[serde(rename = "impact", default)]
    pub impact: Impact,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct ConfigRaw {
    dev_root: String,
    #[serde(rename = "active", alias = "aktif")]
    active: Vec<String>,
    #[serde(rename = "protected", alias = "dilindungi")]
    protected: Vec<String>,
    #[serde(rename = "skip", alias = "lewati")]
    skip: Vec<String>,
    min_mb: u64,
    #[serde(rename = "leftover_age_days", alias = "umur_sisa_app_hari")]
    age_leftover_app_days: i64,
    #[serde(rename = "still_used_days", alias = "umur_masih_dipakai_hari")]
    age_still_used_days: i64,
    #[serde(rename = "project_age_days", alias = "umur_proyek_hari")]
    age_project_days: i64,
    #[serde(rename = "leftover_note_mb", alias = "sisa_catatan_mb")]
    leftover_note_mb: u64,
    #[serde(rename = "disable", alias = "matikan")]
    turn_off: Vec<String>,
    #[serde(rename = "dev_extra", alias = "dev_tambahan")]
    dev_extra: Vec<DevExtra>,
    #[serde(rename = "artifact", alias = "artefak")]
    artifact: Vec<Artifact>,
    #[serde(rename = "location", alias = "lokasi")]
    location: Vec<Location>,
    #[serde(rename = "note", alias = "catatan")]
    note: Vec<Note>,
    #[serde(rename = "app", alias = "aplikasi")]
    app: Vec<DataApp>,
    #[serde(rename = "leftover", alias = "sisa")]
    leftover: Leftover,
}

impl Default for ConfigRaw {
    fn default() -> Self {
        Self {
            dev_root: String::new(),
            active: vec![],
            protected: vec![],
            skip: vec![],
            min_mb: 20,
            age_leftover_app_days: 90,
            age_still_used_days: 14,
            age_project_days: 180,
            leftover_note_mb: 100,
            turn_off: vec![],
            dev_extra: vec![],
            artifact: vec![],
            location: vec![],
            note: vec![],
            app: vec![],
            leftover: Leftover::default(),
        }
    }
}

pub struct Config {
    pub home: PathBuf,
    
    pub project: Project,
    pub skip: Vec<String>,
    pub min_mb: u64,
    pub age_leftover_app_days: i64,
    pub age_still_used_days: i64,
    pub age_project_days: i64,
    pub leftover_note_mb: u64,
    pub dev_extra: Vec<DevExtra>,
    pub rule: Rule,
    pub except: Except,
    pub settings: Settings,
    
    pub source: Source,
    
    pub path_command: Vec<PathBuf>,
    pub folder_app: Vec<PathBuf>,
    
    pub note_installation: PathBuf,
    
    pub mac_pristine: bool,
    pub file_config: PathBuf,
}

const DEFAULT: [(&str, &str); 11] = [
    ("node.toml", include_str!("../rules/node.toml")),
    ("flutter.toml", include_str!("../rules/flutter.toml")),
    ("android.toml", include_str!("../rules/android.toml")),
    ("apple.toml", include_str!("../rules/apple.toml")),
    ("python.toml", include_str!("../rules/python.toml")),
    ("other-languages.toml", include_str!("../rules/other-languages.toml")),
    ("tools.toml", include_str!("../rules/tools.toml")),
    ("junk.toml", include_str!("../rules/junk.toml")),
    ("app-caches.toml", include_str!("../rules/app-caches.toml")),
    ("apps.toml", include_str!("../rules/apps.toml")),
    ("files.toml", include_str!("../rules/files.toml")),
];
#[cfg(windows)]
const WINDOWS: (&str, &str) = ("windows.toml", include_str!("../rules/windows.toml"));
const EXAMPLE: &str = include_str!("config-example.toml");


pub const KIND_OTHER: &str = "Other";

impl Rule {
    
    fn complete(mut self) -> Self {
        let file = std::mem::take(&mut self.kind);
        let content = |j: &mut String, default: &str| {
            if j.is_empty() {
                *j = if file.is_empty() { default.to_string() } else { file.clone() };
            }
        };
        for a in &mut self.artifact {
            content(&mut a.kind, KIND_OTHER);
            a.impact.get_or_insert(Impact { rebuild: !a.dependency, fetch: a.dependency, data: false });
        }
        self.note.iter_mut().for_each(|c| content(&mut c.kind, ""));
        for l in &mut self.location {
            content(&mut l.kind, match l.category {
                Category::Xcode => "Xcode and Swift",
                Category::Android => "Android",
                _ => "",
            });
        }
        self
    }

    fn add(&mut self, x: Rule) {
        let x = x.complete();
        self.artifact.extend(x.artifact);
        self.location.extend(x.location);
        self.note.extend(x.note);
        self.app.extend(x.app);
        self.leftover.app.extend(x.leftover.app);
        self.leftover.command.extend(x.leftover.command);
        self.leftover.name_app.extend(x.leftover.name_app);
        self.leftover.not_leftover.extend(x.leftover.not_leftover);
        self.file.package.extend(x.file.package);
        self.file.whole.extend(x.file.whole);
        self.file.kind.extend(x.file.kind);
    }

    fn check(&self, home: &Path, source: &str) -> Result<(), String> {
        for a in &self.artifact {
            let plain = |s: &str| !s.contains('/') && s != "." && s != "..";
            if a.name.is_empty() || !plain(&a.name) || !a.marker.iter().all(|p| !p.is_empty() && plain(p)) {
                return Err(t!("{0}: invalid artifact name or marker: '{1}'", source, &a.name).to_string());
            }
            if a.marker.is_empty() && a.content_required.is_empty() {
                return Err(t!("{0}: artifact '{1}' needs 'markers' or 'contains' as proof", source, &a.name).to_string());
            }
            if a.name == ".git" {
                return Err(t!("{0}: '.git' cannot be an artifact", source).to_string());
            }
        }
        for l in &self.location {
            if !matches!(l.category, Category::Cache | Category::Junk | Category::Xcode | Category::Android | Category::System) {
                return Err(t!("{0}: 'category' of a location must be cache, junk, xcode, android, or system: {1}", source, &l.path).to_string());
            }
        }
        for path in self.location.iter().map(|l| &l.path).chain(self.app.iter().flat_map(|a| &a.data)) {
            let pattern = expand(home, path).ok_or(t!("{0}: the path must start with ~/ or a known system folder: {1}", source, path).to_string())?;
            glob::Pattern::new(path).map_err(|e| t!("{0}: invalid pattern in {1}: {2}", source, path, e.to_string()).to_string())?;
            if crate::system::rule_path(home, &pattern) {
                continue;
            }
            if let Some(reason) = safety::forbidden(home, &pattern) {
                return Err(t!("{0}: {1} cannot be used as a cleaning location ({2})", source, path, Text::key(reason, vec![])).to_string());
            }
        }
        for p in self.note.iter().map(|c| &c.path).chain(&self.leftover.app).chain(&self.leftover.command) {
            open(home, p).ok_or(t!("{0}: the path must start with ~/ : {1}", source, p).to_string())?;
        }
        Ok(())
    }

    pub fn artifact_for(&self, folder: &Path) -> Option<&Artifact> {
        self.artifact.iter().find(|a| a.matches(folder))
    }

    pub fn name_artifact(&self, name: &str) -> bool {
        self.artifact.iter().any(|a| a.name == name)
    }
}


pub fn open(home: &Path, s: &str) -> Option<PathBuf> {
    let tail = s.strip_prefix("~/").or_else(|| s.strip_prefix("~\\"))?;
    if tail.is_empty() || tail.starts_with(['/', '\\']) {
        return None;
    }
    let p = home.join(tail);
    (!exists_point_two(&p)).then_some(p)
}

pub fn expand(home: &Path, s: &str) -> Option<PathBuf> {
    if let Some(p) = open(home, s) {
        return Some(p);
    }
    crate::system::expand(home, s)
}

fn glob_pattern(home: &Path, pattern: &str) -> Option<String> {
    if let Some(tail) = pattern.strip_prefix("~/").or_else(|| pattern.strip_prefix("~\\")) {
        return Some(format!("{}/{tail}", glob::Pattern::escape(&home.to_string_lossy())));
    }
    let expanded = expand(home, pattern)?;
    let text = sys::slash(&expanded);
    let cut = text.find(['*', '?', '[']).unwrap_or(text.len());
    Some(format!("{}{}", glob::Pattern::escape(&text[..cut]), &text[cut..]))
}

fn location_matches(home: &Path, pattern: &str, p: &Path, options: glob::MatchOptions) -> bool {
    if let Some(tail) = pattern.strip_prefix("~/").or_else(|| pattern.strip_prefix("~\\")) {
        let Ok(rel) = p.strip_prefix(home) else { return false };
        return glob::Pattern::new(tail).is_ok_and(|g| g.matches_path_with(rel, options));
    }
    let Some(full) = expand(home, pattern) else { return false };
    glob::Pattern::new(&sys::slash(&full)).is_ok_and(|g| g.matches_with(&sys::slash(p), options))
}

fn read<T: for<'a> Deserialize<'a>>(text: &str, source: &str) -> Result<T, String> {
    toml::from_str(text).map_err(|e| format!("{source}: {e}"))
}


fn home_pristine(home: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let pristine = unsafe {
            let p = libc::getpwuid(libc::getuid());
            (!p.is_null()).then(|| PathBuf::from(std::ffi::OsStr::from_bytes(std::ffi::CStr::from_ptr((*p).pw_dir).to_bytes())))
        };
        pristine.is_none_or(|a| real(&a) == home)
    }
    #[cfg(not(unix))]
    {
        sys::home_dir().map(|a| real(&a) == real(home)).unwrap_or(true)
    }
}

fn guess_dev_root(home: &Path) -> PathBuf {
    ["Development", "Developer", "Projects", "projects", "dev", "code", "src", "Documents/GitHub"]
        .iter()
        .map(|n| home.join(n))
        .find(|p| p.is_dir())
        .unwrap_or_else(|| home.join("Development"))
}

impl Config {
    pub fn load() -> Result<Self, String> {
        let home = sys::home_dir()?;
        Self::load_from(&home)
    }

    pub fn load_from(home: &Path) -> Result<Self, String> {
        let home = real(home);
        let prod = real(&home.join(".togok"));
        let dev = real(&home.join(".togok-dev"));
        if at_inside(&dev, &prod) || at_inside(&prod, &dev) {
            return Err("Togok and Togok Dev must have separate data folders".into());
        }
        let file_config = home.join(crate::channel::DATA_DIR).join("config.toml");
        let (mut c, exists) = match fs::read_to_string(&file_config) {
            Ok(t) => (read::<ConfigRaw>(&t, &file_config.to_string_lossy())?, true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (ConfigRaw::default(), false),
            Err(e) => return Err(format!("{}: {e}", file_config.display())),
        };

        let mut rule = Rule::default();
        for (n, content) in DEFAULT {
            let a: Rule = read(content, n)?;
            a.check(&home, n)?;
            rule.add(a);
        }
        #[cfg(windows)]
        {
            let a: Rule = read(WINDOWS.1, WINDOWS.0)?;
            a.check(&home, WINDOWS.0)?;
            rule.add(a);
        }
        #[cfg(target_os = "linux")]
        {
            const LINUX: (&str, &str) = ("linux.toml", include_str!("../rules/linux.toml"));
            let a: Rule = read(LINUX.1, LINUX.0)?;
            a.check(&home, LINUX.0)?;
            rule.add(a);
        }
        let mut extra: Vec<_> = fs::read_dir(home.join(crate::channel::DATA_DIR).join("rules"))
            .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml")).collect())
            .unwrap_or_default();
        extra.sort();
        for p in extra {
            let n = p.to_string_lossy().into_owned();
            let a: Rule = read(&fs::read_to_string(&p).map_err(|e| format!("{n}: {e}"))?, &n)?;
            a.check(&home, &n)?;
            rule.add(a);
        }
        let local = Rule { kind: String::new(), artifact: c.artifact, location: c.location, note: c.note, app: c.app, leftover: c.leftover, file: File::default() };
        local.check(&home, "config.toml")?;
        rule.add(local);
        rule.artifact.retain(|a| !c.turn_off.contains(&a.name));
        rule.location.retain(|l| !c.turn_off.contains(&l.path));
        rule.note.retain(|l| !c.turn_off.contains(&l.path));

        let dev_root = match c.dev_root.as_str() {
            "" => guess_dev_root(&home),
            s if Path::new(s).is_absolute() || s.starts_with('/') => PathBuf::from(s),
            s => open(&home, s).ok_or(t!("dev_root must start with ~/ or /: {0}", s).to_string())?,
        };
        let dev_root = real(&dev_root);
        check_dev_root(&home, &dev_root).map_err(|e| e.to_string())?;
        let mac_pristine = home_pristine(&home);
        let (folder_app, note_installation) = if mac_pristine {
            #[cfg(windows)]
            {
                (sys::program_roots(), home.join("InstallHistory.plist"))
            }
            #[cfg(not(windows))]
            {
                (vec!["/Applications".into(), home.join("Applications"), "/System/Applications".into()], "/Library/Receipts/InstallHistory.plist".into())
            }
        } else {
            (vec![home.join("Applications")], home.join("InstallHistory.plist"))
        };
        
        c.dev_extra.iter_mut().for_each(|t| t.path = dev_root.join(&t.path));

        Ok(Self {
            except: Except::load(&home)?,
            settings: Settings::load(&home)?,
            source: Source::new(&home, mac_pristine.then(update::app_this).flatten()),
            path_command: path_command(&home),
            folder_app,
            note_installation,
            mac_pristine,
            skip: c.skip,
            min_mb: c.min_mb,
            age_leftover_app_days: c.age_leftover_app_days,
            age_still_used_days: c.age_still_used_days,
            age_project_days: c.age_project_days,
            leftover_note_mb: c.leftover_note_mb,
            dev_extra: c.dev_extra,
            project: Project::load(&home, Base { exists, dev_root, active: c.active, protected: c.protected })?,
            home,
            rule,
            file_config,
        })
    }

    
    pub fn kind(&self) -> Vec<String> {
        let a = &self.rule;
        let all = a.artifact.iter().map(|x| &x.kind).chain(a.location.iter().map(|x| &x.kind)).chain(a.note.iter().map(|x| &x.kind));
        let other = KIND_OTHER.to_string();
        let mut outcome: Vec<String> = Vec::new();
        for j in all.chain(self.dev_extra.iter().map(|x| &x.kind)).chain([&other]) {
            if !j.is_empty() && !outcome.contains(j) {
                outcome.push(j.clone());
            }
        }
        outcome
    }

    pub fn quarantine(&self) -> PathBuf {
        self.home.join(crate::channel::DATA_DIR).join("stash")
    }

    pub fn short(&self, p: &Path) -> String {
        match p.strip_prefix(&self.home) {
            Ok(x) if !x.as_os_str().is_empty() => format!("~/{}", sys::slash(x)),
            _ => sys::strip_verbatim(p.to_path_buf()).display().to_string(),
        }
    }

    pub fn at(&self, s: &str) -> PathBuf {
        open(&self.home, s).unwrap_or_else(|| self.home.join(s))
    }

    
    pub fn find(&self, pattern: &str) -> Vec<PathBuf> {
        self.find_detail(pattern).0
    }

    
    pub fn find_detail(&self, pattern: &str) -> (Vec<PathBuf>, Vec<PathBuf>) {
        let Some(full) = glob_pattern(&self.home, pattern) else { return Default::default() };
        let (mut matches, mut collapsed) = (vec![], vec![]);
        for x in glob::glob(&full).into_iter().flatten() {
            match x {
                Ok(p) => matches.push(p),
                Err(e) if e.error().kind() == std::io::ErrorKind::PermissionDenied => collapsed.push(e.path().to_path_buf()),
                Err(_) => {}
            }
        }
        (matches, collapsed)
    }

    pub fn matching_location(&self, p: &Path, category: Category) -> bool {
        self.location_for(p, category).is_some()
    }

    
    pub fn location_for(&self, p: &Path, category: Category) -> Option<&Location> {
        let options = glob::MatchOptions { require_literal_separator: true, ..Default::default() };
        let matches = self.rule.location.iter().filter(|l| l.category == category).filter(|l| location_matches(&self.home, &l.path, p, options));
        matches.min_by_key(|l| l.check == Some(Check::AppInstalled))
    }

    
    pub fn create_cursor(&self) -> Result<PathBuf, String> {
        if self.file_config.exists() {
            return Err(t!("config already exists: {0}", self.short(&self.file_config)).to_string());
        }
        let failed = |e: std::io::Error| e.to_string();
        fs::create_dir_all(self.home.join(crate::channel::DATA_DIR).join("rules")).map_err(failed)?;
        let content = EXAMPLE.replace("{{data_dir}}", crate::channel::DATA_DIR).replace("{{dev_root}}", &self.short(&self.project.current().dev_roots[0]));
        fs::write(&self.file_config, content).map_err(failed)?;
        Ok(self.file_config.clone())
    }
}



fn path_command(home: &Path) -> Vec<PathBuf> {
    let mut all = std::env::var("PATH").unwrap_or_default();
    if at_bundle() && cfg!(not(windows)) {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
        let (_, k) = run(&shell, ["-ilc", "printf '\\n@@%s@@' \"$PATH\""], 8);
        if let Some(p) = k.rsplit("@@").nth(1) {
            all = format!("{all}:{p}");
        }
    }
    let mut outcome: Vec<PathBuf> = std::env::split_paths(&all).filter(|p| p.is_absolute()).collect();
    #[cfg(not(windows))]
    outcome.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"].map(PathBuf::from));
    outcome.extend([".local/bin", "bin", ".cargo/bin", "go/bin"].map(|x| home.join(x)));
    let mut unique = Vec::new();
    outcome.retain(|p| !unique.contains(p) && { unique.push(p.clone()); true });
    outcome
}


pub fn at_bundle() -> bool {
    std::env::current_exe().is_ok_and(|p| {
        let text = p.to_string_lossy();
        let lower = text.replace('\\', "/").to_ascii_lowercase();
        text.contains(".app/Contents/MacOS/")
            || (cfg!(windows) && lower.ends_with("/togok.exe") && !lower.contains("/target/"))
    })
}
