#!/usr/bin/env node
import { readFileSync, writeFileSync } from "node:fs";
import { parseArgs } from "node:util";
import { check, last, plan, proposal, watch } from "./index.js";

const help = `prova: rehearse a Soroban contract upgrade on real ledger data. Reads only, no wallet, no keys.

  prova check --id C... --wasm new.wasm     compare the new code with what runs now
  prova last C...                           rehearse a contract's last upgrade again
  prova watch C...                          did an upgrade of something my contract calls break it, or will one
  prova plan --step C...=a.wasm --step C...=b.wasm   several linked upgrades, and every state on the way
  prova proposal GATE NUMBER                a proposal that waits in a Prova Gate
  prova mcp                                 the same as tools for an AI assistant

  --network mainnet|testnet   --rpc-url URL        --state FILE   saved data, no network
  --call NAME:ARG,ARG         --keep NAME[=2%]     --dependent C...   --after-upgrade NAME
  --replay N                  --baseline HASH      --atomic       --json FILE   --html FILE
  --assume C...=HASH          run another contract with other code, on both sides

  Exit code 0: no break found. 1: something breaks. 2: nothing could be concluded. It never means safe.
`;
const many = { type: "string", multiple: true, default: [] }, one = { type: "string" };
async function main() {
  const { values: v, positionals: [what, a, b] } = parseArgs({ allowPositionals: true, options: { id: one, wasm: one, network: one, "rpc-url": one, state: one, baseline: one, replay: one, json: one, html: one, call: many, keep: many, dependent: many, assume: many, "after-upgrade": many, step: many, atomic: { type: "boolean" }, help: { type: "boolean", short: "h" } } });
  if (v.help || !what) { console.log(help); return v.help ? 0 : 2; }
  if (what === "mcp") { await (await import("./mcp.js")).serve(); return 0; }
  const code = s => (/^[0-9a-f]{64}$/i.test(s) ? s : readFileSync(s)), o = { network: v.network, rpc: v["rpc-url"], state: v.state && readFileSync(v.state, "utf8"), replay: v.replay === undefined ? undefined : Number(v.replay) };
  if (process.stderr.isTTY) o.onCall = (_, n, total) => process.stderr.write(`\r${n} of ${total} calls`);
  const need = (x, m) => { if (!x) throw Error(m); return x; };
  let r;
  if (what === "check") r = await check({ ...o, id: need(v.id, "--id is missing"), code: code(need(v.wasm, "--wasm is missing")), baseline: v.baseline, call: v.call, keep: v.keep, dependent: v.dependent, assume: Object.fromEntries(v.assume.map(s => s.split("="))), afterUpgrade: v["after-upgrade"] });
  else if (what === "last") r = await last({ ...o, id: need(a, "name the contract: prova last C..."), keep: v.keep });
  else if (what === "watch") r = await watch({ ...o, id: need(a, "name your contract: prova watch C..."), call: v.call, assume: Object.fromEntries(v.assume.map(s => s.split("="))) });
  else if (what === "plan") r = await plan({ ...o, dependent: v.dependent, atomic: v.atomic, steps: (need(v.step.length, "--step is missing"), v.step).map(s => { const i = s.indexOf("="); if (i < 0) throw Error("--step needs C...=CODE"); return { id: s.slice(0, i), code: code(s.slice(i + 1)) }; }) });
  else if (what === "proposal") r = await proposal({ ...o, gate: need(a, "name the Gate"), number: Number(need(b, "name the proposal number")) });
  else throw Error(`unknown command ${what}`);
  if (process.stderr.isTTY) process.stderr.write("\r\x1b[K");
  console.log(r.text.trimEnd()); if (r.dry) console.log(`\nThe steps do not run today: ${r.dry}`);
  if (v.json) writeFileSync(v.json, JSON.stringify(r.report ?? r.plan ?? r.watch, null, 2)); if (v.html && r.html) writeFileSync(v.html, r.html);
  return r.dry ? 1 : r.exit;
}
main().then(c => (process.exitCode = c), e => { console.error("prova could not finish: " + e.message); process.exitCode = 2; });
