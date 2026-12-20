#!/bin/sh
# Local desktop or CLI. Keep user projects writable on read-only installation media.
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
app="$here/KIONOV-buildingphysics"
if [ ! -x "$app" ]; then
    printf '%s\n' "chmod +x \"$app\"" >&2
    exit 126
fi
if [ -z "${KIONOV_BP_HOME:-}" ]; then
    KIONOV_BP_HOME=${XDG_DATA_HOME:-"$HOME/.local/share"}/KIONOV/buildingphysics
    export KIONOV_BP_HOME
fi
exec "$app" "$@"
