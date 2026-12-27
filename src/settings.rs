

use crate::language::Text;
use crate::t;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};


pub const SELECTION_MB: [u64; 6] = [100, 250, 500, 1024, 2048, 5120];

const TRACE: [&str; 4] = ["history.jsonl", "stash", "karantina", "exclude"];

const SMALLEST_MB: u64 = 50;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Content {
    big_file_mb: u64,
    check_updates: bool,
    welcome_done: bool,
    first_scan_pending: bool,
    stash_reminder_days: Option<u16>,
    measurement_limit: usize,
    menu_bar: bool,
    low_space_gb: u64,
}

impl Default for Content {
    fn default() -> Self {
        
        Self {
            big_file_mb: 1024, check_updates: true, welcome_done: true, first_scan_pending: false,
            stash_reminder_days: None, measurement_limit: 10, menu_bar: false, low_space_gb: 0,
        }
    }
}

pub struct Settings {
    file: PathBuf,
    content: Mutex<Content>,
}

impl Settings {
    pub fn load(home: &Path) -> Result<Self, String> {
        let folder = home.join(crate::channel::DATA_DIR);
        let file = folder.join("settings.json");
        let wrong = |e: &dyn std::fmt::Display| format!("{}: {e}", file.display());
        let content = match fs::read(&file) {
            Ok(b) => serde_json::from_slice(&b).map_err(|e| wrong(&e))?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let old = TRACE.iter().any(|x| folder.join(x).exists());
                Content { welcome_done: old, first_scan_pending: !old, ..Content::default() }
            }
            Err(e) => return Err(wrong(&e)),
        };
        Ok(Self { content: Mutex::new(content), file })
    }

    fn view(&self) -> MutexGuard<'_, Content> {
        self.content.lock().unwrap_or_else(|e| e.into_inner())
    }

    
    pub fn min_big_mb(&self) -> u64 {
        self.view().big_file_mb.max(SMALLEST_MB)
    }

    pub fn set_min_big(&self, mb: u64) -> Result<(), Text> {
        self.change(|i| i.big_file_mb = mb.max(SMALLEST_MB))
    }

    
    pub fn low_space_gb(&self) -> u64 { self.view().low_space_gb }

    pub fn set_low_space_gb(&self, limit: u64) -> Result<(), Text> {
        self.change(|s| s.low_space_gb = limit)
    }

    pub fn menu_bar(&self) -> bool { self.view().menu_bar }

    pub fn set_menu_bar(&self, on: bool) -> Result<(), Text> {
        self.change(|s| s.menu_bar = on)
    }

    pub fn measurement_limit(&self) -> usize {
        self.view().measurement_limit.min(30)
    }

    pub fn set_measurement_limit(&self, keep: usize) -> Result<(), Text> {
        self.change(|s| s.measurement_limit = keep.min(30))
    }

    pub fn stash_reminder_days(&self) -> Option<u16> {
        self.view().stash_reminder_days.filter(|n| *n > 0)
    }

    pub fn set_stash_reminder_days(&self, days: Option<u16>) -> Result<(), Text> {
        self.change(|s| s.stash_reminder_days = days)
    }

    pub fn check_automatic(&self) -> bool {
        self.view().check_updates
    }

    pub fn set_check_automatic(&self, on: bool) -> Result<(), Text> {
        self.change(|i| i.check_updates = on)
    }

    
    pub fn needs_welcome(&self) -> bool {
        !self.view().welcome_done
    }

    pub fn welcome_done(&self) -> Result<(), Text> {
        self.change(|i| i.welcome_done = true)
    }

    pub fn needs_summary(&self) -> bool {
        self.view().first_scan_pending
    }

    pub fn summary_done(&self) -> Result<(), Text> {
        self.change(|i| i.first_scan_pending = false)
    }

    
    fn change(&self, f: impl FnOnce(&mut Content)) -> Result<(), Text> {
        let mut current = self.view();
        let mut new = current.clone();
        f(&mut new);
        self.save(&new).map_err(|e| t!("could not save the setting: {0}", e.to_string()))?;
        *current = new;
        Ok(())
    }

    fn save(&self, content: &Content) -> io::Result<()> {
        if let Some(folder) = self.file.parent() {
            fs::create_dir_all(folder)?;
        }
        let tmp = self.file.with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(content)?)?;
        fs::rename(tmp, &self.file)
    }
}
