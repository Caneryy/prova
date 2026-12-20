# Examples

Run them from a clone, after `./build-site.sh` has built the engine. CI runs all three.

| File | What it shows | Expected exit code |
|---|---|---|
| `node examples/before-you-upgrade.mjs` | New code against savers stored on testnet, with a rule of your own | 1, and 0 with `savings_v2_fixed.wasm` |
| `node examples/does-their-upgrade-break-me.mjs` | Somebody else's new code against your contract, on saved mainnet data | 1 |
| `node examples/watch-a-gate.mjs` | A proposal that waits in a Gate on testnet | 0 |
