#!/usr/bin/env bash
# Install Svale for this user, from this folder's build.  No root needed.
# Usage: scripts/build.sh release && packaging/linux/install.sh
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"; built="$root/target/release"
lib="$HOME/.local/lib/svale"; data="${XDG_DATA_HOME:-$HOME/.local/share}"
# A meeting under way keeps its programs; replacing them is for another time.
if pgrep -u "$(id -u)" -f "^$lib/svale-service" >/dev/null; then echo "Svale is running. Close it, and run this again." >&2; exit 1; fi
mkdir -p "$HOME/.local/lib" "$HOME/.local/bin" "$data/applications" "$data/icons/hicolor/scalable/apps"
# Put together aside, so a full disk leaves the version that was there.
rm -rf "$lib.new"; mkdir "$lib.new"
for p in svale svale-service svale-media svale-engine svale-mcp; do install -m755 "$built/$p" "$lib.new/"; done
install -m644 "$built"/*.so "$root/LICENSE" "$root/THIRD-PARTY.md" "$lib.new/"
install -m755 "$root/scripts/get-models.sh" "$root/packaging/linux/uninstall.sh" "$lib.new/"
rm -rf "$lib.old"; if [ -d "$lib" ]; then mv "$lib" "$lib.old"; fi
mv "$lib.new" "$lib"; rm -rf "$lib.old"
for p in svale svale-mcp; do ln -sf "$lib/$p" "$HOME/.local/bin/$p"; done
install -m644 "$root/packaging/icons/svale.svg" "$data/icons/hicolor/scalable/apps/no.swiftner.Svale.svg"
sed "s|^Exec=.*|Exec=\"$lib/svale\"|" "$root/packaging/linux/svale.desktop" > "$data/applications/no.swiftner.Svale.desktop"
if command -v update-desktop-database >/dev/null; then update-desktop-database "$data/applications" 2>/dev/null || true; fi
"$lib/get-models.sh"
echo "Installed. Start Svale from your applications, or run: $lib/svale"
lacks="$("$lib/svale-media" --check 2>&1 || true)"
if [ -n "$lacks" ]; then
  echo "It can't film yet. This computer lacks: $lacks"
  if command -v pacman >/dev/null; then echo "Get it with: sudo pacman -S --needed gst-plugins-good gst-plugins-bad gst-plugins-ugly gst-libav"
  elif command -v apt >/dev/null; then echo "Get it with: sudo apt install gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-plugins-ugly gstreamer1.0-libav"
  elif command -v dnf >/dev/null; then echo "Get it with: sudo dnf install gstreamer1-plugins-good gstreamer1-plugins-bad-free gstreamer1-plugins-bad-free-extras gstreamer1-plugin-libav gstreamer1-plugins-ugly"; fi
fi
echo "To remove it later: $lib/uninstall.sh"
