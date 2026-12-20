const $ = id => document.getElementById(id);
const esc = s => String(s ?? "").replace(/[&<>"']/g, c => "&#" + c.charCodeAt(0) + ";");
const short = s => s.replace(/\b([CG][A-Z2-7]{4})[A-Z2-7]{47}([A-Z2-7]{4})\b/g, "$1...$2");
const cut = (s, n) => (s.length > n ? s.slice(0, n) + "..." : s);

const SAVINGS = "CA746VPEN3WF24DI7A4CFSCAGWDG4CTRSNMGCJJWOVL5GUEXL4WQQYLI";
const savers = ["GATT3QH4FSAQXI4SRB5LJTNECCGZLSAVPV7CWFMSL237ZJLR4T4KKZYZ", "GBY2JZTVMN3FNXC77F2544PFM65OOGOTXPDJ5YBENLXS5CMXC4ILUHEX", "GBHP4NTM7C3IW4WHWX72I4BU6LL3HQLBQED4VDN55T6ZQ67ONAJLLOLW"].map(a => "balance:" + a);
const demo = { id: SAVINGS, network: "testnet", call: savers, state: "savings" };
const examples = {
  field: { job: { ...demo, title: "Adding one field to a savings contract" }, wasm: "savings_v2", report: "new-field",
    note: "The new version adds a tier field to each saver. Its unit test passes. Savers already stored on testnet have no tier." },
  rename: { job: { ...demo, title: "Renaming a storage key" }, wasm: "savings_v2_renamed", report: "renamed-key",
    note: "The new version calls its storage key Member instead of Saver. Nothing fails, so no alert fires. Balances read as zero." },
  safe: { job: { ...demo, title: "The same change, with old savers converted" }, wasm: "savings_v2_fixed", report: "new-field-fixed",
    note: "Same feature as “Add a field”, but savers stored by the old version are converted when they are first read." },
  pool: { job: { id: "CCTUJZLYFAW7ZNQD2SXMUZIHBUUJJICYRKWLZJ6SK6TGNAWNXOJIV6J7", network: "mainnet", state: "mainnet-pool", title: "A lending pool on mainnet, 19 December 2026",
      baseline: "06ad97dce3df3f7e3c9a9b7151e12bbac9cf68f2a070242c821516408f64b998", hash: "bbf1419542af6c6fb7c46ac02520966e78be5ff8b9ed796d3a3748bf31b35c30", dependent: ["CDTHJR27QWKAPCFTZWKP7GTX3RZO7HACVAC2KLCW2RENCMOCI35ORU5K"], assume: ["CDTHJR27QWKAPCFTZWKP7GTX3RZO7HACVAC2KLCW2RENCMOCI35ORU5K=b3bb5b1852aecbca42560a9f7cf237218ffa353a4997f58a609fb77aba10253e"] }, report: "mainnet-pool",
    note: "Nothing breaks in the upgraded pool itself. What breaks is a token that still calls a function the pool dropped." },
};

let now = "field", worker, calls = [], code = null, page = null;

function seam() {
  const svg = $("seam"), w = svg.clientWidth, h = svg.clientHeight, room = Math.max(calls.length, seam.total || 0, 7);
  const inset = 34, g = (w - inset * 2) / room, b = h - 14;
  svg.innerHTML = calls.map((c, i) => {
    const x = inset + g * (i + .5), bad = c.status === "broken", lost = c.status === "lost", k = Math.min(g * .32, 20);
    const d = bad ? `M${x} 12V92q0 ${k} -${k} ${k}t-${k * .7} ${k * .5}M${x} ${b}V${b - 52}q0 -${k * .6} ${k * .5} -${k * .8}`
      : lost ? `M${x} 12V${h * .5}q0 ${k} ${k} ${k}M${x} ${b}V${b - 36}` : `M${x} 12V${b}`;
    return `<g class="${esc(c.status)}" data-i="${i}" tabindex="0" role="button" aria-label="${esc(c.function)}, ${esc(words[c.status])}"><path class="t" d="${d}"/><path class="hit" d="M${x} 12V${b}"/></g>`;
  }).join("");
}
const words = { broken: "breaks", lost: "loses data", changed: "answers differently", same: "holds", fixed: "works again", inconclusive: "already fails today" };

function show(i) {
  const c = calls[i];
  document.querySelectorAll("#seam g").forEach((g, n) => g.classList.toggle("on", n === i));
  if (!c) return void ($("call").innerHTML = "");
  const args = c.args.length ? "(" + c.args.map(a => cut(short(a), 60)).join(", ") + ")" : "";
  const tone = c.status === "broken" ? "cut" : c.status === "lost" || c.status === "changed" ? "warn" : "";
  $("call").innerHTML = `<h3><code>${esc(c.function + args)}</code> <span class="${tone}">${words[c.status]}</span></h3>${c.why ? `<p>${esc(short(c.why))}</p>` : ""}
    <dl><dt>Now</dt><dd><code>${esc(cut(short(c.before), 180))}</code></dd><dt>After</dt><dd><code>${c.status === "broken" ? "Fails" : esc(cut(short(c.after), 180))}</code></dd></dl>
    <p class="by">Contract ${esc(short(c.contract))}. Found by: ${esc(short(c.source).replace(/^(transaction .{8}).*/, "$1..."))}.</p>`;
}

function verdict(text, tone, note, save = "") {
  $("verdict").textContent = text; $("verdict").className = tone; $("note").textContent = note; $("save").innerHTML = save;
}

function finish(v, how, href) {
  const worst = calls.findIndex(c => c.status === "broken"), lost = calls.findIndex(c => c.status === "lost");
  const tone = v.failed ? (worst < 0 && lost >= 0 ? "warn" : "cut") : "";
  verdict(v.verdict, tone, [examples[now]?.note, how].filter(Boolean).join(" "), `<a href="${href}" ${href.startsWith("blob:") ? 'target="_blank"' : ""}>Open the full report</a>`);
  show(Math.max(worst, lost, 0));
}

function stop() { worker?.terminate(); worker = null; $("go").textContent = "Run the rehearsal"; }

async function pick(name) {
  stop(); now = name; calls = []; seam.total = 0; code = null;
  document.querySelectorAll("[data-x]").forEach(b => b.setAttribute("aria-pressed", b.dataset.x === name));
  const own = name === "own", x = examples[name];
  $("addr").readOnly = !own; $("net").disabled = !own; $("lastbox").hidden = !own; $("file").disabled = !own; $("last").checked = false; $("drop").hidden = false;
  $("oldname").textContent = name === "pool" ? "Code before 19 December" : "Code running now";
  $("addr").value = own ? "" : x.job.id; $("net").value = own ? "mainnet" : x.job.network;
  $("fname").textContent = own ? "Choose or drop a .wasm file" : x.wasm ? x.wasm + ".wasm" : "The pool code of 19 December";
  $("seam").classList.remove("run"); $("idle").textContent = own ? "Each call it finds becomes a stitch between the two versions." : ""; seam(); show(-1);
  if (own) { verdict("", "", ""); return $("addr").focus({ preventScroll: true }); }
  verdict("", "", "");
  try {
    const r = await (await fetch(`reports/${x.report}.json`)).json();
    if (now !== name || worker) return;
    calls = r.findings.map(f => ({ ...f, why: f.why })); seam();
    finish(r.summary, "This result is saved. Run it to do it again, live, in your browser.", `reports/${x.report}.html`);
  } catch { if (now === name) $("idle").textContent = "The saved result did not load. Run the rehearsal to see it live."; }
}

async function run(offline) {
  const name = now, x = examples[name], job = x ? { ...x.job } : { id: $("addr").value.trim(), network: $("net").value, last: $("last").checked };
  if (!x && !/^C[A-Z2-7]{55}$/.test(job.id)) { $("idle").textContent = "Paste a contract address. It starts with C and has 56 characters."; return $("addr").focus(); }
  if (!x && !job.last && !code) { $("idle").textContent = "Add the .wasm file you want to ship, or tick “Use its last upgrade instead”."; return $("file").focus(); }
  stop(); calls = []; seam.total = 0; seam(); show(-1); $("seam").classList.add("run"); $("go").textContent = "Stop";
  verdict("", "", ""); $("idle").textContent = "Starting the engine";
  const me = (worker = new Worker("engine/worker.js"));
  const fail = e => {
    if (worker !== me) return;
    stop();
    if (x && !offline) return run(true);
    $("idle").textContent = ""; calls = []; seam.total = 0; seam(); verdict("Prova could not finish", "cut", e.slice(0, 300) + (/[.!?]$/.test(e) ? "" : "."));
  };
  me.onerror = e => fail(e.message || "The engine did not load");
  me.onmessage = ({ data: d }) => {
    if (worker !== me) return;
    if (d.error) return fail(d.error);
    if (d.stage) $("idle").textContent = d.stage;
    if (d.call) {
      $("idle").textContent = ""; seam.total = d.total; calls.push({ ...d.call, why: d.why }); seam();
      document.querySelectorAll("#seam g").forEach((g, i) => (g.style.animation = i < calls.length - 1 ? "none" : ""));
      $("note").textContent = `${d.n} of ${d.total} calls compared`;
    }
    if (d.done) {
      stop(); $("idle").textContent = ""; URL.revokeObjectURL(page); page = URL.createObjectURL(new Blob([d.done.html], { type: "text/html" }));
      finish(d.done, offline ? "The network did not answer, so this ran in your browser on a saved copy of the data." : `This ran in your browser, on ${job.network} data at ledger ${d.done.ledger}.`, page);
    }
  };
  try {
    const get = async u => { const r = await fetch(u); if (!r.ok) throw Error(`${u} did not load`); return r; };
    const bytes = x ? (x.wasm ? new Uint8Array(await (await get(`examples/${x.wasm}.wasm`)).arrayBuffer()) : null) : code;
    if (offline) job.state = await (await get(`examples/${job.state}.json`)).text(); else delete job.state;
    if (worker === me) me.postMessage({ job, code: bytes });
  } catch (e) { fail(e.message); }
}

async function load(f) {
  if (!f) return;
  const b = new Uint8Array(await f.arrayBuffer());
  if (b[0] !== 0 || b[1] !== 97 || b[2] !== 115 || b[3] !== 109) { code = null; $("fname").textContent = "Choose or drop a .wasm file"; return void ($("idle").textContent = `${f.name} is not a WASM file.`); }
  code = b; $("fname").textContent = f.name; $("idle").textContent = "Ready to run.";
}

document.querySelector(".pick").onclick = e => e.target.dataset.x && pick(e.target.dataset.x);
$("bench").onsubmit = e => { e.preventDefault(); if (worker) { stop(); $("idle").textContent = calls.length ? "" : "Stopped."; } else run(false); };
$("file").onchange = e => load(e.target.files[0]);
$("last").onchange = e => ($("drop").hidden = e.target.checked);
$("drop").ondragover = e => { e.preventDefault(); if (now === "own") $("drop").classList.add("over"); };
$("drop").ondragleave = () => $("drop").classList.remove("over");
$("drop").ondrop = e => { e.preventDefault(); $("drop").classList.remove("over"); if (now === "own") load(e.dataTransfer.files[0]); };
const at = e => { const g = e.target.closest?.("g[data-i]"); if (g) show(+g.dataset.i); };
$("seam").onclick = at;
$("seam").onmouseover = at;
$("seam").addEventListener("focusin", at);
addEventListener("resize", seam);
pick("field");
