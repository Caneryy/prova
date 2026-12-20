#!/usr/bin/env bash
# Re-runs the rehearsals shown on the site, on the saved copy of the data in fixtures/state.
# ./reproduce.sh --live reads testnet and mainnet instead. Read-only: no wallet, no keys, nothing is sent.
set -u
cd "$(dirname "$0")"
cargo build --release --locked || exit 2
fail=0
savings="--state fixtures/state/savings.json"; pool="--state fixtures/state/mainnet-pool.json"
[ "${1:-}" = --live ] && { savings="--network testnet"; pool=""; }
expect() { # expected exit code, name, options
  local want=$1 name=$2; shift 2
  echo; echo "== $name"
  ./target/release/prova check "$@"
  local got=$?
  if [ $got = "$want" ]; then echo "-- as expected (exit $got)"; else echo "-- UNEXPECTED exit $got, wanted $want"; fail=1; fi
}
SAVERS="--call balance:GATT3QH4FSAQXI4SRB5LJTNECCGZLSAVPV7CWFMSL237ZJLR4T4KKZYZ --call balance:GBY2JZTVMN3FNXC77F2544PFM65OOGOTXPDJ5YBENLXS5CMXC4ILUHEX --call balance:GBHP4NTM7C3IW4WHWX72I4BU6LL3HQLBQED4VDN55T6ZQ67ONAJLLOLW"
expect 1 "One new field, unit test passes, real savers unreadable" $savings --id CA746VPEN3WF24DI7A4CFSCAGWDG4CTRSNMGCJJWOVL5GUEXL4WQQYLI --wasm fixtures/savings_v2.wasm $SAVERS
expect 1 "One renamed storage key, nothing fails, balances read as zero" $savings --id CA746VPEN3WF24DI7A4CFSCAGWDG4CTRSNMGCJJWOVL5GUEXL4WQQYLI --wasm fixtures/savings_v2_renamed.wasm $SAVERS
expect 1 "Upgrades get their own role, and contracts from before it ask nobody" $savings --id CA746VPEN3WF24DI7A4CFSCAGWDG4CTRSNMGCJJWOVL5GUEXL4WQQYLI --wasm fixtures/savings_v2_roles.wasm $SAVERS
expect 0 "Same feature with old savers converted" $savings --id CA746VPEN3WF24DI7A4CFSCAGWDG4CTRSNMGCJJWOVL5GUEXL4WQQYLI --wasm fixtures/savings_v2_fixed.wasm $SAVERS
expect 1 "Mainnet pool drops a function its ten tokens still call" $(cat fixtures/state/mainnet-pool.args) $pool
plan() { # expected exit code, name, options
  local want=$1 name=$2; shift 2
  echo; echo "== $name"
  ./target/release/prova plan "$@" | head -4
  local got=${PIPESTATUS[0]}
  if [ $got = "$want" ]; then echo "-- as expected (exit $got)"; else echo "-- UNEXPECTED exit $got, wanted $want"; fail=1; fi
}
expect 0 "The broken version with the fix Prova suggested" $savings --id CA746VPEN3WF24DI7A4CFSCAGWDG4CTRSNMGCJJWOVL5GUEXL4WQQYLI --wasm fixtures/savings_v2_suggested.wasm $SAVERS
[ "${1:-}" = --live ] && vault="--network testnet" || vault="--state fixtures/state/vault.json"
expect 1 "A vault reads Reflector with the wrong decimals, and no call fails" $vault --id CCULPXUJ74ULOOM6WCKQCDHY5DPYOCGGMIWOXMK2ALE2PKYNL5A2UFZP --wasm fixtures/vault_v2.wasm
[ "${1:-}" = --live ] && where="" || where="--state fixtures/state/mainnet-plan.json"
plan 1 "Mainnet pool and ten tokens, one at a time" $(cat fixtures/state/mainnet-plan.args) $where
plan 0 "The same eleven upgrades in one transaction" $(cat fixtures/state/mainnet-plan.args) $where --atomic
exit $fail
