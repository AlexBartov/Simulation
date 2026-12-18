#!/usr/bin/env bash
# Produces a relocatable static site, including under /Simulation/.
set -euo pipefail
cd "$(dirname "$0")"
cargo build --locked --profile web --target wasm32-unknown-unknown --bin simulation-editor
mkdir -p dist
cp web/boot.js ../demo/editor.{gif,png} dist/
wasm-bindgen --target web --out-dir dist --out-name simulation --no-typescript \
  target/wasm32-unknown-unknown/web/simulation-editor.wasm

# Give the loader, generated bindings and WASM a shared browser cache key.
version=$(cat dist/boot.js dist/simulation.js dist/simulation_bg.wasm | cksum | awk '{print $1}')
sed "s|\./boot\.js|./boot.js?v=$version|" web/index.html > dist/index.html
