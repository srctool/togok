## What changed

- Search Stash by path or category and press Space for Quick Look. Hidden search results stay out of bulk actions.
- Review a full session before restoring it. If a build recreated the original folder, keep both versions or restore into another folder on the same volume. History shows where the copy went.
- Explore local volumes and drill into the largest folders with **⌘0**. Partial results and estimates distinguish what was measured from space you might recover.
- Find growing projects and caches under **History → Compare Scans**. Scan History saves ten summaries locally by default. Change retention, clear them, or turn it off in Settings.
- Opt into the menu bar, low-space warnings, and reminders for older Stash items. Nothing is automatically deleted.

## Install on macOS

If Togok is already installed, choose **Download** and then **Install** in Settings.

1. Download the universal macOS package for Apple silicon and Intel. Open the disk image or extract the ZIP.
2. Copy **Togok.app** to Applications. Eject the disk image if you used one.
3. This build has an ad-hoc signature, without Developer ID or Apple notarization. macOS may block it. Only proceed if you trust the source. After attempting to open the app, look for **Open Anyway** under System Settings → Privacy & Security. Managed Macs may restrict this option.

`SHA256SUMS.txt` lists the checksums. Keep the previous download until you have opened the new version and checked Stash. If startup fails, quit Togok and replace only the app bundle with your previous copy. Leave the profile folder intact.
