// Prova as tools for an AI assistant, over standard input and output (Model Context Protocol). It can only read the network.
import { readFileSync } from "node:fs";
import { createInterface } from "node:readline";
import { check, last, proposal, watch } from "./index.js";

const text = { type: "string" }, list = { type: "array", items: text }, network = { type: "string", enum: ["mainnet", "testnet"] };
const tools = [
  { name: "rehearse_upgrade", description: "Run calls on the current and the new code of a Soroban contract, on live ledger data, and say which would break, lose data, answer wrongly or stop asking for a signature. Never proves that an upgrade is safe. Reads only.", inputSchema: { type: "object", required: ["id", "wasm"], properties: { id: { ...text, description: "Contract address, C..." }, wasm: { ...text, description: "Path to the new .wasm, or the hash of uploaded code" }, network, call: { ...list, description: "Extra calls, NAME or NAME:ARG,ARG" }, keep: { ...list, description: "Answers that must not change, NAME or NAME=2%" }, dependent: { ...list, description: "Contracts that call this one" } } }, run: a => check({ ...a, code: /^[0-9a-f]{64}$/i.test(a.wasm) ? a.wasm : readFileSync(a.wasm) }) },
  { name: "rehearse_last_upgrade", description: "Find the last upgrade of a Soroban contract and rehearse it again. Reads only.", inputSchema: { type: "object", required: ["id"], properties: { id: text, network } }, run: a => last(a) },
  { name: "watch_dependencies", description: "Find the contracts a Soroban contract depends on, and say whether their upgrades of the last week, or upgrades waiting in a Prova Gate, break it. Reads only.", inputSchema: { type: "object", required: ["id"], properties: { id: { ...text, description: "Your contract, C..." }, network, call: list } }, run: a => watch(a) },
  { name: "rehearse_proposal", description: "Rehearse an upgrade proposal that waits in a Prova Gate. Reads only, it cannot approve.", inputSchema: { type: "object", required: ["gate", "number"], properties: { gate: text, number: { type: "integer" }, network } }, run: a => proposal(a) },
];
export async function serve() {
  const { version } = JSON.parse(readFileSync(new URL("package.json", import.meta.url))), send = m => process.stdout.write(JSON.stringify({ jsonrpc: "2.0", ...m }) + "\n");
  for await (const line of createInterface({ input: process.stdin })) {
    let m; try { m = JSON.parse(line); } catch { send({ id: null, error: { code: -32700, message: "Not JSON" } }); continue; }
    if (m.id === undefined) continue;
    if (m.method === "initialize") send({ id: m.id, result: { protocolVersion: m.params?.protocolVersion ?? "2025-06-18", capabilities: { tools: {} }, serverInfo: { name: "prova", version } } });
    else if (m.method === "ping") send({ id: m.id, result: {} });
    else if (m.method === "tools/list") send({ id: m.id, result: { tools: tools.map(({ run, ...t }) => t) } });
    else if (m.method === "tools/call") {
      const tool = tools.find(t => t.name === m.params?.name);
      if (!tool) { send({ id: m.id, error: { code: -32602, message: "Unknown tool" } }); continue; }
      try { const r = await tool.run(m.params.arguments ?? {}); send({ id: m.id, result: { content: [{ type: "text", text: r.text + (r.dry ? `\nThe steps do not run today: ${r.dry}` : "") }] } }); }
      catch (e) { send({ id: m.id, result: { isError: true, content: [{ type: "text", text: "Prova could not finish: " + e.message }] } }); }
    } else send({ id: m.id, error: { code: -32601, message: "Unknown method" } });
  }
}
