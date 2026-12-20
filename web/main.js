import "./style.css";
import "./weave.css";
import { Fitting, TONES } from "./cloth.js";
import week from "../site/data/week.json";
import pool from "../site/data/pool.json";
import { start, t } from "./i18n.js";
import { mount } from "./player.js";
import { receipt } from "./receipt.js";

start();

const $ = id => document.getElementById(id), all = s => [...document.querySelectorAll(s)];
const esc = s => String(s ?? "").replace(/[&<>"']/g, c => "&#" + c.charCodeAt(0) + ";");
const short = s => s.replace(/\b([CG][A-Z2-7]{4})[A-Z2-7]{47}([A-Z2-7]{4})\b/g, "$1...$2");
const cut = (s, n) => (s.length > n ? s.slice(0, n) + "..." : s);
const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;

const savers = ["GATT3QH4FSAQXI4SRB5LJTNECCGZLSAVPV7CWFMSL237ZJLR4T4KKZYZ", "GBY2JZTVMN3FNXC77F2544PFM65OOGOTXPDJ5YBENLXS5CMXC4ILUHEX", "GBHP4NTM7C3IW4WHWX72I4BU6LL3HQLBQED4VDN55T6ZQ67ONAJLLOLW"].map(a => "balance:" + a);
const demo = { id: "CA746VPEN3WF24DI7A4CFSCAGWDG4CTRSNMGCJJWOVL5GUEXL4WQQYLI", network: "testnet", call: savers, state: "savings" };
const examples = {
  field: { job: { ...demo, title: "Adding one field to a savings contract" }, wasm: "savings_v2", report: "new-field", cloth: "Adds a tier field",
    note: "The new version gives each saver a tier. Its unit test passes. Savers already stored on testnet have none." },
  rename: { job: { ...demo, title: "Renaming a storage key" }, wasm: "savings_v2_renamed", report: "renamed-key", cloth: "Saver is now Member",
    note: "The storage key is now Member instead of Saver. Nothing fails, and every balance reads as zero." },
  door: { job: { ...demo, title: "Giving upgrades their own role" }, wasm: "savings_v2_roles", report: "open-door", cloth: "Adds an upgrader role",
    note: "The new version lets a separate upgrader sign. Contracts already on the ledger have no upgrader, so it asks nobody." },
  safe: { job: { ...demo, title: "The same change, with old savers converted" }, wasm: "savings_v2_fixed", report: "new-field-fixed", cloth: "Converts old savers",
    note: "Same new field, but savers stored by the old version are converted when they are first read." },
  price: { job: { id: "CCULPXUJ74ULOOM6WCKQCDHY5DPYOCGGMIWOXMK2ALE2PKYNL5A2UFZP", network: "testnet", state: "vault", replay: 0, title: "Reading a Reflector price with the wrong decimals" }, wasm: "vault_v2", report: "price", cloth: "Adds a loan limit",
    note: "A demo vault on testnet, priced by Reflector's live feed. The new version reads 7 decimals where Reflector sends 14." },
  pool: { job: { id: pool.id, network: "mainnet", state: "mainnet-pool", title: "A lending pool and its ten tokens, 19 December 2026", replay: 0, baseline: pool.old, hash: pool.new,
      dependent: pool.tokens.map(t => t.id), assume: pool.tokens.map(t => `${t.id}=${t.old}`) }, report: "mainnet-pool", cloth: "Pool of 19 December",
    note: "The pool itself holds. All ten tokens still call a function it dropped." },
};

let now = "field", worker, calls = [], groups = [], code = null, page = null, cloth;
const words = { broken: "breaks", lost: "loses data", opened: "loses its signature check", changed: "answers differently", same: "holds", fixed: "works again", inconclusive: "already fails today" };

try { cloth = new Fitting($("scene"), $("stage"), { calm, pick: i => show(i) }); window.prova = cloth; } catch (e) { console.error("No WebGL, so the cloth is not drawn.", e); }

// A busy rehearsal would be a blur of threads, so past 48 calls each thread stands for one contract's calls with the same result.
const key = (c, total) => (total > 48 ? c.contract + c.status : groups.length);
function add(c, total) {
  calls.push(c); const k = key(c, total), g = groups.find(g => g.k === k);
  if (g) return void g.n++;
  groups.push({ ...c, k, n: 1 }); cloth?.sew(c.status);
}
const clear = room => { calls = []; groups = []; ticks(); show(-1); cloth?.ready(room); };
function ticks() {
  $("ticks").innerHTML = groups.map((c, i) => `<button type="button" class="${esc(c.status)}" data-i="${i}" aria-label="${esc(c.function)} ${words[c.status]}"></button>`).join("");
}
function show(i) {
  const c = groups[i]; if (cloth) cloth.on = c ? i : -1;
  all("#ticks button").forEach((b, n) => b.classList.toggle("on", n === i));
  if (!c) return void ($("call").innerHTML = "");
  const args = c.args.length ? "(" + c.args.map(a => cut(short(a), 40)).join(", ") + ")" : "", token = pool.tokens.find(t => t.id === c.contract);
  const tone = c.status === "broken" ? "" : ["lost", "changed", "opened"].includes(c.status) ? "amber" : "ok";
  const after = c.status === "broken" ? "fails" : cut(short(c.after), 70), before = cut(short(c.before), 70);
  $("call").innerHTML = `<h3>${token ? esc(token.symbol) + "." : ""}${esc(c.function + args)}</h3><div class="vs ${tone}"><s>${esc(before)}</s>${c.status === "same" ? "<b>holds</b>" : c.status === "inconclusive" ? "<b>already fails today</b>" : `<span>becomes</span><b>${esc(after)}</b>`}</div>${c.why ? `<p>${esc(cut(short(c.why), 190))}</p>` : ""}${c.n > 1 ? `<p>One of ${c.n} calls to this contract that ${c.status === "same" ? "hold" : c.status === "inconclusive" ? "already fail today" : "break"}.</p>` : ""}`;
}
function say(text, tone = "", note = "", save = "") { $("verdict").innerHTML = text ? `<span>${esc(text)}</span>` : ""; $("verdict").className = tone; $("note").textContent = note; $("save").innerHTML = save; }
function finish(v, how, href) {
  const b = groups.findIndex(c => c.status === "broken"), l = groups.findIndex(c => c.status === "lost" || c.status === "opened" || (c.status === "changed" && c.why?.startsWith("The answer has")));
  say(v.verdict, v.failed ? (b < 0 && l >= 0 ? "warn" : "bad") : "", [examples[now]?.note, how].filter(Boolean).join(" "), `<a href="${href}" ${href.startsWith("blob:") ? 'target="_blank"' : ""}>Open the full report</a>`);
  ticks(); show(Math.max(b, l, 0)); cloth?.release();
}
function stop() { worker?.terminate(); worker = null; $("go").textContent = "Run the rehearsal"; }
const dress = (id, name) => cloth?.label(t(now === "pool" || now === "week" ? "Code before" : "Code running now"), id ? short(id) : t("Your contract"), t(name), t(now === "own" ? "your .wasm" : "new code"));

let turn = 0;
async function pick(name, custom) {
  const me = ++turn; stop(); now = name; code = null;
  all(".pick [data-x]").forEach(b => b.setAttribute("aria-pressed", b.dataset.x === (custom ? "own" : name)));
  const own = name === "own", x = custom ?? examples[name]; examples.week = custom;
  $("addr").readOnly = !own; $("net").disabled = !own; $("lastbox").hidden = $("keepbox").hidden = !own; $("file").disabled = !own; $("last").checked = false; $("drop").hidden = false; $("drop").classList.toggle("fixed", !own);
  $("oldname").textContent = own || x.wasm ? "Code running now" : "Contract, with the code it ran before"; $("addr").value = own ? "" : x.job.id; $("net").value = own ? "mainnet" : x.job.network;
  $("fname").textContent = own ? "Choose a .wasm file" : x.wasm ? x.wasm + ".wasm" : "Code of " + (custom ? x.day : "19 December");
  clear(0); dress(own ? "" : x.job.id, own ? "Your new code" : x.cloth);
  if (own) { say("", "", "Paste a contract address and add the code you want to ship. The file stays on your machine."); return; }
  if (custom) return run(false);
  say("");
  try {
    const r = await (await fetch(`reports/${x.report}.json`)).json();
    if (me !== turn || worker) return;
    const all = r.findings, gap = Math.min(90, 1300 / all.length);
    if (cloth && !calm) await new Promise(r => setTimeout(r, 700));
    for (const f of all) { if (me !== turn || worker) return; const n = groups.length; add(f, all.length); if (cloth && !calm && groups.length > n) await new Promise(r => setTimeout(r, gap)); }
    if (me === turn && !worker) finish(r.summary, "", `reports/${x.report}.html`);
  } catch { if (me === turn) say("The saved result did not load", "bad", "Run the rehearsal to see it live."); }
}

async function run(offline) {
  turn++;
  const x = examples[now], job = x ? { ...x.job } : { id: $("addr").value.trim(), network: $("net").value, last: $("last").checked, keep: $("keep").value.split(",").map(s => s.trim()).filter(Boolean) };
  if (!x && !/^C[A-Z2-7]{55}$/.test(job.id)) { say("", "", "Paste a contract address first. It starts with C and has 56 characters."); return $("addr").focus(); }
  if (!x && !job.last && !code) { say("", "", "Add the .wasm file you want to ship, or tick “Use its last upgrade”."); return $("file").focus(); }
  stop(); clear(0); dress(job.id, x ? x.cloth : job.last ? "Its last upgrade" : cut($("fname").textContent, 24)); $("go").textContent = "Stop"; say("Fitting", "", "Starting the engine in your browser");
  const t0 = performance.now(), me = (worker = new Worker("engine/worker.js"));
  const fail = e => {
    if (worker !== me) return;
    stop(); if (x?.job.state && !offline) return run(true);
    clear(0); say("Prova could not finish", "bad", e.slice(0, 260) + (/[.!?]$/.test(e) ? "" : "."));
  };
  me.onerror = e => fail(e.message || "The engine did not load");
  me.onmessage = ({ data: d }) => {
    if (worker !== me) return;
    if (d.error) return fail(d.error);
    if (d.stage) $("note").textContent = d.stage + ".";
    if (d.call) { if (cloth && !calls.length && d.total <= 48) cloth.room = d.total; add({ ...d.call, why: d.why }, d.total); ticks(); $("note").textContent = `${d.n} of ${d.total} calls compared. ${d.call.function} ${words[d.call.status]}.`; }
    if (d.done) {
      stop(); URL.revokeObjectURL(page); page = URL.createObjectURL(new Blob([d.done.html], { type: "text/html" }));
      finish(d.done, offline ? "The network did not answer, so this ran on a saved copy of the data." : `Run just now in your browser on ${job.network} ledger ${d.done.ledger}, in ${Math.round((performance.now() - t0) / 1000)} seconds.`, page);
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
  if (b[0] || b[1] !== 97 || b[2] !== 115 || b[3] !== 109) { code = null; $("fname").textContent = "Choose a .wasm file"; return say("", "", `${f.name} is not a WASM file.`); }
  code = b; $("fname").textContent = f.name; dress($("addr").value.trim(), cut(f.name, 24)); say("", "", "Ready. Run the rehearsal.");
}
document.addEventListener("click", e => { const b = e.target.closest("[data-x]"); if (b) { if (!b.closest(".pick")) $("top").scrollIntoView(); pick(b.dataset.x); } });
$("bench").onsubmit = e => { e.preventDefault(); if (worker) { stop(); say("Stopped"); } else run(false); };
$("file").onchange = e => load(e.target.files[0]); $("last").onchange = e => ($("drop").hidden = e.target.checked);
$("drop").ondragover = e => { e.preventDefault(); if (now === "own") $("drop").classList.add("over"); }; $("drop").ondragleave = () => $("drop").classList.remove("over");
$("drop").ondrop = e => { e.preventDefault(); $("drop").classList.remove("over"); if (now === "own") load(e.dataTransfer.files[0]); };
const at = e => { const b = e.target.closest?.("#ticks button"); if (b) show(+b.dataset.i); }; for (const n of ["click", "focusin", "mouseover"]) $("ticks").addEventListener(n, at);
for (const a of all('a[href="#bench"]')) a.addEventListener("click", e => { e.preventDefault(); $("top").scrollIntoView(); pick("own"); $("addr").focus({ preventScroll: true }); });
{ const heads = [...document.querySelectorAll("#versus thead th")]; const name = () => document.querySelectorAll("#versus tbody tr").forEach(r => [...r.querySelectorAll("td")].forEach((d, i) => (d.dataset.c = heads[i].textContent))); name(); for (const h of heads) new MutationObserver(name).observe(h, { childList: true, characterData: true, subtree: true }); }
$("receipt").innerHTML = receipt(true); window.demo = mount($("demo"));
const bar = () => document.querySelector("nav").classList.toggle("on", scrollY > 40); addEventListener("scroll", bar, { passive: true }); bar();

// The struct that people edit, against one that is already stored.
const fields = { balance: true, since: true, tier: false };
function fit() {
  const want = Object.keys(fields).filter(f => fields[f]), missing = want.filter(f => f === "tier"), extra = ["balance", "since"].filter(f => !fields[f]);
  document.querySelector(".slots").innerHTML = want.map(f => `<div class="${f === "tier" ? "gap" : ""}">${f === "tier" ? "Nothing stored for tier" : ""}</div>`).join("");
  all(".record [data-f]").forEach(d => d.classList.toggle("extra", !fields[d.dataset.f]));
  const wrong = missing.length + extra.length; $("fit").classList.toggle("misfit", !!wrong);
  const why = [missing.length && "has no tier", extra.length && `still has ${extra.join(" and ")}`].filter(Boolean).join(", ");
  $("fitsay").textContent = wrong ? `Cannot be read: it ${why}` : "Reads fine"; $("fitsay").className = wrong ? "bad" : "ok";
}
$("fit").addEventListener("click", e => { const b = e.target.closest(".code button"); if (!b) return; fields[b.dataset.f] = !fields[b.dataset.f]; b.setAttribute("aria-pressed", fields[b.dataset.f]); fit(); });
fit(); new IntersectionObserver(([e], o) => { if (e.isIntersecting) { o.disconnect(); setTimeout(() => { if (!fields.tier) $("fit").querySelector('button[data-f="tier"]').click(); }, 900); } }, { threshold: 0.6 }).observe($("fit"));

function look() {
  const k = $("key").value, hit = k === "Saver"; $("asked").querySelector("b").textContent = k || "?"; $("asked").classList.toggle("hit", hit); $("asked").querySelector("em").textContent = hit ? "650000000" : "nothing there";
  $("wire").style.strokeDasharray = hit ? "none" : "2 12"; $("zero").textContent = hit ? "650000000" : "0"; $("zero").classList.toggle("gone", !hit); $("alarm").textContent = hit ? "The names match, so the balance is found." : "No error, no alert. Type Saver to find the money again.";
}
$("key").oninput = look; look();

// Ten tokens against the pool, ledger by ledger.
const first = pool.ledger - 2, secs = [-10, -5, 0, 5, 10, 15, 20, 25];
$("grid").innerHTML = `<span class="h"></span>` + secs.map((_, i) => `<span class="h" data-l="${i}">${String(first + i).slice(-4)}</span>`).join("") + pool.tokens.map(t => `<span>${esc(t.symbol.replace("variableDebt", "debt "))}</span>` + secs.map((_, i) => { const l = first + i; return `<span class="s ${l < pool.ledger ? "" : l < t.ledger ? "torn" : "new"}" data-l="${i}"></span>`; }).join("")).join("");
function ledger(i) {
  $("led").value = i; all("#grid [data-l]").forEach(s => { s.classList.toggle("seen", +s.dataset.l <= i); s.classList.toggle("now", +s.dataset.l === i); });
  const l = first + i, torn = l < pool.ledger ? 0 : pool.tokens.filter(t => t.ledger > l).length;
  $("clock").textContent = `Ledger ${l}: ${l < pool.ledger ? "everything on old code" : torn ? `${torn} tokens call a missing function` : "all ten work again"}`;
}
let reel; const playback = () => { clearInterval(reel); let i = 0; ledger(0); reel = setInterval(() => (++i > 7 ? clearInterval(reel) : ledger(i)), 650); };
$("led").oninput = e => { clearInterval(reel); ledger(+e.target.value); }; $("play").onclick = playback; ledger(3);
if (!calm) new IntersectionObserver(([e], o) => { if (e.isIntersecting) { o.disconnect(); playback(); } }, { threshold: 0.5 }).observe($("grid"));

// One swatch per contract upgraded that week.
const kind = u => (u.broken || u.lost ? "broken" : u.changed ? "changed" : u.calls && u.calls > u.inconclusive ? "" : "none");
const days = Map.groupBy ? Map.groupBy(week, u => u.at.slice(0, 10)) : week.reduce((m, u) => m.set(u.at.slice(0, 10), [...(m.get(u.at.slice(0, 10)) ?? []), u]), new Map());
const total = week.reduce((n, u) => n + (u.calls || 0), 0), broke = week.filter(u => kind(u) === "broken").length;
$("weeksay").innerHTML = `<p>${week.length} contracts moved to different code between 14 December 2026 and the early morning of the 19th. We rehearsed each one alone, ${total} calls in all. None broke, and ${week.reduce((n, u) => n + u.inconclusive, 0)} could not be compared. The pool above was upgraded 45 seconds after this list ends. It is not in it, and its trouble only shows when its tokens are rehearsed with it.</p><p>We also compared who has to sign. We could compare 408 functions that ask for a signature, in 77 of these contracts. All of them still ask after the upgrade.<br><span class="aside">These runs used calls without arguments, on the data of 20 December.</span></p>`;
$("days").innerHTML = [...days].map(([d, us]) => `<div class="day"><div>${us.map(u => `<button type="button" class="${kind(u)}" data-u="${week.indexOf(u)}" aria-label="Contract ${esc(short(u.id))}, upgraded ${d}"></button>`).join("")}</div><span>${+d.slice(8)} December</span></div>`).join("");
let chosen;
function swatch(i) {
  const u = week[i], k = kind(u); chosen = i; all(".day button").forEach(b => b.classList.toggle("on", +b.dataset.u === i));
  $("swatch").innerHTML = `<code>${esc(short(u.id))}</code>, upgraded ${u.at.slice(11, 16)} UTC. ${{ broken: "Calls broke", changed: `${u.changed} of ${u.calls} answers changed, none broke`, none: "No call could be compared", "": u.same === 1 ? "Its one call gave the same answer" : `${u.same} calls gave the same answer` }[k]}. <a href="https://stellar.expert/explorer/public/tx/${esc(u.tx)}">See the upgrade</a> <button type="button" class="btn small" id="again">Rehearse it now</button>`;
}
$("days").addEventListener("mouseover", e => e.target.dataset.u && swatch(+e.target.dataset.u)); $("days").addEventListener("focusin", e => e.target.dataset.u && swatch(+e.target.dataset.u)); $("days").addEventListener("click", e => e.target.dataset.u && swatch(+e.target.dataset.u));
$("swatch").addEventListener("click", e => {
  if (e.target.id !== "again") return; const u = week[chosen], day = `${+u.at.slice(8, 10)} December`; $("top").scrollIntoView();
  pick("week", { day, cloth: "Code of " + day, note: "", job: { id: u.id, network: "mainnet", baseline: u.old, hash: u.new, replay: 0, title: `The upgrade of ${u.at}` } });
});
$("copy").onclick = async () => { try { await navigator.clipboard.writeText("npx https://prova-two-rho.vercel.app/prova-cli.tgz --help"); $("copy").textContent = "Copied"; } catch { $("copy").textContent = "npx https://prova-two-rho.vercel.app/prova-cli.tgz --help"; } };
(document.fonts?.ready ?? Promise.resolve()).then(() => cloth && cloth.label(...cloth.words)); Promise.all(['600 60px "Funnel Display Variable"', '500 40px "Spline Sans Mono Variable"'].map(f => document.fonts.load(f))).then(() => cloth?.label(...cloth.words)).catch(() => {});
// Left alone, the page goes on to the version that holds.
let touched = false; for (const e of ["pointerdown", "keydown"]) addEventListener(e, () => (touched = true), { once: true });
pick("field").then(() => setTimeout(() => { if (!touched && !worker && now === "field" && scrollY < 200) pick("safe"); }, 7000));
