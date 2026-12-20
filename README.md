# Prova

[![CI](https://github.com/Caneryy/prova/actions/workflows/ci.yml/badge.svg)](https://github.com/Caneryy/prova/actions/workflows/ci.yml) [![MIT](https://img.shields.io/badge/licence-MIT-4a1414)](LICENSE) [![Stellar testnet](https://img.shields.io/badge/Gate-Stellar_testnet-c94e4e)](https://stellar.expert/explorer/testnet/contract/CAUXYBTKCM53VHDK5JGCKOXW3Z7KLNA5FOPY3AWRFK2BALJCSLEVTMYH)

**Find out what a Stellar contract upgrade breaks, yours or somebody else's, before your users do.**

[![Prova in use: a new version breaks six calls, a pool's upgrade breaks a token that depends on it, and two upgrades that only work together](docs/prova.webp)](https://prova-two-rho.vercel.app/)

Code on Stellar can be replaced. The data it wrote stays, and so do the contracts that call it. Prova runs real calls on the old and the new code, on the data that is on the ledger now, and shows what stops working.

> **For judges**
>
> - **Touch nothing:** [the demo plays by itself](https://prova-two-rho.vercel.app/demo.html), in about two and a half minutes. Also as [a film](https://prova-two-rho.vercel.app/prova-demo.mp4).
> - **See who broke a mainnet token:** [the Watch page](https://prova-two-rho.vercel.app/watch.html) opens with the answer.
> - **Try it on any mainnet contract:** `npx https://prova-two-rho.vercel.app/prova-cli.tgz watch CDHRPTO3NLGQ2CV75LFV6NF6ZMXIPGPID5GTAZTEICBYLMLKJICOMFZK`, or with another address
> - **Proof on testnet:** [the pool upgraded alone, and its token fails](https://stellar.expert/explorer/testnet/tx/37d3964631f75532fbef07f8ea9cc0a267594cca5727d2c4fe416c7e13469c1e). [The same upgrade with Prova](https://stellar.expert/explorer/testnet/tx/3338517b03fec868d7181124cb6ca0147797c801391c9860f5e242434ec10cef). [An outdated upgrade, refused](https://stellar.expert/explorer/testnet/tx/2e59f2162197c9f14fc0f42660fe6649bcf86f3921c752b7b9bbc23689d725ed).

## The problem

On 30 August 2022, Compound replaced its price contract on Ethereum. The new code called a function that its ETH market did not have. Three audits had passed. [The market was frozen until 7 September](https://www.comp.xyz/t/ceth-price-feed-incident-post-mortem/3578), because the tests used stand-ins instead of the real contracts. In May 2023 a similar mismatch on Aave [stopped four assets on Polygon](https://governance.aave.com/t/arfc-aave-v2-interest-rate-curve-recommendations-from-gauntlet-2023-04-21/12846/11), [about $110 million](https://cointelegraph.com/news/bug-in-aave-v2-polygon-causes-some-assets-to-become-stuck-in-contracts). Neither was an attack, and no funds were lost.

Stellar contracts can be upgraded in place, so the same mistakes are possible here. An upgrade can succeed, and still:

- **lock people out.** Add one field to a struct, and the new code cannot read the savers who are already stored. [Their calls fail](docs/CATCHES.md) until somebody ships a fix.
- **give wrong answers without an error.** Rename a storage key, and every balance reads as zero.
- **break a contract that calls yours,** and nobody tells its owner.

Unit tests do not show this, because they start from an empty ledger. OpenZeppelin's Stellar library [says that it does not check](https://docs.openzeppelin.com/stellar-contracts/utils/upgradeable) whether stored data still fits. About 15 contracts a day changed code on mainnet last week.

**We found one on Stellar too.** On 19 December 2026 a lending protocol removed a function from its pools that their tokens still called. Three pools changed together with their tokens, each in one transaction. The fourth took two, so for 25 seconds eight tokens called a function that was gone. We read every transaction of those seconds: nobody ran into it. Had one of those tokens belonged to somebody else, it would have stayed broken until its owner noticed.

## What you can do with it

| You want to | Prova | What you are spared |
|---|---|---|
| **Upgrade your contract** | [Rehearses](https://prova-two-rho.vercel.app/) the new code on live data. Names the stored entry that no longer fits, and for some breaks writes the first Rust of the fix | Locking your users out |
| **Catch what does not fail** | Sees balances that would read as zero, prices with the wrong decimals, and calls that stop asking for a signature. [Examples](docs/CATCHES.md) | A quiet loss |
| **Know when somebody else breaks you** | [Watch](https://prova-two-rho.vercel.app/watch.html) finds the contracts yours depends on, tests their upgrades against yours, and looks again every six hours in your GitHub | Finding out from your users |
| **Upgrade several contracts together** | Tries every state on the way, and says whether any order works | A gap like the one above |
| **Ship exactly what was reviewed** | [The Gate](https://prova-two-rho.vercel.app/gate.html), a Soroban contract, applies every step in one transaction, or none. Reviewers approve with a fingerprint. On testnet, not audited | Approving one thing and shipping another |
| **Not take our word for it** | Everyone repeats the rehearsal in their own browser. No wallet, no server of ours | Trusting a report somebody sent you |

**Who it is for:** teams that upgrade contracts people already use, the people who sign for them, and anyone whose contract calls somebody else's.

## With and without it

Two pairs of the same demo contracts on testnet, a pool and a token that calls it. Both got the same new pool code on 20 December 2026.

| | The ordinary way | With Prova |
|---|---|---|
| **Before shipping** | The pool's own calls work, so nothing looks wrong | The rehearsal shows that the token's `total_supply` would break if the pool goes first |
| **Shipping** | The pool is upgraded alone | Both are upgraded in one transaction, approved with a passkey |
| **The token's next call** | **Fails:** `trying to invoke non-existent contract function` | Works |
| **Transaction** | [`37d39646`](https://stellar.expert/explorer/testnet/tx/37d3964631f75532fbef07f8ea9cc0a267594cca5727d2c4fe416c7e13469c1e). The [same call](https://stellar.expert/explorer/testnet/tx/3ef69ba1d443ef97ae30474cfc598b8832ae282632435f896bb769a06cc2e6ad) had worked just before | [`3338517b`](https://stellar.expert/explorer/testnet/tx/3338517b03fec868d7181124cb6ca0147797c801391c9860f5e242434ec10cef) |

We broke the first pair on purpose. It shows what the mistake looks like on the ledger, not a loss that happened to somebody.

## Try it

**In a browser,** with nothing to install: [rehearse an upgrade](https://prova-two-rho.vercel.app/), [check what you depend on](https://prova-two-rho.vercel.app/watch.html), or [walk through a Gate](https://prova-two-rho.vercel.app/gate.html) on testnet in about a minute. In English, Turkish and Spanish.

**On the command line,** with Node and nothing else:

```sh
P=https://prova-two-rho.vercel.app/prova-cli.tgz
npx $P check --id C... --wasm new.wasm     # would my upgrade break something?
npx $P watch C...                          # did, or will, somebody else's upgrade break me?
```

It exits with 0 when no break was found, 1 when something breaks, and 2 when nothing could be concluded.

**In your code:**

```js
import { check } from "prova-cli";

const r = await check({ id, code: wasmBytes, network: "mainnet", keep: ["total_supply", "price=2%"] });
if (r.exit !== 0) throw new Error(r.report.summary.verdict);
```

There is also a GitHub Action, and tools for an AI assistant that can rehearse but never sign. [docs/INTEGRATE.md](docs/INTEGRATE.md) has all of it, with what the Gate costs: about 1.3 XLM for the first proposal, mostly rent, and 0.005 to apply it.

New to contracts? Read [the guide without code](docs/GUIDE.md), also [in Turkish](docs/GUIDE.tr.md) and [in Spanish](docs/GUIDE.es.md).

## How to run

The site is already built in the repository, so a clone and Python are enough:

```sh
git clone https://github.com/Caneryy/prova && cd prova
python3 -m http.server -d site       # then open http://localhost:8000
```

No account, key or environment variable is needed. With Rust, `cargo test` checks the engine and `./reproduce.sh` runs every example, both without a network. [CONTRIBUTING.md](CONTRIBUTING.md) has the rest.

## What is new here

Comparing two versions of a contract is not our idea, and neither is running a fork. Each way is good at something:

| | Unit tests | A testnet run | Comparing types | Prova |
|---|---|---|---|---|
| **Data it runs on** | What you write | What you put there | None, it reads the code | What is on the ledger now |
| **Where the calls come from** | You | You | None are made | Recent traffic, the contract's functions, its callers |
| **Contracts that call yours** | If you add them | If they are there too | No | Those that Prova finds or you name |
| **Somebody else's upgrade** | No | No | No | Yes, against your contract |
| **The moments between linked upgrades** | If you write them | If you try them | No | Every state on the way |
| **Best for** | The rules of your own code | Wallets, deployment, the whole app | A fast first look | What your users and neighbours depend on |

[soroban-upgrades](https://github.com/bielcarpi/soroban-upgrades) and [soroban-upgrade-safeguard](https://github.com/ShippedLabs/soroban-upgrade-safeguard) compare types, and `upgradelab-runner` runs scenarios you write. We found no other Stellar tool that tests somebody else's upgrade against your contract. Keep your tests: Prova does not know what your code is meant to do.

## How it works

```mermaid
flowchart LR
  N[Stellar network<br/>code, data, recent calls] -->|read only| E[Prova engine<br/>old code and new code]
  E --> R[What breaks, and why]
  R --> P[Proposal in a Gate<br/>exact code, by hash]
  V[Reviewers repeat<br/>the rehearsal] -->|fingerprint| P
  P -->|one transaction, or none| C[Your contracts]
```

Prova starts the real Soroban host on your machine or in your browser, gives it live ledger entries, and swaps only the contract's code. It runs each call twice and explains a difference with the host's own events and the types inside both WASM files. [ARCHITECTURE.md](ARCHITECTURE.md) has the design, and [docs/GATE.md](docs/GATE.md) the Gate.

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

## On Stellar's main network

Prova has no contract there, because the Gate is not audited. It reads mainnet, and this is what it found:

| What we looked at | What came out |
|---|---|
| Contracts that moved to different code from 14 December to 05:09 UTC on the 19th | **78**, about 15 a day |
| Those 78, each rehearsed alone, 578 calls | No break. 44 calls could not be compared |
| The pool upgraded right after that, with its ten tokens, 157 calls | **20 calls break**, two in each token |
| The order in which those eleven could be upgraded one by one | None works. They have to change together |
| 400 contracts active that week: is one broken today by somebody else's upgrade? | We found none, with calls that need no arguments |

The upgrades of 19 December on the ledger: [the pool with two tokens](https://stellar.expert/explorer/public/tx/0cbddd5f9c9fff1d79fe7e0cb92408f995dc94e7d2d436604b84c8c68c1b296a), and [the other eight](https://stellar.expert/explorer/public/tx/c72293357b6076fa60fbcf7f9dc3e41d8cb54adb4c7f411cf421f518c0e64512). [How we counted](docs/CATCHES.md#how-often-upgrades-happen).

## Verify it yourself

None of this needs an account, a key or money of yours.

| Command | What it proves | What it does not |
|---|---|---|
| `./reproduce.sh` | Our examples give the stated results, without a network. `--live` reads the networks | That the examples are typical |
| `./txs.sh` | Our seven testnet transactions ended as we say | Why each one did |
| `./verify.sh` | The contracts on testnet are built from this source | That the source is safe |
| `./gate-proof.sh` | The Gate refuses early, thinly approved, repeated and outdated upgrades, with new keys on testnet | That there is no other way in |
| `./mutants.sh` | Take any of 18 checks out of the Gate, and a test fails | That no check is missing |

CI runs these, except `gate-proof.sh`. [docs/TESTS.md](docs/TESTS.md) names the test behind every rule.

## What it does not do

- It never says an upgrade is safe. It runs the calls it can find, and every report lists what it did not reach.
- It knows only the rules you give it with `--keep`. Keep your tests.
- Watch sees an upgrade in advance only when it waits in a Gate. Otherwise it tells you after the fact.
- The Gate has not been audited, so it runs on testnet only. [SECURITY.md](SECURITY.md) says what it protects and what it does not.

More in [the list of limits](docs/CATCHES.md#limits).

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
2. Warnings for upgrades that wait in other multisig contracts, not only in a Gate.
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
| 15:42 | Watch: whose upgrade breaks you | [The page](https://prova-two-rho.vercel.app/watch.html) |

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
| [`docs`](docs) | [How to integrate](docs/INTEGRATE.md), [what it catches](docs/CATCHES.md), [the Gate](docs/GATE.md), [every option](docs/COMMANDS.md), [every test](docs/TESTS.md), and a guide without code in three languages |
| [`web`](web), [`site`](site) | Source of the site, and the built site |
| [`tests`](tests) | Whole rehearsals on saved data |
| [ARCHITECTURE.md](ARCHITECTURE.md), [SECURITY.md](SECURITY.md), [CONTRIBUTING.md](CONTRIBUTING.md) | How it works, what it protects, how to work on it |

## Licence

[MIT](LICENSE). *Prova* is Turkish for a rehearsal. Built for the Build Your Bridge hackathon, Open / Builder Tools.
