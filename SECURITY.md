# Security

Nothing here has been audited. The Gate is for testnet.

## Reporting a problem

Open a private security advisory on GitHub, under the Security tab of this repository. Please do not open a public issue for something that could cost somebody money.

## What the Gate protects

| Against | How | Shown by |
|---|---|---|
| One person upgrading alone | A proposal needs the number of approvals fixed when the Gate was created | `gate-proof.sh`, `gate/src/test.rs` |
| An upgrade nobody had time to look at | A waiting time between proposing and applying | same |
| Approving one thing and shipping another | Each upgrade names the code by hash, and the Gate compares it after the step | `refuses_a_step_that_brings_other_code_than_approved` |
| A hidden upgrade among other steps | A step that changes code without saying so is undone | `refuses_an_upgrade_that_was_not_declared` |
| Applying a rehearsal that no longer holds | The code named as replaced must still be running | `gate-proof.sh` |
| Half an upgrade | All steps run in one transaction | `a_failing_step_undoes_the_others` |
| Applying twice, or from inside a step | The proposal is closed before its first step runs | `gate-proof.sh` |

## What it does not protect

- **Enough reviewers acting together.** They control the contracts behind the Gate.
- **A reviewer who blocks everything.** Any single reviewer can stop a proposal, again and again.
- **Lost reviewer keys.** The rules never change. If too few keys are left, the contracts can no longer be upgraded.
- **Contracts with another way in.** If a contract accepts an upgrade from someone besides its admin, the Gate does not see it.
- **State that changes while people wait.** The Gate checks the code, not the stored data. Rehearse again before you apply.

## What a rehearsal does not tell you

- It never says an upgrade is safe. It runs the calls it can find, on today's data.
- The report hash in a proposal names a report. It does not prove the report is right. Reviewers should run their own.
- Signatures are assumed valid during a replay, and Prova only compares who is asked to sign before and after. It does not know who should be.
- It trusts the RPC server it reads from. Use your own with `--rpc-url` if that matters.

## The site

- The engine runs in your browser. Contract files stay on your machine, unless you propose them: then the code is uploaded to testnet.
- Rehearsing needs no wallet. Signing happens in Freighter or on your device.
- Signing in with a fingerprint creates a [Passkey Kit](https://github.com/stellar/passkey-kit) wallet, which is not audited either. A throwaway testnet account pays its fees. Its key is kept in the browser's local storage. On your own Gate it has no say. On a practice Gate it plays the second reviewer.
- If you clear the browser's storage, the passkey wallet can no longer be opened from this site. Do not use it as the only reviewer of something you care about.
