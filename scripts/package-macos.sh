#!/bin/sh
# Build both the ZIP consumed by the updater and a disk image for manual installs.
set -eu
cd "$(dirname "$0")/.."
export TARGETS="${TARGETS:-aarch64-apple-darwin x86_64-apple-darwin}"
notarize=false
case "$#:${1:-}" in
    0:) ;;
    1:--notarize)
        : "${TOGOK_DEVELOPER_ID:?Set the Developer ID Application certificate name}"
        : "${TOGOK_NOTARY_PROFILE:?Set the notarytool keychain profile name}"
        case "$TOGOK_DEVELOPER_ID" in
            "Developer ID Application: "*) ;;
            *) echo "Expected a Developer ID Application identity." >&2; exit 2 ;;
        esac
        security find-identity -v -p codesigning | grep -Fq "\"$TOGOK_DEVELOPER_ID\"" || {
            echo "Developer ID Application identity unavailable." >&2
            exit 1
        }
        notarize=true
        ;;
    *) echo "Usage: ./scripts/package-macos.sh [--notarize]" >&2; exit 2 ;;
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
mkdir -p dist "$stage/image"
submit() {
    xcrun notarytool submit "$1" --keychain-profile "$TOGOK_NOTARY_PROFILE" --wait --output-format json > "$stage/notary.json"
    plutil -extract id raw "$stage/notary.json"
    test "$(plutil -extract status raw "$stage/notary.json")" = Accepted
}
if [ "$notarize" = true ]; then
    codesign --force --timestamp --options runtime --sign "$TOGOK_DEVELOPER_ID" "$app"
    codesign --verify --strict --all-architectures "$app"
    ditto -c -k --keepParent "$app" "$stage/submit.zip"
    submit "$stage/submit.zip"
    xcrun stapler staple "$app"
    xcrun stapler validate "$app"
fi
ditto -c -k --norsrc --noextattr --keepParent "$app" "$stage/$base.zip"

ditto --norsrc --noextattr "$app" "$stage/image/Togok.app"
ln -s /Applications "$stage/image/Applications"
hdiutil create -volname Togok -format UDZO -fs HFS+ -srcfolder "$stage/image" "$stage/$base.dmg"
if [ "$notarize" = true ]; then
    codesign --timestamp --sign "$TOGOK_DEVELOPER_ID" "$stage/$base.dmg"
    submit "$stage/$base.dmg"
    xcrun stapler staple "$stage/$base.dmg"
    xcrun stapler validate "$stage/$base.dmg"
fi
TOGOK_REQUIRE_NOTARIZATION="$notarize" ./scripts/verify-dmg.sh "$stage/$base.dmg" "$stage/$base.zip"
for ext in zip dmg; do
    mv -f "$stage/$base.$ext" "dist/$base.$ext"
    echo "Packed and verified dist/$base.$ext"
done
