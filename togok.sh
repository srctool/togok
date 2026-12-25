#!/bin/sh
# Entry point. Example: ./togok.sh --preview
folder=$(dirname "$(readlink -f "$0")")
program="$folder/Togok.app/Contents/MacOS/togok"
[ -x "$program" ] || { echo "togok is not built yet. Run: $folder/build-app.sh" >&2; exit 1; }
exec "$program" "$@"
