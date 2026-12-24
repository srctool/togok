# Togok

Finds and removes what you no longer need on a Mac used for development: build output of old
projects, tool caches, Xcode and Android leftovers, and data of apps you no longer have.

Open `Togok.app`, or use the terminal:

```bash
./togok.sh --preview
```

## How it works

1. **Scan** only reads the disk.
2. **Stash** moves the items you chose to `~/.togok/karantina`, like `git stash`. Disk space is not freed yet, and everything can be restored.
3. **Delete** removes stashed items from the disk and frees the space. It always asks first, and there is no way back.

Every step is recorded in **History** (`--log`), like commits: an id, a title, and the full list of paths.
`~` is stashed, `+` is restored, `-` is deleted. The file is `~/.togok/history.jsonl`. **Clear** removes the records only;
everything in the stash can still be restored.

Items marked *safe* are rebuilt automatically and are selected for you. Items that *need review* are
never selected for you. Old projects with uncommitted, unpushed, or git-ignored local files are marked in red:
you can still choose them, but after a permanent delete there is no other copy.

**Apps > Installed** lists every app with its data. Uninstall moves the app to the stash together with its caches, logs,
crash reports, settings, and containers, so you can still undo it. Then it checks again and shows what is still there and
why: data that another app or a terminal command also uses, data locked by macOS, or files that need root.
Apps owned by root have to go to the Trash in Finder first; then *Stash data* takes the rest.
Extra data folders per app are listed in `rules/aplikasi.toml`.

**Apps > Removed** lists apps that are gone but left data behind. It compares the installed apps with the bundle IDs in
`~/Library` and with the macOS install history. A folder with a plain name, such as `LibreOffice`, is listed when there is
proof that an app made it: it looks like an Electron app, or its name is under `nama_aplikasi` in `rules/alat.toml`.
Other unknown folders of 5 MB or more are on **App leftovers**, for you to judge. When in doubt, for example when the same vendor still has an app here, the
data is not listed. Nothing is selected for you, and data that changed in the last 14 days is not part of *Select all*.
Names that are not apps, such as shared libraries, are listed under `bukan_sisa` in `rules/alat.toml`.

**Developer** groups build folders, package caches, and SDKs by project type (Flutter, Android, JavaScript, ...).
The type comes from `jenis` in the rule files. Build output of active projects is listed but never selected for you;
their dependencies, such as `node_modules`, are only listed. **Logs and junk** covers app logs and web caches, and
skips apps that are open.

**Big files** lists every file of 1024 MB or more in your home folder; change the size in Settings. Only your own files can
be stashed. App data, files in active projects, and files tracked by git are listed so you know about them. Debug
symbols (`.dSYM`), Xcode archives, and virtual machines count as one item. Libraries such as Photos are skipped, and so are
build folders, which are on the Developer page together with the APKs, dSYMs, and `libflutter.so` inside them.

**Trash** shows what you moved to the Trash in Finder, and **Empty** deletes exactly the items you see. macOS does not let
apps read the Trash, so Togok asks Finder. Allow that once when macOS asks.

**Settings > Exclude** holds folders and files that Togok leaves alone: they are not scanned, stashed, or uninstalled, and
the scan shows them as *ignored*. You can also point at an item in any list and choose **Exclude**, then **Undo** or
**Include** to take it back. The list is `~/.togok/exclude`, one path per line.

Togok never runs `sudo`. *Needs root* explains what is left in system folders, and the terminal icon copies the command for
you to run. It moves the files to `/Users/Shared/togok-root`, so you can still take them back.

## Commands

| Command | What it does |
|---|---|
| `--ui` | open the app window |
| `--preview` | list and summary, changes nothing |
| `--scan` | find candidates; `--json` for JSON |
| `--clean` | choose candidates and stash them |
| `--restore` | put stashed items back |
| `--delete` | permanently delete the stash |
| `--log` | history |
| `--apps` | installed apps, and data of removed ones, changes nothing |
| `--big` | big files in your home folder, changes nothing |
| `--root` | app leftovers that need root |
| `--rules` | show the active rules |
| `--init` | create a first config |

`--scan` and `--clean` also take `--category`, `--min-size`, and `--include-active`.

## Install

Build it from source. This needs Rust 1.99 or later and the Xcode command line tools.

```bash
./buat-app.sh
```

```bash
./togok.sh --init
```

Then list the projects you still work on under `aktif` in `~/.togok/config.toml`.

A `Togok.app` that was downloaded instead of built on the same Mac is blocked the first time, because it is not signed with an
Apple Developer ID. Open it once, then choose **Open Anyway** in System Settings > Privacy & Security.

## Rules

General rules are in `rules/*.toml` and are built into the app. Rules for one computer go in
`~/.togok/config.toml` or `~/.togok/rules/*.toml`, in the same format:

```toml
[[lokasi]]                    # a fixed location
path = "~/.cache/some-tool"
level = "aman"                # aman = safe, tinjau = needs review
alasan = "some-tool cache"

[[artefak]]                   # a build folder inside projects
nama = "out"
jenis = "SomeTool"             # group on the Developer page
penanda = ["some-tool.json"]  # must exist next to it
```

Rules only decide what is offered. Folders with keys, settings, or personal data are blocked in
`src/aman.rs`, so a mistake in a rule cannot open them.

## Development

```bash
cargo test
```

The tests use a temporary home folder. `src/aman.rs` holds the safety checks, `src/pindai.rs` the scanner,
`src/karantina.rs` moving, restoring, and deleting, `src/aplikasi.rs` installed apps, `src/bekas.rs` removed apps,
`src/besar.rs` big files, `src/sampah.rs` the Trash, `src/kecuali.rs` the Exclude list, `src/setelan.rs` the settings,
`src/riwayat.rs` the history, and `src/pusat.rs` the state shared with the window. The window (GPUI) is in `src/ui/`, with
one file per page in `src/ui/halaman/`.
