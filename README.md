<div align="center">

<img src="docs/images/icon.png" width="96" alt="">

# Togok

**Clean up your development machine.**

Find build folders, caches, and large files. Review each path and move your selection to Stash.<br>
Restore what you need, then delete the rest to free space.

<img src="docs/images/overview.png" width="800" alt="Overview page: 30.0 GB selected in 10 items, grouped into Developer, Caches, Logs and junk, App leftovers, and Old projects">

<small>Screenshots use sample projects and sizes.</small>

</div>

[Product guide, privacy, permissions, and recovery](docs/index.html)

## How it works

1. **Scan** only reads the disk.
2. **Stash** moves what you chose to `~/.togok/stash`, like `git stash`. Disk space is not freed yet, and everything can be restored.
3. **Delete** removes stashed items from the disk and frees the space. It always asks first, and there is no way back.

The welcome screen shows the project location Togok detected. Use **Add Folders…** to select one or more parent folders in Finder. You can repeat this for folders on other disks. **Start scan** begins the first scan. **Skip** opens the app without scanning. After that, Togok scans each time it opens.

The first completed scan shows the number and size of items available for review, folders blocked by macOS,
and projects covered by Active or Protected rules. The size is an estimate of what you can review, not space
already freed. Once you dismiss this summary, it stays closed for that profile.

Manage **Project locations** on the welcome screen or in **Settings**. To replace a location, add the new folder and choose **Remove** next to the old one. This only changes the scan list. Files stay in place. **Reset** in Settings returns to the folder in `config.toml` or the automatically detected location.

Togok saves locations in the current profile’s `projects.json` and keeps reading older single-folder settings. It leaves `config.toml` intact. Changing the list after a completed scan clears the old results and starts a new scan.

Choose **Manage Projects…** on the welcome screen or in **Settings**. Togok lists the folders directly under each project location. For a nested project, use **Add Folder…** and choose its directory in Finder.

- **Default** follows the parent folder and your configuration. Safe build output can be selected automatically after you save.
- **Pin Active** protects the project and lets you review its build output manually. Pinned projects appear first when you reopen the list. Choose **Default** and save to unpin.
- **Protected** keeps the project and its build output out of cleanup.

**Find Active** checks local Git commits across branches and modification dates of recognized source files and
manifests from the last 30 days. It skips known build and dependency folders, excluded folders, and projects
already marked active or protected. A checkout can change file dates. Review the dates and pin only the projects
you want to keep active. Suggestions never change your selections, and pins never expire.

**Save** applies your choices. **Cancel** or Escape discards the edits. Rules from `config.toml` still apply. After a completed scan, saving changes refreshes the results.

Items marked *safe* are rebuilt automatically and are selected for you. Items that *need review* are never selected for you.

### Selecting items

Click a checkbox or **⌘-click** a selectable row to toggle it. **Shift-click** selects a range in the current display order. **⌘-Shift-click** adds a range to the existing selection. Developer group ranges select only safe items. Open a group to review individual items.

In **Big files** and **Apps → Removed**, a filter keeps hidden selections. The footer and Stash action use only matching items. Clear the filter to see the full selection again. In **Stash**, search limits Restore and Delete to matching items. A range skips collapsed groups. Previously checked items in those groups still count toward Restore and Delete.

### Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| **⌘1** to **⌘8** | Overview through Needs root |
| **⌘9** | Settings |
| **⌘0** | Storage Explorer |
| **Space** | Quick Look in Explorer, Big files, or Stash |
| **⌘,** | Settings |
| **⌘R** | Scan again |
| **⌘F** | Search Big files, Apps, Stash, or History |
| **⌘A** | Select everything that is safe to select at once |
| **⌘Return** | Show the focused row in Finder |
| **⌘Z** | Undo the last Exclude, while its message is shown |
| **Esc** | Go back, close a dialog, or clear the search |

**⌘A** adds safe items, recommended leftovers in **Apps → Removed**, or all matching items in **Stash**. It never selects items that need review, so in **Big files** you select them yourself.

## Install

Togok runs on macOS 12 or later, on Apple silicon and Intel. A Windows build is available from source.

1. Download the universal DMG or ZIP from [Releases](https://github.com/srctool/togok/releases/latest). Open the DMG or extract the ZIP.
2. Copy `Togok.app` to Applications. Eject the disk image if you used one, then open the copy in Applications.
3. Check your project locations, choose **Manage Projects…**, and choose **Pin Active** for the projects you still work on. Save your choices, then choose **Start scan**.

> [!NOTE]
> Current packages are ad-hoc signed. They have no Developer ID or Apple notarization. The checksum can
> detect a damaged download, but it does not establish the publisher’s identity. macOS may block opening
> the app. Only if you trust the source, try opening it once and look for **Open Anyway** under System Settings
> → Privacy & Security. See [Apple’s guide to opening apps](https://support.apple.com/en-us/102445).
> Stop if macOS reports malware or a damaged app.

### Updates

Your version is in **Settings**. Togok looks for a new one on GitHub Releases when it opens and once a
day. When there is one, it is announced in the same place and in the sidebar, and both lead to Settings:

1. **Download** fetches the new version and checks its checksum, its signature, and that it starts on your Mac.
2. **Install** replaces the app in one step and restarts Togok. If a check fails, the installed version stays as it is.

The updater contacts GitHub without sending scan results or project paths. To look only when you choose **Check now**, turn off
**Check for updates automatically** in Settings. macOS may ask again for access to your folders after an update.

### Build from source

On macOS you need Rust 1.99 or later and the Xcode command line tools. An app that you build yourself is not blocked.

On Windows you need Rust 1.99 or later and the MSVC C++ build tools. Then:

```bash
git clone https://github.com/srctool/togok.git
cd togok
cargo build --release
./target/release/togok.exe --init
./target/release/togok.exe
```

```bash
git clone https://github.com/srctool/togok.git
cd togok
./build-app.sh
./togok.sh --init
open "Togok Dev.app"
```

### Local and release builds

| | Local development | GitHub release |
|---|---|---|
| App | `Togok Dev.app` (purple) | `Togok.app` (blue) |
| macOS identifier | `local.togok.dev` | `local.togok` |
| Data | `~/.togok-dev/` | `~/.togok/` |
| Manually moved system files | `/Users/Shared/togok-dev-root` | `/Users/Shared/togok-root` |
| GitHub updates | Off | Available in Settings |

`./build-app.sh`, `Togok.command`, `./togok.sh` and ordinary Cargo builds (including `--release`) use the development profile.
Run `./togok.sh --version` to check the profile. Each profile has its own config, rules, exclusions, settings, history and Stash.
Existing data from older builds stays with the release profile. Configure active projects separately for development.

**Both builds operate on the same Mac.** Files, apps and Finder Trash are shared. Restore items with the build that stashed them.
For tests, use a disposable home with sample files. macOS may request permission for each app separately.

`./scripts/package-macos.sh` enables the `production` feature, builds in a temporary staging folder, and writes a DMG and updater ZIP to `dist/`.
It tests the mounted image in a temporary directory and leaves installed copies alone.
See [macOS release verification](docs/rilis-macos.md) for package tests, signing options and remaining checks.
Only enable that feature when deliberately testing the release profile.

Keep the last known working download until the updated app starts. If an update fails before the swap,
open the original app and retry. If a new version fails to launch after installation, quit Togok and
replace only `Togok.app` with the previous copy. Keep `~/.togok` intact and check Stash before deleting anything.

## What it finds

### Developer

Togok scans all selected locations. If you select both `~/Projects` and `~/Projects/client`, each project is counted once. Removing `~/Projects` from the list keeps `~/Projects/client` selected. Projects with the same name in different locations have separate rows with their paths.

**By Technology** groups build folders, caches, and SDKs by toolchain. **By Project** groups local build folders
and dependencies by the nearest Git repository or active project. Without either, Togok checks for project markers
such as Cargo.toml, then falls back to the first folder under the outermost selected location. **Shared caches & SDKs** appear once, separately from projects. Switching views keeps
your selections. Open a group to review or stash only its selected items.

Open a project to see the sizes of build output and dependencies. **Scanned folders** covers the artifact
folders in the results, including protected dependencies and folders in use. **Available** counts only items
eligible for cleanup. **Last change** uses the newest file modification seen in the project, including build
output and dependencies. A rebuild or package install can change this date.

**Reinstall dependencies** shows suggested commands, their working directories and the files that informed
the suggestion. In a monorepo, packages using the same command and workspace lockfile share one row.
For example, a package under `apps/web` can use the root `pnpm-lock.yaml`. A nearer lockfile takes
precedence. Togok stops at the Git repository or the configured project location.

**Copy command** copies a `cd` to the working directory followed by the command. Togok never runs it.
Review it before pasting into Terminal. Package managers can run project scripts, and `npm ci` replaces
existing `node_modules`. If a JavaScript project has no lockfile, check the suggested package manager and
versions. Conflicting package managers prompt a review. **Check again** refreshes the suggestions.

Project details check Git in the background. If the project is a folder inside a larger repository, the checks cover
the whole repository. **Check again** refreshes the warnings after you commit or push.
Togok compares local branches, and commits made without a branch, with locally known remote branches. It does not contact the remote to verify
your backup. Warnings are informational. Use **Manage Projects → Protected** to keep the entire project.

- Build output of active projects is listed but never selected for you.
- Dependencies of active projects, such as `node_modules`, are only listed.

Use **Commit…** next to the Git warnings to review changes across the entire repository.
If you already staged changes, only those changes go into the commit, including partial edits.
Otherwise, tracked changes are selected by default. Select any new files you want to include.
Enter a commit message and confirm.

**Commit** saves locally. The dropdown also offers **Commit & Push** and **Commit, Sync & Push**.
Check the destination branch before confirming. A push includes earlier unpushed commits on that branch.
Togok requires a single push URL matching the fetch URL and never force pushes.

Sync fetches and merges the remote branch before pushing. If tracked edits remain, Togok stops before
merging. If a merge conflicts, Togok lists the files so you can keep yours or use the remote for each
one, then continue and push. **Abort Sync** returns to the state before the sync with your local commit
and uncommitted changes kept. If Togok closes mid-conflict, opening the project again offers to
continue or abort. When the remote changes again before pushing, Togok syncs again instead of force
pushing. If sync or push fails, Togok keeps the local commit and shows what to do next.

<img src="docs/images/developer.png" width="800" alt="Developer page: Android, Xcode and Swift, Flutter, JavaScript, Rust, Python, and Go, each with its size">

### Caches

- **Browsers**: Chrome, Safari, Firefox, Edge, Brave, and Arc. Only the cache: history, passwords, cookies, and sign-ins
  are in other folders, which Togok does not offer.
- **Other installed apps**: their folders in `~/Library/Caches`, with the name of the app. These need your review.
- **CapCut**: its cache only. The folder with your projects is blocked in the code.
- **Tools**: Homebrew, package managers, editors, and AI models.

Pages that sites and apps keep for offline use are listed too, but never selected for you.

An item that belongs to an open app is listed under **In use, quit the app first**. It cannot be selected and is not part
of the total. Quit the app and come back to Togok, and it can be selected again.

macOS keeps some folders closed, such as those of Safari. Togok lists them as **Blocked by macOS** instead of hiding them.
To include them, choose **Allow...** or go to **Settings → macOS permissions → Full Disk Access**.
Enable the build you’re using (Togok or Togok Dev). Togok scans again when you return. Reopen it if macOS asks.
The status in Settings reflects what the scan could read. You can continue with limited access.

### Apps

**Installed** shows the app list before looking up related files or measuring disk usage. Windows uses desktop
uninstall registrations first, then checks direct children of the program folders for portable apps. macOS uses
`.app` bundles and Linux reads XDG `.desktop` entries. Search includes version and publisher when available.
An `≈` size is an installer estimate, not measured space. Icons load for visible rows; up to four workers measure
apps in the background, prioritizing the expanded app and visible rows. **Removed** reuses the same scan.

On Windows, a unique uninstall registration can be removed even when the folder is nested or on another drive.
Missing or shared installation locations and vendor containers stay read-only. Use Windows Settings
for these apps. Togok rechecks ownership before moving files or registry entries; a matching name alone is not
enough to remove a registry key. Use **Refresh** to rebuild the list and icon cache after external changes.

For diagnostics, set `TOGOK_APPS_TIMING=1` and run `cargo run --locked --release -- --apps` (omit `--release`
for debug). Timings on stderr separate initial discovery from enrichment, Removed and sizing. Shortcut parsing
is part of enrichment. The CLI prints the report after sizing; the GUI displays the list earlier.

**Uninstall** moves the app to the stash together with its caches, logs, crash
reports, settings, and containers. On Windows it also takes AppData and ProgramData folders named after the app, Start
Menu, Desktop, taskbar, and Recent shortcuts that open the app, and the matching uninstall, App Paths, and startup
registry entries, so Windows Search and Apps no longer list it. Those registry entries are saved in the stash and come
back if you restore the app. **Clean data** only
moves the caches and logs, so the app and its settings stay. Before you uninstall, the app's bundle ID is recorded and
its related files are grouped by kind, such as caches, logs, preferences, Application Support, containers, Launch
Agents, AppData, shortcuts, and registry, each with its path, size, why it matches, and the total that would move. Anything that
only matches by name outside the usual app-data folders, a shared Group Container, or data that may hold your documents
is listed under **Needs review** and never selected for you; data another installed app also claims is held back. Then
it checks again and shows what is still there and why. Apps on another drive are copied into the stash, then
removed from the original location. On Windows, apps in Program Files need administrator rights:
Togok offers **Continue as Administrator**, asks for permission, and keeps the current window open while the
uninstall finishes. After that move, the stashed copy is handed back to your user account so you can restore
or delete it without staying elevated. If a stashed item still needs administrator rights, Restore and Delete
ask the same way. If you cancel the Windows prompt, Togok stays open. On macOS, apps owned by root
have to go to the Trash in Finder first. On Linux, remove a root-owned app with
your package manager or Files. **Stash data** then takes the rest.

**Show in Finder** opens the place of an app, or the largest folder that a removed app left behind.

**Removed** lists apps that are gone but left data behind. On Windows that includes leftover shortcuts, AppData, and
uninstall registry entries from an earlier uninstall.

- It compares the installed apps with the bundle IDs in `~/Library` and with the macOS install history.
- A folder with a plain name, such as `LibreOffice`, is listed only when there is proof that an app made it.
- When in doubt, for example when the same vendor still has an app here, the data is not listed.
- Nothing is selected for you, and data that changed in the last 14 days is not part of *Select recommended*.
- What an app left in system folders is part of the same row, marked *needs root*.

<img src="docs/images/apps.png" width="800" alt="Apps page, Removed tab: seven removed apps with the data they left behind, two of them selected">

### Big files

Every file of 1024 MB or more in your home folder. You can change the size in Settings.

- Your own files can be stashed one by one.
- A file inside a folder that the scan already offers, such as the Gradle cache, is shown as that folder.
- Other app data, files in active projects, and files tracked by git are listed, but cannot be selected.
- Debug symbols (`.dSYM`), Xcode archives, and virtual machines count as one item.

<img src="docs/images/big-files.png" width="800" alt="Big files page: five files that need review, with a disk image selected">

### And also

- **Logs and junk**: app logs and web caches. Those of open apps cannot be selected until you quit the app.
- **App leftovers**: unknown folders of 5 MB or more, for you to judge.
- **Old projects**: whole project folders you no longer work on. Warnings cover uncommitted changes, unpushed
  commits, Git stashes, ignored local data, missing remotes, and failed checks. They include nested repositories.
  A project folder that contains an active or protected project is listed with that reason and cannot be selected.
  Stash retains the scan warnings and shows them before permanent deletion.
- **Finder Trash**: what you moved to the Trash in Finder. **Empty Trash…** deletes exactly the items you see. If direct access fails,
  Togok asks Finder for the list. If you deny Automation access, Finder Trash stays unavailable. Open **System Settings**
  from the Trash page to enable Finder under your build. Returning refreshes the list without deleting anything.

## Storage changes

After two Overview scans, choose **History → Compare Scans**. Use **Earlier** or **Later** to choose
a different pair. Togok compares scans with matching project locations, rules, exclusions, and recorded
access restrictions. Each section lists up to ten increases. A newly detected folder starts at zero.
These figures describe detected items. Project build output can also appear in a category total.

**Settings → Scan History** stores the last 10 completed scan summaries by default. Choose 2, 10, 30,
or Off. Summaries contain paths, timestamps, and sizes in the current profile’s local
`measurements.json`. **Clear Scans** removes saved summaries. The next scan starts a new series.
Choose Off to clear them and prevent future recording. Stash and action History are independent.

**Show in Menu Bar** and **Low Space Reminder** both start off. While either is on, the app checks
free space on the home volume once a minute. This check does not scan folders. The optional menu
shows free space, Stash size, and the last scan with shortcuts to results. Choose 5, 10, or 20 GB
for a low-space warning in the sidebar and, if enabled, the menu. Neither option runs after quitting.

## Storage Explorer

Open **Explorer** with **⌘0**, then select a local volume to measure its folders. Select a chart segment or
a row, then use **Open Folder** or double-click a folder. Use a breadcrumb, **Back**, or **Esc** to return.
**Space** opens Quick Look for the current item in Explorer, Big files, and Stash.

Logical size counts file lengths. On-disk size uses allocated blocks, counting each hard-linked file once
per item. The chart counts each file once across the folder and groups shared blocks in gray.
Estimated reclaimable space excludes files linked outside the selected item. APFS clones and snapshots
may retain additional blocks. Partial results omit unreadable paths and other mounted volumes.
Explorer never follows symbolic links or moves files.

## Undo and history

Everything you stash stays in **Stash** until you restore or delete it, one item at a time or all together.
Select the items first, or use **Select all**. With nothing selected, both bulk actions are disabled.

Use **⌘F** to search by original path, Stash path, or category. **Preview** opens Quick Look.
Each session shows its age and total size. Clear the search to use **Restore Session**.
Review the destinations, then choose **Skip** to leave conflicts in Stash, **Keep Both** to rename
the restored copy, or **Choose Folder** to send the entire selection to another folder on the same volume.
History records the actual destination. Existing items are never overwritten.

In Settings, **Stash Reminder** can show the estimated size of older items in Overview after 7, 30, or 90 days.
The reminder starts off. Deletion always requires confirmation.

<img src="docs/images/stash.png" width="800" alt="Stash page: six items across two sessions, with two selected and Restore Session available">

In **History**, press **⌘F** to search by name, path, category, or full entry ID. Choose an action to narrow the list.
For example, select **Restore** and search for `~/Development/kopi` to find files restored from that project,
even if you sent them to another folder. Open an entry to see the matching items first, followed by the other
items in that action. The size covers the whole entry. **Back** keeps your search and action filter.

In the details, `~` means stashed, `+` means restored, and `-` means deleted.
If a version is still in Stash, **Show in Stash** opens that group and highlights the exact item.
The action does not select, restore, or change other selections. If the item was restored to another
folder, the details show that final destination. Older records without a session stay **Unconfirmed**
when more than one version of the same path was saved.
Reset the filters to show **Clear History…**. Confirming removes all action records. Files in Stash and
saved scans stay available.

<img src="docs/images/history.png" width="800" alt="History page: stash, restore, and delete steps with an id, title, time, and size">

## Safety

- Folders with keys, settings, or personal data are blocked in the code, so a mistake in a rule cannot open them.
- What an open app uses is not moved. Togok checks this again right before it moves anything.
- Active projects are protected. Only their build folders are offered, and you have to choose them yourself.
- A protected folder inside an active project is never touched, not even its build folders.
- **Settings > Exclude** holds folders and files that Togok leaves alone. You can also point at an item in any list and
  choose **Exclude**. The list is `~/.togok/exclude`, one path per line.
- Togok never runs `sudo`. **Needs root** explains what is left in system folders, and its terminal icon copies the command
  for you to run. It moves the files to the same path under `/Users/Shared/togok-root`, so you can still take them back.

## Terminal

The same scan works without the window. `togok.sh` is in the source folder; it targets Togok Dev. For the GitHub release, use
`/Applications/Togok.app/Contents/MacOS/togok` instead.

```bash
./togok.sh --preview
```

| Command | What it does |
|---|---|
| `--version` | show version, bundle ID and data folder |
| `--ui` | open the app window; on Windows this does not open a terminal |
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

## Rules

What Togok looks for is written in `rules/*.toml` and built into the app. Rules for one computer go in
`~/.togok/config.toml` or `~/.togok/rules/*.toml`, in the same format:

```toml
[[location]]                  # a fixed location
path = "~/.cache/some-tool"
level = "safe"                # safe, or review
reason = "some-tool cache"
impact = ["download"]         # optional: rebuild, download, or data-loss; shown before anything is moved
unchanged_days = 30           # optional: only if nothing in it changed for 30 days
processes = ["Some Tool.app/"] # optional: not while a program with this in its command is running

[[artifact]]                  # a build folder inside projects
name = "out"
group = "SomeTool"            # group on the Developer page
markers = ["some-tool.json"]  # one of these must exist next to it
dependency = false            # true groups this folder with dependencies in project details
```

`impact` is what moving it costs: `rebuild` (the next build starts from scratch), `download` (fetched from the
internet again, and the total size is a large download), or `data-loss` (may be the only copy). If an artifact
leaves `impact` out, Togok assumes `rebuild` for build output and `download` for dependencies.

| File | What it holds |
|---|---|
| `rules/apps.toml` | extra data folders per app |
| `rules/app-caches.toml` | caches of browsers and other installed apps |
| `rules/junk.toml` | logs and web caches inside app data |
| `rules/tools.toml` | `app_names`: app folders with a plain name; `not_apps`: names that are not apps |
| `rules/files.toml` | file types and packages for Big files |
| other files | caches and build folders per language or tool |

Rules only decide what is offered. The safety checks in `src/safety.rs` always have the last word.

## Development

```bash
cargo test
```

The tests use a temporary home folder and never touch your files.

| Path | What it does |
|---|---|
| `src/safety.rs` | safety checks before anything is moved |
| `src/running.rs` | which programs are open, and the files they use |
| `src/rules.rs` | the rules and the config |
| `src/projects.rs` | project locations and active and protected projects: `config.toml` combined with `projects.json` |
| `src/scan.rs`, `src/big_files.rs` | the scanner and big files |
| `src/apps.rs`, `src/removed_apps.rs`, `src/leftovers.rs` | installed apps, removed apps, and what they left behind |
| `src/quarantine.rs`, `src/history.rs` | stash, restore, delete, and the history |
| `src/trash.rs`, `src/exclude.rs`, `src/settings.rs` | Trash, Exclude, and settings |
| `src/terminal.rs` | the terminal commands |
| `src/update.rs` | finds, checks, and installs new versions of Togok |
| `src/state.rs` | the state shared with the window |
| `src/ui/` | the window (GPUI), one file per page in `src/ui/pages/` |

The screenshots show sample data in the production interface.

### Release a new version

GitHub Actions runs the tests on every push to `main`. A version tag also builds the app and publishes it under Releases:

1. Change `version` in `Cargo.toml`, and run `cargo check` so that `Cargo.lock` follows.
2. Commit both files, then push the commit and a tag with the same version:

```bash
git tag v0.1.0
git push origin main v0.1.0
```

The macOS test and build jobs use the Intel pool by default and still produce a universal binary.
Set the repository Actions variable `TOGOK_MACOS_RUNNER` to `macos-26` to use the Arm pool instead.
Before publishing, two additional jobs test the same package on Apple silicon and Intel, regardless of the build runner.
If a tag already has an empty GitHub release, the publish job uploads the verified files without replacing release notes or existing assets.

The release stops if the tag and `Cargo.toml` differ, or if a test fails. A version such as `0.1.0-beta.1` becomes a
pre-release, which installed copies do not offer as an update. To try the build without publishing, run the **Release** workflow by hand from the Actions tab.

## License

Togok is licensed under the [GNU General Public License v3](LICENSE).
The About page in the app shows the same license.
