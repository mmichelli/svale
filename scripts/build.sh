#!/usr/bin/env bash
# Build everything, with the speech library beside the programs that use it.
# Usage: scripts/build.sh [quick|release]
set -euo pipefail
cd "$(dirname "$0")/.."; profile=${1:-quick}
cargo build --profile "$profile"
lib=$(find target/sherpa-onnx-prebuilt -maxdepth 3 -type d -name lib | sort | tail -1)
cp -u "$lib"/*onnx* "target/$profile/"
