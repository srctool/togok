#!/bin/sh
# Build the program and Togok.app from source.
set -e
cd "$(dirname "$0")"
PATH="$HOME/.cargo/bin:$PATH"
cargo build --release
versi=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
isi=Togok.app/Contents
mkdir -p "$isi/MacOS" "$isi/Resources"
cp target/release/togok "$isi/MacOS/togok.baru"
mv -f "$isi/MacOS/togok.baru" "$isi/MacOS/togok"   # safe while the app is open
cp assets/ikon.icns "$isi/Resources/ikon.icns"
cat > "$isi/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Togok</string>
<key>CFBundleIdentifier</key><string>local.togok</string>
<key>CFBundleExecutable</key><string>togok</string>
<key>CFBundleIconFile</key><string>ikon</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$versi</string>
<key>CFBundleVersion</key><string>$versi</string>
<key>CFBundleDevelopmentRegion</key><string>en</string>
<key>LSMinimumSystemVersion</key><string>12.0</string>
<key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSDesktopFolderUsageDescription</key><string>Togok looks for big files here.</string>
<key>NSDocumentsFolderUsageDescription</key><string>Togok looks for big files here.</string>
<key>NSDownloadsFolderUsageDescription</key><string>Togok looks for big files here.</string>
<key>NSAppleEventsUsageDescription</key><string>Togok asks Finder to list and empty the Trash.</string>
</dict></plist>
PLIST
codesign --force --sign - Togok.app
echo "Done: $(pwd)/Togok.app"
