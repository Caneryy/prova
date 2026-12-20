# What is tested, by name

Every rule below has a test you can open and run. Nothing here replaces an audit, and the Gate has not had one.

## The Gate

`cd gate && cargo test` runs 19 tests with the contracts' real WASM files. `./mutants.sh` then removes 18 checks from the contract, one at a time, and looks whether a test fails. The first time we ran it, one check had no test: naming old code that no longer runs when a proposal is opened. It has one now.

| Rule | Test in [`gate/src/test.rs`](../gate/src/test.rs) |
|---|---|
| Rules that protect nothing are refused: no approvals, more approvals than reviewers, one reviewer listed twice, no time to apply | `rules_that_protect_nothing_are_refused` |
| Only a reviewer proposes or stops | `strangers_cannot_propose_and_one_reviewer_can_stop` |
| Proposing, approving and stopping need that reviewer's signature | `every_decision_needs_the_signature_of_its_reviewer` |
| A proposal must name the code that runs now | `refuses_a_proposal_about_code_that_no_longer_runs` |
| An upgrade names both old and new code, and the Gate never calls itself | `rejects_unclear_steps` |
| Enough approvals, and nobody counts twice | `refuses_early_late_and_thin_approval` |
| Applies in the first and the last second, not a second earlier or later | `applies_in_the_first_and_the_last_second_and_not_after` |
| Anyone may apply, and only what was approved | `anyone_may_apply_what_was_approved` |
| Refuses when the code moved after the rehearsal | `refuses_when_the_code_moved_since_the_rehearsal` |
| Refuses other code than approved | `refuses_a_step_that_brings_other_code_than_approved` |
| Refuses an upgrade that a step did not declare | `refuses_an_upgrade_that_was_not_declared` |
| One failing step undoes all of them | `a_failing_step_undoes_the_others` |
| A step cannot apply the proposal again from inside | `a_step_cannot_apply_the_proposal_again` |
| A contract called by a step cannot upgrade another one in the Gate's name | `a_called_contract_cannot_upgrade_in_the_name_of_the_gate` |
| Closed proposals stay closed | `a_closed_or_unknown_proposal_stays_closed` |
| Only the Gate can upgrade what it guards | `only_the_gate_can_upgrade` |
| In 60 runs of 25 random actions, code moves only when a second, simpler model of the rules says it may | `in_any_order_code_moves_only_when_every_rule_holds` |
| Linked upgrades work together, and one alone breaks the other | `applies_both_upgrades_at_once`, `one_without_the_other_breaks_the_token` |

[`gate-proof.sh`](../gate-proof.sh) repeats five refusals on testnet with new keys: a stranger, too few approvals, too early, applying twice, and code that moved.

## The engine

`cargo test` runs 25 tests. These check whole rehearsals on saved ledger data, in [`tests/rehearsals.rs`](../tests/rehearsals.rs):

| What Prova must say | Test |
|---|---|
| A new field breaks stored savers | `a_new_field_breaks_stored_savers` |
| A renamed key loses data, though nothing fails | `a_renamed_key_loses_data_without_failing` |
| A price with the wrong decimals is caught | `a_misread_reflector_price_fails_though_no_call_does` |
| A lost signature check is caught | `an_upgrade_that_stops_asking_for_a_signature_fails` |
| The mainnet pool breaks its token, and not itself | `the_mainnet_pool_breaks_its_token_and_not_itself` |
| A token learns which upgrade broke it | `a_token_learns_that_the_pool_it_calls_broke_it` |
| No order is safe for the mainnet plan | `the_mainnet_plan_has_no_safe_order` |

And what it must **not** say:

| | Test |
|---|---|
| A good version is not accused | `converting_old_savers_holds`, `a_version_that_keeps_its_signatures_is_not_accused` |
| Missing data is an error, not a break | `an_entry_missing_from_saved_data_is_an_error_and_not_a_break` |
| A rule nobody tested is not a pass | `a_rule_holds_or_says_it_was_not_tested` |
| No report claims safety, and each lists its gaps | `never_claims_safety_and_always_lists_gaps` |
| Text from the ledger cannot run inside a report | `chain_data_cannot_escape_the_report` |

## The site and the package

- `cd web && npm test` opens every page on a desktop and a phone, in three languages, with a live proposal from testnet. A virtual fingerprint reader signs in, approves and applies on testnet.
- `node --test npm/test.mjs` has six tests for the command, the library and the assistant tools. One of them checks that no assistant tool can sign.

## Not tested

Real fingerprint hardware, Freighter's own popup, and contracts far larger than the ones we tried.
