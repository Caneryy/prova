// Every page and every example, on a desktop and a phone. Only "live" needs testnet.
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
