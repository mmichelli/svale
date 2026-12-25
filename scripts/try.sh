#!/bin/bash
# Try all of Svale on this computer: the server, a planned meeting, and the
# clerk's window with a test picture instead of a camera.  Nothing leaves the
# computer.  Everything is kept in one folder, and used again the next time.
#
#   scripts/try.sh [FOLDER]        ~/svale-test without one
set -eu
cd "$(dirname "$0")/.."
FOLDER=$(realpath -m "${1:-$HOME/svale-test}")
[ -d "$HOME/.cache/svale-dev" ] && . scripts/dev-env.sh
[ "${SVALE_BIN:-}" ] || scripts/build.sh
export SVALE_BIN=${SVALE_BIN:-$PWD/target/quick}
exec python3 scripts/try.py "$FOLDER"
