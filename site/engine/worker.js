// Runs the Rust engine off the main thread. Synchronous requests are allowed here, and the Soroban host needs them.
let m, answer = new Uint8Array(0);
const text = new TextDecoder(), bytes = new TextEncoder();
const mem = (p, n) => new Uint8Array(m.memory.buffer, p, n);
const prova = {
  post(u, un, b, bn, lenPtr) {
    const url = text.decode(mem(u, un).slice()), body = text.decode(mem(b, bn).slice());
    let code = 0;
    answer = new Uint8Array(0);
    try {
      const x = new XMLHttpRequest();
      x.open("POST", url, false);
      x.setRequestHeader("content-type", "application/json");
      x.send(body);
      code = x.status;
      answer = bytes.encode(x.responseText);
    } catch {}
    new DataView(m.memory.buffer).setUint32(lenPtr, answer.length, true);
    return code;
  },
  take(p) { mem(p, answer.length).set(answer); },
  pause(ms) { const end = performance.now() + ms; while (performance.now() < end); },
  emit(p, n) { postMessage(JSON.parse(text.decode(mem(p, n).slice()))); },
};
const missing = name => () => { throw new Error("the engine asked for " + name); };

onmessage = async ({ data: { job, code } }) => {
  try {
    const compiled = await WebAssembly.compile(await (await fetch("prova.wasm")).arrayBuffer());
    const imports = { prova };
    // Left over from a dependency and never called.
    for (const i of WebAssembly.Module.imports(compiled)) (imports[i.module] ??= {})[i.name] ??= missing(i.name);
    m = (await WebAssembly.instantiate(compiled, imports)).exports;
    const put = b => { const p = m.alloc(b.length); mem(p, b.length).set(b); return [p, b.length]; };
    m.run(...put(bytes.encode(JSON.stringify(job))), ...put(code ?? new Uint8Array(0)));
  } catch (e) {
    postMessage({ error: "The engine stopped: " + e.message });
  }
};
