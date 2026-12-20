import "./style.css";
import "./gate.css";
import "./watch.css";
import { esc, isC, name, names, short } from "./seam.js";
import pool from "../site/data/pool.json";
import demo from "../site/data/gate.json";
import { start } from "./i18n.js";

start();
const $ = id => document.getElementById(id), all = s => [...document.querySelectorAll(s)];
const day = t => { const d = new Date(t); return isNaN(d) ? "" : d.toLocaleDateString("en-GB", { day: "numeric", month: "long", timeZone: "UTC" }) + ", " + d.toISOString().slice(11, 16) + " UTC"; };
names.set(demo.gate, "Prova Gate");
const samples = {
  then: { id: pool.tokens[0].id, net: "mainnet", saved: true, how: "This is what its owner would have seen at 05:10:02 UTC, from saved mainnet data. Their own upgrade came 25 seconds later." },
  now: { id: pool.tokens[0].id, net: "mainnet" },
  waiting: { id: demo.open.token, net: "testnet" },
};
let turn = 0, worker = null;
const say = (text, cls = "") => ($("answer").innerHTML = `<p class="note ${cls}">${esc(text)}</p>`);

function engine(job, stage) {
  worker?.terminate(); const w = (worker = new Worker("engine/worker.js"));
  return new Promise((ok, no) => {
    w.onerror = e => no(Error(e.message || "The engine did not load"));
    w.onmessage = ({ data: d }) => { if (d.error) no(Error(d.error)); if (d.stage) stage(d.stage); if (d.done) ok(d.done); };
    w.postMessage({ job });
  }).finally(() => w.terminate());
}

const thread = state => `<svg class="thread ${state}" viewBox="0 0 200 60" preserveAspectRatio="none" aria-hidden="true">${state === "cut" ? `<path d="M0 30C28 30 52 30 66 34S84 50 78 60"/><path d="M200 30C172 30 148 30 134 27S118 40 124 54"/>` : `<path d="M0 30C60 38 140 38 200 30"/>`}</svg>`;

function draw(r, how) {
  const bad = r.exit === 1, hurt = f => f.filter(x => x.bad), by = id => r.changed.filter(c => c.contract === id), wait = id => r.waiting.filter(w => w.contract === id);
  $("answer").innerHTML = `<h2 class="answer ${bad ? "bad" : ""}"><span class="${bad || r.exit === 2 ? "" : "holds"}">${esc(r.verdict)}</span></h2><p>${esc(how)}</p>`;
  const rows = r.dependencies.map(d => {
    const cs = by(d.contract), ws = wait(d.contract), cut = [...cs.flatMap(c => (c.still ? hurt(c.findings) : [])), ...ws.flatMap(w => hurt(w.findings))];
    const state = cut.length ? "cut" : cs.length || ws.length ? "new" : "on";
    const what = [
      ...cs.map(c => `<p><b>Upgraded ${esc(day(c.at))}</b></p>${c.gap ? `<p>Not tested: ${esc(c.gap)}</p>` : hurt(c.findings).length ? `<ul>${hurt(c.findings).map(f => `<li><code>${esc(f.function)}</code> <mark>breaks</mark></li>`).join("")}</ul><p>${esc(short(hurt(c.findings)[0].why ?? ""))}</p>${c.still ? "" : "<p>It works again today.</p>"}` : "<p>No break found in your calls.</p>"}`),
      ...ws.map(w => `<p><b>An upgrade is waiting</b></p><p>${w.approvals} of ${w.needed} approvals.</p><p>${w.gap ? esc(w.gap) : hurt(w.findings).length ? "It would break you." : "No break found in your calls."}</p><p><a href="gate.html?gate=${esc(w.gate)}&proposal=${w.number}">Open the proposal</a></p>`),
    ];
    if (!what.length) what.push(d.fixed ? "<p>Built into Stellar. Nobody can upgrade it.</p>" : "<p>No upgrade in the last week.</p>");
    return { state, html: `<div class="row">${thread(d.fixed ? "fixed" : state)}<article class="patch ${d.fixed ? "fixed" : state}"><h3>${esc(name(d.contract))}</h3><p class="by">${d.reached_by.length ? `Used by ${d.reached_by.slice(0, 3).map(f => `<code>${esc(f)}</code>`).join(", ")}${d.reached_by.length > 3 ? ` and ${d.reached_by.length - 3} more` : ""}` : "You store its address"}</p>${what.join("")}</article></div>` };
  });
  const order = { cut: 0, new: 1, on: 2 }; rows.sort((a, b) => order[a.state] - order[b.state]);
  $("web").innerHTML = `<div class="weave"><article class="patch mine"><h3>${esc(name(r.contract))}</h3><p>${r.contract === pool.tokens[0].id ? "A lending token on mainnet" : "Your contract"}</p><p>${r.tried} calls tried</p></article><div class="rows">${rows.map(x => x.html).join("") || `<p class="note">Prova saw it call nobody.</p>`}</div></div>`;
  $("more").innerHTML = `<p class="aside">Ledger ${r.ledger} on ${esc(r.network)}.</p>${r.untested.length ? `<details><summary>${r.untested.length === 1 ? "1 function was" : r.untested.length + " functions were"} not tested</summary><p><code>${r.untested.map(esc).join(", ")}</code></p><p>They need arguments that Prova did not find in recent traffic. The command takes your own with <code>--call</code>.</p></details>` : ""}`;
}

async function check(id, net, how = "") {
  const me = ++turn; $("web").innerHTML = $("more").innerHTML = ""; say("Starting the engine in your browser."); yml(id, net);
  const t = performance.now();
  try {
    const d = await engine({ kind: "watch", id, network: net }, s => me === turn && say(s + "."));
    if (me === turn) draw({ ...d.watch, exit: d.exit }, how || `Checked just now in your browser, in ${Math.round((performance.now() - t) / 1000)} seconds.`);
  } catch (x) { if (me === turn) say(x.message, "err"); }
}
async function pick(k) {
  const s = samples[k]; all("[data-w]").forEach(b => b.setAttribute("aria-pressed", b.dataset.w === k)); $("id").value = s.id; $("net").value = s.net;
  if (!s.saved) return check(s.id, s.net);
  const me = ++turn; worker?.terminate(); yml(s.id, s.net);
  try { const r = await (await fetch("reports/watch.json")).json(); if (me === turn) draw(r, s.how); } catch { if (me === turn) say("The saved result did not load. Check it now to see it live."); }
}
all("[data-w]").forEach(b => (b.onclick = () => pick(b.dataset.w)));
$("form").onsubmit = e => {
  e.preventDefault(); const id = $("id").value.trim(), net = $("net").value; all("[data-w]").forEach(b => b.setAttribute("aria-pressed", false));
  if (!isC(id)) { turn++; worker?.terminate(); $("web").innerHTML = $("more").innerHTML = ""; return say("Paste a contract address. It starts with C and has 56 characters."); }
  history.replaceState(null, "", `?id=${id}&network=${net}`); check(id, net);
};

function yml(id, net) {
  $("yml").textContent = `name: Prova watch
on:
  schedule: [{ cron: "23 */6 * * *" }]
  workflow_dispatch:
permissions: {}
jobs:
  watch:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/setup-node@v5
        with: { node-version: 24 }
      - run: >
          npx -y https://prova-two-rho.vercel.app/prova-cli.tgz
          watch ${id}
          --network ${net}
`;
}
$("copy").onclick = async () => { const b = $("copy"); try { await navigator.clipboard.writeText($("yml").textContent); b.textContent = "Copied"; } catch { getSelection().selectAllChildren($("yml")); b.textContent = "Selected. Press copy"; } setTimeout(() => (b.textContent = "Copy the file"), 2000); };

const q = new URLSearchParams(location.search), asked = q.get("id");
if (asked && isC(asked)) { $("id").value = asked; $("net").value = q.get("network") === "testnet" ? "testnet" : "mainnet"; check(asked, $("net").value); } else pick("then");
const bar = () => document.querySelector("nav").classList.toggle("on", scrollY > 40); addEventListener("scroll", bar, { passive: true }); bar();
