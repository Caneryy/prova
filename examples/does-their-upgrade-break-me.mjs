// Somebody else is about to change a contract that yours calls. Rehearse their new code with your contract as a dependent.
// Here: the mainnet pool of 19 December with one of the tokens that called it, both as they were before.
import { readFileSync } from "node:fs";
import { check } from "../npm/index.js";

const pool = JSON.parse(readFileSync(new URL("../site/data/pool.json", import.meta.url))), mine = pool.tokens[0];
const r = await check({ id: pool.id, code: pool.new, baseline: pool.old, dependent: [mine.id], assume: { [mine.id]: mine.old }, replay: 0, state: readFileSync(new URL("../fixtures/state/mainnet-pool.json", import.meta.url), "utf8") });
const hurt = r.report.findings.filter(f => f.contract === mine.id && f.status === "broken");
console.log(`${hurt.length} calls of ${mine.symbol} would break:`, hurt.map(f => f.function).join(", "));
process.exitCode = hurt.length ? 1 : 0;
