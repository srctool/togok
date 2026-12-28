#!/bin/sh
# Build both the ZIP consumed by the updater and a disk image for manual installs.
set -eu
cd "$(dirname "$0")/.."
export TARGETS="${TARGETS:-aarch64-apple-darwin x86_64-apple-darwin}"
sign=false
notarize=false
case "$#:${1:-}" in
    0:) ;;
    1:--sign|1:--notarize)
        : "${TOGOK_DEVELOPER_ID:?Set the Developer ID Application certificate name}"
        case "$TOGOK_DEVELOPER_ID" in
            "Developer ID Application: "*) ;;
            *) echo "Expected a Developer ID Application identity." >&2; exit 2 ;;
        esac
        security find-identity -v -p codesigning | grep -Fq "\"$TOGOK_DEVELOPER_ID\"" || {
            echo "Developer ID Application identity unavailable." >&2
            exit 1
        }
        sign=true
        if [ "$1" = --notarize ]; then
            : "${TOGOK_NOTARY_PROFILE:?Set the notarytool keychain profile name}"
            xcrun notarytool history --keychain-profile "$TOGOK_NOTARY_PROFILE" --output-format json > /dev/null
            notarize=true
        fi
        ;;
    *) echo "Usage: ./scripts/package-macos.sh [--sign | --notarize]" >&2; exit 2 ;;
esac
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
./build-app.sh --production "$stage"
app="$stage/Togok.app"
version=$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")
arch=$(lipo -archs "$app/Contents/MacOS/togok")
case "$arch" in
    *" "*)
        for cpu in arm64 x86_64; do
            lipo "$app/Contents/MacOS/togok" -verify_arch "$cpu"
        done
        arch=universal
        ;;
esac
base="Togok-$version-macos-$arch"
mkdir -p dist
# Keep the layout tools isolated from the user's Python and the app bundle.
python3 -m venv "$stage/tools"
"$stage/tools/bin/python" -m pip install --disable-pip-version-check -q \
    --only-binary=:all: --require-hashes -r scripts/dmg-requirements.txt
clang -fobjc-arc -framework AppKit scripts/render-dmg.m -o "$stage/render-dmg"
"$stage/render-dmg" "$stage"
iconutil -c icns "$stage/disk.iconset" -o "$stage/disk.icns"
submit() {
    xcrun notarytool submit "$1" --keychain-profile "$TOGOK_NOTARY_PROFILE" --output-format json > "$stage/submission.json"
    id=$(plutil -extract id raw "$stage/submission.json")
    echo "Submitted $(basename "$1") to Apple ($id)"
    xcrun notarytool wait "$id" --keychain-profile "$TOGOK_NOTARY_PROFILE" --output-format json > "$stage/notary.json"
    status=$(plutil -extract status raw "$stage/notary.json")
    echo "Notarization status: $status"
    if [ "$status" != Accepted ]; then
        echo "Inspect with: xcrun notarytool log $id --keychain-profile <profile>" >&2
        exit 1
    fi
}
if [ "$sign" = true ]; then
    codesign --force --timestamp --options runtime --sign "$TOGOK_DEVELOPER_ID" "$app"
    codesign --verify --strict --all-architectures "$app"
fi
if [ "$notarize" = true ]; then
    ditto -c -k --keepParent "$app" "$stage/submit.zip"
    submit "$stage/submit.zip"
    xcrun stapler staple "$app"
    xcrun stapler validate "$app"
fi
ditto -c -k --keepParent "$app" "$stage/$base.zip"
"$stage/tools/bin/python" -m dmgbuild -s scripts/dmg-settings.py Togok "$stage/$base.dmg"
if [ "$sign" = true ]; then
    codesign --timestamp --sign "$TOGOK_DEVELOPER_ID" "$stage/$base.dmg"
    codesign --verify --strict "$stage/$base.dmg"
fi
if [ "$notarize" = true ]; then
    submit "$stage/$base.dmg"
    xcrun stapler staple "$stage/$base.dmg"
    xcrun stapler validate "$stage/$base.dmg"
fi
# Finder's file icon lives in the local resource fork. Only the volume icon
# inside the DMG survives a plain download, so check the file icon here.
(
    cd "$stage"
    echo "read 'icns' (-16455) \"disk.icns\";" > icon.r
    Rez -append icon.r -o "$base.dmg"
    SetFile -a C "$base.dmg"
    test "$(GetFileInfo -aC "$base.dmg")" = 1
    test -s "$base.dmg/..namedfork/rsrc"
)
if [ "$sign" = true ]; then
    codesign --verify --strict "$stage/$base.dmg"
fi
TOGOK_REQUIRE_NOTARIZATION="$notarize" ./scripts/verify-dmg.sh "$stage/$base.dmg" "$stage/$base.zip"
for ext in zip dmg; do
    mv -f "$stage/$base.$ext" "dist/$base.$ext"
    echo "Packed and verified dist/$base.$ext"
done
if [ "$sign" = true ] && [ "$notarize" = false ]; then
    echo "Developer ID signed only. Not notarized, for local testing." >&2
fi
