#!/usr/bin/env bash
# Run from the repository root with the same tools as the regular web build.
set -euo pipefail
target=wasm32-unknown-unknown
out=dist/glasses
# Keep the app self-contained for offline play. Pages already has an optimized
# web build, so reuse its bindings, WASM and generated module paths there.
if [[ ${1:-} == --use-web-build ]]; then
  mkdir -p "$out/full"
  cp -R dist/{gridvail.js,gridvail_bg.wasm,snippets} "$out/full/"
else
  cargo build --locked --profile web --target "$target"
  wasm-bindgen --no-typescript --target web --out-dir "$out/full" --out-name gridvail \
    "target/$target/web/pav_ecs_game_bevy_port.wasm"
fi
cargo build --locked --profile web --target "$target" --no-default-features --example glasses
wasm-bindgen --no-typescript --target web --out-dir "$out" --out-name dungeon \
  "target/$target/web/examples/glasses.wasm"
# Use the same Binaryen pass as the standard Pages build when available.
if command -v wasm-opt >/dev/null; then
  wasm-opt -Oz --all-features -o "$out/dungeon_bg.wasm" "$out/dungeon_bg.wasm"
fi
cp -R web/glasses/. "$out/"
cp assets/fonts/{unscii-8.ttf,LICENSE_UNSCII} "$out/"
# wasm-bindgen names its JS snippet directories using the crate hash.
cd "$out"
files=$(find full -type f | LC_ALL=C sort | sed 's|.*|"./&",|' | tr -d '\n')
sed -i "s|/\* FULL_ASSETS \*/|$files|" sw.js
version=$(sha256sum *.html *.css *.js *.wasm *.svg *.ttf $(find full -type f | LC_ALL=C sort) | sha256sum | cut -c1-16)
sed -i "s/__VERSION__/$version/" sw.js
