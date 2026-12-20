// Every page and every example, on a desktop and a phone. Only "live" needs testnet.
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { expect, test } from "@playwright/test";

let errors;
test.beforeEach(({ page }) => { errors = []; page.on("pageerror", e => errors.push(e.message)); });
test.afterEach(() => expect(errors).toEqual([]));
const fits = async page => expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);

for (const [example, says] of [["field", "6 calls would break"], ["rename", "would lose data"], ["price", "power of ten"], ["safe", "No break found"], ["pool", "20 calls would break"]])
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
  await page.click("[data-sample=own]");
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
