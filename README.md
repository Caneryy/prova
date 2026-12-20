# Prova

[![CI](https://github.com/Caneryy/prova/actions/workflows/ci.yml/badge.svg)](https://github.com/Caneryy/prova/actions/workflows/ci.yml) [![MIT](https://img.shields.io/badge/licence-MIT-4a1414)](LICENSE) [![Stellar testnet](https://img.shields.io/badge/Gate-Stellar_testnet-c94e4e)](https://stellar.expert/explorer/testnet/contract/CAUXYBTKCM53VHDK5JGCKOXW3Z7KLNA5FOPY3AWRFK2BALJCSLEVTMYH)

**See what a Stellar contract upgrade will break, before you ship it.**

> **For judges**
>
> - **Watch it, touch nothing:** [prova-two-rho.vercel.app/demo.html](https://prova-two-rho.vercel.app/demo.html), under two minutes. Parts marked Live are computed in your browser while you watch. There is also [a captioned film](https://prova-two-rho.vercel.app/prova-demo.mp4), without sound.
> - **Two contracts upgraded in one testnet transaction, approved with a passkey:** [3338517b](https://stellar.expert/explorer/testnet/tx/3338517b03fec868d7181124cb6ca0147797c801391c9860f5e242434ec10cef)
> - **The same pair without Prova, pool first:** the token's next call [failed on testnet](https://stellar.expert/explorer/testnet/tx/37d3964631f75532fbef07f8ea9cc0a267594cca5727d2c4fe416c7e13469c1e)
> - **An approved upgrade the Gate refused:** [2e59f216](https://stellar.expert/explorer/testnet/tx/2e59f2162197c9f14fc0f42660fe6649bcf86f3921c752b7b9bbc23689d725ed)
> - **One command, only Node needed:** `npx https://prova-two-rho.vercel.app/prova-cli.tgz last CDCXHEVRVWMRUHFLAPIINXTVD3BWHTZDOP4KFQZGSG72XKCNP2RVPQKU` rehearses the last upgrade of a mainnet contract again
> - **Check every example without a network:** `./reproduce.sh`
> - **Stellar tools:** Soroban host, Passkey Kit, Reflector, Stellar RPC, Freighter, SEP-48 and SEP-49. [What each one does](#how-it-uses-stellar)

![A rehearsal snaps six threads, then a reviewer approves with a fingerprint and two contracts change in one transaction](docs/prova.gif)

<sub>Cut from one run on testnet. The waits are left out; the whole run took 78 seconds. A virtual fingerprint reader signed it.</sub>

## The problem, in one real story

On 19 December 2026 at 05:10:02 UTC, a lending protocol on Stellar mainnet upgraded its pool. The new code no longer had a function that its ten token contracts still called. Two tokens were upgraded in the same ledger. The other eight followed 25 seconds later. Run on that new pool, 20 of the 157 calls we could find stop working, `total_supply` of every token among them.

The people who shipped it had no simple way to see this. When you upgrade a Soroban contract, its code changes and its stored data stays, and other contracts keep calling it. Unit tests start from an empty ledger. They cannot tell you whether the new code can read what is already there, or who still needs the function you removed.

We are not saying anyone lost money. [How we worked this out](#what-it-catches).

## What you can do with it

| You want to | Prova | What you are spared | Where |
|---|---|---|---|
| **Know what breaks** before you upgrade | Runs calls on the old and the new code, on the data that is on the ledger now | Finding out from your users | [engine](src/rehearse.rs) |
| **Know why**, and where to start | Names the stored entry that no longer fits, and for some breaks writes the first Rust of the fix | Reading raw host errors | [explain](src/explain.rs), [fix](src/fix.rs) |
| **Catch what does not fail** | Finds lost data, prices read with the wrong decimals and calls that stop asking for a signature | Balances that quietly read as zero | [what it catches](#what-it-catches) |
| **Upgrade contracts that call each other** | Tries every state on the way and says whether any order works | 25 seconds like the ones above | [plan](src/plan.rs) |
| **Ship exactly what was reviewed** | The Gate, a Soroban contract, applies every step in one transaction, or none. Testnet only, not audited | Approving one thing and shipping another | [Gate](gate/src/lib.rs) |
| **Check it without trusting us** | Every reviewer repeats the rehearsal in their own browser. No wallet, no server | Believing a report somebody sent you | [the site](site) |
| **Stop a bad upgrade in CI**, or ask an AI assistant to look | One command that ends with an error, a GitHub Action, and tools that can rehearse but never sign | Remembering to check | [docs/INTEGRATE.md](docs/INTEGRATE.md) |

```mermaid
flowchart LR
  N[Stellar network<br/>code, data, recent calls] -->|read only| E[Prova engine<br/>old code and new code<br/>on the same data]
  E --> R[What breaks, and why]
  R --> P[Proposal in a Gate<br/>exact code, by hash]
  V[Reviewers repeat<br/>the rehearsal] -->|fingerprint| P
  P -->|one transaction, or none| C[Your contracts]
```

New to contracts? [The guide without code](docs/GUIDE.md), also [in Turkish](docs/GUIDE.tr.md) and [in Spanish](docs/GUIDE.es.md).

## With and without it

Two pairs of the same demo contracts on testnet, a pool and a token that calls it. Both got the same new pool code on 20 December 2026.

| | The ordinary way | With Prova |
|---|---|---|
| **Before shipping** | The pool's own calls work, so nothing looks wrong | The rehearsal shows that the token's `total_supply` would break if the pool goes first |
| **Shipping** | The pool is upgraded alone | Both are upgraded in one transaction, approved with a passkey |
| **The token's next call** | **Fails:** `trying to invoke non-existent contract function` | Works |
| **Transaction** | [`37d39646`](https://stellar.expert/explorer/testnet/tx/37d3964631f75532fbef07f8ea9cc0a267594cca5727d2c4fe416c7e13469c1e). The [same call](https://stellar.expert/explorer/testnet/tx/3ef69ba1d443ef97ae30474cfc598b8832ae282632435f896bb769a06cc2e6ad) had worked just before | [`3338517b`](https://stellar.expert/explorer/testnet/tx/3338517b03fec868d7181124cb6ca0147797c801391c9860f5e242434ec10cef) |

We broke the first pair on purpose. It shows what the mistake looks like on the ledger, not a loss that happened to somebody.

## Who it is for

- **A team about to upgrade a contract people already use.** Run it before the upgrade, or on every pull request.
- **Reviewers and signers.** Repeat the rehearsal in your own browser before you approve. You do not have to trust the report you were sent.
- **Anyone who depends on someone else's contract.** Rehearse their new code against your contract while the waiting time runs.

*Prova* is Turkish for rehearsal and Portuguese for proof. Built for the Build Your Bridge hackathon, Open / Builder Tools.

## Try it

In a browser, with nothing to install: open the site, pick an example or paste a contract address, and run it. The engine is the same Rust code compiled to WebAssembly. It talks to Stellar RPC directly, so there is no server and your file stays on your machine. The page is in [`web`](web) and is built by `./build-site.sh`. To serve the site locally:

```sh
python3 -m http.server -d site
```

On the command line, with Node and nothing else:

```sh
npx https://prova-two-rho.vercel.app/prova-cli.tgz check --id C... --wasm new.wasm
```

[docs/INTEGRATE.md](docs/INTEGRATE.md) has the library, the GitHub Action, the tools for an AI assistant, and what the Gate costs.

With Rust, this re-runs the examples on the site from saved ledger data. Add `--live` to read the networks instead:

```sh
./reproduce.sh
```

The native command, which also writes Markdown and replays more traffic:

```sh
cargo install --path .
prova check --id C... --wasm target/wasm32v1-none/release/my_contract.wasm --html report.html
```

| Exit code | Meaning |
|---|---|
| 0 | No break found in what was rehearsed |
| 1 | A call that works today would fail or lose data. With `--strict`, also any different answer |
| 2 | Nothing could be concluded, for example no call could be compared |

## How it uses Stellar

| Piece | What it does here | Where |
|---|---|---|
| Soroban host 30 | Runs old and new code side by side, on your machine or in your browser | [src/fork.rs](src/fork.rs) |
| Stellar RPC | Code, state, events and recent transactions | [src/rpc.rs](src/rpc.rs), [src/calls.rs](src/calls.rs) |
| A Soroban contract | Approvals, waiting time, code hashes and several upgrades in one transaction | [gate/src/lib.rs](gate/src/lib.rs) |
| [Passkey Kit](https://github.com/stellar/passkey-kit) | Reviewers approve with a fingerprint, from a smart wallet | [web/passkey/index.js](web/passkey/index.js) |
| [Reflector](https://reflector.network) | The live price a rehearsal runs on | [demo/vault-v1](demo/vault-v1/src/lib.rs) |
| Contract specs (SEP-48) | Say which stored field no longer fits, and write the start of a fix | [src/explain.rs](src/explain.rs), [src/fix.rs](src/fix.rs) |
| Freighter and the JavaScript SDK | Approving with a wallet you already have | [web/chain.js](web/chain.js) |

[SEP-49](https://github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0049.md) is the reason for all of it: it recommends checking storage before an upgrade.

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

**A number read with the wrong decimals.** [`demo/vault-v1`](demo/vault-v1/src/lib.rs) values its XLM with the live price from Reflector, which has 14 decimals. [`demo/vault-v2`](demo/vault-v2/src/lib.rs) reads it with 7. Every call still succeeds:

```
CHANGED CCULP...UFZP.collateral_value: 59106312977 is now 591063129770250000
        The answer has 7 extra zeros. The new code probably reads a number with the wrong decimals.
```

Prova runs Reflector's own contract and price data during the rehearsal, so a unit test with a made-up price is not enough to hide this.

**A function that stops asking for a signature.** [`demo/v2-roles`](demo/v2-roles/src/lib.rs) gives upgrades their own role. Its tests pass, because a new contract has an upgrader. A contract created by v1 has none:

```
OPENS CA746...QYLI.upgrade
      Today this needs the signature of GCGGQ...BSIJ. The new code does not ask for it, so anyone can call it.
```

Prova compares the signatures that real calls need. Functions nobody called lately are tried with made-up arguments, only to see who is asked to sign.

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

### On testnet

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

## A start for the fix

For a struct that changed shape or a storage key that was removed, Prova writes the Rust that reads old entries: the old struct, the conversion, and a loader that falls back to the old key. It leaves a `todo!()` where only you can choose a value. [`demo/v2-suggested`](demo/v2-suggested/src) is the broken demo with that output pasted in and one `todo!()` filled. It passes the rehearsal. The loader assumes persistent storage.

## What is new here

Comparing two versions of a contract is not our idea, and neither is running a fork. What we did not find elsewhere on Stellar:

- **The calls come from the ledger.** Prova finds them in recent traffic, in the contract's own functions and in the contracts that call it. You do not write scenarios first.
- **The moments between linked upgrades are tested**, not only the end.
- **What was rehearsed is what ships.** The Gate compares the code hash before and after every step.

### Next to other tools

| Tool | What it does | What Prova adds |
|---|---|---|
| Unit tests | Check your own rules on data the test writes | Data that is already stored |
| Fork tests you write | Run the calls you write on a snapshot of real state | Finds calls for you, and compares both versions |
| [soroban-upgrades](https://github.com/bielcarpi/soroban-upgrades), [soroban-upgrade-safeguard](https://github.com/ShippedLabs/soroban-upgrade-safeguard) | Compare two WASM files and their types. The second can also check stored entries you sample | Runs the calls, on live state |
| `upgradelab-runner` | Runs scenarios and invariants you write, with state you set up | Live state, linked contracts, every state on the way |

Prova knows only the rules you give it with `--keep`. Keep your tests.

## Why not just a testnet run?

Do one, it finds other mistakes. But testnet has the data you put there, and the contracts you deployed there. The savers from last month and the token somebody else wrote against your pool are on mainnet. The pool of 19 December is an example: called alone, it works. The break only shows when its real callers are there.

## How often this happens

Between 14 December 2026 and 05:09 UTC on the 19th, 78 mainnet contracts moved to different code. [SEP-49](https://github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0049.md) recommends checking storage consistency before an upgrade. The tools we found cover parts of it, see [the comparison](#next-to-other-tools).

We rehearsed each of those 78 upgrades alone, with calls that need no arguments, 578 in all. 515 gave the same answer, 16 worked again, 3 changed, and 44 could not be compared. None broke. The pool above was upgraded 45 seconds after this list ends and is not in it. Its trouble sits between contracts, so it only shows when the tokens are rehearsed with it. The stored-data examples are our own demo contract. The site lets you open and re-run every one of the 78. We could also compare 408 functions that ask for a signature, in 77 of these contracts. All of them still ask after the upgrade.

## How it works

1. Reads the contract's code and state through Stellar RPC, on demand, and caches it in memory.
2. Starts the real Soroban host locally with that state, and swaps the contract's code.
3. Runs each call twice, on the old and the new code.
4. For a call that stops working, reads the host's diagnostic events and compares stored fields with the type definitions inside both WASM files.

Calls come from functions without arguments, recent transactions with their real arguments, functions that take one address, contracts you name with `--dependent`, and anything you add with `--call`. A transaction that reaches your contract through another contract is replayed from the outside, so the caller is rehearsed too.

Every option is in [docs/COMMANDS.md](docs/COMMANDS.md), and the design in [ARCHITECTURE.md](ARCHITECTURE.md).

## Use it in your project

```sh
npx https://prova-two-rho.vercel.app/prova-cli.tgz check --id C... --wasm new.wasm --keep total_supply
```

```js
import { check } from "prova-cli";

const r = await check({ id, code: wasmBytes, network: "mainnet", keep: ["total_supply", "price=2%"] });
console.log(r.report.summary.verdict, r.exit); // 0 no break found, 1 something breaks, 2 nothing could be concluded
```

On every pull request:

```yaml
- uses: Caneryy/prova@main
  with:
    id: C...
    wasm: target/wasm32v1-none/release/my_contract.wasm
    args: --replay 50
```

The job fails when a call would break, and the summary lists the reasons. [Our own CI](.github/workflows/ci.yml) runs the good and the broken upgrade on every push.

An AI assistant can rehearse too, with one settings entry. It cannot approve or sign. That entry, the Gate step by step and the types are in [docs/INTEGRATE.md](docs/INTEGRATE.md). [Three examples](examples) run in CI.

**What it costs.** Rehearsing is free. Measured on testnet for one proposal with two upgrades:

| Step | Fee in XLM |
|---|---|
| Propose, the first in a new Gate. Mostly rent for 90 days | 1.295 |
| Approve | 0.042 |
| Apply both upgrades | 0.005 |
| For comparison: one upgrade without the Gate | 0.0004 |

## Verify it yourself

None of this needs an account, a key or money of yours.

| Check | Command | What it proves | What it does not |
|---|---|---|---|
| 1. The examples | `./reproduce.sh` | Every example on this page gives the stated result, without a network. `--live` reads the networks instead | That the examples are typical |
| 2. The transactions | `./txs.sh` | The seven transactions on this page ended as we say | Why each one ended so. Open it in the explorer for that |
| 3. The code on testnet | `./verify.sh` | The Gate and the demo contracts are built from this source. Needs the Stellar CLI 26.0.0, and a Mac with Apple silicon for the same bytes | That the source is safe |
| 4. The Gate says no | `./gate-proof.sh` | New keys on testnet: it refuses early, thinly approved, repeated and outdated upgrades, and applies two at once | That there is no other way in. It is not audited |
| 5. The Gate's tests | `./mutants.sh` | We remove 18 checks from the Gate, one at a time, and a test fails each time | That no rule is missing |
| 6. The site | `cd web && npm ci && npm test` | Every page on a desktop and a phone, and a passkey that approves and applies on testnet | Real fingerprint hardware. The test uses a virtual reader |
| 7. The engine, the Gate, the package | `cargo test`, `cd gate && cargo test`, `node --test npm/test.mjs` | The rules hold, each with [a test you can look up by name](docs/TESTS.md) | Contracts unlike the ones we tried |

CI runs 1, 3, 5, 6 and 7 on every push, and 2 every six hours together with the public command.

## Limits

- Prova never says an upgrade is safe. Every report lists the functions it did not exercise.
- It checks the entries those calls read, not everything a contract has stored.
- Replays run on today's state, with signatures assumed valid. Prova compares who is asked to sign, not whether that is the right person. Old transactions can fail for reasons of their own and are then marked inconclusive.
- Recent transactions are found through contract events, so a contract that emits none needs `--call` or `--dependent`.
- The Gate has not been audited. Whoever controls enough reviewer keys controls your contracts.
- A plan's states on the way are made by swapping code. The end state of a Gate proposal is made by running its real calls.
- The search for another order stops after 60 states and says so when it does.
- Entries load one by one while the network moves on, so a busy contract's state can span a few ledgers.
- The explanations cover structs and enum cases. Any other change that breaks a call is still caught, with the host's own error.
- Lost data is recognised for entries stored under their own key. For values inside instance storage, a different answer is listed as changed.

## What is real, what is recorded, what is missing

| | |
|---|---|
| **Real** | The engine, the Soroban host, the mainnet contracts and their data, the Gate and its testnet transactions, the passkey approval, Reflector's price |
| **Saved** | The examples and the demo run on ledger data we saved, so they work without a network. The calculation itself happens in your browser. "Run the rehearsal" reads the network |
| **Recorded** | The Gate part of the demo. Its transactions are linked, and you can repeat it with the practice Gate |
| **Made for the demo** | The savings, vault, pool and token contracts on testnet, and their mistakes. Only the pool of 19 December is someone else's real upgrade |
| **Signed by a machine** | The recorded passkey run used a virtual fingerprint reader |
| **Missing** | An audit, a Gate on mainnet, and users. Nobody outside this project has used Prova yet |

## Privacy, in short

- There is no server of ours. The engine runs in your browser or on your machine, and your `.wasm` stays there.
- The RPC you read from sees which contracts you look at. Choose your own with `--rpc-url`.
- A proposal is public, like everything on the ledger: the code, the steps and who approved.
- A passkey wallet keeps its key on your device. [SECURITY.md](SECURITY.md#the-site) says what the browser stores.

## What comes next

1. An audit of the Gate, and then mainnet.
2. Richer rules, for example between two answers.
3. Reading every entry a contract has stored, not only those the calls touch.
4. The package on npm. Until then it installs from our site.

## What was built when

Everything was built on 20 December 2026, during the hackathon. Commit dates are set by whoever commits, so the last column is the independent record. Times are UTC.

| When | What | How to check |
|---|---|---|
| 09:34 | First demo contract on testnet, then the engine and the command | [The contract](https://stellar.expert/explorer/testnet/contract/CA746VPEN3WF24DI7A4CFSCAGWDG4CTRSNMGCJJWOVL5GUEXL4WQQYLI) |
| 11:23 | Plans and the Gate. It upgrades a pool and its token together | [`7aa99f11`](https://stellar.expert/explorer/testnet/tx/7aa99f116f5f7a6a500f48d3431e2e4fa5b78c8edeff6a26263c2a3ef2f90e9a) |
| 11:33 | Repository on GitHub, first CI run | [Actions](https://github.com/Caneryy/prova/actions) |
| 12:46 | Reflector and Passkey Kit. A passkey approves two upgrades, and the Gate applies them | [`3338517b`](https://stellar.expert/explorer/testnet/tx/3338517b03fec868d7181124cb6ca0147797c801391c9860f5e242434ec10cef) |
| 12:48 | The Gate refuses an approved upgrade, because the code had moved | [`2e59f216`](https://stellar.expert/explorer/testnet/tx/2e59f2162197c9f14fc0f42660fe6649bcf86f3921c752b7b9bbc23689d725ed) |
| 14:00 | The same upgrade without the Gate, and the call that fails | [`37d39646`](https://stellar.expert/explorer/testnet/tx/37d3964631f75532fbef07f8ea9cc0a267594cca5727d2c4fe416c7e13469c1e) |
| 14:41 | The Node package, the guides and the check that runs every six hours | [Evidence runs](https://github.com/Caneryy/prova/actions/workflows/evidence.yml) |

[CHANGELOG.md](CHANGELOG.md) has the list, including the mistakes we fixed.

## Where things are

| Folder | Content |
|---|---|
| [`src`](src) | The engine and the command. The same code runs in the browser |
| [`gate`](gate) | The Gate contract and its tests |
| [`demo`](demo) | The contracts the examples use, old and new versions |
| [`fixtures`](fixtures) | Their built code, and saved ledger data |
| [`npm`](npm) | The same engine for Node: command, library and tools for an AI assistant |
| [`examples`](examples) | Three small programs that CI runs |
| [`docs`](docs) | [How to integrate](docs/INTEGRATE.md), [every option](docs/COMMANDS.md), [every test](docs/TESTS.md), and a guide without code in three languages |
| [`web`](web), [`site`](site) | Source of the site, and the built site |
| [`tests`](tests) | Whole rehearsals on saved data |
| [ARCHITECTURE.md](ARCHITECTURE.md), [SECURITY.md](SECURITY.md), [CONTRIBUTING.md](CONTRIBUTING.md) | How it works, what it protects, how to work on it |

## Licence

[MIT](LICENSE).
