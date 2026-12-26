//! togok: pembersih folder development dan cache macOS.
//!
//! Bawaannya hanya memindai. Item yang dibersihkan dipindah ke karantina dan bisa dipulihkan;
//! ruang disk baru kembali setelah isi karantina dihapus permanen.
pub mod apps;
pub mod big_files;
pub mod channel;
pub mod exclude;
pub mod git;
pub mod history;
pub mod impact;
pub mod language;
pub mod leftovers;
pub mod projects;
pub mod quarantine;
pub mod removed_apps;
pub mod rules;
pub mod running;
pub mod safety;
pub mod scan;
pub mod settings;
pub mod state;
pub mod terminal;
pub mod trash;
pub mod ui;
pub mod update;
pub mod util;
