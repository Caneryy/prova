# Plans and the Gate

For upgrades that belong together.

## Several contracts at once

```sh
prova plan --step POOL=pool_v2.wasm --step TOKEN=token_v2.wasm
```

Prova runs the calls with everything upgraded, then after each step. If calls break on the way, it looks for another order. The answer is one of these:

- The order works, one step at a time.
- Another order works, and here it is.
- No order works, so ship them in one transaction.
- The new code breaks even when everything is upgraded.

On the mainnet pool and its ten tokens, 157 calls, the answer is one transaction. Every order passes through a state where `total_supply` fails. `./reproduce.sh` repeats this offline.

## The Gate

The Gate becomes the admin of your contracts. An upgrade then goes through four steps:

1. A reviewer proposes the steps. Each upgrade names the code it replaces and the code it brings, by hash.
2. Other reviewers open the proposal, rehearse it themselves and approve.
3. A waiting time passes. Anyone who depends on you can rehearse the new code against their own contract in the meantime.
4. Anyone calls `apply`. Every step runs in one transaction. If one fails, none happen.

It refuses to apply when:

- approvals are missing, the waiting time is not over, or the proposal has expired
- a contract no longer runs the code that was rehearsed
- a step brings other code than approved, or changes code without saying so

Any reviewer can stop a proposal. The rules are fixed when the Gate is created.

The report hash in a proposal names the report the proposer used. It does not prove the report is right, so reviewers rehearse again instead of trusting it.

## On testnet

| What happened | Result | Transaction |
|---|---|---|
| The ordinary way: a pool upgraded alone, then a call to its token. The [same call](https://stellar.expert/explorer/testnet/tx/3ef69ba1d443ef97ae30474cfc598b8832ae282632435f896bb769a06cc2e6ad) worked just before | **Failed**, `trying to invoke non-existent contract function` | [37d39646](https://stellar.expert/explorer/testnet/tx/37d3964631f75532fbef07f8ea9cc0a267594cca5727d2c4fe416c7e13469c1e) |
| A pool and its token upgraded together | Applied | [7aa99f11](https://stellar.expert/explorer/testnet/tx/7aa99f116f5f7a6a500f48d3431e2e4fa5b78c8edeff6a26263c2a3ef2f90e9a) |
| Two upgrades proposed | Open | [fb05a85f](https://stellar.expert/explorer/testnet/tx/fb05a85f8bf5e4ee7026a695732e60af06c28290c387ee4043c8a68af724599b) |
| Approved from a Passkey Kit wallet, after a rehearsal in the browser | Approved | [7af79455](https://stellar.expert/explorer/testnet/tx/7af794559c935b05f9a500d83ce70283be5c2444adf0873294be6358c669b201) |
| Both upgrades of that proposal | Applied | [3338517b](https://stellar.expert/explorer/testnet/tx/3338517b03fec868d7181124cb6ca0147797c801391c9860f5e242434ec10cef) |
| An approved upgrade, after the contract had moved to other code | **Failed, error 9 `CodeMoved`** | [2e59f216](https://stellar.expert/explorer/testnet/tx/2e59f2162197c9f14fc0f42660fe6649bcf86f3921c752b7b9bbc23689d725ed) |

`./txs.sh` reads them back from the network and checks the results. [Gate CAUXY...TMYH](https://stellar.expert/explorer/testnet/contract/CAUXYBTKCM53VHDK5JGCKOXW3Z7KLNA5FOPY3AWRFK2BALJCSLEVTMYH) has a proposal open. Rehearse it yourself:

```sh
prova proposal CAUXYBTKCM53VHDK5JGCKOXW3Z7KLNA5FOPY3AWRFK2BALJCSLEVTMYH 2 --network testnet
```
