// Offline: the package gives the same answers as the Rust command on the same saved data.
import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { check, plan } from "./index.js";

const file = p => new URL("../fixtures/" + p, import.meta.url), state = p => readFileSync(file("state/" + p), "utf8");
const id = "CA746VPEN3WF24DI7A4CFSCAGWDG4CTRSNMGCJJWOVL5GUEXL4WQQYLI", saver = "balance:GATT3QH4FSAQXI4SRB5LJTNECCGZLSAVPV7CWFMSL237ZJLR4T4KKZYZ";
const on = (v, more) => check({ id, code: readFileSync(file(v + ".wasm")), state: state("savings.json"), call: [saver], ...more });

test("a new field breaks savers that are already stored", async () => {
  const seen = [], r = await on("savings_v2", { onCall: c => seen.push(c) });
  assert.equal(r.exit, 1); assert.equal(seen.length, r.report.findings.length); assert.match(r.text, /it has no tier/); assert.match(r.text, /on testnet/);
});
test("the version that converts old savers holds", async () => assert.equal((await on("savings_v2_fixed", { keep: ["balance"] })).exit, 0));
test("a rule that nothing tested is not a pass", async () => assert.equal((await on("savings_v2_fixed", { keep: ["nothing"] })).exit, 2));
test("no order works for the mainnet pool, one transaction does", async () => {
  const steps = readFileSync(file("state/mainnet-plan.args"), "utf8").match(/C[A-Z2-7]{55}=\S+/g).map(s => { const [id, c] = s.split("="), [old, code] = c.includes("..") ? c.split("..") : [undefined, c]; return { id, old, code }; });
  const o = { steps, network: "mainnet", state: state("mainnet-plan.json") };
  assert.deepEqual([(await plan(o)).exit, (await plan({ ...o, atomic: true })).exit], [1, 0]);
});
test("a mistake ends with exit code 2 and a reason", () => {
  const r = spawnSync(process.execPath, [new URL("cli.js", import.meta.url).pathname, "check", "--id", "C123", "--wasm", file("savings_v2.wasm").pathname, "--state", file("state/savings.json").pathname]);
  assert.equal(r.status, 2); assert.match(String(r.stderr), /not a contract address/);
});
test("an assistant sees four tools, and none of them can sign", () => {
  const out = execFileSync(process.execPath, [new URL("cli.js", import.meta.url).pathname, "mcp"], { input: '{"jsonrpc":"2.0","id":1,"method":"tools/list"}\nnot json\n' }).toString().trim().split("\n").map(JSON.parse);
  assert.deepEqual(out[0].result.tools.map(t => t.name), ["rehearse_upgrade", "rehearse_last_upgrade", "watch_dependencies", "rehearse_proposal"]); assert.equal(out[1].error.code, -32700);
});
