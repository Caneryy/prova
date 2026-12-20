# Changelog

Newest first. All dates are 2026.

## 0.3.0, 20 December

**Added**

- Watch: finds the contracts yours depends on and tests their recent and waiting upgrades against yours. A page, a command, and a file for GitHub.
- A Node package with the same engine: a command, a library and tools for AI assistants. No Rust needed On npm as `prova-cli`.
- Your own rules: `--keep total_supply`, or `--keep price=2%`. Also in the browser.
- A check for functions that stop asking for a signature, tried on 78 mainnet upgrades without a false alarm.
- A demo that plays by itself, a receipt of a real and a refused upgrade, and a comparison on the home page.
- Contracts that called yours in recent traffic are rehearsed without being named.
- `prova plan` rehearses linked upgrades and every state on the way, and looks for an order that breaks nothing.
- The Gate, a Soroban contract that applies an approved plan in one transaction or not at all, and `prova proposal`, which rehearses what waits in one.
- A page for plans, proposals and new Gates. Reviewers sign in with a fingerprint through Passkey Kit, or with Freighter.
- A practice Gate: the whole path, from rehearsal to a finished upgrade, in about a minute.
- The site in English, Turkish and Spanish. Reports stay in English.
- A check for answers that are off by a power of ten, with a demo vault that reads its price from Reflector.
- Rust to start a fix from, for changed structs and removed storage keys.
- The engine in the browser, saved state for offline runs, and a check for data that is lost without an error.
- `gate-proof.sh` and `verify.sh`, browser tests on a desktop and a phone, and a CI job for each.

**Fixed**

- The GitHub Action failed before it started, because its cache key pointed outside the caller's workspace.
- The CI job for the broken upgrade passed when Prova failed for another reason. It now reads the reason.
- Prova called an answer "lost data" whenever an entry disappeared. It now proves the link first.
- The mainnet example counted the tokens of two pools as one. It has ten tokens, and eight were upgraded 25 seconds late.
