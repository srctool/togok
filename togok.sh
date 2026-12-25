#!/bin/sh
# Entry point. Example: ./togok.sh --preview
folder=$(dirname "$(readlink -f "$0")")
program="$folder/Togok Dev.app/Contents/MacOS/togok-dev"
[ -x "$program" ] || { echo "Togok Dev is not built yet. Run: $folder/build-app.sh" >&2; exit 1; }
exec "$program" "$@"
