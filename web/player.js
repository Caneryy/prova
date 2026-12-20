// The demo that plays by itself. Every frame is worked out from the time alone, so pausing, seeking and sound stay in step.
// What says "Live" is computed in this browser while it plays. What says "Recorded" links to the transaction.
import "./player.css";
import pool from "../site/data/pool.json";
import run from "../site/data/run.json";
import voice from "../site/data/voice.json";
import demo from "../site/data/gate.json";
import { esc, h8, seam } from "./seam.js";
import { receipt, tx } from "./receipt.js";

const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
const part = (t, a, b) => Math.max(0, Math.min(1, (t - a) / (b - a)));
/** Writes only what changed, so the translation that sits over the page is not undone every frame. */
const put = (e, text) => { if (e && e.source !== text) { e.source = text; e.textContent = text; } };
const on = (e, name, yes) => e?.classList.toggle(name, !!yes);

const savers = ["GATT3QH4FSAQXI4SRB5LJTNECCGZLSAVPV7CWFMSL237ZJLR4T4KKZYZ", "GBY2JZTVMN3FNXC77F2544PFM65OOGOTXPDJ5YBENLXS5CMXC4ILUHEX", "GBHP4NTM7C3IW4WHWX72I4BU6LL3HQLBQED4VDN55T6ZQ67ONAJLLOLW"].map(a => "balance:" + a);
// Four runs, each started before its scene needs it. If one cannot finish, its saved report stands in and the label says so.
const jobs = {
  saved: { saved: "new-field", state: "savings", wasm: "savings_v2", job: { id: "CA746VPEN3WF24DI7A4CFSCAGWDG4CTRSNMGCJJWOVL5GUEXL4WQQYLI", network: "testnet", replay: 0, title: "The demo", call: savers } },
  watch: { saved: "watch", state: "mainnet-pool", job: { kind: "watch", id: pool.tokens[0].id, network: "mainnet", replay: 0, assume: [`${pool.tokens[0].id}=${pool.tokens[0].old}`], changed: [`${pool.id}=${pool.old}..${pool.new}`] } },
  price: { saved: "price", state: "vault", wasm: "vault_v2", job: { id: "CCULPXUJ74ULOOM6WCKQCDHY5DPYOCGGMIWOXMK2ALE2PKYNL5A2UFZP", network: "testnet", replay: 0, title: "The demo" } },
  plan: { saved: "plan-mainnet", state: "mainnet-pool", job: { kind: "plan", network: "mainnet", replay: 0, upgrades: [pool, ...pool.tokens].map(c => ({ id: c.id, hash: c.new, old: c.old })) } },
};
const runs = {};
function begin(k) {
  if (runs[k]) return runs[k];
  const r = (runs[k] = { calls: [], done: false, live: true }), { state, wasm, job } = jobs[k];
  const give = e => { if (!r.done) saved(k); console.warn("Prova demo:", e); };
  (async () => {
    const [data, code] = await Promise.all([fetch(`examples/${state}.json`).then(x => x.text()), wasm ? fetch(`examples/${wasm}.wasm`).then(x => x.arrayBuffer()).then(b => new Uint8Array(b)) : null]);
    const w = new Worker("engine/worker.js"), t0 = performance.now();
    w.onerror = e => give(e.message);
    w.onmessage = ({ data: d }) => {
      if (r.done) return w.terminate();
      if (d.error) { w.terminate(); return give(d.error); }
      if (d.call) { r.calls.push({ ...d.call, why: d.why }); r.total = d.total; }
      if (d.done) { r.plan = d.done.plan; r.watch = d.done.watch; r.ms = performance.now() - t0; r.done = true; w.terminate(); }
    };
    w.postMessage({ job: { ...job, state: data }, code });
  })().catch(give);
  return r;
}
async function saved(k) {
  const r = runs[k]; if (r.done || r.asked) return; r.asked = true;
  const s = await (await fetch(`reports/${jobs[k].saved}.json`)).json();
  if (!r.done) Object.assign(r, { live: false, done: true, calls: s.findings ?? [], total: s.findings?.length, plan: s.upgrades ? s : undefined, watch: s.changed ? s : undefined });
}

/** The pool and the ten tokens that hang from it, one thread each. */
function loom(wide) {
  const W = wide ? 1000 : 400, n = pool.tokens.length, gap = W / n, w = gap - (wide ? 14 : 7), bar = wide ? 92 : 84, drop = wide ? 250 : 220, tall = wide ? 190 : 170;
  const tag = (k, i) => {
    const x = gap * (i + 0.5), name = k.symbol.replace("variableDebt", "debt ");
    return `<g class="token" data-i="${i}"><path class="thread" pathLength="1" d="M${x} ${bar - 10}V${drop + 16}"/><path class="stub" d="M${x} ${bar - 10}v34q${i % 2 ? 12 : -12} 14 ${i % 2 ? 2 : -2} 30"/><g class="tag" style="--r:${(i % 2 ? 1 : -1) * (wide ? 3 + (i % 3) * 2 : 1.5)}deg;transform-origin:${x}px ${drop}px"><path class="tail" d="M${x} ${drop + 16}q${i % 2 ? -10 : 10} -14 ${i % 2 ? -4 : 4} -32"/><rect x="${x - w / 2}" y="${drop}" width="${w}" height="${tall}" rx="${wide ? 10 : 6}"/><circle cx="${x}" cy="${drop + 16}" r="5"/><text transform="translate(${x} ${drop + tall - 14}) rotate(-90)" dominant-baseline="central">${esc(name)}</text></g></g>`;
  };
  return `<svg class="loom" viewBox="0 0 ${W} ${drop + tall + 46}" role="img" aria-label="A lending pool and the ten token contracts that call it"><g class="pool"><rect x="2" y="2" width="${W - 4}" height="${bar - 4}" rx="14"/><text class="big" x="22" y="${wide ? 41 : 36}">Lending pool</text><text class="hash" x="22" y="${wide ? 69 : 62}"></text></g><g class="lostfn" style="transform-origin:${W - 150}px 40px"><rect x="${W - (wide ? 268 : 214)}" y="22" width="${wide ? 246 : 198}" height="42" rx="21"/><text x="${W - (wide ? 145 : 115)}" y="48" text-anchor="middle">get_reserve_indices</text></g>${pool.tokens.map(tag).join("")}</svg>`;
}
const threads = (el, f) => el.querySelectorAll(".token").forEach((g, i) => { const s = f(i); if (g.dataset.s !== s) g.dataset.s = s; });
const side = html => `<div class="side">${html}</div>`;

const scenes = [
  {
    id: "hello", name: "Prova", kind: "", source: "Build Your Bridge, December 2026",
    cap: ["Hi, I'm Caner, and this is Prova, my project for Build Your Bridge.", "It shows you what a contract upgrade will break on Stellar, before you ship it."],
    html: () => `<div class="hello"><h2>Prova</h2><p>See what a Stellar upgrade breaks, before you ship it</p><svg viewBox="0 0 1000 120" preserveAspectRatio="none" aria-hidden="true">${[0, 1, 2, 3, 4, 5, 6, 7].map(i => `<path class="whole" d="M${60 + i * 126} 0V120"/><path class="torn" d="M${60 + i * 126} 0v34q${i % 2 ? 12 : -12} 12 0 26M${60 + i * 126} 120v-26q${i % 2 ? -12 : 12} -12 0 -24"/>`).join("")}</svg></div>`,
    tick(el, t, at) { on(el, "a", t > at[1]); on(el, "b", t > at[1] + 1.6); },
  },
  {
    id: "real", name: "The problem", kind: "", source: "", late: [3, "Compound on Ethereum, 30 August to 7 September 2022"],
    links: [["Compound's report", "https://www.comp.xyz/t/ceth-price-feed-incident-post-mortem/3578"], ["Aave's report", "https://governance.aave.com/t/arfc-aave-v2-interest-rate-curve-recommendations-from-gauntlet-2023-04-21/12846/11"]],
    cap: ["On Stellar, an upgrade replaces a contract's code.", "The stored data stays, and other contracts keep calling it.", "If the new code doesn't fit, people get stuck.", "It happened to Compound on Ethereum in 2022.", "Their new code had been audited three times, and still nobody could withdraw ETH from one market for seven days."],
    html: () => `<div class="weave"><article class="patch mine"><h3 class="left"></h3><p class="ver"></p></article><div class="rows"><div class="row"><svg class="thread" viewBox="0 0 200 60" preserveAspectRatio="none" aria-hidden="true"><path class="whole" d="M0 30C60 38 140 38 200 30"/><path class="torn" d="M0 30C28 30 52 30 66 34S84 50 78 60"/><path class="torn" d="M200 30C172 30 148 30 134 27S118 40 124 54"/></svg><article class="patch dep"><h3 class="right"></h3><p class="by"></p><ul></ul></article></div></div></div>` + side(`<p class="count"></p><p class="again">Aave on Polygon, May 2023: about $110 million stuck</p><p class="small">Neither was an attack, and no funds were lost. The new code did not fit a contract already in use.</p>`),
    tick(el, t, at) {
      if (t > at[3]) begin("saved");
      const told = t > at[3], cut = t > at[2] + 0.9, day = Math.round(part(t, at[4] + 4.2, at[4] + 7) * 7), weave = el.querySelector(".weave"), ul = el.querySelector("ul"), n = el.querySelector(".count");
      on(weave, "found", t > at[1]); on(weave, "torn", cut); on(el.querySelector(".dep"), "cut", cut); on(el, "a", t > at[4] + 1.5);
      put(el.querySelector(".left"), told ? "Price contract" : "Contract"); put(el.querySelector(".ver"), told ? (t > at[4] ? "New code, audited three times" : "New code") : t > 1.4 ? "New code" : "Old code");
      put(el.querySelector(".right"), told ? "Compound's ETH market" : "Stored data and other contracts"); put(el.querySelector(".by"), told ? "Frozen" : cut ? "No longer fits" : "Still the same");
      if (told && !ul.firstChild) ul.innerHTML = `<li><code>underlying()</code> <mark>not there</mark></li>`;
      on(n, "red", cut); put(n, told ? (day ? `Day ${day}: no withdrawals` : "No withdrawals") : cut ? "People get stuck" : t > 1.4 ? "The code changes" : "Everything works");
    },
  },
  {
    id: "saved", name: "Locked out", kind: "live", job: "saved", need: 5, source: "A demo savings contract on testnet with its stored data, run in this browser",
    cap: ["Let me show you how Prova finds this.", "This savings contract gets one new field.", "It compiles, and its tests pass.", "Prova runs the new code on the stored data, and all three savers are locked out.", "The new code can't read their old balances."],
    html: () => `<div class="ledger"><p class="q">What is my balance?</p><table><thead><tr><td></td><th>Old code</th><th>New code</th></tr></thead><tbody></tbody></table></div>` + side(`<p class="count"></p><p class="why"></p><p class="small">The old entries have no <code>tier</code>. A unit test writes new entries, so it never meets one.</p>`),
    tick(el, t, at) {
      const r = begin("saved"), rows = r.calls.filter(c => c.function === "balance"), body = el.querySelector("tbody"), xlm = v => (Number(v) / 1e7).toLocaleString("en-US");
      if (rows.length && r.done && !body.firstChild) body.innerHTML = rows.map(c => { const who = /Saver\((G\w+)\)/.exec(c.why ?? "")?.[1] ?? ""; return `<tr><th scope="row"><code>${esc(who.slice(0, 4))}...${esc(who.slice(-4))}</code></th><td>${xlm(c.before)}</td><td><b>${c.status === "broken" ? "fails" : xlm(c.after)}</b></td></tr>`; }).join("");
      if (t > at[2]) begin("price");
      on(el, "a", t > at[1]); on(el, "b", t > at[3] + 1.6); put(el.querySelector(".q"), t > at[3] ? "What is my balance?" : "Three people saved before the upgrade");
      const n = rows.filter(c => c.status === "broken").length, c = el.querySelector(".count"), bad = t > at[3] + 2.4 && n; on(c, "red", bad); put(c, bad ? `${n} savers locked out` : t > at[2] ? "Unit tests pass" : "Everything works");
      put(el.querySelector(".why"), t > at[1] ? "The new version adds a field: tier" : "");
    },
  },
  {
    id: "silent", name: "Silent errors", kind: "live", job: "price", need: 5, source: "A demo vault on testnet with Reflector's price data, run in this browser",
    cap: ["Some mistakes give no error at all.", "Here the new code reads a price with the wrong decimals.", "It now values 50,000 lumens at 59 billion dollars."],
    html: () => `<div class="money"><p class="q">What are 50,000 XLM worth?</p><div class="row"><span>Old code</span><b class="m0"></b></div><div class="row"><span>New code</span><b class="m1"></b></div></div>` + side(`<p class="count"></p><p class="why"></p><p class="small">No call failed. A test with a made-up price would pass.</p>`),
    tick(el, t, at) {
      const r = begin("price"), x = r.calls.find(c => c.function === "collateral_value"), usd = v => "$" + (Number(v) / 1e7).toLocaleString("en-US", { minimumFractionDigits: 2, maximumFractionDigits: 2 });
      on(el, "a", t > 0.8); on(el, "b", t > at[2] - 0.2); on(el, "c", t > at[2] + 0.4); if (!x) return;
      put(el.querySelector(".m0"), usd(x.before)); put(el.querySelector(".m1"), usd(x.after));
      const c = el.querySelector(".count"); on(c, "red", true); put(c, "7 zeros too many"); put(el.querySelector(".why"), "Reflector sends prices with 14 decimals. The new code reads 7.");
    },
  },
  {
    id: "happened", name: "On mainnet", kind: "recorded", source: "Stellar mainnet, 19 December 2026",
    links: [["The pool and two tokens", tx("public", "0cbddd5f9c9fff1d79fe7e0cb92408f995dc94e7d2d436604b84c8c68c1b296a")], ["The other eight", tx("public", "c72293357b6076fa60fbcf7f9dc3e41d8cb54adb4c7f411cf421f518c0e64512")]],
    cap: ["It also happens on Stellar's main network.", "On December 19, a lending pool lost a function that ten tokens still called.", "Eight of them still needed it for 25 seconds, until the same team upgraded them too.", "Luckily, no transaction triggered the bug."],
    html: w => loom(w) + side(`<p class="clock"></p><p class="count"></p><p class="small">We read every transaction of those 25 seconds. Apart from the two upgrades, none touched these contracts.</p>`),
    tick(el, t, at) {
      begin("watch"); // ready by the time its scene starts
      const up = t > at[1] + 0.3, torn = at[1] + 3.6, s = Math.round(part(t, at[2] + 1.5, at[2] + 5.4) * 25), fixed = s >= 25;
      on(el, "newpool", up); on(el, "nofn", t > at[1] + 2); put(el.querySelector(".hash"), "code " + h8(up ? pool.new : pool.old));
      threads(el, i => { const first = pool.tokens[i].ledger === pool.ledger; return !up ? "on" : first ? "new" : fixed ? "new" : t > torn + i * 0.07 ? "cut" : "on"; });
      put(el.querySelector(".clock"), up ? `05:10:${String(2 + s).padStart(2, "0")} UTC` : "05:09:57 UTC");
      const c = el.querySelector(".count"); put(c, !up ? "Everything works" : fixed ? "All ten work again" : t > torn ? "8 tokens call a missing function" : "The pool changes"); on(c, "red", up && !fixed && t > torn);
    },
  },
  {
    id: "watch", name: "Who broke you", kind: "live", job: "watch", need: 5, source: "One of those tokens on saved mainnet data, run in this browser",
    cap: ["Now say one of those tokens is yours.", "Give Prova its address, and it finds the pool.", "Then it tests the pool's upgrade on your token. Here, two calls fail.", "Prova can check again every six hours."],
    html: () => `<div class="weave"><article class="patch mine"><h3>kUSDC</h3><p>Your token</p></article><div class="rows"><div class="row"><svg class="thread" viewBox="0 0 200 60" preserveAspectRatio="none" aria-hidden="true"><path class="whole" d="M0 30C60 38 140 38 200 30"/><path class="torn" d="M0 30C28 30 52 30 66 34S84 50 78 60"/><path class="torn" d="M200 30C172 30 148 30 134 27S118 40 124 54"/></svg><article class="patch dep"><h3>Pool</h3><p class="by"></p><ul></ul></article></div></div></div>` + side(`<p class="count"></p><p class="again">Every six hours, in your own GitHub</p><p class="small">Prova finds the contracts your calls reach. You do not list them.</p>`),
    tick(el, t, at) {
      const r = begin("watch"), c = r.watch?.changed[0]; if (t > at[1]) begin("plan");
      const found = t > at[1] + 1.8, cut = t > at[2] + 3.1 && c, weave = el.querySelector(".weave"); on(weave, "found", found); on(weave, "torn", cut); on(el.querySelector(".dep"), "cut", cut); on(el, "a", t > at[3]);
      put(el.querySelector(".by"), t > at[2] ? "Upgraded 19 December, 05:10 UTC" : "Your token calls it");
      const ul = el.querySelector("ul"); if (cut && !ul.firstChild) ul.innerHTML = c.findings.filter(f => f.status === "broken").map(f => `<li><code>${esc(f.function)}</code> <mark>breaks</mark></li>`).join("");
      const n = el.querySelector(".count"); on(n, "red", cut); put(n, cut ? "Somebody else's upgrade broke 2 calls of yours" : found ? "It depends on the pool" : "Looking for what it depends on");
    },
  },
  {
    id: "plan", name: "Plan", kind: "live", job: "plan", need: 3, source: "The same pool and tokens, every state on the way, run in this browser",
    cap: ["Sometimes no order is safe, and several contracts have to change together."],
    html: () => `<div class="planbox"></div>` + side(`<p class="count red">One at a time, calls break</p><p class="count good">Together, everything holds</p><p class="small legend"><i></i> a call that works <i class="x"></i> a call that breaks</p>`),
    tick(el, t, at) {
      const r = begin("plan"), b = el.querySelector(".planbox"); if (!r.plan) return; if (!b.firstChild) b.innerHTML = seam(r.plan);
      const rows = b.querySelectorAll("tbody tr"), k = t > 3 ? rows.length : Math.ceil(part(t, 0.1, 2.2) * (rows.length - 1)); rows.forEach((x, i) => on(x, "wait", i >= k));
      on(el, "a", t > 1.2); on(el, "b", t > 3.1);
    },
  },
  {
    id: "gate", name: "Gate", kind: "recorded", source: "Stellar testnet, 20 December 2026", links: [["The Gate", `https://stellar.expert/explorer/testnet/contract/${run.gate}`]],
    cap: ["For that, I wrote a Soroban contract called the Gate.", "A reviewer repeats the test in their own browser and approves with a passkey.", "Then both contracts are upgraded in one transaction.", "If the code has changed since the review, the Gate blocks the upgrade."],
    html: () => receipt() + side(`<p class="count good now"></p><p class="small">Passkey Kit holds the reviewer's wallet. A virtual fingerprint reader signed this recording. You can do it with your own finger.</p>`),
    tick(el, t, at) { el.querySelectorAll(".receipt li").forEach((x, i) => on(x, "in", t > [0.3, 1.6, at[1], at[1] + 2.8, at[2]][i])); on(el.querySelector(".codes2"), "now", t > at[2] + 0.6); on(el.querySelector(".alone"), "in", t > 1 && t < at[2]); on(el.querySelector(".refused"), "in", t > at[3] + 0.6); if (t > at[2] + 1) check(el.querySelector(".side .now")); },
  },
  {
    id: "stack", name: "On Stellar's tools", kind: "", source: "What Prova runs on",
    cap: ["Prova runs the real Soroban engine in your browser, on live data from Stellar RPC.", "Approvals use Passkey Kit, and the price test uses Reflector."],
    html: () => `<ul class="stack"><li><b>Soroban host</b><span>The real engine, compiled for your browser</span></li><li><b>Stellar RPC</b><span>Live code, stored data and transactions</span></li><li><b>Passkey Kit</b><span>Approve with a fingerprint</span></li><li><b>Reflector</b><span>Real prices inside the test</span></li></ul>`,
    tick(el, t, at) { el.querySelectorAll(".stack li").forEach((x, i) => on(x, "in", t > [0.5, 4, at[1], at[1] + 1.9][i])); },
  },
  {
    id: "yours", name: "Yours", kind: "", source: "",
    cap: ["The Gate is on the test network and hasn't been audited yet.", "The rest already works with mainnet contracts.", "Paste your contract's address and try it.", "Thanks for watching."],
    html: () => `<div class="last"><h2>Know what an upgrade breaks, yours or somebody else's</h2><ul><li>Try your upgrade on the data already on the ledger. In your browser, no wallet.</li><li>Find out when somebody else's upgrade breaks you.</li><li>Ship several contracts in one transaction, exactly as reviewed.</li></ul><p><a class="btn" href="index.html#top">Rehearse your contract</a> <a class="btn small" href="watch.html">Check what you depend on</a> <a class="more" href="https://github.com/Caneryy/prova">Source on GitHub</a></p></div>`,
    tick() {},
  },
];
/** Asks testnet whether the two contracts from the recording still run the approved code. */
async function check(el) {
  if (el.asked) return; el.asked = true;
  try {
    const r = await fetch("https://soroban-testnet.stellar.org", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "getLedgerEntries", params: { keys: run.keys } }) }).then(x => x.json());
    const hex = r.result.entries.map(e => [...atob(e.xdr)].map(c => c.charCodeAt(0).toString(16).padStart(2, "0")).join(""));
    if (hex.length === 2 && [demo.hash.pool2, demo.hash.token2].every(h => hex.some(x => x.includes(h)))) put(el, "Live: both contracts run the approved code right now");
  } catch { /* The recording stands without it. */ }
}

// Without a voice track, a sentence stays as long as it takes to read.
const read = s => 0.9 + s.length / 18;
let from = 0;
scenes.forEach((s, i) => {
  const own = s.cap.map(read), len = voice.starts ? (voice.starts[i + 1] ?? voice.length) - voice.starts[i] : own.reduce((a, b) => a + b, 0.8);
  const all = own.reduce((a, b) => a + b, 0); let at = 0; s.at = from; s.len = len; s.lines = voice.lines?.[i].map(x => x - voice.starts[i]) ?? own.map(x => ((at += (x / all) * (len - 0.4)), at - (x / all) * (len - 0.4))); from += len;
});
const length = from;

export function mount(root, { full = false } = {}) {
  root.classList.add("player"); on(root, "full", full);
  root.innerHTML = `<div class="top"><span class="kind"></span><span class="source"></span><span class="links"></span></div><div class="screen"></div><p class="cap" aria-live="off"></p><div class="keys"><button type="button" class="btn small toggle">Pause</button>${voice.file ? `<button type="button" class="btn small sound">Sound on</button>` : ""}<div class="parts">${scenes.map((s, i) => `<button type="button" data-i="${i}" style="flex-grow:${s.len}"><i><b></b></i><span>${s.name}</span></button>`).join("")}</div></div>`;
  const $ = s => root.querySelector(s), screen = $(".screen"), audio = voice.file ? new Audio(voice.file) : null;
  let t = 0, playing = false, last = 0, at = -1, held = 0, visible = full, stopped = calm, wide = null;
  const enter = i => {
    const s = scenes[(at = i)]; screen.innerHTML = s.html(wide); screen.className = "screen s-" + s.id;
    $(".links").innerHTML = (s.links ?? []).map(([n, u]) => `<a href="${u}">${n}</a>`).join("");
    root.querySelectorAll(".parts button").forEach((b, n) => (n === i ? b.setAttribute("aria-current", "step") : b.removeAttribute("aria-current")));
  };
  const draw = () => {
    let i = scenes.length - 1; while (i && t < scenes[i].at) i--; if (i !== at) enter(i);
    const s = scenes[i], local = t - s.at, r = s.job && runs[s.job]; s.tick(screen, local, s.lines);
    const k = s.kind === "live" && r && !r.live ? "saved" : s.kind; $(".kind").dataset.k = k; put($(".kind"), { live: "Live", recorded: "Recorded", saved: "Saved result" }[k] ?? ""); put($(".source"), s.late && local > s.lines[s.late[0]] ? s.late[1] : s.source);
    let l = s.lines.length - 1; while (l && local < s.lines[l]) l--; put($(".cap"), s.cap[l]);
    root.querySelectorAll(".parts b").forEach((b, n) => (b.style.width = part(t, scenes[n].at, scenes[n].at + scenes[n].len) * 100 + "%"));
    put($(".toggle"), t >= length ? "Watch again" : playing ? "Pause" : t ? "Play" : "Play the demo");
  };
  const frame = now => {
    requestAnimationFrame(frame); const d = Math.min(0.1, (now - last) / 1000); last = now;
    const w = root.clientWidth > 760; if (w !== wide) { wide = w; at = -1; draw(); }
    if (!playing) return;
    const s = scenes[at], r = s.job && runs[s.job];
    if (r && !r.done && t - s.at > s.need) { if ((held += d) > 8) { held = 0; saved(s.job); } audio?.pause(); return draw(); } // waiting for the engine
    held = 0;
    if (audio && !audio.muted) { if (audio.paused && !audio.ended) { audio.currentTime = t; audio.play().catch(() => { audio.muted = true; sound(); }); } t = Math.max(t, audio.currentTime); if (audio.ended) t = length; } else t += d;
    if (t >= length) { t = length; playing = false; stopped = true; audio?.pause(); }
    draw();
  };
  const go = yes => { playing = yes; if (!yes) audio?.pause(); draw(); };
  const seek = x => { t = x; if (audio) audio.currentTime = x; at = -1; stopped = false; go(true); };
  const sound = () => put($(".sound"), audio.muted ? "Sound on" : "Sound off");
  $(".toggle").onclick = () => { if (t >= length) return seek(0); stopped = playing; go(!playing); };
  if (audio) { audio.muted = true; audio.preload = "none"; $(".sound").onclick = () => { audio.muted = !audio.muted; audio.pause(); if (!audio.muted) { audio.currentTime = t; audio.play(); if (!playing && t < length) { stopped = false; go(true); } } sound(); }; }
  $(".parts").onclick = e => { const b = e.target.closest("[data-i]"); if (b) seek(scenes[+b.dataset.i].at + 0.01); };
  for (const u of ["engine/prova.wasm", "examples/savings.json", "examples/mainnet-pool.json"]) fetch(u, { priority: "low" }).catch(() => {});
  wide = root.clientWidth > 760; draw();
  if (full) go(!calm); else new IntersectionObserver(([e]) => { visible = e.intersectionRatio > 0.45; if (visible && !stopped && !playing && t < length) go(true); else if (!visible && playing) go(false); }, { threshold: [0, 0.45, 0.6] }).observe(root);
  requestAnimationFrame(x => { last = x; frame(x); });
  return { seek, length, scenes, get time() { return t; }, get playing() { return playing; } };
}
