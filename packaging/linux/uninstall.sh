#!/usr/bin/env bash
# Remove the program.  Recordings, setup and the speech model stay.
set -euo pipefail
data="${XDG_DATA_HOME:-$HOME/.local/share}"
rm -rf "$HOME/.local/lib/svale"
rm -f "$HOME/.local/bin/svale" "$HOME/.local/bin/svale-mcp" "$data/applications/no.swiftner.Svale.desktop" "$data/icons/hicolor/scalable/apps/no.swiftner.Svale.svg"
if command -v update-desktop-database >/dev/null; then update-desktop-database "$data/applications" 2>/dev/null || true; fi
echo "Removed Svale. Your recordings, the setup and the speech model are still in $data/svale"
