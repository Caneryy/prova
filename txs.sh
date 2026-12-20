#!/usr/bin/env bash
# Reads the transactions named in the README back from testnet and checks that each ended the way we say.
set -uo pipefail
fail=0
tx() { # expected result, name, hash
  local got; got=$(curl -fsS "https://horizon-testnet.stellar.org/transactions/$3" | grep -oE '"successful": *(true|false)' | grep -oE 'true|false')
  if [ "$got" = "$1" ]; then echo "as stated  $2 (successful: $got)"
  elif [ -z "$got" ]; then echo "??         $2: testnet did not answer"; fail=1
  else echo "OTHER      $2 (successful: $got)"; fail=1; fi
}
tx true "A token call before its pool was upgraded alone" 3ef69ba1d443ef97ae30474cfc598b8832ae282632435f896bb769a06cc2e6ad
tx false "The same call after it" 37d3964631f75532fbef07f8ea9cc0a267594cca5727d2c4fe416c7e13469c1e
tx true "A pool and its token upgraded together" 7aa99f116f5f7a6a500f48d3431e2e4fa5b78c8edeff6a26263c2a3ef2f90e9a
tx true "Two upgrades proposed" fb05a85f8bf5e4ee7026a695732e60af06c28290c387ee4043c8a68af724599b
tx true "Approved with a passkey" 7af794559c935b05f9a500d83ce70283be5c2444adf0873294be6358c669b201
tx true "Both upgrades applied in one transaction" 3338517b03fec868d7181124cb6ca0147797c801391c9860f5e242434ec10cef
tx false "An approved upgrade refused, because the code had moved" 2e59f2162197c9f14fc0f42660fe6649bcf86f3921c752b7b9bbc23689d725ed
exit $fail
