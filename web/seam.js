// What a plan looks like: rows are moments, columns are calls. Used by the Gate page and the demo.
import pool from "../site/data/pool.json";
import demo from "../site/data/gate.json";

export const esc = s => String(s ?? "").replace(/[&<>"']/g, c => "&#" + c.charCodeAt(0) + ";");
export const short = s => String(s).replace(/\b([CG][A-Z2-7]{4})[A-Z2-7]{47}([A-Z2-7]{4})\b/g, "$1...$2"), h8 = h => (h ? h.slice(0, 8) : "none");
export const names = new Map([[pool.id, "Pool"], ...pool.tokens.map(t => [t.id, t.symbol.replace("variableDebt", "debt ")]), ...Object.entries(demo.names)]);
export const name = id => names.get(id) ?? short(id), isC = s => /^C[A-Z2-7]{55}$/.test(s), bad = f => f.bad ?? (["broken", "lost", "opened"].includes(f.status));
// A cut thread is a call that breaks at that moment.
export function seam(p) {
  const id = f => f.contract + f.function + f.args.join(), calls = p.findings.filter(f => f.status !== "inconclusive"), many = calls.length > 24;
  const cols = many ? [...new Set(calls.map(f => f.contract))].map(c => ({ label: name(c), title: c, has: calls.filter(f => f.contract === c).map(id) })) : calls.map(f => ({ label: f.function, sub: name(f.contract), title: f.contract, has: [id(f)] }));
  const n = p.upgrades.length, rows = [{ label: "Today", broken: [] }];
  if (n > 1) p.stages.forEach((s, i) => rows.push({ label: i ? `Then ${name(s.contract)}` : `${name(s.contract)} alone`, broken: s.broken }));
  rows.push({ label: n > 1 ? "All together" : "Upgraded", broken: p.findings.filter(bad), end: true });
  const why = new Map(); rows.forEach(r => r.broken.forEach(f => why.set(id(f), f.why)));
  const cell = (r, c) => { const cut = new Set(r.broken.map(id)), k = c.has.filter(x => cut.has(x)); return `<td class="${k.length ? "cut" : "on"}" ${k.length ? `tabindex="0" data-why="${esc(`${r.label}: ${many ? k.length + " calls to " : ""}${c.label}${k.length > 1 ? " break" : " breaks"}. ${short(why.get(k[0]) ?? "")}`)}"` : ""}><span class="sr">${k.length ? "breaks" : "holds"}</span></td>`; };
  return `<div class="scroll"><table class="seamtable ${cols.length > 6 ? "dense" : ""}"><thead><tr><td></td>${cols.map(c => `<th scope="col" title="${esc(c.title)}"><span>${c.sub ? `<small>${esc(c.sub)}</small>` : ""}${esc(c.label)}</span></th>`).join("")}</tr></thead><tbody>${rows.map(r => `<tr class="${r.end ? "end" : ""}"><th scope="row">${esc(r.label)}</th>${cols.map(c => cell(r, c)).join("")}</tr>`).join("")}</tbody></table></div><p class="why" aria-live="polite"></p>`;
}
