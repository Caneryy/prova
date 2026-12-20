# Prova

**Rehearse a Soroban upgrade on real ledger state, let reviewers repeat it, and ship exactly that code in one transaction.**

When you upgrade a Soroban contract, the code changes and the stored data stays. Unit tests start from an empty ledger. They cannot tell you whether the new code can read what is already there, or whether another contract still calls the function you just removed.

Prova copies the live state it needs to your machine, runs real calls on the old and the new code, and shows which ones break and why. Rehearsing needs no wallet and sends nothing to the network.

| Part | What it does |
|---|---|
| `prova check` | Rehearses one upgrade and, for some breaks, writes Rust to start the fix from |
| `prova plan` | Rehearses several linked upgrades and every state on the way. Says whether they can go one by one |
| [Gate](gate/src/lib.rs) | A Soroban contract that applies an approved plan in one transaction, or not at all. Testnet only, not audited |
| `prova proposal` | Rehearses a proposal waiting in a Gate, using its exact calls |
| [The site](site) | All of this in a browser, with Freighter for proposing, approving and applying |

*Prova* is Turkish for rehearsal and Portuguese for proof. Built for the Build Your Bridge hackathon, Open / Builder Tools.

## Try it

In a browser, with nothing to install: open the site, pick an example or paste a contract address, and run it. The engine is the same Rust code compiled to WebAssembly. It talks to Stellar RPC directly, so there is no server and your file stays on your machine. The page is in [`web`](web) and is built by `./build-site.sh`. To serve the site locally:

```sh
python3 -m http.server -d site
```

On the command line you need Rust. This re-runs the examples on the site from saved ledger data. Add `--live` to read the networks instead:

```sh
./reproduce.sh
```

For your own contract:

```sh
cargo install --path .
prova check --id C... --wasm target/wasm32v1-none/release/my_contract.wasm --html report.html
```

| Exit code | Meaning |
|---|---|
| 0 | No break found in what was rehearsed |
| 1 | A call that works today would fail or lose data. With `--strict`, also any different answer |
| 2 | Nothing could be concluded, for example no call could be compared |

## What it catches

**A stored entry the new code cannot read.** [`demo/v2`](demo/v2/src/lib.rs) adds one field to a struct. It compiles and its unit test passes. On testnet, where savers from v1 exist, Prova reports:

```
BREAKS CA746...QYLI.balance
       The stored entry Saver(GATT3...) was written as the old Saver: it has no tier.
       was: 650000000
```

[`demo/v2-fixed`](demo/v2-fixed/src/lib.rs) converts old savers when they are read, and passes.

**Data the new code no longer looks for.** [`demo/v2-renamed`](demo/v2-renamed/src/lib.rs) renames a storage key. Nothing fails, and every balance reads as zero:

```
LOSES DATA CA746...QYLI.balance: 650000000 is now 0
       The new code never finds the stored entry Saver(GATT3...): Key no longer has Saver.
```

Prova checks the cause before it says this. It hides the entry from the old code, and reports lost data only if that produces the new answer.

**A contract that depends on yours.** On 19 December 2026 a lending protocol on mainnet upgraded its pool and removed a function that its ten token contracts still called. Two tokens were upgraded in the same ledger as the pool. The other eight followed 5 ledgers later, about 25 seconds. Prova shows that `total_supply` fails in all ten when the new pool meets their old code.

We worked the timing out from public upgrade events and code. We did not look for failed transactions, and we do not claim anyone lost money.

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

On testnet, [Gate CAUXY...TMYH](https://stellar.expert/explorer/testnet/contract/CAUXYBTKCM53VHDK5JGCKOXW3Z7KLNA5FOPY3AWRFK2BALJCSLEVTMYH) upgraded a pool and its token in [one transaction](https://stellar.expert/explorer/testnet/tx/7aa99f116f5f7a6a500f48d3431e2e4fa5b78c8edeff6a26263c2a3ef2f90e9a). Proposal 2 is still open. Rehearse it with `prova proposal CAUXYBTKCM53VHDK5JGCKOXW3Z7KLNA5FOPY3AWRFK2BALJCSLEVTMYH 2 --network testnet`.

## A start for the fix

For a struct that changed shape or a storage key that was removed, Prova writes the Rust that reads old entries: the old struct, the conversion, and a loader that falls back to the old key. It leaves a `todo!()` where only you can choose a value. [`demo/v2-suggested`](demo/v2-suggested/src) is the broken demo with that output pasted in and one `todo!()` filled. It passes the rehearsal. The loader assumes persistent storage.

## Why we think it is needed

Between 14 and 20 December 2026, 78 mainnet contracts moved to different code. [SEP-49](https://github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0049.md) recommends checking storage consistency before an upgrade. We looked for a tool that does this against live state and did not find one.

We rehearsed each of those 78 upgrades alone, with calls that need no arguments, 578 in all. None broke. The trouble we found sat between contracts, in the pool above. The stored-data examples are our own demo contract. The site lets you open and re-run every one of the 78.

## How it works

1. Reads the contract's code and state through Stellar RPC, on demand, and caches it in memory.
2. Starts the real Soroban host locally with that state, and swaps the contract's code.
3. Runs each call twice, on the old and the new code.
4. For a call that stops working, reads the host's diagnostic events and compares stored fields with the type definitions inside both WASM files.

Calls come from functions without arguments, recent transactions with their real arguments, functions that take one address, contracts you name with `--dependent`, and anything you add with `--call`. A transaction that reaches your contract through another contract is replayed from the outside, so the caller is rehearsed too.

| Option | Use |
|---|---|
| `--replay 50 --ledgers 60000` | Replay more transactions from further back |
| `--dependent C...` | Also rehearse a contract that calls yours |
| `--call balance:G...` | Add a call. Arguments are addresses or base64 XDR |
| `--after-upgrade migrate` | Run your migration on the new code first |
| `--baseline CODE`, `--assume C...=CODE` | Rehearse a past or planned combination of versions |
| `--strict` | Also fail when a call works but answers differently |
| `--save-state FILE`, `--state FILE` | Save the data a rehearsal read, and repeat it offline |
| `--rpc-url URL` | Use your own RPC endpoint |

`prova last C...` finds a contract's most recent upgrade, within the week or so that RPC keeps, and rehearses it again.

## In CI

```yaml
- uses: Caneryy/prova@main
  with:
    id: C...
    wasm: target/wasm32v1-none/release/my_contract.wasm
    args: --replay 50
```

The job fails when a call would break, and the summary lists the reasons. [Our own CI](.github/workflows/ci.yml) runs the good and the broken upgrade on every push.

## Limits

- Prova never says an upgrade is safe. Every report lists the functions it did not exercise.
- It checks the entries those calls read, not everything a contract has stored.
- Replays run on today's state, with signatures assumed valid. Old transactions can fail for reasons of their own and are then marked inconclusive.
- Recent transactions are found through contract events, so a contract that emits none needs `--call` or `--dependent`.
- The Gate has not been audited. Whoever controls enough reviewer keys controls your contracts.
- A plan's states on the way are made by swapping code. The end state of a Gate proposal is made by running its real calls.
- The search for another order stops after 60 states and says so when it does.
- Entries load one by one while the network moves on, so a busy contract's state can span a few ledgers.
- The explanations cover structs and enum cases. Any other change that breaks a call is still caught, with the host's own error.
- Lost data is recognised for entries stored under their own key. For values inside instance storage, a different answer is listed as changed.

## Stellar pieces used

A Soroban contract (the Gate) with contract authorization and atomic cross-contract calls, Freighter and the Stellar JavaScript SDK, Stellar RPC (`getLedgerEntries`, `getEvents`, `getTransaction`), the Soroban host 30, contract specs (SEP-48), and the code references added in protocol 30.

MIT licensed.
