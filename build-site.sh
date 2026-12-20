#!/bin/sh
# Builds the browser engine and the page, and copies the files the examples run on.
set -eu
cd "$(dirname "$0")"
cargo build --profile web --lib --target wasm32-unknown-unknown
mkdir -p site/engine site/examples
rm -rf site/chunks
cp target/wasm32-unknown-unknown/web/prova.wasm site/engine/
cp target/wasm32-unknown-unknown/web/prova.wasm LICENSE npm/
(cd npm && npm pack --silent --pack-destination ../site >/dev/null && mv ../site/prova-cli-*.tgz ../site/prova-cli.tgz)
cp fixtures/savings_v2.wasm fixtures/savings_v2_fixed.wasm fixtures/savings_v2_renamed.wasm fixtures/vault_v2.wasm fixtures/savings_v2_roles.wasm site/examples/
cp fixtures/state/savings.json fixtures/state/mainnet-pool.json fixtures/state/vault.json site/examples/
cd web
[ -d node_modules ] || npm ci
[ -d passkey/node_modules ] || npm ci --prefix passkey
npm run build
