#!/bin/sh
# Build the program and Togok.app from source, for this Mac.
# TARGETS="aarch64-apple-darwin x86_64-apple-darwin" builds one program for several kinds of Mac.
set -e
cd "$(dirname "$0")"
PATH="$HOME/.cargo/bin:$PATH"
export MACOSX_DEPLOYMENT_TARGET=12.0
if [ -z "$TARGETS" ]; then
    cargo build --release --locked
    program=target/release/togok
else
    set --
    for target in $TARGETS; do
        cargo build --release --locked --target "$target"
        set -- "$@" "target/$target/release/togok"
    done
    program=target/togok-combined
    lipo -create "$@" -output "$program"
fi
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
contents=Togok.app/Contents
mkdir -p "$contents/MacOS" "$contents/Resources"
cp "$program" "$contents/MacOS/togok.new"
mv -f "$contents/MacOS/togok.new" "$contents/MacOS/togok"   # safe while the app is open
cp assets/icon.icns "$contents/Resources/icon.icns"
cat > "$contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Togok</string>
<key>CFBundleIdentifier</key><string>local.togok</string>
<key>CFBundleExecutable</key><string>togok</string>
<key>CFBundleIconFile</key><string>icon</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>CFBundleDevelopmentRegion</key><string>en</string>
<key>LSMinimumSystemVersion</key><string>$MACOSX_DEPLOYMENT_TARGET</string>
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
