# Use GStreamer plugins unpacked in a private folder, for a computer where they
# can't be installed.  Usage: source scripts/dev-env.sh
D="$HOME/.cache/svale-dev"
export GST_PLUGIN_PATH="$D/root/usr/lib/gstreamer-1.0" LD_LIBRARY_PATH="$D/root/usr/lib" GST_REGISTRY="$D/registry.bin"
