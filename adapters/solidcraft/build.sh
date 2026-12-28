#!/bin/sh
# Bygger SolidCraft-komponenten utan att kopiera verktyg eller binärer till repot.
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
CARGO=${CARGO:-cargo}
WASM_TOOLS=${WASM_TOOLS:-wasm-tools}

cd "$ROOT/speaker-cabinet-src"
"$CARGO" build --release --target wasm32-unknown-unknown
"$WASM_TOOLS" component new \
  target/wasm32-unknown-unknown/release/speaker_cabinet_src.wasm \
  -o "$ROOT/speaker-cabinet/speaker-cabinet.wasm"
