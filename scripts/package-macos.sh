#!/bin/sh
# Build Togok.app for Apple silicon and Intel, and pack it into dist/ for a release.
# TARGETS="aarch64-apple-darwin" packs it for one kind of Mac only.
set -eu
cd "$(dirname "$0")/.."
export TARGETS="${TARGETS:-aarch64-apple-darwin x86_64-apple-darwin}"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
./build-app.sh --production "$stage"
app="$stage/Togok.app"

version=$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")
arch=$(lipo -archs "$app/Contents/MacOS/togok")
case "$arch" in *" "*) arch=universal ;; esac
zip="dist/Togok-$version-macos-$arch.zip"
mkdir -p dist
rm -f "$zip"
ditto -c -k --norsrc --noextattr --keepParent "$app" "$zip"

# What people download must still have a valid signature and start.
check="$stage/check"
ditto -x -k "$zip" "$check"
codesign --verify --strict "$check/Togok.app"
test "$(plutil -extract CFBundleIdentifier raw "$check/Togok.app/Contents/Info.plist")" = local.togok
test "$("$check/Togok.app/Contents/MacOS/togok" --version)" = "Togok $version (local.togok, ~/.togok)"
"$check/Togok.app/Contents/MacOS/togok" --help > /dev/null
echo "Packed: $zip"
