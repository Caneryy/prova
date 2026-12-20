import "./style.css";
import "./gate.css";
import pool from "../site/data/pool.json";
import demo from "../site/data/gate.json";
import { start } from "./i18n.js";

start();

const $ = id => document.getElementById(id), all = (s, r = document) => [...r.querySelectorAll(s)];
const esc = s => String(s ?? "").replace(/[&<>"']/g, c => "&#" + c.charCodeAt(0) + ";");
const short = s => String(s).replace(/\b([CG][A-Z2-7]{4})[A-Z2-7]{47}([A-Z2-7]{4})\b/g, "$1...$2"), h8 = h => (h ? h.slice(0, 8) : "none");
const names = new Map([[pool.id, "Pool"], ...pool.tokens.map(t => [t.id, t.symbol.replace("variableDebt", "debt ")]), ...Object.entries(demo.names)]);
const name = id => names.get(id) ?? short(id), isC = s => /^C[A-Z2-7]{55}$/.test(s), bad = f => f.bad ?? (f.status === "broken" || f.status === "lost");
const hex = async b => [...new Uint8Array(await crypto.subtle.digest("SHA-256", b))].map(x => x.toString(16).padStart(2, "0")).join("");
const span = s => (s < 120 ? `${Math.round(s)} seconds` : s < 7200 ? `${Math.round(s / 60)} minutes` : s < 172800 ? `${Math.round(s / 3600)} hours` : `${Math.round(s / 86400)} days`);

let chain, me = null;
const chainCode = async () => (chain ??= await import("./chain.js"));

/** One job on the engine. Rejects with the engine's own words. */
function engine(job, code, on = {}) {
  const w = new Worker("engine/worker.js");
  const p = new Promise((ok, no) => {
    w.onerror = e => no(Error(e.message || "The engine did not load"));
    w.onmessage = ({ data: d }) => { if (d.error) no(Error(d.error)); if (d.stage) on.stage?.(d.stage); if (d.call) on.call?.(d); if (d.done) ok(d.done); };
    w.postMessage({ job, code });
  }).finally(() => w.terminate());
  p.stop = () => w.terminate();
  return p;
}

// Rows are moments, columns are calls. A cut thread is a call that breaks at that moment.
function seam(p) {
  const id = f => f.contract + f.function + f.args.join(), calls = p.findings.filter(f => f.status !== "inconclusive"), many = calls.length > 24;
  const cols = many ? [...new Set(calls.map(f => f.contract))].map(c => ({ label: name(c), title: c, has: calls.filter(f => f.contract === c).map(id) })) : calls.map(f => ({ label: f.function, sub: name(f.contract), title: f.contract, has: [id(f)] }));
  const n = p.upgrades.length, rows = [{ label: "Today", broken: [] }];
  if (n > 1) p.stages.forEach((s, i) => rows.push({ label: i ? `Then ${name(s.contract)}` : `${name(s.contract)} alone`, broken: s.broken }));
  rows.push({ label: n > 1 ? "All together" : "Upgraded", broken: p.findings.filter(bad), end: true });
  const why = new Map(); rows.forEach(r => r.broken.forEach(f => why.set(id(f), f.why)));
  const cell = (r, c) => { const cut = new Set(r.broken.map(id)), k = c.has.filter(x => cut.has(x)); return `<td class="${k.length ? "cut" : "on"}" ${k.length ? `tabindex="0" data-why="${esc(`${r.label}: ${many ? k.length + " calls to " : ""}${c.label}${k.length > 1 ? " break" : " breaks"}. ${short(why.get(k[0]) ?? "")}`)}"` : ""}><span class="sr">${k.length ? "breaks" : "holds"}</span></td>`; };
  return `<div class="scroll"><table class="seamtable ${cols.length > 6 ? "dense" : ""}"><thead><tr><td></td>${cols.map(c => `<th scope="col" title="${esc(c.title)}"><span>${c.sub ? `<small>${esc(c.sub)}</small>` : ""}${esc(c.label)}</span></th>`).join("")}</tr></thead><tbody>${rows.map(r => `<tr class="${r.end ? "end" : ""}"><th scope="row">${esc(r.label)}</th>${cols.map(c => cell(r, c)).join("")}</tr>`).join("")}</tbody></table></div><p class="why" aria-live="polite"></p>`;
}
const answers = {
  breaks: ["It breaks even when everything is upgraded", "The new code itself needs a fix before any of this ships."],
  any_step: ["No break found", "These upgrades can go one at a time, in this order."],
  other_order: ["Wrong order", "Upgraded in this order, calls break on the way. Another order holds:"],
  one_transaction: ["Ship them in one transaction", "Together they hold. One at a time, calls break in between."],
  nothing: ["Nothing could be compared", "Prova found no call that works today. Add contracts that use these."],
};
function result(p, how) {
  let [head, text] = answers[p.answer]; const fail = p.answer === "breaks" || (!p.atomic && p.answer !== "any_step" && p.answer !== "nothing");
  if (p.atomic && !fail && p.answer !== "nothing") [head, text] = ["No break found", "The Gate applies every step in one transaction, so nobody meets a half-upgraded state."];
  if (p.answer === "other_order" && !p.atomic) text += " " + p.order.map(name).join(", then ") + ".";
  if (p.answer === "one_transaction" && !p.searched_all) text += " Not every order was tried.";
  const n = p.findings.length;
  return `<h3 class="answer ${fail ? "bad" : ""}"><span>${head}</span></h3><p>${esc(text)}</p>${seam(p)}<p class="aside">${n} ${n === 1 ? "call" : "calls"} run on ${esc(p.network)} data from ledger ${p.ledger}. ${esc(how)} Functions that need arguments were ${p.replayed ? "replayed from recent transactions where found" : "not tried"}.</p>`;
}
document.addEventListener("mouseover", e => explain(e.target)); document.addEventListener("focusin", e => explain(e.target));
function explain(t) { const c = t.closest?.("[data-why]"); if (c) { all(".pin").forEach(x => x.classList.remove("pin")); c.classList.add("pin"); c.closest(".scroll").nextElementSibling.textContent = c.dataset.why; } }

// Tabs
const tabs = ["plan", "gate", "new"];
function tab(t, push = true) { if (!tabs.includes(t)) t = "plan"; all("[data-tab]").forEach(b => b.setAttribute("aria-selected", b.dataset.tab === t)); tabs.forEach(x => ($("tab-" + x).hidden = x !== t)); if (push) history.replaceState(null, "", t === "gate" && gate ? `?gate=${gate.gate.id}#gate` : "?#" + t); }

// Plan
let rows = [], plan = null, job = 0;
const row = (id = "", hash = "", old = "", file = null) => ({ id, hash, old, file, label: "" });
function drawRows() {
  $("rows").innerHTML = rows.map((r, i) => `<li><label><span>Contract</span><input spellcheck="false" data-i="${i}" data-k="id" value="${esc(r.id)}" placeholder="C..."></label><label><span>New code</span><input spellcheck="false" data-i="${i}" data-k="hash" value="${esc(r.file ? r.file.name : r.hash)}" ${r.file ? "readonly" : ""} placeholder="Code hash, or choose a file"></label><label class="filebtn">${r.file ? "Other file" : "Choose file"}<input type="file" accept=".wasm" data-i="${i}"></label><button type="button" data-up="${i}" ${i ? "" : "disabled"} aria-label="Move step ${i + 1} up">Up</button><button type="button" data-del="${i}" aria-label="Remove step ${i + 1}">Remove</button></li>`).join("");
}
$("rows").oninput = e => { const { i, k } = e.target.dataset; if (k && !(k === "hash" && rows[i].file)) { rows[i][k] = e.target.value.trim(); if (k === "hash") rows[i].old = ""; stale(); } };
$("rows").onchange = async e => { if (e.target.type !== "file" || !e.target.files[0]) return; const f = e.target.files[0], i = e.target.dataset.i, b = new Uint8Array(await f.arrayBuffer()); if (b[1] !== 97 || b[2] !== 115) return note("planout", `${f.name} is not a WASM file.`); rows[i].file = { name: f.name, bytes: b }; rows[i].hash = await hex(b); rows[i].old = ""; stale(); drawRows(); };
$("rows").onclick = e => { const u = e.target.dataset.up, d = e.target.dataset.del; if (u) [rows[u - 1], rows[u]] = [rows[u], rows[u - 1]]; else if (d) rows.splice(d, 1); else return; if (!rows.length) rows.push(row()); stale(); drawRows(); };
$("addrow").onclick = () => { rows.push(row()); drawRows(); all("#rows input[data-k=id]").at(-1).focus(); };
const note = (id, text, cls = "") => ($(id).innerHTML = `<p class="note ${cls}">${esc(text)}</p>`);
function stale() { job++; plan = null; $("propose").hidden = true; $("planout").innerHTML = ""; }
const samples = {
  demo: { net: "testnet", saved: "plan-demo", rows: () => [row(demo.open.pool, demo.hash.pool2), row(demo.open.token, demo.hash.token2)], text: "Two small contracts on testnet. The new pool renames a function its token calls." },
  mainnet: { net: "mainnet", saved: "plan-mainnet", rows: () => [row(pool.id, pool.new, pool.old), ...pool.tokens.map(t => row(t.id, t.new, t.old))], text: "The real pool and ten tokens upgraded on mainnet on 19 December, with the code they ran before." },
};
async function sample(k) {
  const s = samples[k]; stale(); const mine = job; rows = s.rows(); $("pnet").value = s.net; $("replay").checked = false; drawRows(); $("planabout").textContent = s.text;
  all("[data-sample]").forEach(b => b.setAttribute("aria-pressed", b.dataset.sample === k));
  try { const p = await (await fetch(`reports/${s.saved}.json`)).json(); if (mine === job) showPlan(p, "This is a saved result. Run the rehearsal to repeat it live."); } catch { note("planout", "The saved result did not load. Run the rehearsal to see it live."); }
}
function showPlan(p, how) { plan = p; $("planout").innerHTML = result(p, how); $("propose").hidden = p.network !== "testnet" || !["any_step", "one_transaction", "other_order"].includes(p.answer) || rows.some(r => r.old); }
all("[data-sample]").forEach(b => (b.onclick = () => (b.dataset.sample === "own" ? (stale(), (rows = [row(), row()]), drawRows(), all("[data-sample]").forEach(x => x.setAttribute("aria-pressed", x === b)), ($("planabout").textContent = "List the contracts in the order you would upgrade them. Files stay in your browser.")) : sample(b.dataset.sample))));
$("planform").onsubmit = async e => {
  e.preventDefault();
  if (!rows.every(r => isC(r.id))) return note("planout", "Every step needs a contract address. It starts with C and has 56 characters.");
  if (!rows.every(r => /^[0-9a-f]{64}$/.test(r.hash))) return note("planout", "Every step needs new code: a 64 character hash, or a .wasm file.");
  stale(); const mine = job; let from = 0; const files = [];
  const upgrades = rows.map(r => { if (!r.file) return { id: r.id, hash: r.hash, old: r.old }; files.push(r.file.bytes); const u = { id: r.id, from, to: (from += r.file.bytes.length) }; return u; });
  const code = new Uint8Array(from); files.reduce((at, f) => (code.set(f, at), at + f.length), 0);
  const network = $("pnet").value, t0 = performance.now(), replay = $("replay").checked ? 15 : 0; note("planout", "Starting the engine in your browser.");
  try {
    const d = await engine({ kind: "plan", network, upgrades, replay }, code, { stage: s => mine === job && note("planout", s + "."), call: c => mine === job && note("planout", `${c.n} of ${c.total} calls compared.`) });
    if (mine === job) showPlan({ ...d.plan, replayed: replay > 0 }, `Run just now in your browser, in ${Math.round((performance.now() - t0) / 1000)} seconds.`);
  } catch (x) { if (mine === job) note("planout", x.message, "err"); }
};

// Gate
let gate = null, at = null, rehearsed = new Map(), reading = 0;
async function open(id, pickId) {
  if (!isC(id)) return note("gateout", "Paste a Gate address. It starts with C and has 56 characters.");
  const mine = ++reading; gate = null; $("gateaddr").value = id; $("proposals").innerHTML = ""; $("proposal").innerHTML = ""; note("gateout", "Reading the Gate from testnet.");
  try { const g = await engine({ kind: "gate", network: "testnet", gate: id }); if (mine !== reading) return; gate = g; gate.seen = Date.now() / 1000; } catch (x) { if (mine === reading) note("gateout", x.message, "err"); return; }
  const g = gate.gate; tab("gate");
  $("gateout").innerHTML = `<p class="rules">${g.approvals} of ${g.reviewers.length} reviewers must approve. ${g.delay ? `A proposal waits at least ${span(g.delay)}, then can be applied for ${span(g.window)}` : `A proposal can then be applied right away, for ${span(g.window)}`}.</p>`;
  if (!gate.proposals.length) return void ($("proposal").innerHTML = `<p class="note">No proposals yet. Rehearse a plan, then propose it here.</p>`);
  choose(gate.proposals.find(p => p.id === pickId)?.id ?? gate.proposals[0].id);
}
const clock = () => gate.now + (Date.now() / 1000 - gate.seen);
function phase(p) {
  const g = gate.gate, left = p.ready_at - clock(), need = g.approvals - p.approvals.length;
  if (p.state !== "open") return { word: p.state === "applied" ? "Applied" : "Stopped", closed: true };
  if (clock() > p.expires_at) return { word: "Expired", closed: true };
  if (p.steps.some(s => s.before && s.before !== s.live)) return { word: "Out of date", closed: false, moved: true };
  if (need > 0) return { word: need === 1 ? "Needs 1 approval" : `Needs ${need} approvals` };
  return left > 0 ? { word: `Ready in ${span(left)}` } : { word: "Ready to apply", ready: true };
}
function choose(id) {
  at = id; const p = gate.proposals.find(x => x.id === id), s = phase(p), g = gate.gate, run = rehearsed.get(g.id + id);
  $("proposals").innerHTML = gate.proposals.map(x => `<button type="button" data-p="${x.id}" aria-pressed="${x.id === id}"><b>Proposal ${x.id}</b><span>${phase(x).word}</span></button>`).join("");
  const mine = me && g.reviewers.includes(me), did = me && p.approvals.includes(me);
  $("proposal").innerHTML = `<div class="phead"><h2>Proposal ${p.id}</h2><span class="state ${s.ready ? "ready" : ""}">${s.word}</span></div>
  <ol class="steps">${p.steps.map(x => `<li><b>${esc(name(x.contract))}</b><a href="https://stellar.expert/explorer/testnet/contract/${esc(x.contract)}">${esc(short(x.contract))}</a>${x.after ? `<span class="swap"><code>${h8(x.before)}</code><svg viewBox="0 0 40 10" aria-label="becomes"><path d="M0 5H34M29 1l6 4-6 4"/></svg><code>${h8(x.after)}</code></span><em>${x.live === x.before ? "runs the old code" : x.live === x.after ? "runs the new code" : "runs other code"}</em>` : `<code>${esc(x.function)}(${esc(short(x.args.join(", ")))})</code>`}</li>`).join("")}</ol>
  <div class="stitches" aria-label="${p.approvals.length} of ${g.approvals} approvals">${g.reviewers.map(r => `<span class="${p.approvals.includes(r) ? "sewn" : ""}"><i></i>${esc(short(r))}${r === p.proposer ? " proposed" : p.approvals.includes(r) ? " approved" : ""}</span>`).join("")}</div>
  <div id="runout">${run ? result(run.plan, "Run just now in your browser.") + (run.dry ? `<p class="note err">The steps do not run today. ${esc(short(run.dry))}</p>` : `<p>The exact calls in this proposal were run too, and they succeed.</p>`) : ""}</div>
  <div class="acts"><button type="button" class="btn" data-a="run">${run ? "Rehearse again" : "Rehearse it yourself"}</button>${s.closed ? "" : `<button type="button" class="btn small" data-a="approve" ${mine && !did && run && !s.moved ? "" : "disabled"}>Approve</button><button type="button" class="btn small" data-a="apply" ${me && s.ready ? "" : "disabled"}>Apply in one transaction</button><button type="button" class="link" data-a="cancel" ${mine ? "" : "disabled"}>Stop this proposal</button>`}</div>
  <p class="aside" id="actsay">${s.closed ? "" : s.moved ? "A contract changed since this was proposed, so the Gate will refuse to apply it." : !me ? "Sign in as a reviewer to approve. Anyone can rehearse." : !mine ? "Your account is not a reviewer. You can rehearse, and apply once it is ready." : did ? "You approved this." : run ? "" : "Rehearse it first, then approve."}</p>
  ${/^0+$/.test(p.report) ? "" : `<p class="aside">Report SHA-256 <code>${esc(p.report.slice(0, 16))}...</code>${/^https:\/\//.test(p.link) ? ` <a href="${esc(p.link)}" rel="noopener noreferrer">Open the report</a>` : ""}. It names the report the proposer used. Your own rehearsal does not depend on it.</p>`}`;
}
$("proposals").onclick = e => { const b = e.target.closest("[data-p]"); if (b) choose(+b.dataset.p); };
$("proposal").onclick = async e => {
  const a = e.target.dataset.a, id = at, g = gate?.gate.id; if (!a) return;
  if (a === "run") {
    e.target.disabled = true; note("runout", "Starting the engine in your browser."); const here = () => at === id && gate?.gate.id === g && $("runout");
    try { const d = await engine({ kind: "proposal", network: "testnet", gate: g, number: id }, null, { stage: s => here() && note("runout", s + "."), call: c => here() && note("runout", `${c.n} of ${c.total} calls compared.`) }); rehearsed.set(g + id, d); if (here()) choose(id); }
    catch (x) { if (here()) { note("runout", x.message, "err"); e.target.disabled = false; } }
    return;
  }
  busy(e.target, "actsay", async () => { await (await chainCode()).act(a, me, g, id); await open(g, id); });
};
$("openform").onsubmit = e => { e.preventDefault(); open($("gateaddr").value.trim()); };
async function busy(b, where, work) { const t = b.textContent; b.disabled = true; b.textContent = "Waiting for your approval"; $(where).textContent = ""; try { await work(); } catch (x) { const n = $(where); if (n) n.textContent = x.message; } finally { b.textContent = t; b.disabled = false; } }

// Wallet
$("wallet").onclick = () => ($("ways").hidden = !$("ways").hidden);
all("[data-connect]").forEach(b => (b.onclick = async () => { const p = b.dataset.connect === "passkey"; $("ways").hidden = true; $("walletsay").textContent = p ? "Follow your device. The first time also creates the wallet, which takes a few seconds." : "Waiting for Freighter."; try { const c = await chainCode(); me = await (p ? c.connectPasskey() : c.connect()); } catch (x) { $("walletsay").textContent = x.message || "That did not work. Try again."; return; } $("walletsay").textContent = ""; $("wallet").textContent = short(me); if (gate?.proposals.length) choose(at); if (!$("reviewers").value) $("reviewers").value = me; if (wanted) practise(); }));
let wanted = false;
async function practise() {
  if (!me) { wanted = true; $("ways").hidden = false; $("practisesay").textContent = "Choose how you want to approve, at the top of the page."; return; }
  wanted = false; const b = $("practise"); b.disabled = true;
  try { const p = await (await chainCode()).practice(me, demo.hash, t => ($("practisesay").textContent = t)); names.set(p.pool, "Practice pool"); names.set(p.token, "Practice token"); $("practisesay").textContent = "Your colleague proposed an upgrade. Rehearse it, approve it, then apply it."; await open(p.gate, 1); $("sheet").scrollIntoView(); }
  catch (x) { $("practisesay").textContent = x.message; } finally { b.disabled = false; }
}
$("practise").onclick = practise;
const needWallet = where => { if (me) return true; $(where).textContent = "Sign in first, at the top of the page."; return false; };

$("propose").onclick = e => {
  if (!needWallet("proposesay")) return; const id = $("togate").value.trim(), p = plan; if (!isC(id)) return void ($("proposesay").textContent = "Paste the address of the Gate that controls these contracts.");
  if (!e.target.matches("button[data-go]")) return;
  busy(e.target, "proposesay", async () => {
    const c = await chainCode(), steps = [];
    for (const [i, r] of rows.entries()) { if (r.file && !(await c.onNetwork(r.hash))) await c.act("upload", me, r.file.bytes); steps.push({ contract: r.id, before: p.upgrades[i].old_hash, after: r.hash, args: await c.upgradeArgs(r.id, r.hash, id) }); }
    const text = JSON.stringify(p, null, 1), sum = await hex(new TextEncoder().encode(text));
    const got = await c.act("propose", me, id, steps, sum, "");
    const a = document.createElement("a"); a.href = URL.createObjectURL(new Blob([text], { type: "application/json" })); a.download = `prova-report-${sum.slice(0, 8)}.json`; a.click();
    await open(id, Number(got.value));
  });
};
$("newform").onsubmit = e => {
  e.preventDefault(); if (!needWallet("newsay")) return;
  const reviewers = [...new Set($("reviewers").value.split(/[\s,]+/).filter(Boolean))], approvals = +$("need").value, b = e.submitter;
  if (!reviewers.length || !reviewers.every(r => /^[GC][A-Z2-7]{55}$/.test(r))) return void ($("newsay").textContent = "List one reviewer address per line.");
  if (!(approvals >= 1 && approvals <= reviewers.length)) return void ($("newsay").textContent = `Approvals must be between 1 and ${reviewers.length}.`);
  busy(b, "newsay", async () => { const got = await (await chainCode()).act("gate", me, demo.hash.gate, { reviewers, approvals, delay: Math.round(+$("delay").value * 3600), window: Math.round(+$("window").value * 86400) }); $("togate").value = got.value; await open(String(got.value)); });
};

all("[data-tab]").forEach(b => (b.onclick = () => { tab(b.dataset.tab); if (b.dataset.tab === "gate" && !gate) open($("gateaddr").value.trim() || demo.gate); }));
addEventListener("scroll", () => document.querySelector("nav").classList.toggle("on", scrollY > 40), { passive: true });
const q = new URLSearchParams(location.search); $("gateaddr").value = $("togate").value = q.get("gate") ?? demo.gate;
sample("demo"); if (q.get("gate") || location.hash === "#gate") { tab("gate", false); open($("gateaddr").value, +q.get("proposal")); } else tab(location.hash.slice(1), false);
