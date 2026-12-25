#!/bin/sh
# Local builds are always Togok Dev. Only the release packager requests production.
# TARGETS="aarch64-apple-darwin x86_64-apple-darwin" builds one program for several kinds of Mac.
set -eu
cd "$(dirname "$0")"
PATH="$HOME/.cargo/bin:$PATH"
export MACOSX_DEPLOYMENT_TARGET=12.0
case "$#:${1:-}" in
    0:)
        name="Togok Dev"
        bundle=local.togok.dev
        icon=assets/icon-dev.icns
        executable=togok-dev
        app="$name.app"
        set --
        ;;
    2:--production)
        name=Togok
        bundle=local.togok
        icon=assets/icon.icns
        executable=togok
        app="$2/$name.app"
        # Production is built in a fresh staging directory, never into an installed app.
        mkdir "$app"
        set -- --features production
        ;;
    *) echo "Usage: ./build-app.sh (local) or ./scripts/package-macos.sh (release)" >&2; exit 2 ;;
esac

# Do not accidentally package a stale binary when Cargo has a custom target-dir.
export CARGO_TARGET_DIR="$PWD/target"
if [ -z "${TARGETS:-}" ]; then
    cargo build --release --locked "$@"
    program=target/release/togok
else
    for target in $TARGETS; do
        cargo build --release --locked "$@" --target "$target"
    done
    set --
    for target in $TARGETS; do
        set -- "$@" "target/$target/release/togok"
    done
    program="target/$executable-combined"
    lipo -create "$@" -output "$program"
fi
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
contents="$app/Contents"
mkdir -p "$contents/MacOS" "$contents/Resources"
cp "$program" "$contents/MacOS/$executable.new"
mv -f "$contents/MacOS/$executable.new" "$contents/MacOS/$executable"   # safe while the app is open
cp "$icon" "$contents/Resources/icon.icns"
cat > "$contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleDisplayName</key><string>$name</string>
<key>CFBundleName</key><string>$name</string>
<key>CFBundleIdentifier</key><string>$bundle</string>
<key>CFBundleExecutable</key><string>$executable</string>
<key>CFBundleIconFile</key><string>icon</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>CFBundleDevelopmentRegion</key><string>en</string>
<key>LSMinimumSystemVersion</key><string>$MACOSX_DEPLOYMENT_TARGET</string>
<key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSDesktopFolderUsageDescription</key><string>$name looks for big files here.</string>
<key>NSDocumentsFolderUsageDescription</key><string>$name looks for big files here.</string>
<key>NSDownloadsFolderUsageDescription</key><string>$name looks for big files here.</string>
<key>NSAppleEventsUsageDescription</key><string>$name asks Finder to list and empty the Trash.</string>
</dict></plist>
PLIST
codesign --force --sign - "$app"
echo "Done: $app"
