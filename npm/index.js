import { MessageChannel, Worker } from "node:worker_threads";

/** Runs one job in the engine. Nothing is written to the network. */
function run(job, code, onCall) {
  const main = new MessageChannel(), net = new MessageChannel(), flag = new SharedArrayBuffer(4), bell = new Int32Array(flag);
  const w = new Worker(new URL("worker.js", import.meta.url), { workerData: { port: main.port2, net: net.port2, flag, job, code }, transferList: [main.port2, net.port2] });
  net.port1.on("message", async ({ url, body }) => {
    let r = { status: 0, body: "" };
    try { const x = await fetch(url, { method: "POST", headers: { "content-type": "application/json" }, body, signal: AbortSignal.timeout(60_000) }); r = { status: x.status, body: await x.text() }; } catch { /* The engine sees status 0 and says the network failed. */ }
    net.port1.postMessage(r); Atomics.store(bell, 0, 1); Atomics.notify(bell, 0);
  });
  return new Promise((ok, no) => {
    const stop = (f, x) => { main.port1.close(); net.port1.close(); w.terminate(); f(x); };
    w.on("error", e => stop(no, e));
    main.port1.on("message", d => {
      if (d.error) stop(no, new Error(d.error));
      else if (d.done) stop(ok, d.done);
      else if (d.end) stop(no, new Error("The engine ended without an answer"));
      else if (d.call) onCall?.({ ...d.call, why: d.why ?? null }, d.n, d.total);
    });
  });
}

const source = new_ => (typeof new_ === "string" ? [{ hash: new_ }, undefined] : [{}, new Uint8Array(new_)]);

/** Rehearses one upgrade. `code` is the new WASM as bytes, or the hash of code that is already uploaded. `assume` runs other contracts with the code you name, as { address: hash }, on both sides. */
export function check({ id, code, network = "mainnet", rpc, state, baseline, call = [], keep = [], dependent = [], assume = {}, afterUpgrade = [], replay = 25, onCall }) {
  const [where, wasm] = source(code);
  return run({ id, network, rpc, state, baseline, call, keep, dependent, assume: Object.entries(assume).map(x => x.join("=")), after_upgrade: afterUpgrade, replay, full: true, ...where }, wasm, onCall);
}

/** Finds the last upgrade of a contract and rehearses it again. */
export const last = ({ id, network = "mainnet", rpc, keep = [], replay = 25, onCall }) => run({ id, network, rpc, keep, replay, last: true, full: true }, undefined, onCall);

/** Rehearses several upgrades and every state on the way. Each step is { id, code }. */
export function plan({ steps, network = "mainnet", rpc, state, dependent = [], replay = 0, atomic = false, onCall }) {
  let all = new Uint8Array(0);
  const upgrades = steps.map(({ id, code, old }) => {
    const [where, wasm] = source(code); if (!wasm) return { id, old, ...where };
    const from = all.length, next = new Uint8Array(from + wasm.length); next.set(all); next.set(wasm, from); all = next; return { id, old, from, to: next.length };
  });
  return run({ kind: "plan", network, rpc, state, dependent, replay, atomic, upgrades }, all, onCall);
}

/** Finds the contracts `id` depends on and tests their recent and waiting upgrades against it. Without history, name them in `changed` as "ID=OLDHASH..NEWHASH". */
export const watch = ({ id, network = "mainnet", rpc, state, call = [], assume = {}, changed = [], replay = 15 }) => run({ kind: "watch", id, network, rpc, state, call, changed, assume: Object.entries(assume).map(x => x.join("=")), replay });

/** Rehearses a proposal that waits in a Prova Gate, with its exact calls. */
export const proposal = ({ gate, number, network = "testnet", rpc, onCall }) => run({ kind: "proposal", gate, number, network, rpc }, undefined, onCall);
