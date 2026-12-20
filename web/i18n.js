// The page is written in English. Other languages are laid over it: every text that appears is looked up here,
// so the rest of the code does not know about languages. Reports, code and contract names stay as they are.
import words from "./words.json";

const langs = ["en", "tr", "es"], asked = new URLSearchParams(location.search).get("lang");
if (langs.includes(asked)) localStorage.setItem("prova-lang", asked);
export const lang = [asked, localStorage.getItem("prova-lang"), navigator.language.slice(0, 2)].find(l => langs.includes(l)) ?? "en";
const col = langs.indexOf(lang), exact = new Map(), shaped = [];
if (col) for (const w of words) {
  if (!w[0].includes("{}")) { exact.set(w[0], w[col]); continue; }
  // A gap never swallows the end of a sentence.
  shaped.push([RegExp("^" + w[0].split("{}").map(s => s.replace(/[.*+?^$()|[\]\\{}]/g, "\\$&")).join("((?:(?!\\. ).)+?)") + "$", "s"), w[col]]);
}
function one(s) {
  if (exact.has(s)) return exact.get(s);
  for (const [r, to] of shaped) { const m = r.exec(s); if (m) { let i = 1; return to.replace(/\{(\d?)\}/g, (_, n) => t(m[n ? +n : i++])); } }
}
/** Looks up a whole text, then its sentences, longest run first. What is not found stays English. */
export function t(text) {
  if (!col || !/[a-z]/i.test(text)) return text;
  const [, a, s, z] = /^(\s*)(.*?)(\s*)$/s.exec(text), hit = one(s.replace(/\s+/g, " "));
  if (hit !== undefined) return a + hit + z;
  const parts = s.split(/(?<=[.!?:]) /); if (parts.length < 2) return text;
  const out = [];
  for (let i = 0; i < parts.length; ) { let j = parts.length, h; for (; j > i; j--) if ((h = one(parts.slice(i, j).join(" "))) !== undefined) break; out.push(h ?? parts[i]); i = Math.max(j, i + 1); }
  return a + out.join(" ") + z;
}

const skip = "code,pre,script,style,textarea,[translate=no]", attrs = ["placeholder", "aria-label", "title"], done = new WeakMap();
function text(n) { if (n.parentElement?.closest(skip) || done.get(n) === n.data) return; const to = t(n.data); done.set(n, to); if (to !== n.data) n.data = to; }
function walk(root) {
  if (root.nodeType === 3) return text(root); if (root.nodeType !== 1) return;
  const w = document.createTreeWalker(root, NodeFilter.SHOW_TEXT); while (w.nextNode()) text(w.currentNode);
  for (const e of [root, ...root.querySelectorAll("[placeholder],[aria-label],[title]")]) for (const a of attrs) { const v = e.getAttribute(a); if (v) { const to = t(v); if (to !== v) e.setAttribute(a, to); } }
}
export function start() {
  const pick = document.createElement("select"); pick.id = "lang"; pick.setAttribute("aria-label", "Language"); pick.setAttribute("translate", "no");
  pick.innerHTML = [["en", "English"], ["tr", "Türkçe"], ["es", "Español"]].map(([l, n]) => `<option value="${l}" lang="${l}" ${l === lang ? "selected" : ""}>${n}</option>`).join("");
  pick.onchange = () => { localStorage.setItem("prova-lang", pick.value); const u = new URL(location); u.searchParams.delete("lang"); u.href === location.href ? location.reload() : location.replace(u); };
  document.querySelector("footer").append(pick);
  if (!col) return;
  document.documentElement.lang = lang; document.title = t(document.title); walk(document.body);
  new MutationObserver(ms => ms.forEach(m => (m.type === "characterData" ? text(m.target) : m.addedNodes.forEach(walk)))).observe(document.body, { subtree: true, childList: true, characterData: true });
}
