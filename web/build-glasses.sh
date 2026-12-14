#!/usr/bin/env bash
# Run from the repository root with the same tools as the regular web build.
set -euo pipefail
target=wasm32-unknown-unknown
out=dist/glasses
cargo build --locked --profile web --target "$target" --no-default-features --example glasses
wasm-bindgen --no-typescript --target web --out-dir "$out" --out-name dungeon \
  "target/$target/web/examples/glasses.wasm"
cp -R web/glasses/. "$out/"
cp assets/fonts/{unscii-8.ttf,LICENSE_UNSCII} "$out/"
# Changing any file (including the game) installs a fresh offline cache.
version=$(cd "$out" && sha256sum *.html *.css *.js *.wasm *.svg *.ttf | sha256sum | cut -c1-16)
sed -i "s/__VERSION__/$version/" "$out/sw.js"
