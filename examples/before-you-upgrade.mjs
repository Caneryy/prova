// Rehearse new code against savers that are really stored on testnet. Ends with the exit code of the rehearsal.
import { readFileSync } from "node:fs";
import { check } from "../npm/index.js";

const r = await check({
  id: "CA746VPEN3WF24DI7A4CFSCAGWDG4CTRSNMGCJJWOVL5GUEXL4WQQYLI",
  code: readFileSync(new URL("../fixtures/" + (process.argv[2] ?? "savings_v2.wasm"), import.meta.url)),
  network: "testnet",
  call: ["balance:GATT3QH4FSAQXI4SRB5LJTNECCGZLSAVPV7CWFMSL237ZJLR4T4KKZYZ"],
  keep: ["balance"],
});
console.log(r.report.summary.verdict);
for (const f of r.report.findings) if (f.status === "broken") console.log(`  ${f.function}: ${f.why}`);
process.exitCode = r.exit;
