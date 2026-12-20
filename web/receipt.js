// The recorded run on testnet, drawn as a receipt. Used by the home page and the demo.
import run from "../site/data/run.json";
import demo from "../site/data/gate.json";
import { h8 } from "./seam.js";

export const tx = (net, hash) => `https://stellar.expert/explorer/${net}/tx/${hash}`;
const at = k => run.tx[k].at.slice(11, 19), link = k => `<a href="${tx("testnet", run.tx[k].hash)}">${run.tx[k].hash.slice(0, 8)}</a>`;
const row = (time, text, l = "") => `<li><time>${time}</time><span>${text}</span>${l}</li>`;
const code = (name, a, b) => `<p>${name} <code>${h8(a)}</code> <code>${h8(b)}</code></p>`;
/** `still` shows every line at once. */
export const receipt = still => {
  const html = `<div class="receipts"><ol class="receipt"><li class="codes2">${code("Pool", demo.hash.pool1, demo.hash.pool2)}${code("Token", demo.hash.token1, demo.hash.token2)}</li>${row(at("propose"), "A colleague proposes two upgrades", link("propose"))}${row("12:46:10", "The reviewer rehearses them in the browser")}${row(at("approve"), "Approves with a fingerprint", link("approve"))}${row(at("apply"), "Both change in one transaction", link("apply"))}</ol><div class="cards"><div class="receipt no alone"><b>Without the Gate</b><p>The same two demo contracts. The pool was upgraded alone, and the next call to the token failed.</p>${link("alone")}</div><div class="receipt no refused"><b>Refused</b><p>An approved upgrade, sent after the contract had already moved to other code.</p>${link("refused")}</div></div></div>`;
  return still ? html.replaceAll("<li>", '<li class="in">').replace('"codes2"', '"codes2 in now"').replaceAll("receipt no", "receipt no in").replace('"cards"', '"cards both"') : html;
};
