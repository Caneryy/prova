#!/usr/bin/env bash
# Writes the saved reports the site opens, from the saved ledger data in fixtures/state.
set -eu
cd "$(dirname "$0")"
cargo build --release --locked
out=site/reports
ID=CA746VPEN3WF24DI7A4CFSCAGWDG4CTRSNMGCJJWOVL5GUEXL4WQQYLI
SAVERS="--call balance:GATT3QH4FSAQXI4SRB5LJTNECCGZLSAVPV7CWFMSL237ZJLR4T4KKZYZ --call balance:GBY2JZTVMN3FNXC77F2544PFM65OOGOTXPDJ5YBENLXS5CMXC4ILUHEX --call balance:GBHP4NTM7C3IW4WHWX72I4BU6LL3HQLBQED4VDN55T6ZQ67ONAJLLOLW"
check() { # file name, title, options. Exit 1 means a break was found, which is the point of most of these.
  local name=$1 title=$2; shift 2
  ./target/release/prova check "$@" --title "$title" --json "$out/$name.json" --html "$out/$name.html" > /dev/null || [ $? = 1 ]
}
savings() { check "$1" "$2" --state fixtures/state/savings.json --id $ID --wasm "fixtures/$3.wasm" $SAVERS; }
savings new-field "Adding one field to a savings contract" savings_v2
savings renamed-key "Renaming a storage key" savings_v2_renamed
savings new-field-fixed "The same change, with old savers converted" savings_v2_fixed
savings open-door "Giving upgrades their own role" savings_v2_roles
check price "Reading a Reflector price with the wrong decimals" --state fixtures/state/vault.json --id CCULPXUJ74ULOOM6WCKQCDHY5DPYOCGGMIWOXMK2ALE2PKYNL5A2UFZP --wasm fixtures/vault_v2.wasm
check mainnet-pool "A lending pool and its ten tokens, 19 December 2026" $(cat fixtures/state/mainnet-pool.args) --state fixtures/state/mainnet-pool.json
read -r id old pool from to <<< "$(node -p 'const p=require("./site/data/pool.json"),t=p.tokens[0];[t.id,t.old,p.id,p.old,p.new].join(" ")')"
./target/release/prova watch "$id" --assume "$id=$old" --changed "$pool=$from..$to@2026-12-19T05:10:02Z" --state fixtures/state/mainnet-pool.json --json $out/watch.json > /dev/null || [ $? = 1 ]
hash=$(node -e 'const s=require("fs").readFileSync("src/report.html","utf8"),i=s.lastIndexOf("<script>")+8;console.log(require("crypto").createHash("sha256").update(s.slice(i,s.lastIndexOf("</script>"))).digest("base64"))')
perl -pi -e "s|sha256-[^']+|sha256-$hash|" site/vercel.json
echo "Reports written. Script hash $hash"
