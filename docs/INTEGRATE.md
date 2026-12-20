# Use Prova in your project

Five ways in. All of them run the same engine, and none of them needs a key to rehearse.

## 1. One command, Node only

```sh
P=https://prova-two-rho.vercel.app/prova-cli.tgz
npx $P last C...                                              # rehearse a contract's last upgrade again
npx $P check --id C... --wasm new.wasm                        # your next one
npx $P check --id C... --wasm new.wasm --call balance:G...    # with a call that needs an argument
npx $P check --id C... --wasm new.wasm --keep total_supply --keep price=2%
npx $P plan --step C1=pool.wasm --step C2=token.wasm          # upgrades that belong together
```

Add `--network testnet` for testnet. Exit code 0: no break found. 1: something breaks. 2: nothing could be concluded.

## 2. From JavaScript

```js
import { check } from "prova-cli";
const r = await check({ id, code: wasmBytes, network: "testnet", keep: ["total_supply"] });
if (r.exit !== 0) throw new Error(r.report.summary.verdict);
```

Types, `plan`, `last` and `proposal` are in [`npm/index.d.ts`](../npm/index.d.ts).

## 3. On every pull request

The [GitHub Action](../action.yml) builds the engine and fails the check when a call breaks. For example:

```yaml
- uses: Caneryy/prova@main
  with:
    id: C...
    wasm: target/wasm32v1-none/release/my_contract.wasm
    args: --replay 50
```

Any other CI can run the command above.

## 4. An AI assistant

```json
{ "mcpServers": { "prova": { "command": "npx", "args": ["-y", "https://prova-two-rho.vercel.app/prova-cli.tgz", "mcp"] } } }
```

Four tools: rehearse an upgrade, rehearse a contract's last upgrade, watch what a contract depends on, rehearse a proposal in a Gate. The assistant cannot approve, sign or apply.

## 5. Keep watch on what you depend on

Put this in your repository as `.github/workflows/prova-watch.yml`. [The Watch page](https://prova-two-rho.vercel.app/watch.html) writes it with your address filled in. The run fails while somebody else's upgrade breaks you, or when one that waits in a Gate would.

```yaml
name: Prova watch
on:
  schedule: [{ cron: "23 */6 * * *" }]
  workflow_dispatch:
permissions: {}
jobs:
  watch:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/setup-node@v5
        with: { node-version: 24 }
      - run: >
          npx -y https://prova-two-rho.vercel.app/prova-cli.tgz
          watch C...
          --network mainnet
```

## Ship through the Gate (testnet)

1. Give your contract an `upgrade(wasm)` function that asks its admin for a signature.
2. Create a Gate on the [Gate page](https://prova-two-rho.vercel.app/gate.html#new): reviewers, number of approvals, waiting time.
3. Make the Gate the admin of your contracts. From then on they change only through it.
4. Upload the new code, rehearse the plan on the page and propose it.
5. Reviewers rehearse it themselves and approve. After the waiting time, anyone can apply it.

Read [SECURITY.md](../SECURITY.md) first. The Gate has not been audited.

### What it costs

Measured on testnet on 20 December 2026, for one proposal that upgrades two small contracts:

| Step | Fee in XLM | Transaction |
|---|---|---|
| Propose, the first one in a Gate | 1.295 | `37828adb` |
| Propose, the next one, with one step | 0.689 | `52506e43` |
| Approve | 0.042 | `27726de0` |
| Apply both upgrades | 0.005 | `f070adb4` |
| For comparison: one upgrade without the Gate | 0.0004 | `ec9aec77` |

Nearly all of the proposal's fee is rent. It keeps the proposal and the Gate on the ledger for 90 days. Rehearsing is free.
