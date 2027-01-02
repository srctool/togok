
use crate::apps::{self, AppEntry};
use crate::big_files;
use crate::history::{self, Recorder};
use crate::impact::explain;
use crate::leftovers;
use crate::quarantine::{self, Content, kind_content};
use crate::removed_apps;
use crate::rules::{Config, Category, Level, at_bundle};
use crate::scan::{Item, discard_child, scan_all};
use crate::state::{Hub, item};
use crate::util::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::io::{BufRead, IsTerminal, Write};
use std::time::Instant;
use std::path::PathBuf;

const HELP: &str = "\
Cleaner for your projects folder and app caches. Without options: open the menu.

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
                     dev, active, xcode, android, cache, junk, leftover, project, system, note
  --min-size MB      minimum size
  --include-active   include build folders of active projects
  --json             JSON output (--scan only)
";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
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
pub struct Options {
    pub action: Command,
    pub category: Vec<Category>,
    pub min: Option<u64>,
    pub active: bool,
    pub json: bool,
}

pub fn parse(args: &[String]) -> Result<Options, String> {
    let mut o = Options { action: Command::Menu, category: vec![], min: None, active: false, json: false };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let (name, mut value) = match a.split_once('=') {
            Some((n, v)) => (n, Some(v.to_string())),
            None => (a.as_str(), None),
        };
        let mut take = || value.take().or_else(|| it.next().cloned()).ok_or(format!("{name} needs a value"));
        let action = match name {
            "--ui" => Command::Ui,
            "--preview" => Command::Preview,
            "--scan" => Command::Scan,
            "--clean" => Command::Clean,
            "--restore" => Command::Restore,
            "--delete" => Command::Delete,
            "--log" => Command::Log,
            "--apps" => Command::Apps,
            "--big" => Command::Big,
            "--root" => Command::Root,
            "--rules" => Command::Rules,
            "--init" => Command::Init,
            "--help" | "-h" => Command::Help,
            "--category" => {
                let v = take()?;
                o.category.push(Category::from(&v).ok_or(format!("unknown category: {v}"))?);
                continue;
            }
            "--min-size" => {
                o.min = Some(take()?.parse().map_err(|_| "--min-size must be a number of MB".to_string())?);
                continue;
            }
            "--include-active" if value.is_none() => {
                o.active = true;
                continue;
            }
            "--json" if value.is_none() => {
                o.json = true;
                continue;
            }
            _ => return Err(format!("unknown option: {a}")),
        };
        if value.is_some() {
            return Err(format!("{name} does not take a value"));
        }
        if o.action != Command::Menu {
            return Err("choose only one action".into());
        }
        o.action = action;
    }
    if !matches!(o.action, Command::Scan | Command::Clean) && (!o.category.is_empty() || o.min.is_some() || o.active) {
        return Err("--category, --min-size, and --include-active only work with --scan or --clean".into());
    }
    if o.json && o.action != Command::Scan {
        return Err("--json only works with --scan".into());
    }
    Ok(o)
}


pub fn main(args: Vec<String>) -> i32 {
    
    crate::sys::ignore_sigpipe();
    let failed = |code: i32, s: &str| {
        eprintln!("togok: {s}");
        code
    };
    
    let opening_ui = args.as_slice() == ["--ui"]
        || (args.is_empty() && at_bundle() && !std::io::stdin().is_terminal());
    let elevate_job = args.as_slice() == ["--elevate-job"];
    if crate::sys::privileged() && !(cfg!(windows) && (opening_ui || elevate_job)) {
        return failed(1, if cfg!(windows) { "do not run this as Administrator." } else { "do not run this with sudo." });
    }
    if elevate_job {
        crate::sys::hide_console();
        return match run_elevate_job() {
            Ok(()) => 0,
            Err(e) => {
                write_elevate_result(false, &e);
                failed(1, &e)
            }
        };
    }
    if opening_ui {
        crate::sys::hide_console();
    }
    if args == ["--version"] {
        println!("{} {} ({}, ~/{})", crate::channel::NAME, env!("CARGO_PKG_VERSION"), crate::channel::BUNDLE_ID, crate::channel::DATA_DIR);
        return 0;
    }
    let mut o = match parse(&args) {
        Ok(o) => o,
        Err(e) => return failed(2, &format!("{e}\nSee: togok --help")),
    };
    if o.action == Command::Help {
        print!("{HELP}");
        return 0;
    }
    if o.action == Command::Menu && at_bundle() && !std::io::stdin().is_terminal() {
        o.action = Command::Ui; 
    }
    if o.action == Command::Ui {
        crate::sys::hide_console();
    }
    let load = || Config::load().and_then(|c| quarantine::relocate_folder_old(&c).map(|_| c).map_err(|e| format!("could not move the old stash folder: {e}")));
    let cfg = match load() {
        Ok(c) => c,
        Err(e) if o.action == Command::Ui => return crate::ui::show_mistake(e),
        Err(e) => return failed(1, &e),
    };
    if o.action == Command::Ui {
        return crate::ui::spawn(cfg);
    }
    if !crate::channel::PRODUCTION && std::io::stderr().is_terminal() && !o.json {
        eprintln!("Togok Dev · ~/{} · actions affect real files", crate::channel::DATA_DIR);
    }
    match spawn(&cfg, &o) {
        Ok(()) => 0,
        Err(e) => failed(1, &e),
    }
}

#[derive(Serialize, Deserialize)]
struct ElevateJob {
    #[serde(default)]
    action: String,
    paths: Vec<PathBuf>,
}

fn run_elevate_job() -> Result<(), String> {
    if !cfg!(windows) || !crate::sys::privileged() {
        return Err("administrator uninstall needs an elevated Windows process".into());
    }
    let cfg = Config::load()?;
    let job_path = crate::sys::elevate_job_path(&cfg.home);
    let job: ElevateJob = serde_json::from_slice(&std::fs::read(&job_path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&job_path);
    if job.paths.is_empty() || job.paths.iter().any(|p| !p.is_absolute()) {
        return Err("administrator uninstall job is invalid".into());
    }
    quarantine::relocate_folder_old(&cfg).map_err(|e| e.to_string())?;
    let hub = Hub::new(cfg);
    let outcome = match job.action.as_str() {
        "" | "uninstall" => hub.detach_blocking(job.paths),
        "delete" => hub.delete_blocking(job.paths)?,
        "restore" => hub.restore_blocking(job.paths)?,
        _ => return Err("administrator uninstall job is invalid".into()),
    };
    if let Some(failed) = outcome.failed {
        return Err(failed.to_string());
    }
    if outcome.count == 0 {
        let reason = outcome.via.first().map(|(_, s)| s.to_string())
            .or_else(|| outcome.failed_items.first().map(|(_, s)| s.to_string()))
            .unwrap_or_else(|| "nothing was moved".into());
        return Err(reason);
    }
    write_elevate_result(true, "");
    Ok(())
}

fn write_elevate_result(ok: bool, error: &str) {
    let Ok(home) = crate::sys::home_dir() else { return };
    let path = crate::sys::elevate_result_path(&home);
    let _ = std::fs::write(path, serde_json::json!({ "ok": ok, "error": error }).to_string());
}

fn spawn(cfg: &Config, o: &Options) -> Result<(), String> {
    match o.action {
        Command::Scan => scan(cfg, o).map(|_| ()),
        Command::Clean => clean(cfg, o),
        Command::Preview => preview(cfg),
        Command::Restore => quarantine_action(cfg, false),
        Command::Delete => quarantine_action(cfg, true),
        Command::Log => log(cfg),
        Command::Apps => apps(cfg),
        Command::Big => {
            big(cfg);
            Ok(())
        }
        Command::Root => root(cfg),
        Command::Rules => rule(cfg),
        Command::Init => {
            let p = cfg.create_cursor()?;
            println!("Config created: {}\nNext, list the projects you still work on under 'active'.", cfg.short(&p));
            Ok(())
        }
        Command::Menu => menu(cfg),
        Command::Ui | Command::Help => Ok(()),
    }
}



const RED: &str = "1;31";
const GREEN: &str = "32";
const YELLOW: &str = "33";
const DIM: &str = "2";
const BOLD: &str = "1";
const BLOCK_RED: &str = "1;97;41";
const BLOCK_BLUE: &str = "1;97;44";

fn color_level(l: Level) -> &'static str {
    [GREEN, YELLOW, DIM][l as usize]
}


fn color(text: &str, code: &str) -> String {
    let plain = code.is_empty()
        || !std::io::stdout().is_terminal()
        || std::env::var_os("NO_COLOR").is_some()
        || std::env::var("TERM").is_ok_and(|t| t == "dumb");
    if plain { text.to_string() } else { format!("\x1b[{code}m{text}\x1b[0m") }
}

fn info(text: &str) {
    if std::io::stderr().is_terminal() {
        eprint!("\r\x1b[K{text}{}", if text.is_empty() { "" } else { "..." });
    }
}

fn print(cfg: &Config, items: &[Item]) {
    let mut at = None;
    for (n, i) in items.iter().enumerate() {
        if at != Some(i.category) {
            at = Some(i.category);
            println!("\n{}", color(&i.category.title().to_string(), BOLD));
        }
        let no = if !i.can() { "   -".into() } else { format!("{:4}", n + 1) };
        let level = color(&format!("{:<7}", i.level.text()), color_level(i.level));
        let size = if i.ignored || i.locked { "-".into() } else { human(i.size) };
        println!("{no}  {size:>7}  {level}  {:<10}  {}\n{:28}{}", i.last, cfg.short(&i.path), "", i.reason);
        if let Some((s, at_risk)) = explain([i]).filter(|_| i.level != Level::Note) {
            println!("{:28}{}", "", color(&s.to_string(), if at_risk { YELLOW } else { DIM }));
        }
        if let Some(s) = &i.used {
            println!("{:28}{}", "", color(&s.to_string(), YELLOW));
        }
    }
}


fn summary(title: &str, row: &[(String, u64, &'static str)], block: &str) {
    let mut per: HashMap<&str, (usize, u64, &str)> = HashMap::new();
    for (j, u, code) in row {
        let x = per.entry(j).or_insert((0, 0, code));
        (x.0, x.1) = (x.0 + 1, x.1 + u);
    }
    let mut per: Vec<_> = per.into_iter().collect();
    per.sort_by_key(|(j, x)| (std::cmp::Reverse(x.1), *j));
    println!("\n{}", color(&format!(" {title:<66} "), block));
    println!("{}", color(&format!("  {:<48} {:>5}  {:>8}", "Kind", "Items", "Size"), DIM));
    for (j, (n, u, code)) in per {
        let big = if u >= GB { RED } else { "" };
        println!("  {} {n:5}  {}", color(&format!("{j:<48}"), code), color(&format!("{:>8}", human(u)), big));
    }
    let total = human(row.iter().map(|b| b.1).sum());
    println!("{}", color(&format!("  {:<48} {:5}  {total:>8}  ", "TOTAL", row.len()), block));
}

fn summary_candidate(items: &[Item], title: &str) {
    
    let count: Vec<&Item> = items.iter().filter(|i| i.can() && i.category != Category::Project).collect();
    let row: Vec<_> = count.iter().map(|i| (format!("{} [{}]", i.category.title(), i.level.text()), i.size, color_level(i.level))).collect();
    summary(title, &row, BLOCK_BLUE);
    let count = |l| human(count.iter().filter(|i| i.level == l).map(|i| i.size).sum());
    println!("  {}   {}", color(&format!("safe: {}", count(Level::Safe)), GREEN), color(&format!("needs review: {}", count(Level::Review)), YELLOW));
    let used: Vec<u64> = items.iter().filter(|i| i.used.is_some()).map(|i| i.size).collect();
    if !used.is_empty() {
        println!("  {}", color(&format!("In use: {}, {}. Quit those apps, then scan again.", item(used.len()), human(used.iter().sum())), YELLOW));
    }
    if items.iter().any(|i| i.category == Category::Project) {
        println!("{}", color("  Whole projects are not part of the total.", DIM));
    }
}

fn note_except(cfg: &Config) {
    let d: Vec<String> = cfg.except.list().iter().map(|p| cfg.short(p)).collect();
    if !d.is_empty() {
        println!("\n{}", color(&format!("Ignored, on your Exclude list: {}", d.join(", ")), DIM));
    }
}

fn without_config(cfg: &Config) {
    if !cfg.project.current().known {
        println!("{}", color("\nNo config yet, so your active projects are unknown. Create one with: --init", YELLOW));
    }
}



fn scan(cfg: &Config, o: &Options) -> Result<Vec<Item>, String> {
    let mut category = o.category.clone();
    if category.is_empty() {
        category = Category::ALL.into_iter().filter(|k| *k != Category::Active).collect();
    }
    if o.active && !category.contains(&Category::Active) {
        category.push(Category::Active);
    }
    let started = Instant::now();
    let items = scan_all(cfg, &category, o.min.unwrap_or(cfg.min_mb), &|t| info(&t.to_string()));
    info("");
    if o.json {
        let d: Vec<_> = items
            .iter()
            .map(|i| {
                serde_json::json!({"category": i.category.code(), "type": i.kind, "path": i.path, "level": i.level.text(),
                    "size": i.size, "last_changed": i.last, "at_risk": i.at_risk, "reason": i.reason.to_string(), "impact": i.impact.code(),
                    "in_use": i.used.as_ref().map(|s| s.to_string()), "blocked": i.locked})
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&d).map_err(|e| e.to_string())?);
    } else {
        print(cfg, &items);
        summary_candidate(&items, "SUMMARY: candidates");
        note_except(cfg);
        without_config(cfg);
        println!("\nScan finished in {}.", duration_ui(started.elapsed()));
    }
    Ok(items)
}


fn preview(cfg: &Config) -> Result<(), String> {
    let session = quarantine::list(cfg);
    println!("{}", color("WILL BE PERMANENTLY DELETED by '--delete' (stash)", BOLD));
    if session.is_empty() {
        println!("\n  The stash is empty.");
    }
    for (p, data) in &session {
        println!("\nSession {}: {}, {}", name_session(p), item(data.len()), human(count(data)));
        let mut d: Vec<&Content> = data.iter().collect();
        d.sort_by_key(|c| std::cmp::Reverse(c.size));
        for (n, c) in d.iter().enumerate() {
            println!("{:4}  {:>7}  {}", n + 1, human(c.size), cfg.short(&c.origin));
        }
    }
    println!("\n{}", color("NEXT CANDIDATES for '--clean' (still in place)", BOLD));
    let category: Vec<_> = Category::ALL
        .into_iter()
        .filter(|k| !matches!(k, Category::Active | Category::Project | Category::Note))
        .collect();
    let items = scan_all(cfg, &category, cfg.min_mb, &|t| info(&t.to_string()));
    info("");
    print(cfg, &items);
    let delete: Vec<_> = session.iter().flat_map(|(_, d)| d).map(|c| (kind_content(c, cfg), c.size, "")).collect();
    summary_candidate(&items, "SUMMARY: next candidates, not moved yet");
    summary("SUMMARY: will be permanently deleted (stash)", &delete, BLOCK_RED);
    let empty = disk(&cfg.home).1;
    let later = empty + delete.iter().map(|h| h.1).sum::<u64>();
    println!("\nFree space: {} now, up to {} after --delete.", color(&human(empty), BOLD), color(&human(later), "1;32"));
    note_except(cfg);
    without_config(cfg);
    println!("This is only a preview. Nothing was moved or deleted.");
    Ok(())
}

fn count(d: &[Content]) -> u64 {
    d.iter().map(|c| c.size).sum()
}

fn name_session(p: &std::path::Path) -> String {
    name(p).chars().take(15).collect()
}

fn needs_terminal() -> Result<(), String> {
    if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() {
        return Ok(());
    }
    Err("this command asks for confirmation, so run it directly in a terminal.".into())
}

fn ask(text: &str) -> String {
    print!("{text}");
    let _ = std::io::stdout().flush();
    let mut s = String::new();
    if std::io::stdin().lock().read_line(&mut s).unwrap_or(0) == 0 {
        println!();
    }
    s.trim().to_string()
}


pub fn select(text: &str, items: &[Item]) -> Result<Vec<Item>, String> {
    let mut take = BTreeSet::new();
    for b in text.split([',', ' ']).filter(|b| !b.is_empty()) {
        if b == "safe" {
            take.extend((0..items.len()).filter(|n| items[*n].level == Level::Safe));
            continue;
        }
        let (a, z) = b.split_once('-').unwrap_or((b, b));
        let (Ok(a), Ok(z)) = (a.parse::<usize>(), z.parse::<usize>()) else { return Err(format!("not recognised: {b}")) };
        if !(1 <= a && a <= z && z <= items.len()) {
            return Err(format!("number not in the list: {b}"));
        }
        take.extend(a - 1..z);
    }
    Ok(discard_child(take.into_iter().map(|n| items[n].clone()).filter(Item::can).collect()))
}

fn clean(cfg: &Config, o: &Options) -> Result<(), String> {
    needs_terminal()?;
    let items = scan(cfg, o)?;
    if items.is_empty() {
        return Ok(());
    }
    let chosen = match select(&ask("\nChoose items (for example: safe  or  1,3-5), Enter to cancel: "), &items) {
        Ok(d) => d,
        Err(e) => {
            println!("Cancelled, {e}");
            return Ok(());
        }
    };
    if chosen.is_empty() {
        println!("Cancelled, nothing selected.");
        return Ok(());
    }
    println!("\nWill be stashed:");
    for i in &chosen {
        println!("  {:>7}  {}", human(i.size), cfg.short(&i.path));
        if i.at_risk {
            println!("           {}", color(&i.reason.to_string(), RED));
        }
    }
    println!("Total {} in {}.", human(chosen.iter().map(|i| i.size).sum()), item(chosen.len()));
    if let Some((s, at_risk)) = explain(&chosen) {
        println!("{}", color(&s.to_string(), if at_risk { YELLOW } else { DIM }));
    }
    if ask("Type 'yes' to continue: ").to_lowercase() != "yes" {
        println!("Cancelled.");
        return Ok(());
    }
    let h = quarantine::relocate(&chosen, cfg).map_err(|e| e.to_string())?;
    for (i, reason) in &h.skipped {
        println!("  skipped: {} ({reason})", cfg.short(&i.path));
    }
    println!("{} moved, {}.", item(h.move_.len()), human(count(&h.move_)));
    if h.session.is_some() {
        println!("Disk space is not freed yet. Check your projects first, then run: --delete\nTo undo: --restore");
    }
    Ok(())
}

fn quarantine_action(cfg: &Config, delete: bool) -> Result<(), String> {
    needs_terminal()?;
    let session = quarantine::list(cfg);
    if session.is_empty() {
        println!("The stash is empty.");
        return Ok(());
    }
    for (n, (p, data)) in session.iter().enumerate() {
        println!("{:3}  {}  {:>7}  {}", n + 1, name_session(p), human(count(data)), item(data.len()));
        for c in data.iter().take(5) {
            println!("       {}", cfg.short(&c.origin));
        }
        if data.len() > 5 {
            println!("       ... and {} more", data.len() - 5);
        }
    }
    let x = ask("\nSession number, or 'all', Enter to cancel: ");
    let chosen: Vec<&PathBuf> = match x.parse::<usize>() {
        _ if x == "all" => session.iter().map(|s| &s.0).collect(),
        Ok(n) if (1..=session.len()).contains(&n) => vec![&session[n - 1].0],
        _ => {
            println!("Cancelled.");
            return Ok(());
        }
    };
    if !delete {
        let mut record = Recorder::start(cfg, history::Kind::Restore).map_err(|e| e.to_string())?;
        let mut n = 0;
        for p in chosen {
            let (recover, via) = quarantine::restore(p, None, cfg, &mut record).map_err(|e| e.to_string())?;
            n += recover.len();
            for (a, s) in via {
                println!("  skipped: {} ({s})", cfg.short(&a));
            }
        }
        println!("{} restored.", item(n));
        return Ok(());
    }
    for c in session.iter().filter(|s| chosen.contains(&&s.0)).flat_map(|s| &s.1).filter(|c| c.at_risk) {
        println!("  {} {}", color("only copy:", RED), cfg.short(&c.origin));
    }
    if ask("This is permanent and cannot be undone. Type 'DELETE' to continue: ") != "DELETE" {
        println!("Cancelled.");
        return Ok(());
    }
    let mut record = Recorder::start(cfg, history::Kind::Delete).map_err(|e| e.to_string())?;
    let cursor = disk(&cfg.home).1;
    for p in chosen {
        quarantine::delete(p, None, cfg, &mut record).map_err(|e| e.to_string())?;
    }
    println!("Done. Free space: {} -> {}", human(cursor), human(disk(&cfg.home).1));
    Ok(())
}


fn apps(cfg: &Config) -> Result<(), String> {
    info("Measuring apps");
    let start = Instant::now();
    let scan = apps::discover(cfg);
    apps::timing("initial list", start, scan.installed.len());
    let (apps, _) = scan.enrich(cfg, true, None);
    let measured = std::sync::Mutex::new(Vec::with_capacity(apps.len()));
    apps::Priority::default().measure(apps, |a| measured.lock().unwrap().push(a));
    let mut all = measured.into_inner().unwrap();
    info("");
    all.sort_by_key(|a| std::cmp::Reverse(a.total()));
    let (gone, exists): (Vec<_>, Vec<_>) = all.into_iter().partition(|a| a.leftover);
    println!("{}", color("INSTALLED", BOLD));
    exists.iter().for_each(|a| print_app(cfg, a));
    println!("\n{}", color("REMOVED, but their data is still here", BOLD));
    gone.iter().for_each(|a| print_app(cfg, a));
    let count = |d: &[AppEntry]| format!("{}, {}", d.len(), human(d.iter().map(|a| a.total()).sum()));
    println!("\nInstalled: {}. Removed: {}. Apple apps are not listed.", count(&exists), count(&gone));
    Ok(())
}

fn big(cfg: &Config) {
    let started = Instant::now();
    info("Looking for big files");
    let mut all = big_files::find(cfg);
    info("");
    all.sort_by_key(|i| std::cmp::Reverse(i.size));
    for i in &all {
        println!("{:>7} {}  {} ({})", human(i.size), cfg.short(&i.path), i.reason, i.last);
    }
    let total = human(all.iter().map(|i| i.size).sum());
    println!("\n{} of {} MB or more, {total}. Change the size in Settings.", item(all.len()), cfg.settings.min_big_mb());
    println!("Search finished in {}.", duration_ui(started.elapsed()));
}

fn print_app(cfg: &Config, a: &AppEntry) {
    let when = match (a.opened.as_str(), a.leftover) {
        ("", _) => String::new(),
        (d, true) => format!("{}, changed {d}", a.id),
        (d, false) => format!("opened {d}"),
    };
    let size = if a.measured { human(a.total()) } else { a.estimated.map(|n| format!("~{}", human(n))).unwrap_or_else(|| "—".into()) };
    println!("{} {}  {}", color(&format!("{size:>7}"), BOLD), color(&a.name, BOLD), color(&when, DIM));
    if !a.leftover && !a.unverified {
        println!("         {:>7}  {}", human(a.size), cfg.short(&a.path));
    }
    for (p, u) in &a.data {
        println!("         {:>7}  {}", human(*u), cfg.short(p));
    }
    for (p, u, s) in &a.review {
        println!("         {:>7}  {}", human(*u), color(&format!("{} ({s}, not selected for you)", cfg.short(p)), YELLOW));
    }
    for (p, s) in &a.withheld {
        println!("            {}", color(&format!("kept  {} ({s})", cfg.short(p)), DIM));
    }
    for key in &a.registry {
        println!("            {}", color(&format!("registry  {key}"), DIM));
    }
    for i in a.content_root() {
        println!("         {:>7}  {}", human(i.size), color(&format!("{} ({}, see --root)", i.path, i.kind), YELLOW));
    }
    for s in a.warning() {
        println!("            {}", color(&s.to_string(), YELLOW));
    }
}


fn log(cfg: &Config) -> Result<(), String> {
    let all = history::read(cfg);
    if all.is_empty() {
        println!("No history yet.");
    }
    for t in all.iter().rev() {
        let (mark, code) = (t.action.mark(), [YELLOW, GREEN, RED, YELLOW, YELLOW, RED][t.action as usize]);
        println!("{} {}", color(&t.id, "36"), color(&t.title(), BOLD));
        println!("{}  {}", time(t.time), color(&format!("{mark}{}", human(t.size())), code));
        for b in &t.content {
            println!("  {} {:>7}  {}", color(mark, code), human(b.size), cfg.short(&b.path));
        }
        println!();
    }
    Ok(())
}

fn root(cfg: &Config) -> Result<(), String> {
    let outcome = removed_apps::root(cfg);
    println!("\nLOCATIONS THAT NEED ROOT (togok never runs sudo)\n");
    if outcome.is_empty() {
        println!("No app leftovers found.");
    }
    for r in &outcome {
        let u = if r.size() > 0 { format!("  {}", human(r.size())) } else { String::new() };
        println!("{}{u}", color(&r.name, BOLD));
        for i in &r.content {
            println!("  {}  {}", i.path, color(&i.kind.to_string(), DIM));
        }
        if let Some(c) = &r.note {
            println!("  {}", color(&c.to_string(), YELLOW));
        }
        if let Some(x) = leftovers::command(&r.content) {
            println!("  Command: {x}");
        }
        println!();
    }
    if outcome.iter().any(|r| leftovers::command(&r.content).is_some()) {
        println!("The mv commands move files to {}, so you can still put them back.", crate::channel::ROOT_DIR);
    }
    Ok(())
}

fn rule(cfg: &Config) -> Result<(), String> {
    println!("{}", color("Config of this computer", BOLD));
    let project = cfg.project.current();
    let exists = if cfg.file_config.exists() { "" } else { "  (none yet, create one with --init)" };
    println!("  file        {}{exists}", cfg.short(&cfg.file_config));
    for root in &project.dev_roots { println!("  dev_root    {}", cfg.short(root)); }
    for (title, d) in [("active", &project.active), ("protected", &project.protected)] {
        println!("  {title:<10}  {}", d.iter().map(|p| cfg.short(p)).collect::<Vec<_>>().join(", "));
    }
    if cfg.project.file().exists() {
        println!("  from the app  {}", cfg.short(cfg.project.file()));
    }
    println!("\n{}", color("Build folders, recognised by a marker in their parent folder", BOLD));
    for a in &cfg.rule.artifact {
        let evidence = if a.marker.is_empty() { format!("contains {}", a.content_required) } else { a.marker.join(", ") };
        println!("  {:<14}  {evidence}", a.name);
    }
    println!("\n{}", color("Fixed locations", BOLD));
    for l in &cfg.rule.location {
        println!("  {}  {:<8} {}", color(&format!("{:<7}", l.level.text()), color_level(l.level)), l.category.code(), l.path);
    }
    println!("\nTurn a rule off with 'disable' in the config. Add rules as .toml files in ~/{}/rules/", crate::channel::DATA_DIR);
    Ok(())
}

fn menu(cfg: &Config) -> Result<(), String> {
    needs_terminal()?;
    loop {
        println!(
            "\ntogok   free space: {}\n  1  Preview: list and summary, deletes nothing\n  2  Stash\n  3  Stash, including build folders of active projects\n  4  Locations that need root (explanation only)\n  5  Restore from the stash\n  6  Permanently delete the stash\n  7  Open the app window\n  8  History\n  0  Quit",
            human(disk(&cfg.home).1)
        );
        let args: &[&str] = match ask("Choose: ").as_str() {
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
                let mut cmd = crate::sys::command(exe);
                cmd.arg("--ui");
                cmd.spawn().map_err(|e| e.to_string())?;
                return Ok(());
            }
            _ => continue,
        };
        spawn(cfg, &parse(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())?)?;
    }
}
