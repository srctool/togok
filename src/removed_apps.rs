





use crate::apps::*;
use crate::leftovers::{self, PREFIX, AppInstalled, Method, LeftoverRoot, COMMON, norm, subfolder};
use crate::rules::Config;
use crate::t;
use crate::util::*;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};


const VENDOR_SHARED: [&str; 4] = ["github", "gitlab", "electron", "google"];

const NO_CLEAR: [&str; 19] = [
    "app", "mac", "macosx", "osx", "ios", "agent", "gui", "direct", "drive", "vpn", "vpnclient", "family", "installer", "webinstaller", "editor", "servers",
    "autoupdate", "shared", "script",
];


struct Past {
    name: String,
    id: String,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Removed {
    name: String,
    id: String,
    #[serde(default)]
    path: PathBuf,
}

fn record_file(cfg: &Config) -> PathBuf {
    cfg.home.join(crate::channel::DATA_DIR).join("removed.json")
}

fn recorded_raw(cfg: &Config) -> Vec<Removed> {
    std::fs::read(record_file(cfg)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

#[cfg(windows)]
pub(crate) fn recorded_paths(cfg: &Config) -> Vec<PathBuf> {
    recorded_raw(cfg).into_iter().filter(|x| !x.id.contains('.') && crate::registry::local_path(&x.path)).map(|x| x.path).collect()
}

/// Ingat identitas aplikasi yang sudah tidak terpasang supaya sisa datanya tetap dikenali saat dipindai ulang.
pub fn record(cfg: &Config, name: &str, id: &str) {
    record_at(cfg, name, id, Path::new(""));
}

pub fn record_at(cfg: &Config, name: &str, id: &str, path: &Path) {
    let id = id.to_lowercase();
    let windows = cfg!(windows) && !id.contains('.');
    if name.is_empty() || id_protected(&id) || (!windows && id.split('.').count() < 3) || (windows && id.len() < 2) {
        return;
    }
    let mut all = recorded_raw(cfg);
    if all.iter().any(|x| x.id == id) {
        return;
    }
    all.push(Removed { name: name.to_string(), id, path: path.to_path_buf() });
    let file = record_file(cfg);
    let Some(folder) = file.parent() else { return };
    if std::fs::create_dir_all(folder).is_err() {
        return;
    }
    let tmp = file.with_extension("json.tmp");
    if std::fs::write(&tmp, serde_json::to_vec_pretty(&all).unwrap_or_default()).is_ok() {
        let _ = std::fs::rename(&tmp, &file);
    }
}


fn label(n: &str) -> &str {
    let n = [".plist", ".savedState", ".binarycookies", ".ShipIt"].iter().find_map(|x| n.strip_suffix(x)).unwrap_or(n);
    without_prefix_cluster(without_prefix_cluster(n))
}


fn vendor(id: &str) -> String {
    id.split('.').take(2).collect::<Vec<_>>().join(".")
}


fn vendor_prefix(id: &str) -> &str {
    id.split('.').nth(1).unwrap_or("")
}

fn past_installed(cfg: &Config, apps: &AppInstalled) -> Vec<Past> {
    let mut outcome: Vec<Past> = Vec::new();
    if let Ok(v) = plist::Value::from_file(&cfg.note_installation) {
        for d in v.as_array().into_iter().flatten().filter_map(|x| x.as_dictionary()) {
            
            let name = d.get("displayName").and_then(|x| x.as_string()).unwrap_or("").replace('\u{200e}', "");
            for id in d.get("packageIdentifiers").and_then(|x| x.as_array()).into_iter().flatten().filter_map(|x| x.as_string()) {
                let id = id.to_lowercase();
                if id.split('.').count() >= 3 && !id_protected(&id) && !apps.has(&name, &id) && !outcome.iter().any(|h| h.id == id) {
                    outcome.push(Past { name: name.clone(), id });
                }
            }
        }
    }
    for x in recorded_raw(cfg) {
        if !apps.has(&x.name, &x.id) && !outcome.iter().any(|h| h.id == x.id) {
            outcome.push(Past { name: x.name, id: x.id });
        }
    }
    outcome
}



fn name_from_id(label: &[String]) -> String {
    let faint = |x: &str| x.len() < 3 || COMMON.contains(&x.to_lowercase().as_str()) || NO_CLEAR.contains(&x.to_lowercase().as_str());
    let mut product: Vec<&str> = label.iter().filter_map(|l| l.split('.').nth(2)).filter(|x| !faint(x)).collect();
    product.sort_by_key(|x| x.len());
    let p = vendor_prefix(label.first().map_or("", |x| x));
    let front = product.first().map_or(String::new(), |x| norm(x).chars().take(5).collect());
    let named = product.iter().find(|x| norm(x).contains(&norm(p)));
    let same_family = product.first().filter(|_| product.iter().all(|x| norm(x).starts_with(&front)));
    leftovers::letter_big(named.or(same_family).unwrap_or(&p))
}


fn owned_electron(p: &Path) -> bool {
    p.join("Local Storage").is_dir() && p.join("Preferences").is_file() && ["Cookies", "Network Persistent State"].iter().any(|n| p.join(n).is_file())
}


fn name_without_app(cfg: &Config, apps: &AppInstalled, not: impl Fn(&Path) -> bool) -> Vec<String> {
    let leftover = &cfg.rule.leftover;
    let exists = |list: &[String], n: &str| list.iter().any(|x| x.eq_ignore_ascii_case(n));
    subfolder(&cfg.home.join(WITH_NAME[0])).into_iter()
        .filter(|p| exists(&leftover.name_app, &name(p)) || owned_electron(p))
        .filter(|p| !apps.known_name(&name(p)) && !exists(&leftover.not_leftover, &name(p)) && !not(p))
        .map(|p| name(&p))
        .collect()
}


fn same_vendor(a: &str, b: &str) -> bool {
    let (short, long) = if a.len() < b.len() { (a, b) } else { (b, a) };
    short.len() >= 5 && (long.starts_with(short) || long.ends_with(short))
}


fn add_named(a: &mut AppEntry, p: &Path, cfg: &Config) {
    let days = age_days(p);
    let new = (days < NEW_DAYS).then(|| t!("changed {0} days ago, may belong to something else", days));
    match new.or_else(|| held(p, cfg)) {
        Some(s) => a.withheld.push((p.to_path_buf(), s)),
        None => a.data.push((p.to_path_buf(), 0)),
    }
}


fn group(cfg: &Config, apps: &AppInstalled, past: &[Past], inputs: &Inputs) -> Vec<AppEntry> {
    let command: HashSet<String> = inputs.commands.iter().map(|x| x.0.clone()).collect();
    let active: Vec<String> = cfg.project.current().active.iter().map(|p| norm(&name(p))).filter(|n| n.len() >= 5).collect();
    let rule = &cfg.rule;
    let already_handled = leftovers::already_handled(cfg);
    let owned_active = |n: &str| active.iter().any(|a| norm(n).contains(a.as_str()));
    let not = |id: &str| rule.leftover.not_leftover.iter().any(|b| id == b || id.starts_with(&format!("{b}.")));

    let mut found: BTreeMap<String, (Vec<String>, Vec<PathBuf>)> = BTreeMap::new();
    for (folder, files) in &inputs.files {
        let with_name = WITH_NAME.iter().any(|d| *folder == cfg.home.join(d));
        for p in files {
            let full = name(p);
            let pristine = label(&full);
            let id = pristine.to_lowercase();
            let b: Vec<&str> = id.split('.').collect();
            if b.len() < 3 || !PREFIX.contains(&b[0]) || id_protected(&id) || not(&id) {
                continue;
            }
            let key = if apps.known(&id) || apps.similar(&id) {
                let Some(x) = past.iter().find(|x| matches_id(&id, &x.id)) else { continue };
                x.id.clone()
            } else {
                b[..if VENDOR_SHARED.contains(&b[1]) { 3 } else { 2 }].join(".")
            };
            
            let owned_command = b.contains(&"cli") || (with_name && b[1..].iter().any(|x| command.contains(&norm(x))));
            if owned_command || owned_active(&id) || already_handled(&p) {
                continue;
            }
            let k = found.entry(key).or_default();
            k.0.push(pristine.to_string());
            k.1.push(p.clone());
        }
    }

    let mut named = inputs.named.clone();
    let point = subfolder(&cfg.home).into_iter().filter(|p| name(p).starts_with('.') && !command.contains(&norm(&name(p))));
    named.extend(subfolder(&cfg.home.join(PREFERENCES)).into_iter().chain(point).map(|p| (p.clone(), norm(&name(&p)))));
    let mut outcome: Vec<AppEntry> = Vec::new();
    let mut product: Vec<Vec<String>> = Vec::new(); 
    for (key, (mut label, mut data)) in found {
        label.sort_by_key(|l| (l.split('.').count(), l.len()));
        let recorded = past.iter().find(|x| x.id == key).or_else(|| past.iter().find(|x| vendor(&x.id) == key));
        let from_id = name_from_id(&label);
        let name_app = recorded.map_or(from_id.clone(), |x| x.name.clone());
        let aliases: Vec<String> = [&name_app, &from_id, vendor_prefix(&key)].map(norm).into_iter().filter(|n| n.len() >= 4).collect();
        product.push(label.iter().filter_map(|l| l.split('.').nth(2)).map(norm).chain(aliases.iter().cloned()).collect());
        let mut a = leftover(cfg, name_app, &key, label.swap_remove(0));
        
        
        let one_vendor = key.split('.').count() == 2;
        for (p, _) in named.iter().filter(|(p, n)| one_vendor && aliases.contains(n) && !apps.known(n) && !data.contains(p)) {
            add_named(&mut a, p, cfg);
        }
        data.sort();
        if key == "com.example" {
            a.note = Some(t!("com.example is the default ID of apps you build yourself. Check them first."));
        }
        for p in data {
            match held(&p, cfg) {
                Some(s) => a.withheld.push((p, s)),
                None => a.data.push((p, 0)),
            }
        }
        a.data.sort();
        outcome.push(a);
    }

    let not = |p: &Path| command.contains(&norm(&name(p))) || owned_active(&name(p)) || already_handled(p);
    for n in name_without_app(cfg, apps, not) {
        let plain = norm(&n);
        let owned = |a: &AppEntry, p: &Path| a.data.iter().map(|d| &d.0).chain(a.withheld.iter().map(|d| &d.0)).any(|x| x == p);
        let new: Vec<&PathBuf> = named.iter().filter(|(p, x)| *x == plain && !outcome.iter().any(|a| owned(a, p))).map(|x| &x.0).collect();
        if let Some(i) = product.iter().position(|d| d.iter().any(|x| same_vendor(x, &plain))) {
            new.iter().for_each(|p| add_named(&mut outcome[i], p, cfg));
            outcome[i].data.sort();
            if norm(&outcome[i].name) == plain {
                outcome[i].name = n; 
            }
            continue;
        }
        let mut a = leftover(cfg, n.clone(), &plain, n);
        new.iter().for_each(|p| add_named(&mut a, p, cfg));
        
        if !a.data.is_empty() {
            a.note = Some(t!("Found by its folder name. It may hold your own files or settings."));
            outcome.push(a);
        }
    }
    outcome
}


fn leftover(cfg: &Config, name: String, key: &str, id: String) -> AppEntry {
    let root = cfg.folder_app.first().cloned().unwrap_or_else(|| cfg.home.join("Applications"));
    AppEntry { name, path: root.join(format!("{key}.app")), id, leftover: true, ..Default::default() }
}


pub fn root(cfg: &Config) -> Vec<LeftoverRoot> {
    if !cfg.mac_pristine || !cfg!(target_os = "macos") {
        return vec![];
    }
    let scan = discover(cfg);
    let mut apps = AppInstalled::default();
    for app in &scan.installed { apps.add_app(app); }
    let past = past_installed(cfg, &apps);
    root_for(cfg, &apps, &past, &group(cfg, &apps, &past, &Inputs::read(cfg, &scan)))
}

fn root_for(cfg: &Config, apps: &AppInstalled, past: &[Past], rows: &[AppEntry]) -> Vec<LeftoverRoot> {
    if !cfg.mac_pristine || !cfg!(target_os = "macos") { return vec![]; }
    let all = rows.iter().map(|a| (&a.name, &a.id)).chain(past.iter().map(|x| (&x.name, &x.id)));
    
    let mut name: Vec<String> = all.flat_map(|(n, id)| [norm(&n), norm(vendor_prefix(&id))]).collect();
    name.retain(|n| n.len() >= 5 && !COMMON.contains(&n.as_str()) && !apps.known(n));
    name.sort();
    name.dedup();
    leftovers::scan_root(apps, &name, &cfg.except)
}



pub fn gone(cfg: &Config, root: &[LeftoverRoot]) -> Vec<AppEntry> {
    let (all, _) = discover(cfg).enrich(cfg, true, Some(root));
    all.into_iter().filter(|a| a.leftover).collect()
}

pub(crate) fn from_inputs(cfg: &Config, root: Option<&[LeftoverRoot]>, apps: &AppInstalled, inputs: &Inputs) -> (Vec<AppEntry>, Vec<LeftoverRoot>) {
    let past = past_installed(cfg, apps);
    let mut outcome = group(cfg, apps, &past, inputs);
    let root = root.map(<[_]>::to_vec).unwrap_or_else(|| root_for(cfg, apps, &past, &outcome));
    
    for r in root.iter().filter(|r| r.content.iter().any(|i| i.method != Method::Delete)) {
        let n = norm(&r.name);
        let matches = |name: &str, id: &str| [norm(name), norm(vendor_prefix(id))].iter().any(|x| *x == n || (x.len() >= 5 && n.starts_with(x.as_str())));
        let x = outcome.iter().position(|a| matches(&a.name, &a.id)).unwrap_or_else(|| {
            outcome.push(match past.iter().find(|x| matches(&x.name, &x.id)) {
                Some(x) => leftover(cfg, x.name.clone(), &vendor(&x.id), x.id.clone()),
                None => leftover(cfg, r.name.clone(), &n, r.name.clone()),
            });
            outcome.len() - 1
        });
        outcome[x].root.push(r.clone());
    }
    outcome.sort_by_key(|a| a.name.to_lowercase());
    (outcome, root)
}
