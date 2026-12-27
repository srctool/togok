#!/bin/sh
# Rasterize each point size from its vector source, including the two Retina scales.
set -eu
cd "$(dirname "$0")/.."
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
clang -fobjc-arc -framework AppKit scripts/render-icon.m -o "$stage/render"
for base in icon icon-dev; do
    setdir="$stage/$base.iconset"
    mkdir "$setdir"
    for n in 16 32 128 256 512; do
        for scale in 1 2; do
            suffix=
            if [ "$scale" = 2 ]; then suffix=@2x; fi
            size=$((n * scale))
            "$stage/render" "assets/$base.svg" "$size" "$setdir/icon_${n}x${n}$suffix.png" >/dev/null
        done
    done
    iconutil -c icns -o "$stage/$base.icns" "$setdir"
    iconutil -c iconset -o "$stage/check-$base.iconset" "$stage/$base.icns"
    test -s "$stage/check-$base.iconset/icon_512x512@2x.png"
    cp "$stage/$base.icns" "assets/$base.icns"
    cp "$setdir/icon_128x128@2x.png" "docs/images/$base.png"
done
