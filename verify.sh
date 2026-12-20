#!/usr/bin/env bash
# Is the code on testnet the code in this repository? Builds the contracts and compares their SHA-256. Reads only.
# The bytes depend on the toolchain, so rust-toolchain.toml pins it and the Stellar CLI has to be 26.0.0.
set -uo pipefail
cd "$(dirname "$0")"
fail=0
hash() { if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -c1-64; }
on_chain() { # the hash of the code a testnet contract runs
  local f; f=$(mktemp); stellar contract fetch --id "$1" --network testnet --out-file "$f" >/dev/null 2>&1 && hash "$f"; rm -f "$f"
}
for d in gate demo; do (cd $d && stellar contract build >/dev/null 2>&1) || { echo "The contracts in $d did not build"; exit 2; }; done
check() { # name, built file, contract
  local built live; built=$(hash "$2"); live=$(on_chain "$3")
  if [ -z "$live" ]; then echo "??    $1: testnet did not answer"; fail=1
  elif [ "$built" = "$live" ]; then echo "same  $1 $3 ${live:0:16}"
  else echo "OTHER $1 $3 runs ${live:0:16}, this checkout builds ${built:0:16}"; fail=1; fi
}
out=target/wasm32v1-none/release
check "Gate" gate/$out/prova_gate.wasm CAUXYBTKCM53VHDK5JGCKOXW3Z7KLNA5FOPY3AWRFK2BALJCSLEVTMYH
check "Demo pool, upgraded by the Gate" demo/$out/pool_v2.wasm CCIT3274SXMNARKFGDAVM64PKJQ6RQSHODJJ2ADMRDJUKYMWZWCHTRDL
check "Demo token, upgraded by the Gate" demo/$out/token_v2.wasm CDVXMWEKW6JDXPR22Y2VBXAIRWBHJL7JKYABSWOCGWRRWZXDHJ3I6D4R
check "Savings demo" demo/$out/savings_v1.wasm CA746VPEN3WF24DI7A4CFSCAGWDG4CTRSNMGCJJWOVL5GUEXL4WQQYLI
check "Vault priced by Reflector" demo/$out/vault_v1.wasm CCULPXUJ74ULOOM6WCKQCDHY5DPYOCGGMIWOXMK2ALE2PKYNL5A2UFZP
exit $fail
