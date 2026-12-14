#!/usr/bin/env bash
# Build the browser version of the app (docs/web-build.md) into a folder:
#   scripts/build-web.sh [out-dir] [--release]
# Needs: the wasm32-unknown-unknown Rust target, wasm-bindgen-cli at the version in Cargo.lock
# (cargo install wasm-bindgen-cli --version <it>), and Node with `npm ci` done in tauri/.
set -euo pipefail
cd "$(dirname "$0")/.."
out="${1:-_site/app}"
profile=debug; flag=""
if [ "${2:-}" = "--release" ]; then profile=web-release; flag="--profile web-release"; fi

# 1. The Rust core as WebAssembly, with its JavaScript glue, where the worker imports it from.
cargo build --target wasm32-unknown-unknown $flag -p portmanteau-web
rm -rf tauri/src/web/engine
wasm-bindgen --target web --no-typescript --out-dir tauri/src/web/engine --out-name portmanteau_web \
  "target/wasm32-unknown-unknown/$profile/portmanteau_web.wasm"

# 2. The front end, started from src/web/main.tsx.
(cd tauri && npx vite build --config vite.web.config.ts)

# 3. Put it together.
rm -rf "$out"
mkdir -p "$out"
cp -r tauri/dist-web/. "$out/"
mv "$out/web.html" "$out/index.html"
cp assets/icon/icon.png "$out/icon.png"
ls -l "$out" "$out/assets" | head -30
