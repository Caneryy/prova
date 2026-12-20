# What Prova catches

Each one is a contract in this repository that you can build and rehearse.

**A stored entry the new code cannot read.** [`demo/v2`](../demo/v2/src/lib.rs) adds one field to a struct. It compiles and its unit test passes. On testnet, where savers from v1 exist, Prova reports:

```
BREAKS CA746...QYLI.balance
       The stored entry Saver(GATT3...) was written as the old Saver: it has no tier.
       was: 650000000
```

[`demo/v2-fixed`](../demo/v2-fixed/src/lib.rs) converts old savers when they are read, and passes.

**Data the new code no longer looks for.** [`demo/v2-renamed`](../demo/v2-renamed/src/lib.rs) renames a storage key. Nothing fails, and every balance reads as zero:

```
LOSES DATA CA746...QYLI.balance: 650000000 is now 0
       The new code never finds the stored entry Saver(GATT3...): Key no longer has Saver.
```

Prova checks the cause before it says this. It hides the entry from the old code, and reports lost data only if that produces the new answer.

**A number read with the wrong decimals.** [`demo/vault-v1`](../demo/vault-v1/src/lib.rs) values its XLM with the live price from Reflector, which has 14 decimals. [`demo/vault-v2`](../demo/vault-v2/src/lib.rs) reads it with 7. Every call still succeeds:

```
CHANGED CCULP...UFZP.collateral_value: 59106312977 is now 591063129770250000
        The answer has 7 extra zeros. The new code probably reads a number with the wrong decimals.
```

Prova runs Reflector's own contract and price data during the rehearsal, so a unit test with a made-up price is not enough to hide this.

**A function that stops asking for a signature.** [`demo/v2-roles`](../demo/v2-roles/src/lib.rs) gives upgrades their own role. Its tests pass, because a new contract has an upgrader. A contract created by v1 has none:

```
OPENS CA746...QYLI.upgrade
      Today this needs the signature of GCGGQ...BSIJ. The new code does not ask for it, so anyone can call it.
```

Prova compares the signatures that real calls need. Functions nobody called lately are tried with made-up arguments, only to see who is asked to sign.

**A contract that depends on yours.** This is how [Compound's ETH market froze for a week](https://www.comp.xyz/t/ceth-price-feed-incident-post-mortem/3578) in 2022, and how [four assets on Aave](https://governance.aave.com/t/arfc-aave-v2-interest-rate-curve-recommendations-from-gauntlet-2023-04-21/12846/11) got stuck on Polygon in 2023. Both were on other chains, where Prova does not run. [A 2025 study](https://arxiv.org/html/2508.02145v1) lists 37 upgrade incidents, the Aave one among them. In its table, 26 of the 37 were malicious code or faults in the new version's own logic. Prova does not look for those.

On Stellar we found a short one. On 19 December 2026 a lending protocol on mainnet upgraded its pool and removed a function that its ten token contracts still called. Two tokens were upgraded in the same ledger as the pool. The other eight followed 5 ledgers later, about 25 seconds. Prova shows that `total_supply` fails in all ten when the new pool meets their old code.

The same protocol changed three other pools that night, each together with its tokens in one transaction. This one took two.

We worked the timing out from public upgrade events and code. Then we read every transaction in ledgers 66073128 to 66073133. Apart from the two upgrades, none touched the pool or its tokens, so nobody ran into the gap.

## A start for the fix

For a struct that changed shape or a storage key that was removed, Prova writes the Rust that reads old entries: the old struct, the conversion, and a loader that falls back to the old key. It leaves a `todo!()` where only you can choose a value. [`demo/v2-suggested`](../demo/v2-suggested/src) is the broken demo with that output pasted in and one `todo!()` filled. It passes the rehearsal. The loader assumes persistent storage.

## How often upgrades happen

Between 14 December 2026 and 05:09 UTC on the 19th, 78 mainnet contracts moved to different code. [SEP-49](https://github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0049.md) recommends checking storage consistency before an upgrade. The tools we found cover parts of it, see [the comparison](../README.md#what-is-new-here).

We rehearsed each of those 78 upgrades alone, with calls that need no arguments, 578 in all. 515 gave the same answer, 16 worked again, 3 changed, and 44 could not be compared. None broke. The pool above was upgraded 45 seconds after this list ends and is not in it. Its trouble sits between contracts, so it only shows when the tokens are rehearsed with it. The stored-data examples are our own demo contract. The site lets you open and re-run every one of the 78. We could also compare 408 functions that ask for a signature, in 77 of these contracts. All of them still ask after the upgrade.

We also looked for contracts that are broken today because of somebody else's upgrade. On 20 December we called every function without arguments in 400 contracts that were active that week. We found none that fails because a contract it depends on changed.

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
