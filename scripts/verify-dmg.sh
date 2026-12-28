#!/bin/sh
# Exercise an installed copy on the current Mac, without touching /Applications.
set -eu
test "$#" -eq 2 || { echo "Usage: $0 package.dmg package.zip" >&2; exit 2; }
stage=$(mktemp -d)
mount="$stage/mounted"
attached=false
cleanup() {
    if [ "$attached" = true ]; then
        hdiutil detach "$mount" -quiet || return
    fi
    rm -rf "$stage"
}
trap cleanup EXIT

hdiutil verify "$1"
mkdir "$stage/home" "$stage/Applications"
hdiutil attach -quiet -readonly -nobrowse -mountpoint "$mount" "$1"
attached=true
test "$(readlink "$mount/Applications")" = /Applications
test "$(GetFileInfo -aC "$mount")" = 1
iconutil -c iconset "$mount/.VolumeIcon.icns" -o "$stage/volume.iconset"
test -s "$stage/volume.iconset/icon_512x512@2x.png"
test -s "$mount/.DS_Store"
test -s "$mount/.background.tiff"
app="$stage/Applications/Togok.app"
ditto "$mount/Togok.app" "$app"
hdiutil detach -quiet "$mount"
attached=false

ditto -x -k "$2" "$stage/archive"
diff -qr "$app/Contents" "$stage/archive/Togok.app/Contents"
test "$(plutil -extract CFBundleIdentifier raw "$app/Contents/Info.plist")" = local.togok
version=$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")
for bundle in "$app" "$stage/archive/Togok.app"; do
    codesign --verify --strict --all-architectures "$bundle"
    if [ "${TOGOK_REQUIRE_NOTARIZATION:-false}" = true ]; then
        xcrun stapler validate "$bundle"
        spctl --assess --type execute "$bundle"
    fi
    exe="$bundle/Contents/MacOS/togok"
    test "$(HOME="$stage/home" "$exe" --version)" = "Togok $version (local.togok, ~/.togok)"
    HOME="$stage/home" "$exe" --help > /dev/null
done
echo "Verified matching DMG and ZIP for Togok $version on $(uname -m)"
