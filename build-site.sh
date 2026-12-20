#!/bin/sh
# Builds the browser engine and copies the example files the site runs.
set -eu
cd "$(dirname "$0")"
cargo build --profile web --lib --target wasm32-unknown-unknown
mkdir -p site/engine site/examples
cp target/wasm32-unknown-unknown/web/prova.wasm site/engine/
cp fixtures/savings_v2.wasm fixtures/savings_v2_fixed.wasm fixtures/savings_v2_renamed.wasm site/examples/
cp fixtures/state/savings.json fixtures/state/mainnet-pool.json site/examples/
