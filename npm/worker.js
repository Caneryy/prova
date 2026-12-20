// Runs the engine off the main thread. The Soroban host needs its answers at once, so this thread sleeps while the main thread fetches.
import { readFileSync } from "node:fs";
import { receiveMessageOnPort, workerData } from "node:worker_threads";

const { port, net, flag, job, code } = workerData;
const bell = new Int32Array(flag), text = new TextDecoder(), bytes = new TextEncoder();
let m, answer = new Uint8Array(0);
const mem = (p, n) => new Uint8Array(m.memory.buffer, p, n), say = x => port.postMessage(x);
const prova = {
  post(u, un, b, bn, lenPtr) {
    Atomics.store(bell, 0, 0);
    net.postMessage({ url: text.decode(mem(u, un)), body: text.decode(mem(b, bn)) });
    Atomics.wait(bell, 0, 0);
    const r = receiveMessageOnPort(net).message;
    answer = bytes.encode(r.body);
    new DataView(m.memory.buffer).setUint32(lenPtr, answer.length, true);
    return r.status;
  },
  take(p) { mem(p, answer.length).set(answer); },
  pause(ms) { Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms); },
  emit(p, n) { say(JSON.parse(text.decode(mem(p, n)))); },
};
try {
  const compiled = new WebAssembly.Module(readFileSync(new URL("prova.wasm", import.meta.url))), imports = { prova };
  // Left over from a dependency and never called.
  for (const i of WebAssembly.Module.imports(compiled)) (imports[i.module] ??= {})[i.name] ??= () => { throw new Error("the engine asked for " + i.name); };
  m = new WebAssembly.Instance(compiled, imports).exports;
  const put = b => { const p = m.alloc(b.length); mem(p, b.length).set(b); return [p, b.length]; };
  m.run(...put(bytes.encode(JSON.stringify(job))), ...put(code ?? new Uint8Array(0)));
} catch (e) {
  say({ error: "The engine stopped: " + e.message });
}
say({ end: true });
