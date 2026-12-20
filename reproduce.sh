#!/usr/bin/env bash
# Re-runs the four rehearsals shown on the site, on the saved copy of the data in fixtures/state.
# ./reproduce.sh --live reads testnet and mainnet instead. Read-only: no wallet, no keys, nothing is sent.
set -u
cd "$(dirname "$0")"
cargo build --release --locked || exit 2
fail=0
savings="--state fixtures/state/savings.json"; pool="--state fixtures/state/mainnet-pool.json"
[ "${1:-}" = --live ] && { savings="--network testnet"; pool="--replay 0"; }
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
expect 0 "Same feature with old savers converted" $savings --id CA746VPEN3WF24DI7A4CFSCAGWDG4CTRSNMGCJJWOVL5GUEXL4WQQYLI --wasm fixtures/savings_v2_fixed.wasm $SAVERS
expect 1 "Mainnet pool drops a function its tokens still call" $pool \
  --id CCTUJZLYFAW7ZNQD2SXMUZIHBUUJJICYRKWLZJ6SK6TGNAWNXOJIV6J7 \
  --baseline 06ad97dce3df3f7e3c9a9b7151e12bbac9cf68f2a070242c821516408f64b998 \
  --wasm bbf1419542af6c6fb7c46ac02520966e78be5ff8b9ed796d3a3748bf31b35c30 \
  --dependent CDTHJR27QWKAPCFTZWKP7GTX3RZO7HACVAC2KLCW2RENCMOCI35ORU5K \
  --assume CDTHJR27QWKAPCFTZWKP7GTX3RZO7HACVAC2KLCW2RENCMOCI35ORU5K=b3bb5b1852aecbca42560a9f7cf237218ffa353a4997f58a609fb77aba10253e
exit $fail
