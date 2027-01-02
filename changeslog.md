# Changes log

Catatan perubahan Togok. Setiap perubahan mencantumkan apa yang dilakukan, file terdampak, siapa, dan kapan.

Entri terbaru ada di atas. Perubahan yang belum di-commit ada di **Unreleased**. Setelah commit, entri dipindah ke **Committed** bersama hash-nya.

## Unreleased

### 2027-01-02 18:11 · Cursor agent

- **What:** NEXT.md menambahkan tiga pekerjaan berikutnya: Flush DNS, optimasi daftar Apps agar tetap halus, dan penanganan uninstall aplikasi atau game Steam.
- **Files:** `NEXT.md`

### 2027-01-02 17:28 · Cursor agent

- **What:** Uninstall Program Files tetap meminta Continue as Administrator. Setelah folder masuk Stash, izinnya dikembalikan ke akun pengguna. Restore dan Delete untuk item Stash yang masih terkunci juga meminta izin administrator di jendela yang sama.
- **Files:** `src/sys.rs`, `src/quarantine.rs`, `src/state.rs`, `src/terminal.rs`, `src/ui/dialog.rs`, `src/ui/pages/apps.rs`, `src/ui/window_tests.rs`, `tests/apps.rs`, `README.md`

### 2027-01-02 17:13 · Cursor agent

- **What:** Jendela pertama tetap compact 900 × 540. Ukuran simpanan yang sama dengan cadangan besar GPUI tidak dipakai lagi, dan letak di layar kedua dihitung dari origin layar itu.
- **Files:** `src/ui/window_state.rs`

### 2027-01-02 17:10 · Cursor agent

- **What:** Uninstall Windows tidak lagi menutup jendela Togok. Aplikasi di Program Files meminta izin administrator di jendela yang sama, lalu uninstall dilanjutkan. Folder instalasi yang terdaftar secara unik bisa dipindah meskipun bersarang atau berada di drive lain, termasuk salinan lintas volume ke Stash.
- **Files:** `src/apps.rs`, `src/apps/discovery.rs`, `src/quarantine.rs`, `src/registry.rs`, `src/registry/catalog.rs`, `src/state.rs`, `src/sys.rs`, `src/terminal.rs`, `src/ui/pages/apps.rs`, `src/ui/window_tests.rs`, `tests/apps.rs`, `README.md`

### 2027-01-02 16:35 · Cursor agent

- **What:** Apps menampilkan daftar awal dari registry Windows, bundle macOS, atau entri desktop Linux sebelum membaca shortcut dan menghitung ukuran. Installed dan Removed memakai hasil pemindaian yang sama, ikon dimuat sesuai area terlihat, dan pengukuran dibatasi empat worker dengan pencatatan waktu per fase. Uninstall dan Stash memeriksa ulang kepemilikan serta melindungi folder bersama dan lokasi yang tidak terverifikasi.
- **Files:** `Cargo.toml`, `Cargo.lock`, `src/apps.rs`, `src/apps/discovery.rs`, `src/apps/session.rs`, `src/apps/shortcuts.rs`, `src/apps/work.rs`, `src/registry.rs`, `src/registry/catalog.rs`, `src/leftovers.rs`, `src/removed_apps.rs`, `src/quarantine.rs`, `src/state.rs`, `src/sys.rs`, `src/terminal.rs`, `src/util.rs`, `src/ui/app_icons.rs`, `src/ui/mod.rs`, `src/ui/pages/apps.rs`, `src/ui/filter.rs`, `src/ui/scroll.rs`, `src/ui/window_tests.rs`, `tests/apps.rs`, `README.md`

### 2027-01-02 11:50 · Cursor agent

- **What:** Uninstall di Windows sekarang ikut memindahkan shortcut, data AppData, dan entri registry aplikasi. Aplikasi yang sudah terhapus tetapi masih meninggalkan sisa juga muncul di Removed, dan Restore mengembalikan entri registry itu.
- **Files:** `src/apps.rs`, `src/registry.rs`, `src/quarantine.rs`, `src/removed_apps.rs`, `src/leftovers.rs`, `src/state.rs`, `src/safety.rs`, `src/sys.rs`, `src/lib.rs`, `src/ui/pages/apps.rs`, `src/terminal.rs`, `tests/apps.rs`, `README.md`

### 2027-01-02 10:18 · Cursor agent

- **What:** Membuka jendela Togok di Windows tidak lagi memunculkan banyak jendela Terminal. Saat scan, Togok menjalankan Git dan perintah lain tanpa membuat konsol baru.
- **Files:** `src/sys.rs`, `src/util.rs`, `src/git/commit.rs`, `src/update.rs`, `src/terminal.rs`, `README.md`

### 2027-01-02 10:08 · Cursor agent

- **What:** Membuka jendela Togok di Windows tidak lagi membuat banyak jendela Terminal. GUI dijalankan tanpa konsol baru, dan Togok tidak lagi menyembunyikan jendela Windows Terminal.
- **Files:** `src/sys.rs`, `src/terminal.rs`, `README.md`

### 2027-01-02 09:52 · Cursor agent

- **What:** Restart as Administrator tidak lagi meninggalkan jendela konsol kosong. Saat Togok membuka jendela, konsol Windows disembunyikan dan dilepas. Restart memakai jendela tersembunyi agar konsol tidak muncul.
- **Files:** `src/sys.rs`, `src/terminal.rs`, `src/ui/mod.rs`, `README.md`

### 2027-01-02 09:33 · Cursor agent

- **What:** Restart as Administrator tidak lagi membuat Togok crash. UAC dijalankan di luar peminjaman App GPUI, jendela dibuka ulang dengan `--ui`, dan jendela GUI Windows boleh jalan sebagai administrator agar uninstall Program Files bisa dilanjutkan. Perintah CLI tetap menolak administrator.
- **Files:** `src/ui/pages/apps.rs`, `src/sys.rs`, `src/terminal.rs`, `README.md`

### 2027-01-02 09:26 · Cursor agent

- **What:** Uninstall yang butuh hak tinggi sekarang menampilkan popup. Di Windows, Togok menawarkan Restart as Administrator untuk aplikasi di Program Files. Di macOS, popup mengarahkan memindahkan aplikasi lewat Finder. Di Linux, popup mengarahkan manajer paket atau Files, tanpa menjalankan Togok sebagai root.
- **Files:** `src/sys.rs`, `src/apps.rs`, `src/ui/dialog.rs`, `src/ui/pages/apps.rs`, `src/ui/window_tests.rs`, `tests/apps.rs`, `README.md`

### 2027-01-02 09:22 · Cursor agent

- **What:** Menambah `changeslog.md` dan rule agar setiap agen selalu mencatat perubahan: apa yang dilakukan, file terdampak, siapa, dan kapan.
- **Files:** `changeslog.md`, `.cursor/rules/changeslog.mdc`

### 2027-01-02 09:18 · Cursor agent

- **What:** Pesan skip saat folder aplikasi tidak bisa dipindah disesuaikan dengan OS. Windows menyebut menutup aplikasi dan menjalankan sebagai administrator. macOS tetap memakai App Management. Linux memakai pesan izin foldernya sendiri. Pesan data aplikasi yang terkunci juga memakai Explorer di Windows dan file manager di Linux.
- **Files:** `src/sys.rs`, `src/quarantine.rs`, `src/apps.rs`, `tests/apps.rs`

### 2027-01-02 09:07 · Cursor agent

- **What:** Uninstall di Windows ikut memindahkan folder AppData yang namanya sama dengan aplikasi, plus shortcut Start Menu, Desktop, taskbar, dan Recent yang membuka aplikasi itu, ke Stash. Clean data tetap hanya mengambil cache dan log. Shortcut yang membuka aplikasi lain dibiarkan.
- **Files:** `src/apps.rs`, `src/sys.rs`, `src/safety.rs`, `rules/windows.toml`, `tests/apps.rs`, `README.md`

### 2027-01-02 · Cursor agent

- **What:** History menampilkan **Show in Stash** untuk membuka sisa item di Stash dan menyorot versi yang masih ada. Jika item sudah dipulihkan ke tempat lain, tujuan akhirnya ditampilkan.
- **Files:** `src/history.rs`, `src/ui/pages/history.rs`, `src/ui/pages/quarantine.rs`, `src/ui/mod.rs`, `src/ui/window_tests.rs`, `tests/actions.rs`, `README.md`, `NEXT.md`

### 2027-01-02 · Cursor agent

- **What:** Menambah Select all dan Deselect all di daftar yang bisa dipilih, termasuk Stash. Ikon taskbar Windows diperbesar. Ikon aplikasi Windows dan Linux ditambahkan. Durasi scan ditampilkan setelah scan selesai. Tombol minimize, maximize, dan close ditambahkan di title bar Windows.
- **Files:** `src/ui/selection.rs`, `src/ui/pages/overview.rs`, `src/ui/pages/quarantine.rs`, `src/ui/frame.rs`, `src/ui/mod.rs`, `src/ui/theme.rs`, `src/ui/first_scan.rs`, `src/state.rs`, `src/util.rs`, `src/ui/window_tests.rs`, `assets/icon.ico`, `assets/icon-dev.ico`, `assets/window/minimize.svg`, `assets/window/maximize.svg`, `assets/window/restore.svg`, `assets/window/close.svg`, `build.rs`

### 2027-01-02 · Cursor agent

- **What:** Melanjutkan dukungan Windows dan Linux: pemindaian sistem, aturan Linux, ikon, dan perbaikan path serta izin lintas platform yang belum masuk commit.
- **Files:** `src/sys.rs`, `src/system.rs`, `src/scan.rs`, `src/rules.rs`, `src/safety.rs`, `src/terminal.rs`, `src/ui/navigation.rs`, `src/ui/pages/details.rs`, `src/ui/pages/big_files.rs`, `src/ui/permissions.rs`, `src/big_files.rs`, `src/measurements.rs`, `src/lib.rs`, `rules/apple.toml`, `rules/windows.toml`, `rules/linux.toml`, `src/ui/icon.m`, `tests/scan.rs`, `tests/system.rs`, `README.md`

## Committed

### 9f247ee · 2026-12-30 · IAMutaki

- **What:** Merge pull request #2 from Sacchi4649/main.
- **Files:** merge commit

### d66e126 · 2026-12-30 · Sacchi4649

- **What:** Add Windows support so Togok can build and run on macOS and Windows.
- **Files:** `.github/workflows/test.yml`, `README.md`, `build.rs`, `rules/windows.toml`, `src/apps.rs`, `src/big_files.rs`, `src/channel.rs`, `src/exclude.rs`, `src/explorer.rs`, `src/git/commit.rs`, `src/git/commit/conflict.rs`, `src/git/commit/tests.rs`, `src/history.rs`, `src/leftovers.rs`, `src/lib.rs`, `src/measurements.rs`, `src/projects.rs`, `src/projects/activity.rs`, `src/projects/rebuild.rs`, `src/quarantine.rs`, `src/rules.rs`, `src/running.rs`, `src/safety.rs`, `src/scan.rs`, `src/sys.rs`, `src/terminal.rs`, `src/trash.rs`, `src/ui/context_menu.rs`, `src/ui/filter.rs`, `src/ui/menu.rs`, `src/ui/mod.rs`, `src/ui/pages/apps.rs`, `src/ui/pages/developer.rs`, `src/ui/preview.rs`, `src/ui/project_editor.rs`, `src/ui/search.rs`, `src/ui/status.rs`, `src/ui/window_tests.rs`, `src/update.rs`, `src/util.rs`, `tests/actions.rs`, `tests/apps.rs`, `tests/big_files.rs`, `tests/channel.rs`, `tests/commands.rs`, `tests/common/mod.rs`, `tests/exclude.rs`, `tests/projects.rs`, `tests/removed_apps.rs`, `tests/safety.rs`, `tests/scan.rs`, `tests/trash.rs`, `tests/update.rs`, `windows/togok.manifest`

### f14707a · 2026-12-27 · IAMutaki

- **What:** Merge pull request #1 from srctool/verify/macos-universal-0.1.0.
- **Files:** merge commit

### 5aa0f6a · 2026-12-27 · Ibnul Mutaki

- **What:** Release Togok 0.2.0.
- **Files:** `Cargo.lock`, `Cargo.toml`

### aa1ad5e · 2026-12-27 · Ibnul Mutaki

- **What:** Release Togok 1.0.0.
- **Files:** `Cargo.lock`, `Cargo.toml`

### 1526dc1 · 2026-12-27 · Ibnul Mutaki

- **What:** Sign and notarize release packages on GitHub Actions via repo secrets.
- **Files:** `.github/release-notes.md`, `.github/workflows/release.yml`, `docs/rilis-macos.md`

### a3b295f · 2026-12-27 · Ibnul Mutaki

- **What:** License under GNU GPLv3, credit developer, and reserve a contributors area in About.
- **Files:** `Cargo.toml`, `LICENSE`, `README.md`, `src/ui/pages/about.rs`, `src/ui/window_tests.rs`

### 42cdd2c · 2026-12-27 · Ibnul Mutaki

- **What:** Apply Terminal icon: dark mascot with >_ panel on mint tile, purple tile for Dev.
- **Files:** `assets/icon-dev.icns`, `assets/icon-dev.svg`, `assets/icon.icns`, `assets/icon.svg`, `docs/images/icon-dev.png`, `docs/images/icon.png`

### 751746b · 2026-12-27 · Ibnul Mutaki

- **What:** Add History search and action filter, group repeated IDs, and link follow-up status to Stash sessions.
- **Files:** `NEXT.md`, `README.md`, `src/history.rs`, `src/quarantine.rs`, `src/ui/filter.rs`, `src/ui/frame.rs`, `src/ui/messages.rs`, `src/ui/mod.rs`, `src/ui/pages/history.rs`, `src/ui/pages/overview.rs`, `src/ui/search.rs`, `src/ui/window_tests.rs`, `tests/actions.rs`, `tests/apps.rs`

### 092a121 · 2026-12-27 · Ibnul Mutaki

- **What:** Sign local macOS packages with Developer ID and document notarization setup.
- **Files:** `docs/rilis-macos.md`, `scripts/package-macos.sh`

### 832da63 · 2026-12-27 · Ibnul Mutaki

- **What:** Add Stash recovery, storage explorer and scan comparisons, and verify macOS packages on both architectures.
- **Files:** `.github/release-notes.md`, `.github/workflows/release.yml`, `NEXT.md`, `README.md`, `assets/icon-dev.icns`, `assets/icon-dev.svg`, `assets/icon.icns`, `assets/icon.svg`, `assets/menu/explorer.svg`, `build.rs`, `docs/idle.md`, `docs/images/apps.png`, `docs/images/big-files.png`, `docs/images/developer.png`, `docs/images/history.png`, `docs/images/icon-dev.png`, `docs/images/icon.png`, `docs/images/overview.png`, `docs/images/stash.png`, `docs/index.html`, `docs/pesan-produk.md`, `docs/rilis-macos.md`, `scripts/build-icons.sh`, `scripts/idle-sample.c`, `scripts/measure-idle.py`, `scripts/package-macos.sh`, `scripts/render-icon.m`, `scripts/verify-dmg.sh`, `src/explorer.rs`, `src/history.rs`, `src/lib.rs`, `src/measurements.rs`, `src/quarantine.rs`, `src/settings.rs`, `src/state.rs`, `src/ui/components.rs`, `src/ui/dialog.rs`, `src/ui/filter.rs`, `src/ui/frame.rs`, `src/ui/menu.rs`, `src/ui/messages.rs`, `src/ui/mod.rs`, `src/ui/navigation.rs`, `src/ui/pages/about.rs`, `src/ui/pages/changes.rs`, `src/ui/pages/explorer.rs`, `src/ui/pages/history.rs`, `src/ui/pages/mod.rs`, `src/ui/pages/quarantine.rs`, `src/ui/pages/settings.rs`, `src/ui/preview.rs`, `src/ui/restore_stash.rs`, `src/ui/selection.rs`, `src/ui/status.m`, `src/ui/status.rs`, `src/ui/theme.rs`, `src/ui/volumes.m`, `src/ui/window_tests.rs`, `src/update.rs`, `tests/actions.rs`, `tests/channel.rs`, `tests/commands.rs`, `tests/update.rs`

### fbddac9 · 2026-12-27 · Ibnul Mutaki

- **What:** Release Togok 0.1.0.
- **Files:** `Cargo.lock`, `Cargo.toml`

### c118ddd · 2026-12-27 · Ibnul Mutaki

- **What:** Separate skipped and failed items in outcome with full reasons and History link.
- **Files:** `NEXT.md`, `src/state.rs`, `src/ui/messages.rs`, `src/ui/pages/overview.rs`, `src/ui/window_tests.rs`, `tests/actions.rs`

### abd0aa3 · 2026-12-27 · Ibnul Mutaki

- **What:** Show measured free space change next to removed item size.
- **Files:** `NEXT.md`, `src/state.rs`, `src/ui/messages.rs`, `src/ui/window_tests.rs`, `tests/actions.rs`

### 3c0e419 · 2026-12-27 · Ibnul Mutaki

- **What:** Rescan leftovers from recorded app identity and confirm before stashing.
- **Files:** `NEXT.md`, `src/removed_apps.rs`, `src/state.rs`, `src/ui/dialog.rs`, `src/ui/pages/apps.rs`, `src/ui/window_tests.rs`, `tests/apps.rs`

### 62240c7 · 2026-12-27 · Ibnul Mutaki

- **What:** Ask to quit a running app before uninstalling it.
- **Files:** `NEXT.md`, `src/running.rs`, `src/state.rs`, `src/ui/dialog.rs`, `src/ui/pages/apps.rs`, `src/ui/pages/root.rs`, `src/ui/window_tests.rs`, `tests/apps.rs`

### a8a6cee · 2026-12-27 · Ibnul Mutaki

- **What:** Tighten UI copy and add copywriting rules.
- **Files:** `NEXT.md`, `src/apps.rs`, `src/leftovers.rs`, `src/scan.rs`, `src/ui/messages.rs`, `src/ui/mod.rs`, `src/ui/pages/apps.rs`, `src/ui/pages/big_files.rs`, `src/ui/pages/details.rs`, `src/ui/pages/developer.rs`, `src/ui/pages/overview.rs`, `src/ui/pages/quarantine.rs`, `src/ui/pages/root.rs`, `src/ui/pages/settings.rs`, `src/ui/pages/trash.rs`, `src/ui/updates.rs`

### 0ab51d7 · 2026-12-27 · Ibnul Mutaki

- **What:** Rename all Indonesian identifiers to English.
- **Files:** `src/apps.rs`, `src/big_files.rs`, `src/channel.rs`, `src/exclude.rs`, `src/git.rs`, `src/git/commit.rs`, `src/git/commit/conflict.rs`, `src/git/commit/konflik.rs`, `src/git/commit/tests.rs`, `src/history.rs`, `src/impact.rs`, `src/language.rs`, `src/leftovers.rs`, `src/lib.rs`, `src/main.rs`, `src/projects.rs`, `src/projects/activity.rs`, `src/projects/rebuild.rs`, `src/quarantine.rs`, `src/removed_apps.rs`, `src/rules.rs`, `src/running.rs`, `src/safety.rs`, `src/scan.rs`, `src/settings.rs`, `src/state.rs`, `src/terminal.rs`, `src/trash.rs`, `src/ui/components.rs`, `src/ui/context_menu.rs`, `src/ui/dialog.rs`, `src/ui/exclude.rs`, `src/ui/filter.rs`, `src/ui/first_scan.rs`, `src/ui/frame.rs`, `src/ui/loading.rs`, `src/ui/menu.rs`, `src/ui/messages.rs`, `src/ui/mod.rs`, `src/ui/motion.rs`, `src/ui/navigation.rs`, `src/ui/pages/apps.rs`, `src/ui/pages/big_files.rs`, `src/ui/pages/details.rs`, `src/ui/pages/developer.rs`, `src/ui/pages/history.rs`, `src/ui/pages/mod.rs`, `src/ui/pages/overview.rs`, `src/ui/pages/projects.rs`, `src/ui/pages/quarantine.rs`, `src/ui/pages/root.rs`, `src/ui/pages/settings.rs`, `src/ui/pages/trash.rs`, `src/ui/pages/welcome.rs`, `src/ui/permissions.rs`, `src/ui/project_commit.rs`, `src/ui/project_editor.rs`, `src/ui/project_git.rs`, `src/ui/project_rebuild.rs`, `src/ui/scroll.rs`, `src/ui/search.rs`, `src/ui/selection.rs`, `src/ui/theme.rs`, `src/ui/updates.rs`, `src/ui/window_state.rs`, `src/ui/window_tests.rs`, `src/update.rs`, `src/util.rs`, `tests/actions.rs`, `tests/apps.rs`, `tests/big_files.rs`, `tests/channel.rs`, `tests/commands.rs`, `tests/common/mod.rs`, `tests/exclude.rs`, `tests/language.rs`, `tests/projects.rs`, `tests/removed_apps.rs`, `tests/safety.rs`, `tests/scan.rs`, `tests/trash.rs`, `tests/update.rs`

### 3908525 · 2026-12-27 · Ibnul Mutaki

- **What:** Protect shared app data and list name-only matches for review.
- **Files:** `NEXT.md`, `README.md`, `src/apps.rs`, `src/state.rs`, `src/terminal.rs`, `src/ui/filter.rs`, `src/ui/pages/apps.rs`, `tests/apps.rs`

### 1bccc3a · 2026-12-27 · Ibnul Mutaki

- **What:** Group app data by kind with reasons before uninstall.
- **Files:** `NEXT.md`, `README.md`, `src/apps.rs`, `src/ui/pages/apps.rs`, `tests/apps.rs`

### ab992bb · 2026-12-27 · Ibnul Mutaki

- **What:** Rename clean-data helpers to English.
- **Files:** `src/apps.rs`, `src/quarantine.rs`, `src/state.rs`, `src/ui/mod.rs`, `src/ui/pages/apps.rs`, `tests/apps.rs`

### 98ccb63 · 2026-12-27 · Ibnul Mutaki

- **What:** Separate Clean data from Uninstall in Apps.
- **Files:** `NEXT.md`, `README.md`, `src/apps.rs`, `src/history.rs`, `src/quarantine.rs`, `src/state.rs`, `src/terminal.rs`, `src/ui/components.rs`, `src/ui/mod.rs`, `src/ui/pages/apps.rs`, `tests/apps.rs`, `tests/commands.rs`

### b7a793c · 2026-12-27 · Ibnul Mutaki

- **What:** Add Abort Sync and recover an interrupted sync when the project is opened again.
- **Files:** `NEXT.md`, `README.md`, `src/git/commit.rs`, `src/git/commit/konflik.rs`, `src/git/commit/tests.rs`, `src/ui/mod.rs`, `src/ui/project_commit.rs`, `src/ui/project_git.rs`, `src/ui/window_tests.rs`

### d8a31d6 · 2026-12-27 · Ibnul Mutaki

- **What:** Add commit dialog with per-file conflict resolution before pushing.
- **Files:** `NEXT.md`, `README.md`, `src/git.rs`, `src/git/commit.rs`, `src/git/commit/konflik.rs`, `src/git/commit/tests.rs`, `src/state.rs`, `src/ui/context_menu.rs`, `src/ui/dialog.rs`, `src/ui/messages.rs`, `src/ui/mod.rs`, `src/ui/pages/details.rs`, `src/ui/project_commit.rs`, `src/ui/project_git.rs`, `src/ui/search.rs`, `src/ui/window_tests.rs`

### 5e6f6c8 · 2026-12-27 · Ibnul Mutaki

- **What:** Explain cleaning impact, allow several project folders, and suggest rebuild commands.
- **Files:** `NEXT.md`, `README.md`, `rules/android.toml`, `rules/apple.toml`, `rules/flutter.toml`, `rules/junk.toml`, `rules/node.toml`, `rules/other-languages.toml`, `rules/python.toml`, `rules/tools.toml`, `src/big_files.rs`, `src/config-example.toml`, `src/impact.rs`, `src/lib.rs`, `src/projects.rs`, `src/projects/activity.rs`, `src/projects/rebuild.rs`, `src/quarantine.rs`, `src/rules.rs`, `src/safety.rs`, `src/scan.rs`, `src/state.rs`, `src/terminal.rs`, `src/ui/components.rs`, `src/ui/loading.rs`, `src/ui/mod.rs`, `src/ui/pages/details.rs`, `src/ui/pages/developer.rs`, `src/ui/pages/overview.rs`, `src/ui/pages/projects.rs`, `src/ui/pages/welcome.rs`, `src/ui/project_editor.rs`, `src/ui/project_git.rs`, `src/ui/project_rebuild.rs`, `src/ui/scroll.rs`, `src/ui/window_tests.rs`, `tests/commands.rs`, `tests/projects.rs`, `tests/scan.rs`

### 5205ad7 · 2026-12-26 · Ibnul Mutaki

- **What:** Set up projects and permissions in the app, and explain project risks.
- **Files:** `NEXT.md`, `README.md`, `rules/apple.toml`, `rules/node.toml`, `rules/other-languages.toml`, `rules/python.toml`, `src/git.rs`, `src/projects.rs`, `src/projects/activity.rs`, `src/rules.rs`, `src/scan.rs`, `src/settings.rs`, `src/state.rs`, `src/ui/dialog.rs`, `src/ui/first_scan.rs`, `src/ui/frame.rs`, `src/ui/loading.rs`, `src/ui/messages.rs`, `src/ui/mod.rs`, `src/ui/navigation.rs`, `src/ui/pages/details.rs`, `src/ui/pages/developer.rs`, `src/ui/pages/mod.rs`, `src/ui/pages/overview.rs`, `src/ui/pages/projects.rs`, `src/ui/pages/quarantine.rs`, `src/ui/pages/settings.rs`, `src/ui/pages/trash.rs`, `src/ui/pages/welcome.rs`, `src/ui/permissions.rs`, `src/ui/project_editor.rs`, `src/ui/project_git.rs`, `src/ui/window_tests.rs`, `tests/actions.rs`, `tests/scan.rs`, `tests/update.rs`

### ae8aee3 · 2026-12-26 · Ibnul Mutaki

- **What:** Store project choices from the app next to config.toml.
- **Files:** `NEXT.md`, `README.md`, `src/big_files.rs`, `src/lib.rs`, `src/projects.rs`, `src/quarantine.rs`, `src/removed_apps.rs`, `src/rules.rs`, `src/safety.rs`, `src/scan.rs`, `src/terminal.rs`, `src/ui/messages.rs`, `tests/channel.rs`, `tests/projects.rs`, `tests/scan.rs`

### e0e14e3 · 2026-12-26 · Ibnul Mutaki

- **What:** Welcome new users before the first scan.
- **Files:** `NEXT.md`, `README.md`, `assets/menu/restore.svg`, `src/settings.rs`, `src/ui/components.rs`, `src/ui/dialog.rs`, `src/ui/frame.rs`, `src/ui/mod.rs`, `src/ui/pages/mod.rs`, `src/ui/pages/welcome.rs`, `src/ui/theme.rs`, `src/ui/window_tests.rs`, `tests/channel.rs`, `tests/update.rs`

### 5380f52 · 2026-12-26 · Ibnul Mutaki

- **What:** Make Togok look and behave more like a Mac app.
- **Files:** `Cargo.lock`, `Cargo.toml`, `NEXT.md`, `README.md`, `build.rs`, `docs/audit-aksesibilitas.md`, `src/ui/accessibility.m`, `src/ui/components.rs`, `src/ui/context_menu.m`, `src/ui/context_menu.rs`, `src/ui/dialog.rs`, `src/ui/filter.rs`, `src/ui/frame.rs`, `src/ui/loading.rs`, `src/ui/menu.rs`, `src/ui/messages.rs`, `src/ui/mod.rs`, `src/ui/motion.rs`, `src/ui/pages/apps.rs`, `src/ui/pages/big_files.rs`, `src/ui/pages/details.rs`, `src/ui/pages/developer.rs`, `src/ui/pages/history.rs`, `src/ui/pages/overview.rs`, `src/ui/pages/quarantine.rs`, `src/ui/pages/root.rs`, `src/ui/pages/settings.rs`, `src/ui/pages/trash.rs`, `src/ui/search.rs`, `src/ui/selection.rs`, `src/ui/theme.rs`, `src/ui/updates.rs`, `src/ui/window_state.rs`, `src/ui/window_tests.rs`

### 5223062 · 2026-12-25 · Ibnul Mutaki

- **What:** Prepare Togok 0.0.2 with separate development and release profiles.
- **Files:** `.github/workflows/release.yml`, `.github/workflows/test.yml`, `.gitignore`, `Cargo.lock`, `Cargo.toml`, `README.md`, `Togok.command`, `assets/icon-dev.icns`, `assets/icon-dev.svg`, `build-app.sh`, `docs/audit-visual.md`, `scripts/package-macos.sh`, `src/apps.rs`, `src/big_files.rs`, `src/channel.rs`, `src/config-example.toml`, `src/exclude.rs`, `src/history.rs`, `src/leftovers.rs`, `src/lib.rs`, `src/quarantine.rs`, `src/removed_apps.rs`, `src/rules.rs`, `src/safety.rs`, `src/scan.rs`, `src/settings.rs`, `src/state.rs`, `src/terminal.rs`, `src/ui/components.rs`, `src/ui/dialog.rs`, `src/ui/frame.rs`, `src/ui/messages.rs`, `src/ui/mod.rs`, `src/ui/navigation.rs`, `src/ui/pages/apps.rs`, `src/ui/pages/big_files.rs`, `src/ui/pages/details.rs`, `src/ui/pages/developer.rs`, `src/ui/pages/history.rs`, `src/ui/pages/overview.rs`, `src/ui/pages/quarantine.rs`, `src/ui/pages/root.rs`, `src/ui/pages/trash.rs`, `src/ui/theme.rs`, `src/ui/updates.rs`, `src/update.rs`, `tests/actions.rs`, `tests/apps.rs`, `tests/big_files.rs`, `tests/channel.rs`, `tests/commands.rs`, `tests/common/mod.rs`, `tests/exclude.rs`, `tests/removed_apps.rs`, `tests/safety.rs`, `tests/scan.rs`, `tests/update.rs`, `togok.sh`

### 2b8cf8d · 2026-12-25 · Ibnul Mutaki

- **What:** Keep the footer the same size on every page.
- **Files:** `src/ui/components.rs`, `src/ui/frame.rs`, `src/ui/mod.rs`, `src/ui/updates.rs`

### 091c68e · 2026-12-25 · Ibnul Mutaki

- **What:** List browser and app caches, and mark items that open apps use.
- **Files:** `README.md`, `rules/app-caches.toml`, `rules/junk.toml`, `src/apps.rs`, `src/big_files.rs`, `src/leftovers.rs`, `src/lib.rs`, `src/quarantine.rs`, `src/rules.rs`, `src/running.rs`, `src/safety.rs`, `src/scan.rs`, `src/state.rs`, `src/terminal.rs`, `src/ui/mod.rs`, `src/ui/navigation.rs`, `src/ui/pages/details.rs`, `src/ui/pages/developer.rs`, `src/ui/pages/overview.rs`, `src/ui/updates.rs`, `tests/actions.rs`, `tests/apps.rs`, `tests/big_files.rs`, `tests/safety.rs`, `tests/scan.rs`

### 5a02284 · 2026-12-25 · Ibnul Mutaki

- **What:** Find, download, and install updates from GitHub Releases.
- **Files:** `.github/release-notes.md`, `README.md`, `src/lib.rs`, `src/rules.rs`, `src/settings.rs`, `src/state.rs`, `src/ui/frame.rs`, `src/ui/mod.rs`, `src/ui/pages/settings.rs`, `src/ui/updates.rs`, `src/update.rs`, `tests/update.rs`

### c790742 · 2026-12-25 · Ibnul Mutaki

- **What:** Animate the window and add Show in Finder to Apps.
- **Files:** `README.md`, `assets/menu/chevron.svg`, `src/ui/components.rs`, `src/ui/dialog.rs`, `src/ui/exclude.rs`, `src/ui/frame.rs`, `src/ui/loading.rs`, `src/ui/messages.rs`, `src/ui/mod.rs`, `src/ui/motion.rs`, `src/ui/pages/apps.rs`, `src/ui/pages/details.rs`, `src/ui/pages/developer.rs`, `src/ui/pages/history.rs`, `src/ui/pages/overview.rs`, `src/ui/pages/quarantine.rs`, `src/ui/pages/settings.rs`, `src/ui/scroll.rs`, `src/ui/theme.rs`

### 6546495 · 2026-12-25 · Ibnul Mutaki

- **What:** Set the version to 0.0.1 for the first release.
- **Files:** `.github/workflows/release.yml`, `Cargo.lock`, `Cargo.toml`, `README.md`

### 75a0ce2 · 2026-12-25 · Ibnul Mutaki

- **What:** Publish macOS releases from version tags.
- **Files:** `.github/release-notes.md`, `.github/workflows/release.yml`, `.github/workflows/test.yml`, `Cargo.toml`, `README.md`, `build-app.sh`, `scripts/package-macos.sh`, `src/terminal.rs`, `tests/actions.rs`, `tests/scan.rs`

### 70f335d · 2026-12-25 · Ibnul Mutaki

- **What:** Use English names for files, config, and the stash folder.
- **Files:** `README.md`, `assets/icon.icns`, `build-app.sh`, `rules/alat.toml`, `rules/android.toml`, `rules/apple.toml`, `rules/apps.toml`, `rules/bahasa-lain.toml`, `rules/berkas.toml`, `rules/files.toml`, `rules/flutter.toml`, `rules/junk.toml`, `rules/node.toml`, `rules/other-languages.toml`, `rules/python.toml`, `rules/tools.toml`, `src/apps.rs`, `src/big_files.rs`, `src/config-example.toml`, `src/exclude.rs`, `src/git.rs`, `src/history.rs`, `src/language.rs`, `src/leftovers.rs`, `src/lib.rs`, `src/quarantine.rs`, `src/removed_apps.rs`, `src/rules.rs`, `src/safety.rs`, `src/scan.rs`, `src/settings.rs`, `src/state.rs`, `src/terminal.rs`, `src/trash.rs`, `src/ui/components.rs`, `src/ui/dialog.rs`, `src/ui/exclude.rs`, `src/ui/frame.rs`, `src/ui/halaman/mod.rs`, `src/ui/loading.rs`, `src/ui/messages.rs`, `src/ui/mod.rs`, `src/ui/navigation.rs`, `src/ui/pages/apps.rs`, `src/ui/pages/big_files.rs`, `src/ui/pages/details.rs`, `src/ui/pages/developer.rs`, `src/ui/pages/history.rs`, `src/ui/pages/mod.rs`, `src/ui/pages/overview.rs`, `src/ui/pages/quarantine.rs`, `src/ui/pages/root.rs`, `src/ui/pages/settings.rs`, `src/ui/pages/trash.rs`, `src/ui/scroll.rs`, `src/ui/theme.rs`, `tests/actions.rs`, `tests/apps.rs`, `tests/big_files.rs`, `tests/commands.rs`, `tests/common/mod.rs`, `tests/exclude.rs`, `tests/language.rs`, `tests/removed_apps.rs`, `tests/safety.rs`, `tests/scan.rs`, `tests/trash.rs`, `togok.sh`

### 790e9ca · 2026-12-25 · Ibnul Mutaki

- **What:** Show progress everywhere and offer more leftovers for cleanup.
- **Files:** `README.md`, `docs/images/apps.png`, `docs/images/big-files.png`, `docs/images/developer.png`, `docs/images/history.png`, `docs/images/icon.png`, `docs/images/overview.png`, `docs/images/stash.png`, `rules/alat.toml`, `rules/junk.toml`, `src/aman.rs`, `src/aplikasi.rs`, `src/aturan.rs`, `src/bekas.rs`, `src/besar.rs`, `src/pindai.rs`, `src/pusat.rs`, `src/sisa.rs`, `src/terminal.rs`, `src/ui/dialog.rs`, `src/ui/gulir.rs`, `src/ui/halaman/aplikasi.rs`, `src/ui/halaman/besar.rs`, `src/ui/halaman/developer.rs`, `src/ui/halaman/karantina.rs`, `src/ui/halaman/rincian.rs`, `src/ui/halaman/riwayat.rs`, `src/ui/halaman/root.rs`, `src/ui/halaman/sampah.rs`, `src/ui/halaman/utama.rs`, `src/ui/kerangka.rs`, `src/ui/komponen.rs`, `src/ui/memuat.rs`, `src/ui/mod.rs`, `src/ui/pesan.rs`, `src/util.rs`, `tests/bekas.rs`, `tests/besar.rs`, `tests/perintah.rs`, `tests/pindai.rs`

### 61d7f78 · 2026-12-25 · Ibnul Mutaki

- **What:** Add Togok, a cleaner for Macs used for development.
- **Files:** `.gitignore`, `Cargo.lock`, `Cargo.toml`, `README.md`, `Togok.command`, `assets/finder/empty.applescript`, `assets/finder/list.applescript`, `assets/ikon.icns`, `assets/menu/apps.svg`, `assets/menu/big.svg`, `assets/menu/developer.svg`, `assets/menu/history.svg`, `assets/menu/overview.svg`, `assets/menu/root.svg`, `assets/menu/settings.svg`, `assets/menu/stash.svg`, `assets/menu/terminal.svg`, `assets/menu/trash.svg`, `buat-app.sh`, `rules/alat.toml`, `rules/android.toml`, `rules/aplikasi.toml`, `rules/apple.toml`, `rules/bahasa-lain.toml`, `rules/berkas.toml`, `rules/flutter.toml`, `rules/junk.toml`, `rules/node.toml`, `rules/python.toml`, `src/aman.rs`, `src/aplikasi.rs`, `src/aturan.rs`, `src/bahasa.rs`, `src/bekas.rs`, `src/besar.rs`, `src/config-contoh.toml`, `src/git.rs`, `src/karantina.rs`, `src/kecuali.rs`, `src/lib.rs`, `src/main.rs`, `src/pindai.rs`, `src/pusat.rs`, `src/riwayat.rs`, `src/sampah.rs`, `src/setelan.rs`, `src/sisa.rs`, `src/terminal.rs`, `src/ui/dialog.rs`, `src/ui/halaman/aplikasi.rs`, `src/ui/halaman/besar.rs`, `src/ui/halaman/developer.rs`, `src/ui/halaman/karantina.rs`, `src/ui/halaman/mod.rs`, `src/ui/halaman/rincian.rs`, `src/ui/halaman/riwayat.rs`, `src/ui/halaman/root.rs`, `src/ui/halaman/sampah.rs`, `src/ui/halaman/setelan.rs`, `src/ui/halaman/utama.rs`, `src/ui/kecualikan.rs`, `src/ui/kerangka.rs`, `src/ui/komponen.rs`, `src/ui/mod.rs`, `src/ui/navigasi.rs`, `src/ui/pesan.rs`, `src/ui/tema.rs`, `src/util.rs`, `tests/aksi.rs`, `tests/aplikasi.rs`, `tests/bahasa.rs`, `tests/bantu/mod.rs`, `tests/bekas.rs`, `tests/besar.rs`, `tests/kecuali.rs`, `tests/pengaman.rs`, `tests/perintah.rs`, `tests/pindai.rs`, `tests/sampah.rs`, `togok.sh`
