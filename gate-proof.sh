#!/usr/bin/env bash
# What the Gate refuses, shown on testnet with new throwaway keys. Needs the Stellar CLI. Takes about two minutes.
set -uo pipefail
cd "$(dirname "$0")"
keys=$(mktemp -d); trap 'rm -rf "$keys"' EXIT
net=(--network testnet --config-dir "$keys")
gate=257ea76441ebbdc4dbb839f79e1bc8d01ed69a5a91d296e67886945397179417; p1=f634474c91753f7a2d9b5397ac37eaf1d0ab1139327cd58b42e0f6f9ce202eae; p2=d6dbdf7fe9d06ecc85016e1d829a0d8ce11f7e7fa27eb58d480e63ea1a108424; t1=dd7c4f85d7e607bea4f284cfdf9271a25c974b7e37cd1fb06affce6f5d4744b5; t2=1be7d8b50356c53fa8466206c773d2ac472ff6c8a35ab03c4bf86b7f6b750364
for k in ana ben eve; do stellar keys generate $k --fund "${net[@]}" >/dev/null 2>&1 || { echo "Testnet did not fund a key. Try again later."; exit 2; }; done
A=$(stellar keys address ana --config-dir "$keys"); B=$(stellar keys address ben --config-dir "$keys"); E=$(stellar keys address eve --config-dir "$keys")
deploy() { local h=$1; shift; stellar contract deploy --wasm-hash "$h" --source ana "${net[@]}" -- "$@" 2>/dev/null; }
call() { local who=$1; shift; stellar contract invoke --id "$G" --source "$who" "${net[@]}" -- "$@" 2>&1; }
step() { echo "{\"contract\":\"$1\",\"function\":\"upgrade\",\"args\":[{\"bytes\":\"$3\"}],\"before\":\"$2\",\"after\":\"$3\"}"; }
propose() { call ana propose --proposer "$A" --steps "[$1]" --report "$(printf '0%.0s' {1..64})" --link '""' | tail -1; }
fail=0
link() { grep -oE "https://stellar.expert[^ ]*" <<<"$1" | head -1; }
refused() { # what, error number, answer
  if grep -q "Error(Contract, #$2)" <<<"$3"; then echo "refused  $1"; else echo "WRONG    $1"; echo "$3" | tail -3; fail=1; fi
}
worked() { if grep -q "submitted successfully" <<<"$2"; then echo "done     $1  $(link "$2")"; else echo "WRONG    $1"; echo "$2" | tail -3; fail=1; fi; }

G=$(deploy $gate --rules "{\"reviewers\":[\"$A\",\"$B\"],\"approvals\":2,\"delay\":40,\"window\":86400}")
P=$(deploy $p1 --admin "$G"); T=$(deploy $t1 --admin "$G" --pool "$P")
[ -n "$T" ] || { echo "The contracts were not deployed. Try again later."; exit 2; }
echo "Gate $G, pool $P, token $T"; echo
both="$(step "$P" $p1 $p2),$(step "$T" $t1 $t2)"
one=$(propose "$both"); two=$(propose "$(step "$P" $p1 $p2)")
refused "A stranger proposes an upgrade" 2 "$(call eve propose --proposer "$E" --steps "[$both]" --report "$(printf '0%.0s' {1..64})" --link '""')"
refused "Applying with one approval of two" 6 "$(call eve apply --id "$one")"
worked "The second reviewer approves" "$(call ben approve --reviewer_ "$B" --id "$one")"
refused "Applying before the waiting time is over" 7 "$(call eve apply --id "$one")"
call ben approve --reviewer_ "$B" --id "$two" >/dev/null
sleep 45
worked "Both contracts are upgraded in one transaction" "$(call eve apply --id "$one")"
refused "Applying the same proposal twice" 4 "$(call eve apply --id "$one")"
refused "Applying a plan that was rehearsed on older code" 9 "$(call eve apply --id "$two")"
supply=$(stellar contract invoke --id "$T" --source ana "${net[@]}" -- total_supply 2>/dev/null)
if [ "$supply" = '"4200000"' ]; then echo "done     The token still works: total_supply is 4200000"; else echo "WRONG    total_supply is $supply"; fail=1; fi
exit $fail
