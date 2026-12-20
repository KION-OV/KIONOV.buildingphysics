#!/bin/sh
# Same source tree and project format on Linux. No downloads or VM changes.
set -eu
cd "$(dirname "$0")/.."
export CARGO_NET_OFFLINE=true
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-3}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-"$PWD/target/linux"}"
if [ ! -f Linux/Cargo.lock ]; then
    cargo generate-lockfile --manifest-path Linux/Cargo.toml --offline
fi
cargo build --manifest-path Linux/Cargo.toml --release --locked --offline
app="$CARGO_TARGET_DIR/release/kionov-buildingphysics"
printf '%s\n' "$app"
case "${1:-}" in
  --probe|--probe-solver)
    folder="$PWD/Testlaeufe/Linux-$(date -u +%Y%m%d-%H%M%S)-$$"
    "$app" "$1" "$folder"
    cat "$folder/Bedienpruefung.txt"
    ;;
esac
