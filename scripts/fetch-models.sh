#!/usr/bin/env bash
# Downloads the default speech models into ./models (Git Bash, macOS, Linux).
set -euo pipefail
BASE="https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models"
ARCHIVE="sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8.tar.bz2"
SHA256="a2bc508667e1016024d4a335627c1f3d866a0b9e70a2279fed299b18e756e3d1"
cd "$(dirname "$0")/.."
mkdir -p models
if [ ! -f models/parakeet-tdt-0.6b-v3/tokens.txt ]; then
  curl -fL --retry 3 -o "models/$ARCHIVE" "$BASE/$ARCHIVE"
  echo "$SHA256  models/$ARCHIVE" | sha256sum -c -
  tar -xjf "models/$ARCHIVE" -C models
  rm -rf models/parakeet-tdt-0.6b-v3
  mv models/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8 models/parakeet-tdt-0.6b-v3
  rm "models/$ARCHIVE"
fi
[ -f models/silero_vad.onnx ] || curl -fL --retry 3 -o models/silero_vad.onnx "$BASE/silero_vad.onnx"
echo "models ready in $(pwd)/models"
