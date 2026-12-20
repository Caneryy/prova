# prova-cli

Rehearse a Soroban contract upgrade on real ledger data before you ship it. This is the same engine as the [Prova site](https://prova-two-rho.vercel.app), compiled to WebAssembly. It needs Node 20 or newer and nothing else. It reads the network and never writes to it.

```sh
npx https://prova-two-rho.vercel.app/prova-cli.tgz last CDCXHEVRVWMRUHFLAPIINXTVD3BWHTZDOP4KFQZGSG72XKCNP2RVPQKU
npx https://prova-two-rho.vercel.app/prova-cli.tgz check --id C... --wasm new.wasm --keep total_supply
```

From code:

```js
import { readFileSync } from "node:fs";
import { check } from "prova-cli";

const r = await check({ id: "C...", code: readFileSync("new.wasm"), network: "testnet", keep: ["total_supply"] });
console.log(r.report.summary.verdict, r.exit); // 0 no break found, 1 something breaks, 2 nothing could be concluded
```

For an AI assistant, over the Model Context Protocol:

```json
{ "mcpServers": { "prova": { "command": "npx", "args": ["-y", "https://prova-two-rho.vercel.app/prova-cli.tgz", "mcp"] } } }
```

The assistant can rehearse. It cannot approve, sign or apply anything.

Exit code 0 does not mean the upgrade is safe. Every result lists what was not tested.
