
use super::*;


pub(super) struct Cluster {
    pub(super) name: &'static str,
    pub(super) desc: &'static str,
    pub(super) color: u32,
}

impl Cluster {
    pub(super) fn title(&self) -> Text {
        Text::key(self.name, vec![])
    }
}

pub(super) const N: usize = 5;
pub(super) const DEVELOPER: usize = 0;
pub(super) const CLUSTER: [Cluster; N] = [
    Cluster { name: "Developer", desc: "Build folders, package caches, and SDKs", color: 0x4c8dff },
    Cluster { name: "Caches", desc: "Browsers, other apps, Homebrew, and AI models", color: 0x2bb8a8 },
    Cluster { name: "Logs and junk", desc: "App logs and web caches", color: 0x9b7bff },
    Cluster { name: "App leftovers", desc: "Data from apps you no longer have", color: 0xf2994a },
    Cluster { name: "Old projects", desc: "Whole project folders you no longer work on", color: 0xe667a6 },
];


#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum JunkFilter {
    #[default]
    All,
    Dev,
    System,
    Apps,
    Bloat,
}

impl JunkFilter {
    pub(super) const ALL: [JunkFilter; 5] = [Self::All, Self::Dev, Self::System, Self::Apps, Self::Bloat];

    pub(super) fn title(self) -> Text {
        match self {
            Self::All => t!("All"),
            Self::Dev => t!("Dev junk"),
            Self::System => t!("System and cache"),
            Self::Apps => t!("Browser and apps"),
            Self::Bloat => t!("Storage bloat"),
        }
    }

    pub(super) fn shows(self, group: usize) -> bool {
        match self {
            Self::All => true,
            Self::Dev => group == DEVELOPER || group == 4,
            Self::System => group == 2,
            Self::Apps => group == 1 || group == 3,
            Self::Bloat => false,
        }
    }
}

pub(super) fn cluster(i: &Item) -> Option<usize> {
    match i.category {
        Category::Note | Category::App | Category::Big => None,
        Category::Junk | Category::System => Some(2),
        Category::Leftover => Some(3),
        Category::Project => Some(4),
        _ if i.kind.is_empty() => Some(1),
        _ => Some(DEVELOPER),
    }
}


pub(super) const MENU: [(Screen, &str, &str); 10] = [
    (Screen::Main, "overview", "Overview"),
    (Screen::Developer, "developer", "Developer"),
    (Screen::AppEntry, "apps", "Apps"),
    (Screen::Big, "bigfiles", "Big files"),
    (Screen::Quarantine, "stash", "Stash"),
    (Screen::Trash, "trash", "Finder Trash"),
    (Screen::History, "history", "History"),
    (Screen::Root, "root", "Needs root"),
    (Screen::Settings, "settings", "Settings"),
    (Screen::Explorer, "explorer", "Explorer"),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Screen {
    Main,
    Developer,
    
    Kind(usize),
    Detail(usize),
    Info,
    Big,
    Quarantine,
    Trash,
    Root,
    History,
    AppEntry,
    Settings,
    Explorer,
    Changes,
    About,
    
    Operation(usize),
}

impl Screen {
    pub(super) fn parent(self) -> Screen {
        match self {
            Screen::Detail(_) | Screen::Info => Screen::Main,
            Screen::Kind(_) => Screen::Developer,
            Screen::About => Screen::Settings,
            Screen::Operation(_) | Screen::Changes => Screen::History,
            l => l,
        }
    }

    pub(super) fn number(self) -> usize {
        match self {
            Screen::Main => 0,
            Screen::Info => 1,
            Screen::Quarantine => 2,
            Screen::Root => 3,
            Screen::History => 4,
            Screen::AppEntry => 5,
            Screen::Developer => 6,
            Screen::Settings => 7,
            Screen::Trash => 8,
            Screen::Big => 9,
            Screen::Explorer => 15,
            Screen::Changes => 16,
            Screen::About => 17,
            Screen::Detail(g) => 10 + g,
            Screen::Kind(j) => 20 + 2 * j,
            Screen::Operation(n) => 21 + 2 * n,
        }
    }
}
