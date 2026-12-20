// Every page and every example, on a desktop and a phone. Only "live" needs testnet.
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { expect, test } from "@playwright/test";

let errors;
test.beforeEach(({ page }) => { errors = []; page.on("pageerror", e => errors.push(e.message)); });
test.afterEach(() => expect(errors).toEqual([]));
const fits = async page => expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);

for (const [example, says] of [["field", "6 calls would break"], ["rename", "would lose data"], ["price", "power of ten"], ["door", "lose its signature check"], ["safe", "No break found"], ["pool", "20 calls would break"]])
  test(`the example "${example}"`, async ({ page }) => {
    await page.goto("index.html");
    await page.click(`.pick [data-x=${example}]`);
    await expect(page.locator("#verdict")).toContainText(says, { timeout: 30_000 });
    await fits(page);
  });

test("the saved plans, and why a call breaks", async ({ page }) => {
  await page.goto("gate.html");
  await expect(page.locator(".answer")).toHaveText("Ship them in one transaction");
  await page.click("[data-sample=mainnet]");
  await expect(page.locator(".seamtable tbody tr")).toHaveCount(12);
  await page.locator(".cut").first().focus();
  await expect(page.locator(".why")).toContainText("no longer has the function get_reserve_indices");
  await fits(page);
});

test("wrong input says what to do", async ({ page }) => {
  await page.goto("gate.html");
  await page.click("[data-sample=own]"); // opens the form
  await page.click("#planform .bar2 .btn");
  await expect(page.locator("#planout")).toContainText("needs a contract address");
  await page.click("[data-tab=new]");
  await page.click("#newform .btn");
  await expect(page.locator("#newsay")).toContainText("Sign in first");
  await fits(page);
});

test("live: a proposal is read from testnet and rehearsed", async ({ page }) => {
  await page.goto("gate.html#gate");
  await page.click("[data-p='2']", { timeout: 45_000 });
  await page.click("[data-a=run]");
  await expect(page.locator("#runout")).toContainText("No break found", { timeout: 45_000 });
  await fits(page);
});

for (const [lang, title, answer, why] of [["tr", "Plan ve Gate", "Tek işlemde yayınla", "fonksiyonu yok"], ["es", "Planes y Gate", "Publícalos en una transacción", "ya no tiene la función"]])
  test(`the page in "${lang}"`, async ({ page }) => {
    await page.goto(`index.html?lang=${lang}`);
    await expect(page.locator('nav a[href="gate.html"]')).toHaveText(title);
    await expect(page.locator("html")).toHaveAttribute("lang", lang);
    await fits(page);
    // The choice stays, and text that appears later is translated too.
    await page.goto("gate.html");
    await expect(page.locator(".answer")).toHaveText(answer);
    await page.locator(".cut").first().focus();
    await expect(page.locator(".why")).toContainText(why);
    await expect(page.locator("#planout")).not.toContainText(/calls run|not tried/);
    await fits(page);
  });

// The site's security headers allow the report's script by its hash, so a changed report has to change vercel.json too.
test("a full report opens", async ({ page }) => {
  await page.goto("reports/price.html");
  await expect(page.locator("main")).toContainText("What this did not cover");
  const script = await page.evaluate(() => [...document.scripts].find(s => s.type !== "application/json").textContent);
  const hash = createHash("sha256").update(script).digest("base64");
  expect(readFileSync("../site/vercel.json", "utf8")).toContain(hash);
});

test("the demo plays to the end by itself, on saved data", async ({ page }) => {
  test.setTimeout(240_000);
  await page.goto("demo.html");
  await fits(page);
  for (const [name, says] of [["The problem", "no withdrawals"], ["Locked out", "3 savers locked out"], ["Silent errors", "$59,106,312,977.03"], ["Who broke you", "broke 2 calls of yours"], ["Plan", "Together, everything holds"], ["Gate", "Both change in one transaction"]]) {
    await expect(page.locator(".parts [aria-current]")).toContainText(name, { timeout: 60_000 });
    await expect(page.locator(".screen")).toContainText(says, { timeout: 25_000 });
    if (!["Gate", "The problem"].includes(name)) await expect(page.locator(".kind")).toHaveText("Live");
    await fits(page);
  }
  await expect(page.locator(".toggle")).toHaveText("Watch again", { timeout: 60_000 });
});

test("the demo waits on the home page until it is seen, then can be paused", async ({ page }) => {
  await page.goto("index.html");
  expect(await page.evaluate(() => window.demo.playing)).toBe(false);
  await page.locator("#demo").scrollIntoViewIfNeeded();
  await page.evaluate(() => document.getElementById("demo").scrollIntoView({ block: "center", behavior: "instant" }));
  await expect.poll(() => page.evaluate(() => window.demo.playing)).toBe(true);
  await page.click(".toggle");
  expect(await page.evaluate(() => window.demo.playing)).toBe(false);
  await fits(page);
});

test("your own rule reaches the engine", async ({ page }) => {
  await page.goto("/index.html"); await page.click(".pick [data-x=own]"); await expect(page.locator("#keep")).toBeVisible();
  const job = page.evaluate(() => new Promise(ok => { const W = Worker; window.Worker = class extends W { postMessage(m, ...r) { ok(m.job); super.postMessage(m, ...r); } }; }));
  await page.fill("#addr", "CCM7UBNTZOWPTS2HTNFMQSPVBQHXL366F6FMP5D2QSO24Q4SCYJKYFR5"); await page.check("#last"); await page.fill("#keep", "total_supply, price=2%"); await page.click("#go");
  expect((await job).keep).toEqual(["total_supply", "price=2%"]);
});

test("the watch page shows who broke a mainnet token, then checks live", async ({ page }) => {
  await page.goto("watch.html");
  await expect(page.locator("#answer h2")).toHaveText("Somebody else's upgrade broke 2 calls of yours");
  await expect(page.locator(".patch.cut mark")).toHaveCount(2);
  await fits(page);
  await page.click("[data-w=waiting]");
  await expect(page.locator(".weave")).toContainText("An upgrade is waiting", { timeout: 80_000 });
  await expect(page.locator("#yml")).toContainText("--network testnet");
});
