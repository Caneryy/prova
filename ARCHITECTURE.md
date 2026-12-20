# Architecture

Prova has two halves. The **engine** rehearses: it reads a network and never writes to it. The **Gate** ships: it is a contract, and it trusts nothing the engine says. They meet in a proposal, which names exact code by hash.

```mermaid
flowchart LR
  subgraph Reads only
    RPC[Stellar RPC<br/>code, state, events, transactions]
    subgraph Engine["Engine (Rust, native or WebAssembly)"]
      F[fork.rs<br/>the Soroban host on live state]
      C[calls.rs<br/>finds calls worth running]
      X[rehearse.rs / plan.rs<br/>old code against new code]
      E[explain.rs, permit.rs, fix.rs<br/>why, who signs, where to start]
    end
  end
  RPC --> F
  C --> X
  F --> X --> E --> R[Report, exit code, page]
  R -. a person decides .-> P
  subgraph Writes to testnet
    P[Proposal<br/>code hashes, exact calls]
    G[Gate contract]
    K[Your contracts]
  end
  V[Reviewers<br/>Passkey Kit or Freighter] -->|rehearse again, approve| P
  P --> G -->|every step in one transaction, or none| K
```

## How a rehearsal runs

1. **Read.** `fork.rs` hands the real Soroban host (`soroban-env-host` 30) a storage source that fetches each ledger entry from RPC on first use and keeps it. Mainnet's limits per transaction are switched on.
2. **Swap.** The contract instance keeps its data, and only its code hash is replaced. The old side and the new side therefore meet the same entries.
3. **Find calls.** Functions without arguments, recent transactions with their real arguments, functions that take one address seen in that traffic, contracts that reached yours, and anything you name.
4. **Compare.** Each call runs on both sides in its own throwaway host. Nothing carries over between calls.
5. **Explain.** A failing call is traced through the host's diagnostic events and the type definitions inside both WASM files.
6. **Check who signs.** The host records whose signature a call needs. Functions nobody called are tried with made-up arguments for this one question, and for nothing else.

## What each finding means

| Finding | When Prova says it | What keeps it honest | Test |
|---|---|---|---|
| Breaks | The call works on the old code and fails on the new | A call that already fails today is marked inconclusive | `a_new_field_breaks_stored_savers` |
| Loses data | The new code never looks up an entry the old code read | The entry is hidden from the old code. It counts only if that gives the new answer | `a_renamed_key_loses_data_without_failing` |
| Off by a power of ten | The answer moved by two or more whole zeros | Small numbers and single zeros are ignored | `only_whole_powers_of_ten_count` |
| Loses its signature check | Both versions succeed, and the new one asks fewer people to sign | A different signer is not reported. A made-up call that fails is ignored | `an_upgrade_that_stops_asking_for_a_signature_fails` |
| Against your rule | The answer moved further than `--keep` allows | Failure. Exit code 2 when no call tested the rule | `a_number_may_move_only_as_far_as_the_rule_says`, `a_rule_holds_or_says_it_was_not_tested` |
| Changed | Both succeed with different answers | Listed, and a failure only with `--strict` | `lost_data_fails_and_strict_fails_on_any_change` |

## How a plan runs

`plan.rs` runs every call with all upgrades in place, then again after each step. A call is repeated only if it touches a contract whose code differs at that moment. If the given order breaks calls, it searches other orders, up to 60 states, and says when it stopped early. For a Gate proposal, the end state is reached by making the proposal's own calls on live code, not by swapping code.

## How Watch works

`watch.rs` runs your calls and notes every contract they reach, and adds the contracts whose address you store. It reads their upgrade events from RPC, then runs your calls with the code from before and after each one. An upgrade that broke you counts only while the call still fails with the code of today. It also looks for Gates among the addresses your dependencies store, and runs open proposals before your calls. The test is `a_token_learns_that_the_pool_it_calls_broke_it`.

## The Gate

| Rule | Error | Test in `gate/src/test.rs` |
|---|---|---|
| Only a reviewer proposes or approves | 2 `NotReviewer` | `strangers_cannot_propose_and_one_reviewer_can_stop` |
| Enough approvals | 6 `NeedsApprovals` | `refuses_early_late_and_thin_approval` |
| The waiting time is over, the proposal has not expired | 7 `TooEarly`, 8 `Expired` | same |
| The contract still runs the code that was reviewed | 9 `CodeMoved` | `refuses_when_the_code_moved_since_the_rehearsal` |
| After its step, it runs the code that was approved | 10 `WrongCode` | `refuses_a_step_that_brings_other_code_than_approved` |
| No step changes code without saying so | 10 `WrongCode` | `refuses_an_upgrade_that_was_not_declared` |
| One failing step undoes the rest | the host's own error | `a_failing_step_undoes_the_others` |

Who it defends against, and who it does not, is in [SECURITY.md](SECURITY.md).

## Decisions

- **The host itself, not a model of it.** Reimplementing Soroban would add a second place to be wrong.
- **No server.** The engine is the same Rust in the browser, so a reviewer does not have to trust our machine. They do trust the RPC they read from, and can choose it.
- **The Gate does not check the report.** A contract cannot repeat a rehearsal. It stores the report's hash as a name and leaves the judgement to reviewers who run their own.
- **Rules are fixed when a Gate is created.** Nobody can shorten the waiting time for one upgrade. The price is that lost keys cannot be replaced.
