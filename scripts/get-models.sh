#!/usr/bin/env bash
# Fetch what the captions need: the National Library of Norway's Whisper, and a
# small model that finds speech.  375 MB, once.  Run it again to go on after a stop.
# Usage: get-models.sh [FOLDER]
set -euo pipefail
data="${XDG_DATA_HOME:-$HOME/.local/share}"
dir="${1:-$data/svale/models}"
elg="$data/elg/models"   # Elg, the sister app, uses the same files
right() { [ -f "$1" ] && echo "$2  $1" | sha256sum -c --status -; }
quiet=(--progress-bar); [ -t 2 ] || quiet=(-sS)
get() { # address, file, sha256
  local to="$dir/$2"
  right "$to" "$3" && return
  mkdir -p "$(dirname "$to")"
  if right "$elg/$2" "$3" && cp --reflink=auto "$elg/$2" "$to.part"; then echo "from Elg: $2"
  else
    echo "fetching $2"
    curl "${quiet[@]}" -fL --retry 5 --connect-timeout 20 --speed-limit 1000 --speed-time 60 -C - -o "$to.part" "$1"
  fi
  right "$to.part" "$3" || { rm -f "$to.part"; echo "$2 arrived damaged. Run this again." >&2; exit 1; }
  mv "$to.part" "$to"
}
norwegian=https://github.com/mmichelli/elg/releases/download/languages-1
get https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/silero_vad.onnx silero_vad.onnx 9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6
get $norwegian/nb-whisper-small-encoder.int8.onnx nb-whisper-small/nb-whisper-small-encoder.int8.onnx b4c6c42131bb0072240edd3a82eb929520f4a19feafeb2a559eb9928d4257a3b
get $norwegian/nb-whisper-small-decoder.int8.onnx nb-whisper-small/nb-whisper-small-decoder.int8.onnx eeeb850839c9d0852995dd31e57e1af7699a34b13bc70be3aafa5e75b9c6c345
get $norwegian/nb-whisper-small-tokens.txt nb-whisper-small/nb-whisper-small-tokens.txt b34b360dbb493e781e479794586d661700670d65564001f23024971d1f2fa126
echo "The speech model is in $dir"
